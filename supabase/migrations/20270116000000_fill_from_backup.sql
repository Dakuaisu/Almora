-- An empty server takes a whole shop from the rows of a full backup, when its own data was lost.
-- One transaction: the rows are read, checked against themselves and written, then the server's own
-- full pull must be the rows again, else nothing is kept. What follows from other figures is never
-- copied (balances, dues, ledgers, stock in packets), so a file that does not agree with itself
-- shows there. The core's `confirmation::filled` applies the same rules in the same words.
--
-- The rows come as text in one request: the terms kept with the request hold their digest instead,
-- which a repeated request and a lookup compare. Every account's statements end after 8 seconds; a
-- pull may take 120 and this 150, as it writes a shop and then pulls it.
--
-- The revision ends far above the file's and the server's own, and the change history is empty, so
-- every device takes a full copy. No request from before the loss is known any more: a lookup says
-- so, and the device asks its user before it sends one that could be saved twice.

insert into alm_private.permissions (function_name, manager) values ('fill_from_backup', false);

-- When this server was filled from a backup; null for one that never was.
alter table public.authority_state add column filled_at timestamptz;

create function alm_private.not_filled(p_why text)
returns void
language plpgsql
set search_path = ''
as $$
begin
    perform alm_private.invalid(p_why || ' Nothing was changed.');
end;
$$;

-- The first kind of record this server holds; null for an empty one. The shop's details, its
-- settings and the log of saving them are no records: restoring a backup's settings puts them on an
-- empty server.
create function alm_private.shop_records()
returns text
language sql
stable
set search_path = ''
as $$
    select case
        when exists (select 1 from public.sales) then 'bills'
        when exists (select 1 from public.receipts) then 'payments'
        when exists (select 1 from public.products) then 'products'
        when exists (select 1 from public.customers) then 'customers'
        when exists (select 1 from public.purchase_orders) then 'purchase orders'
        when exists (select 1 from public.suppliers) then 'suppliers'
        when exists (select 1 from public.cash_days) then 'Cash Book days'
        when exists (select 1 from public.gst_bills)
            or exists (select 1 from public.gst_deleted) then 'GST invoices'
        when exists (select 1 from public.crate_templates) then 'crates'
        when exists (select 1 from public.godown_rows) then 'godown items'
        when exists (select 1 from public.legacy_manifests) then 'old-app imports'
        when exists (select 1 from public.activity where kind not in ('restore', 'shop-details'))
            then 'records in its activity log'
    end
$$;

-- The first place where p_held is not p_file, as the core's `filled::difference` names it; null
-- when they are the same.
create function alm_private.row_difference(p_file jsonb, p_held jsonb, p_path text default '')
returns text
language plpgsql
immutable
set search_path = ''
as $$
declare
    v_step text := case when p_path = '' then '' else p_path || ' › ' end;
    v_key text;
    v_place bigint;
    v_file jsonb;
    v_held jsonb;
begin
    if p_file is not distinct from p_held then
        return null;
    end if;
    if jsonb_typeof(p_file) = 'object' and jsonb_typeof(p_held) = 'object' then
        for v_key in
            select u.k from (select jsonb_object_keys(p_file) as k
                union select jsonb_object_keys(p_held)) u order by u.k collate "C"
        loop
            if p_file -> v_key is distinct from p_held -> v_key then
                return alm_private.row_difference(p_file -> v_key, p_held -> v_key, v_step || v_key);
            end if;
        end loop;
    elsif jsonb_typeof(p_file) = 'array' and jsonb_typeof(p_held) = 'array' then
        select n, f.e, h.e into v_place, v_file, v_held
            from jsonb_array_elements(p_file) with ordinality f(e, n)
                full join jsonb_array_elements(p_held) with ordinality h(e, n) using (n)
            where f.e is distinct from h.e
            order by n limit 1;
        return alm_private.row_difference(v_file, v_held, v_step || 'row ' || v_place);
    end if;
    return p_path;
end;
$$;

-- True while a fill writes the rows of a file: a receipt, an ordered line and a crate keep the pack
-- they were saved with, which today's pack of the product must not judge again.
create function alm_private.filling()
returns boolean
language sql
stable
set search_path = ''
as $$
    select coalesce(current_setting('alm.filling', true), '') = 'on'
$$;

create or replace function alm_private.receipt_pack_snapshot() returns trigger
language plpgsql set search_path = '' as $$
begin
    if alm_private.filling() then
        return new;
    end if;
    select p.id, p.pack_size into new.inventory_product, new.pack_size from public.purchase_lines l
        join public.products p on p.id = l.product_id
        where l.po_id = new.po_id and l.position = new.position;
    new.inventory_recorded := true;
    return new;
end;
$$;

create or replace function alm_private.component_whole_pieces()
returns trigger
language plpgsql
set search_path = ''
as $$
declare
    v_refusal text;
begin
    if alm_private.filling() then
        return new;
    end if;
    v_refusal := (select alm_private.quantity_refusal(item, new.quantity, new.piece, pack_size)
        from public.products where id = new.product_id);
    if v_refusal is not null then
        perform alm_private.invalid(v_refusal);
    end if;
    return new;
end;
$$;

create or replace function alm_private.ordered_whole_pieces()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if not alm_private.filling() then
        perform alm_private.packet_pieces(new.product_id, new.ordered);
    end if;
    return new;
end;
$$;

-- The lots, bills, bill lines and what each line holds, from a file's book. A bill's place in the
-- file is its id, a lot's place its id, so that later ones go on after them.
create function alm_private.read_filling(p_book jsonb)
returns void
language plpgsql
set search_path = ''
as $$
begin
    create temp table if not exists filling_lots (
        id bigint primary key, product_id bigint not null, place bigint not null, body jsonb not null
    ) on commit drop;
    create temp table if not exists filling_bills (
        id bigint primary key, body jsonb not null, invoice bigint, live boolean not null,
        ordinary integer not null
    ) on commit drop;
    -- `short`: pieces sold beyond stock, which no lot holds.
    create temp table if not exists filling_takes (
        sale_id bigint not null, position integer not null, product_id bigint not null,
        short boolean not null, lot_id bigint, pieces bigint not null, pack integer not null,
        cost bigint, basis jsonb, unit bigint, seq bigint
    ) on commit drop;
    -- `sold`: the pack the line was sold in; `pack` and `pieces`: as the bill holds them now.
    create temp table if not exists filling_lines (
        sale_id bigint not null, position integer not null, product_id bigint, quantity numeric,
        piece_unit boolean not null, price bigint, crated boolean not null, sold integer,
        pack integer, pieces bigint, sound boolean not null, basis jsonb, frozen boolean not null,
        frozen_unit bigint, cost bigint, primary key (sale_id, position)
    ) on commit drop;
    truncate pg_temp.filling_lots, pg_temp.filling_bills, pg_temp.filling_takes,
        pg_temp.filling_lines;

    insert into pg_temp.filling_lots (id, product_id, place, body)
        select row_number() over (order by p.n, l.n), (p.e ->> 'id')::bigint, l.n - 1, l.e
        from jsonb_array_elements(p_book -> 'products') with ordinality p(e, n)
            cross join lateral jsonb_array_elements(p.e -> 'lots') with ordinality l(e, n);
    insert into pg_temp.filling_bills (id, body, invoice, live, ordinary)
        select n, e, (e ->> 'invoice')::bigint, not (e ->> 'cancelled')::boolean,
            jsonb_array_length(e -> 'lines')
        from jsonb_array_elements(p_book -> 'sales') with ordinality t(e, n);
    analyze pg_temp.filling_lots;
    analyze pg_temp.filling_bills;

    insert into pg_temp.filling_takes (sale_id, position, product_id, short, lot_id, pieces, pack,
            cost, basis)
        select a.sale_id, a.position, a.product_id, false, l.id, (a.e ->> 5)::bigint,
            (a.e ->> 6)::integer, (a.e ->> 4)::bigint, nullif(a.e -> 7, 'null'::jsonb)
        from (
            select b.id as sale_id, (t.e ->> 0)::integer as position,
                (t.e ->> 1)::bigint as product_id, (t.e ->> 2)::bigint as place, t.e
            from pg_temp.filling_bills b
                cross join lateral jsonb_array_elements(b.body -> 'allocations') t(e)
        ) a
        left join pg_temp.filling_lots l on l.product_id = a.product_id and l.place = a.place;
    insert into pg_temp.filling_takes (sale_id, position, product_id, short, pieces, pack, cost,
            basis, unit, seq)
        select b.id, (t.e ->> 0)::integer, (t.e ->> 1)::bigint, true, (t.e ->> 2)::bigint,
            (t.e ->> 3)::integer,
            alm_private.floor_div(2 * (t.e ->> 2)::numeric * (t.e ->> 4)::numeric
                + (t.e ->> 3)::numeric, 2 * (t.e ->> 3)::numeric)::bigint,
            nullif(t.e -> 6, 'null'::jsonb), (t.e ->> 4)::bigint, (t.e ->> 5)::bigint
        from pg_temp.filling_bills b
            cross join lateral jsonb_array_elements(b.body -> 'shorts') t(e);
    analyze pg_temp.filling_takes;

    -- The lines of the bill first, then what each crate holds, in pieces. A line's cost is its own
    -- exact one, else the unit its first edit froze, else that of its lots.
    insert into pg_temp.filling_lines (sale_id, position, product_id, quantity, piece_unit, price,
            crated, sold, pack, pieces, sound, basis, frozen, frozen_unit, cost)
        with listed as materialized (
            select b.id as sale_id, (t.n - 1)::integer as position,
                (t.e ->> 0)::bigint as product_id, (t.e ->> 1)::numeric as quantity,
                coalesce((t.e ->> 2)::boolean, false) as piece_unit,
                (b.body -> 'prices' ->> (t.n - 1)::integer)::bigint as price, false as crated,
                (b.body -> 'line_packs' ->> (t.n - 1)::integer)::integer as sold
            from pg_temp.filling_bills b
                cross join lateral jsonb_array_elements(b.body -> 'lines') with ordinality t(e, n)
            union all
            select c.sale_id, c.ordinary + c.place, c.product_id,
                c.crates * c.each * case when c.piece then 1 else (c.packs ->> c.place)::integer end,
                false, 0, true, (c.packs ->> c.place)::integer
            from (
                select b.id as sale_id, b.ordinary, b.body -> 'crate_packs' as packs,
                    (r.e ->> 'quantity')::numeric as crates, (p.e ->> 0)::bigint as product_id,
                    (p.e ->> 1)::numeric as each, (p.e ->> 2)::boolean as piece,
                    (row_number() over (partition by b.id order by r.n, p.n) - 1)::integer as place
                from pg_temp.filling_bills b
                    cross join lateral jsonb_array_elements(b.body -> 'crate_rows')
                        with ordinality r(e, n)
                    cross join lateral jsonb_array_elements(r.e -> 'components')
                        with ordinality p(e, n)
            ) c
        ), held as materialized (
            select t.sale_id, t.position, min(t.product_id) as product_id, min(t.pack) as pack,
                sum(t.pieces)::bigint as pieces, (array_agg(t.basis))[1] as basis,
                case when count(t.cost) = count(*) then sum(t.cost)::bigint end as cost,
                min(t.product_id) = max(t.product_id) and min(t.pack) = max(t.pack)
                    and bool_and(t.pieces <> 0 and (t.short or t.lot_id is not null)) as sound
            from pg_temp.filling_takes t
            group by t.sale_id, t.position
        ), frozen as materialized (
            select b.id as sale_id, (u.e ->> 0)::integer as position, (u.e ->> 1)::bigint as unit
            from pg_temp.filling_bills b
                cross join lateral jsonb_array_elements(b.body -> 'line_units') u(e)
        ), sold as (
            select l.sale_id, l.position, l.product_id, l.quantity, l.piece_unit, l.price, l.crated,
                coalesce(l.sold, case when not l.crated then h.pack end) as sold,
                h.pack, h.pieces, h.sound, h.product_id as held_product, h.basis,
                h.cost as lots_cost, f.sale_id is not null as frozen, f.unit
            from listed l
                left join held h on h.sale_id = l.sale_id and h.position = l.position
                left join frozen f on f.sale_id = l.sale_id and f.position = l.position
        ), made as (
            select s.*, s.quantity * case when s.piece_unit or s.crated then 1 else s.sold end
                as made
            from sold s
        )
        select m.sale_id, m.position, m.product_id, m.quantity, m.piece_unit, m.price, m.crated,
            m.sold, m.pack, m.pieces,
            coalesce(m.sound and m.held_product = m.product_id and m.price is not null
                and mod(m.made, 1) = 0 and m.pieces::numeric * m.sold = m.made * m.pack, false),
            m.basis, m.frozen, m.unit,
            case when m.basis is not null then
                    alm_private.floor_div(2 * (m.basis ->> 0)::numeric * m.pieces
                        + (m.basis ->> 1)::numeric * (m.basis ->> 2)::numeric,
                        2 * (m.basis ->> 1)::numeric * (m.basis ->> 2)::numeric)::bigint
                when m.frozen then m.unit * m.pieces
                else m.lots_cost end
        from made m;
    analyze pg_temp.filling_lines;
end;
$$;

-- What the tables cannot see: every record another one names is there, each next number is free,
-- stock is what the lots hold less what is short, and each bill's lines come to its total, its cost
-- and what it took from stock. The rest shows when the pull is compared with the file.
create function alm_private.check_filling(p_rows jsonb)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_book jsonb := p_rows #> '{owner,book}';
    v_settings jsonb := v_book -> 'settings';
    v_next bigint := (v_settings ->> 'next_invoice')::bigint;
    v_invoice bigint;
    v_wrong boolean;
    v_item text;
begin
    if exists (select 1 from jsonb_array_elements(v_book -> 'customers') c
            where (c ->> 'registered')::boolean
                and not exists (select 1 from jsonb_array_elements(p_rows -> 'customers') l
                    where l ->> 'id' = c ->> 'id'))
        or exists (select 1 from (
                select b.body #>> '{customer,id}' as id from pg_temp.filling_bills b
                    where b.body #>> '{customer,kind}' = 'selected'
                union all
                select r ->> 'customer' from jsonb_array_elements(v_book -> 'receipts') r
            ) n where not exists (select 1 from jsonb_array_elements(v_book -> 'customers') c
                where c ->> 'id' = n.id))
    then
        perform alm_private.not_filled('The file names a customer it does not hold.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book -> 'checkout_terms') t
            where not exists (select 1 from jsonb_array_elements(v_book -> 'products') p
                where p ->> 'id' = t ->> 0)) then
        perform alm_private.not_filled('The file names a product it does not hold.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book #> '{purchasing,orders}') o
            where not exists (select 1 from jsonb_array_elements(v_book #> '{purchasing,suppliers}') s
                where s ->> 0 = o ->> 'supplier')) then
        perform alm_private.not_filled('The file names a supplier it does not hold.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book #> '{purchasing,quotes}') q
            where not exists (select 1 from jsonb_array_elements(v_book -> 'products') p
                where p ->> 'id' = q ->> 0)) then
        perform alm_private.not_filled('The file names a product it does not hold.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book #> '{purchasing,quotes}') q
                cross join lateral jsonb_array_elements(q -> 1) r
            where not exists (select 1 from jsonb_array_elements(v_book #> '{purchasing,suppliers}') s
                where s ->> 1 = r ->> 0)) then
        perform alm_private.not_filled('The file names a supplier it does not hold.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book #> '{legacy,records}') r
            where not exists (select 1 from jsonb_array_elements(v_book #> '{legacy,manifests}') m
                where m ->> 'id' = r ->> 'manifest')) then
        perform alm_private.not_filled('The file names an old-app import it does not hold.');
    end if;

    select b.invoice, b.invoice < 1 or b.nth > 1 into v_invoice, v_wrong
        from (select id, invoice, row_number() over (partition by invoice order by id) as nth
            from pg_temp.filling_bills) b
        where b.invoice < 1 or b.nth > 1 or b.invoice >= v_next
        order by b.id limit 1;
    if v_wrong then
        perform alm_private.not_filled('Bill #' || v_invoice || ' in the file does not add up.');
    elsif v_invoice is not null then
        perform alm_private.not_filled('The file''s next bill number is already used.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book -> 'cash_days') d
            where (d ->> 'id')::bigint >= (v_settings ->> 'next_cash')::bigint) then
        perform alm_private.not_filled('The file''s next Cash Book number is already used.');
    end if;
    if exists (select 1 from jsonb_array_elements(v_book #> '{crates,templates}') t
            where (t ->> 'id')::bigint > (v_book #>> '{crates,last_id}')::bigint) then
        perform alm_private.not_filled('The file''s next crate number is already used.');
    end if;
    if (v_settings ->> 'loading')::bigint < 0 then
        perform alm_private.not_filled('The file does not hold the rows of a whole shop.');
    end if;

    select coalesce(p.e #>> '{details,item}', p.e ->> 'id') into v_item
        from jsonb_array_elements(v_book -> 'products') with ordinality p(e, n)
            left join (select product_id, sum((body ->> 3)::bigint) as pieces
                from pg_temp.filling_lots group by product_id) l
                on l.product_id = (p.e ->> 'id')::bigint
            left join (select t.product_id, sum(t.pieces) as pieces
                from pg_temp.filling_takes t join pg_temp.filling_bills b on b.id = t.sale_id
                where t.short and b.live group by t.product_id) s
                on s.product_id = (p.e ->> 'id')::bigint
        where (p.e ->> 'piece_qty')::bigint is distinct from coalesce(l.pieces, 0)
            - coalesce(s.pieces, 0) - coalesce((p.e ->> 'count_short')::bigint, 0)
        order by p.n limit 1;
    if found then
        perform alm_private.not_filled('The stock of ' || v_item
            || ' in the file is not what its lots hold.');
    end if;

    select b.invoice into v_invoice
        from pg_temp.filling_bills b
            left join (
                select sale_id, bool_and(sound) as sound,
                    sum(case when crated then 0 else alm_private.quantity_amount(price, quantity) end)
                        as amount,
                    case when count(cost) = count(*) then sum(cost) end as cost,
                    jsonb_agg(jsonb_build_array(pieces, pack)) filter (where pieces is not null)
                        as demands
                from pg_temp.filling_lines group by sale_id
            ) l on l.sale_id = b.id
            left join lateral (
                select sum(alm_private.quantity_amount(
                    (b.body -> 'prices' ->> (b.ordinary + r.n - 1)::integer)::bigint,
                    (r.e ->> 'quantity')::numeric)) as amount
                from jsonb_array_elements(b.body -> 'crate_rows') with ordinality r(e, n)
            ) c on true
        where not coalesce(l.sound, true) or b.body ->> 'date' is null
            or (b.body ->> 'total')::bigint is distinct from coalesce(l.amount, 0)
                + coalesce(c.amount, 0) + case when (b.body ->> 'loading')::bigint = 0 then 0
                    else alm_private.piece_loading((b.body ->> 'loading')::bigint,
                        coalesce(l.demands, '[]'::jsonb)) end
            or (b.body ->> 'cost')::bigint is distinct from
                case when l.sale_id is null then 0 else l.cost end
            or b.id in (select t.sale_id from pg_temp.filling_takes t
                left join pg_temp.filling_lines x on x.sale_id = t.sale_id and x.position = t.position
                where x.sale_id is null)
        order by b.id limit 1;
    if found then
        perform alm_private.not_filled('Bill #' || v_invoice || ' in the file does not add up.');
    end if;
end;
$$;

-- Products, lots, bills with their lines and what each holds, counts.
create function alm_private.write_filled_sales(p_rows jsonb, p_rev bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_book jsonb := p_rows #> '{owner,book}';
begin
    insert into public.products (id, item, brand, sell_minor, buy_minor, reorder_level, stock,
            piece_qty, pack_size, fridge, seeded_opening, count_short_qty, gst_rate, cess, hsn,
            pack_label, uom, mrp_minor, provisional_minor, purchase_item, purchase_buy_minor,
            purchase_avg_minor, purchase_cost_seq, ord, rev)
        select (p.e ->> 'id')::bigint, p.e #>> '{details,item}', p.e #>> '{details,brand}',
            (p.e ->> 'sell')::bigint, (p.e ->> 'buy')::bigint,
            (p.e #>> '{details,reorder_level}')::integer, (p.e ->> 'stock')::integer,
            (p.e ->> 'piece_qty')::bigint, (p.e ->> 'pack_size')::integer,
            (p.e ->> 'fridge')::integer, (p.e ->> 'seeded_opening')::integer,
            coalesce((p.e ->> 'count_short')::bigint, 0), (p.e #>> '{details,gst_rate}')::integer,
            (p.e #>> '{details,cess}')::integer, p.e #>> '{details,hsn}',
            p.e #>> '{details,pack_size}', p.e #>> '{details,uom}',
            (p.e #>> '{details,mrp}')::bigint,
            -- Only a product billed at another rate than its own has one.
            nullif((c.e ->> 'rate')::bigint, (p.e ->> 'sell')::bigint),
            b.e ->> 1, (b.e ->> 2)::bigint, (a.e ->> 1)::bigint, a.n, p.n, p_rev
        from jsonb_array_elements(v_book -> 'products') with ordinality p(e, n)
            left join jsonb_array_elements(p_rows -> 'catalog') c(e) on c.e ->> 'id' = p.e ->> 'id'
            left join jsonb_array_elements(v_book #> '{purchasing,products}') b(e)
                on b.e ->> 0 = p.e ->> 'id'
            left join jsonb_array_elements(v_book #> '{purchasing,costs}') with ordinality a(e, n)
                on a.e ->> 0 = p.e ->> 'id';

    insert into public.product_lots (id, product_id, received_on, remaining, unit_cost_minor,
            piece_qty, pack_size, first_pieces, source, po_id, po_line, po_receipt)
        overriding system value
        select l.id, l.product_id, (l.body ->> 0)::date, (l.body ->> 1)::integer,
            (l.body ->> 2)::bigint, (l.body ->> 3)::bigint, (l.body ->> 4)::integer,
            (l.body ->> 5)::bigint,
            case when o.receipt is not null then 'receipt' else l.body ->> 6 end,
            (o.receipt ->> 0)::bigint, (o.receipt ->> 1)::integer, (o.receipt ->> 2)::integer
        from pg_temp.filling_lots l
            cross join lateral (select case when jsonb_typeof(l.body -> 6) = 'array'
                then l.body -> 6 end as receipt) o;
    -- A lot from before its source was kept: the table's trigger gave it one.
    update public.product_lots p set first_pieces = (l.body ->> 5)::bigint,
            source = case when l.body ->> 6 is null then null else p.source end
        from pg_temp.filling_lots l
        where l.id = p.id and (l.body ->> 5 is null or l.body ->> 6 is null);

    -- A deleted customer's name is the one its payments show, else the one on its first bill.
    insert into public.customers (id, name, opening_minor, opening_date, registered, has_balance,
            has_opening, mobile, addr1, addr2, gstin, rev)
        select c.e ->> 'id', coalesce(l.e ->> 'name', k.name, c.e ->> 'id'),
            coalesce((c.e ->> 'opening')::bigint, 0), (c.e ->> 'opening_date')::date,
            (c.e ->> 'registered')::boolean, (c.e ->> 'balance') is not null,
            (c.e ->> 'has_opening')::boolean, coalesce(l.e ->> 'mobile', ''),
            coalesce(l.e ->> 'addr1', ''), coalesce(l.e ->> 'addr2', ''),
            coalesce(l.e ->> 'gstin', ''), p_rev
        from jsonb_array_elements(v_book -> 'customers') c(e)
            left join jsonb_array_elements(p_rows -> 'customers') l(e) on l.e ->> 'id' = c.e ->> 'id'
            left join (
                select distinct on (u.id) u.id, u.name from (
                    select r.e ->> 'customer' as id, s.e ->> 'customer' as name, 0 as rank, r.n
                    from jsonb_array_elements(v_book -> 'receipts') with ordinality r(e, n)
                        join jsonb_array_elements(p_rows -> 'receipts') with ordinality s(e, n)
                            on s.n = r.n
                    union all
                    select b.body #>> '{customer,id}', b.body #>> '{customer,name}', 1, b.id
                    from pg_temp.filling_bills b
                ) u where u.id is not null order by u.id, u.rank, u.n
            ) k on k.id = c.e ->> 'id';

    insert into public.sales (id, invoice_no, draft_id, posted_at, customer_id, customer_name,
            sale_date, total_minor, paid_minor, loading_minor, payment_mode, cancelled,
            cancel_reason, note, epoch, edits, cost_minor, balance_after, crate_rows, crate_packs, rev)
        overriding system value
        select b.id, b.invoice, b.body ->> 'draft',
            timestamptz 'epoch' + (b.body ->> 'creation_key')::bigint * interval '1 millisecond',
            b.body #>> '{customer,id}', coalesce(b.body #>> '{customer,name}', ''),
            (b.body ->> 'date')::date, (b.body ->> 'total')::bigint,
            (b.body #>> '{payment,amount}')::bigint, (b.body ->> 'loading')::bigint,
            case when (b.body ->> 'online')::boolean then 'online'
                when (b.body #>> '{payment,credit}')::boolean then 'credit' else 'cash' end,
            not b.live, b.body ->> 'cancel_reason', coalesce(b.body ->> 'note', ''),
            (b.body ->> 'epoch')::bigint, (b.body ->> 'edits')::bigint, (b.body ->> 'cost')::bigint,
            (b.body ->> 'customer_balance')::bigint, b.body -> 'crate_rows',
            -- As a new bill keeps them: the pack of what a crate holds in pieces.
            coalesce((select jsonb_agg(case when (p.e ->> 2)::boolean
                    then b.body -> 'crate_packs' -> (p.place - 1)::integer else '1'::jsonb end
                    order by p.place)
                from (select c.e, row_number() over (order by r.n, c.n) as place
                    from jsonb_array_elements(b.body -> 'crate_rows') with ordinality r(e, n)
                        cross join lateral jsonb_array_elements(r.e -> 'components')
                            with ordinality c(e, n)) p), '[]'::jsonb),
            p_rev
        from pg_temp.filling_bills b;

    -- A bill whose lines name their packs though none is sold by Piece or was converted keeps
    -- naming them.
    insert into public.sale_lines (sale_id, position, product_id, quantity, unit_price_minor,
            amount_minor, cost_minor, item, frozen, frozen_unit, piece_billing, cost_basis_minor,
            cost_basis_pieces, cost_basis_numerator, cost_basis_denominator, piece_qty, pack_size,
            piece_unit, pack_label, uom, mrp_minor, sold_pack)
        select l.sale_id, l.position, l.product_id, l.quantity, l.price,
            alm_private.quantity_amount(l.price, l.quantity), l.cost, i.e ->> 1, l.frozen,
            l.frozen_unit, true, l.cost, coalesce((l.basis ->> 2)::bigint, abs(l.pieces)),
            (l.basis ->> 0)::numeric, (l.basis ->> 1)::numeric, l.pieces, l.pack, l.piece_unit,
            i.e ->> 2, i.e ->> 3, (i.e ->> 4)::bigint,
            case when l.sold <> l.pack or (not l.crated and l.named and not l.told) then l.sold end
        from (
            select f.*, jsonb_typeof(b.body -> 'line_packs') = 'array' as named,
                b.body -> 'items' as items,
                coalesce(bool_or(f.piece_unit or f.sold <> f.pack) filter (where not f.crated)
                    over (partition by f.sale_id), false) as told
            from pg_temp.filling_lines f join pg_temp.filling_bills b on b.id = f.sale_id
        ) l
        cross join lateral (select l.items -> l.position as e) i;
    insert into public.sale_line_lots (sale_id, position, lot_id, quantity, piece_qty, pack_size)
        select t.sale_id, t.position, t.lot_id, 1, t.pieces, (l.body ->> 4)::integer
        from pg_temp.filling_takes t join pg_temp.filling_lots l on l.id = t.lot_id
        where not t.short;
    -- What the pieces cost when they were sold, whatever the lot costs now.
    update public.sale_line_lots a set cost_minor = t.cost
        from pg_temp.filling_takes t
        where not t.short and t.sale_id = a.sale_id and t.position = a.position
            and t.lot_id = a.lot_id and a.cost_minor is distinct from t.cost;
    insert into public.sale_line_shorts (sale_id, position, product_id, piece_qty, pack_size,
            unit_cost_minor, seq)
        select t.sale_id, t.position, t.product_id, t.pieces, t.pack, t.unit, t.seq
        from pg_temp.filling_takes t where t.short;

    insert into public.stock_counts (id, product_id, count_date, from_qty, to_qty, reason, note,
            from_piece_qty, to_piece_qty, pack_size)
        overriding system value
        select (c ->> 'seq')::bigint, (p ->> 'id')::bigint, (c ->> 'date')::date,
            (c ->> 'from')::integer, (c ->> 'to')::integer, c ->> 'reason', c ->> 'note',
            (c -> 'pieces' ->> 0)::bigint, (c -> 'pieces' ->> 1)::bigint,
            (c -> 'pieces' ->> 2)::integer
        from jsonb_array_elements(v_book -> 'products') p
            cross join lateral jsonb_array_elements(p -> 'counts') c;
    insert into public.receipts (id, customer_id, receipt_date, amount_minor, online, after_invoice,
            created_ms, selected_name, note, rev)
        overriding system value
        select r.n, r.e ->> 'customer', (r.e ->> 'date')::date, (r.e ->> 'amount')::bigint,
            (r.e ->> 'online')::boolean, (r.e ->> 'after_invoice')::bigint,
            (r.e ->> 'creation_key')::bigint, r.e ->> 'selected_name', coalesce(r.e ->> 'note', ''),
            p_rev
        from jsonb_array_elements(v_book -> 'receipts') with ordinality r(e, n);

    -- One mark for each bill, instead of one for each row written of it.
    delete from alm_private.sale_marks where true;
    insert into alm_private.sale_marks (sale_id) select id from public.sales;
end;
$$;

-- Suppliers, orders, crates, Godown, Cash Book, GST invoices, imports, the log and the settings.
create function alm_private.write_filled_books(p_rows jsonb, p_rev bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_book jsonb := p_rows #> '{owner,book}';
    v_purchasing jsonb := v_book -> 'purchasing';
    v_settings jsonb := v_book -> 'settings';
    v_shop jsonb := p_rows -> 'shop';
begin
    insert into public.suppliers (id, name, mobile, note, price_column, rev)
        select (s ->> 0)::bigint, s ->> 1, coalesce(s ->> 2, ''), coalesce(s ->> 3, ''),
            v_purchasing -> 'price_suppliers' @> (s -> 0), p_rev
        from jsonb_array_elements(v_purchasing -> 'suppliers') s;
    insert into public.supplier_prices (product_id, supplier_id, rate_minor, seq, rev)
        select (q.e ->> 0)::bigint, s.id, (r.e ->> 1)::bigint,
            row_number() over (order by q.n, r.n), p_rev
        from jsonb_array_elements(v_purchasing -> 'quotes') with ordinality q(e, n)
            cross join lateral jsonb_array_elements(q.e -> 1) with ordinality r(e, n)
            join public.suppliers s on s.name = r.e ->> 0;

    insert into public.purchase_orders (id, supplier_id, supplier_name, order_date, note, cancelled,
            edits, rev)
        select (o ->> 'id')::bigint, (o ->> 'supplier')::bigint, o ->> 'supplier_name',
            (o ->> 'date')::date, o ->> 'note', (o ->> 'cancelled')::boolean,
            coalesce((o ->> 'edits')::bigint, 0), p_rev
        from jsonb_array_elements(v_purchasing -> 'orders') o;
    insert into public.purchase_lines (po_id, position, item, product_id, ordered, received, closed,
            rate_minor)
        select (o ->> 'id')::bigint, l.n - 1, l.e ->> 'item', (l.e ->> 'product')::bigint,
            (l.e ->> 'ordered')::numeric, (l.e ->> 'received')::numeric,
            (l.e ->> 'closed')::numeric, (l.e ->> 'rate')::bigint
        from jsonb_array_elements(v_purchasing -> 'orders') o
            cross join lateral jsonb_array_elements(o -> 'lines') with ordinality l(e, n);
    -- What a receipt put into stock: null from before it was kept, false for no product.
    insert into public.purchase_receipts (po_id, position, seq, receipt_date, quantity, rate_minor,
            inventory_recorded, inventory_product, pack_size)
        overriding system value
        select (o.e ->> 'id')::bigint, l.n - 1, row_number() over (order by o.n, l.n, r.n),
            (r.e ->> 0)::date, (r.e ->> 1)::numeric, (r.e ->> 2)::bigint, (r.e ->> 3) is not null,
            (i.stock ->> 0)::bigint, (i.stock ->> 1)::integer
        from jsonb_array_elements(v_purchasing -> 'orders') with ordinality o(e, n)
            cross join lateral jsonb_array_elements(o.e -> 'lines') with ordinality l(e, n)
            cross join lateral jsonb_array_elements(l.e -> 'receipts') with ordinality r(e, n)
            cross join lateral (select case when jsonb_typeof(r.e -> 3) = 'array'
                then r.e -> 3 end as stock) i;
    -- Last: a deleted order takes no line, and an order puts its supplier back on the list.
    update public.purchase_orders set deleted = true
        where id in (select (o ->> 'id')::bigint
            from jsonb_array_elements(v_purchasing -> 'orders') o where (o ->> 'deleted')::boolean);
    update public.suppliers set deleted = true
        where id in (select (s ->> 0)::bigint
            from jsonb_array_elements(v_purchasing -> 'suppliers') s where (s ->> 4)::boolean);

    -- A product that once had a pack keeps its pieces when it gets another.
    update public.products set checkout_pack_declared = true
        where id in (
            select (t ->> 0)::bigint from jsonb_array_elements(v_book -> 'checkout_terms') t
            union all select product_id from public.product_lots where pack_size <> 1
            union all select product_id from public.sale_lines where pack_size <> 1
            union all select product_id from public.stock_counts where pack_size <> 1
            union all select inventory_product from public.purchase_receipts where pack_size <> 1);
    insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
        select (t ->> 0)::bigint, (t ->> 1)::integer, (t ->> 2)::bigint, (t ->> 3)::bigint
        from jsonb_array_elements(v_book -> 'checkout_terms') t;

    insert into public.crate_templates (id, name, price_minor, rev)
        select (t ->> 'id')::bigint, t ->> 'name', (t ->> 'price')::bigint, p_rev
        from jsonb_array_elements(v_book #> '{crates,templates}') t;
    insert into public.crate_components (crate_id, position, product_id, quantity, piece)
        select (t ->> 'id')::bigint, c.n - 1, (c.e ->> 0)::bigint, (c.e ->> 1)::numeric,
            (c.e ->> 2)::boolean
        from jsonb_array_elements(v_book #> '{crates,templates}') t
            cross join lateral jsonb_array_elements(t -> 'components') with ordinality c(e, n);
    insert into public.crate_piece_mrps (product_id, mrp_minor)
        select (m ->> 0)::bigint, (m ->> 1)::bigint
        from jsonb_array_elements(v_book #> '{crates,piece_mrps}') m;
    insert into public.godown_rows (key, item, cases, note, rev)
        select lower(g ->> 'item'), g ->> 'item', (g ->> 'cases')::numeric, g ->> 'note', p_rev
        from jsonb_array_elements(v_book -> 'godown') g;
    insert into public.cash_days (id, day, cash_minor, paytm_minor, phonepe_minor, goods_minor,
            misc_minor, salary_minor, debt_minor, goods_note, misc_note, rev)
        select (d ->> 'id')::bigint, (d ->> 'date')::date, (d ->> 'cash')::bigint,
            (d ->> 'paytm')::bigint, (d ->> 'phonepe')::bigint, (d ->> 'goods')::bigint,
            (d ->> 'misc')::bigint, (d ->> 'salary')::bigint, (d ->> 'debt')::bigint,
            coalesce(d ->> 'goods_note', ''), coalesce(d ->> 'misc_note', ''), p_rev
        from jsonb_array_elements(v_book -> 'cash_days') d;
    insert into public.gst_bills (id, number, cancelled, body, rev)
        select 'gst-' || (g ->> 'id'), (g ->> 'number')::bigint, (g ->> 'cancelled')::boolean, g, p_rev
        from jsonb_array_elements(v_book -> 'gst_bills') g;
    insert into public.gst_deleted (id)
        select 'gst-' || (g #>> '{}') from jsonb_array_elements(v_book -> 'gst_deleted') g;

    insert into public.legacy_manifests (id, digest, version, entries)
        select (m ->> 'id')::bigint, m ->> 'digest', m ->> 'version', m -> 'entries'
        from jsonb_array_elements(v_book #> '{legacy,manifests}') m;
    insert into public.legacy_records (seq, authority_id, kind, legacy_id, body, manifest)
        overriding system value
        select r.n, r.e ->> 'authority_id', r.e ->> 'kind', r.e ->> 'legacy_id', r.e -> 'body',
            (r.e ->> 'manifest')::bigint
        from jsonb_array_elements(v_book #> '{legacy,records}') with ordinality r(e, n);
    insert into public.legacy_resolutions (seq, manifest, entry, kind, legacy_id, decision, reason,
            authority_id)
        overriding system value
        select r.n, (r.e ->> 'manifest')::bigint, (r.e ->> 'entry')::integer, r.e ->> 'kind',
            r.e ->> 'legacy_id', r.e ->> 'decision', r.e ->> 'reason', r.e ->> 'authority_id'
        from jsonb_array_elements(v_book #> '{legacy,resolutions}') with ordinality r(e, n);

    -- The book knows a bill sold as a crate by its request.
    insert into public.command_requests (request_id, command, terms, outcome)
        select 'filled:' || md5(b.body ->> 'draft'), 'sell_crate',
            jsonb_build_object('draft_id', b.body ->> 'draft'),
            jsonb_build_object('draft_id', b.body ->> 'draft', 'invoice', b.invoice,
                'quantity', b.body -> 'quantity', 'total_minor', b.body -> 'total')
        from pg_temp.filling_bills b where jsonb_typeof(b.body -> 'checkout') = 'object';
    -- The file's log, without what writing its rows has logged.
    delete from public.activity where true;
    insert into public.activity (id, at_ms, device, account, kind, subject, amount_minor, detail)
        overriding system value
        select a.n, (a.e ->> 'at_ms')::bigint, a.e ->> 'device', a.e ->> 'account', a.e ->> 'kind',
            a.e ->> 'subject', (a.e ->> 'amount')::bigint, a.e ->> 'detail'
        from jsonb_array_elements(v_book -> 'activity') with ordinality a(e, n);

    insert into public.invoice_counters (series, next_no)
        values ('sale', (v_settings ->> 'next_invoice')::bigint)
        on conflict (series) do update set next_no = excluded.next_no;
    update public.authority_state set
            default_product = (v_settings ->> 'default_product')::bigint,
            reorder_default = (v_settings ->> 'reorder_default')::integer,
            loading_minor = (v_settings ->> 'loading')::bigint,
            crate_rate_minor = (v_settings ->> 'crate_rate')::bigint,
            movement = (v_settings ->> 'movement')::bigint,
            next_cash = (v_settings ->> 'next_cash')::bigint,
            next_short = coalesce((v_settings ->> 'next_short')::bigint, 0),
            last_crate = (v_book #>> '{crates,last_id}')::bigint,
            next_customer = 1 + coalesce((select max(substring(c.id from '^cust-([0-9]{1,18})$')::bigint)
                from public.customers c), 0),
            bill_loading_minor = (v_shop ->> 'loading')::bigint,
            shop_version = (v_shop ->> 'version')::bigint,
            shop_details = case when (v_shop ->> 'saved')::boolean
                then v_shop - array['saved', 'version', 'loading'] end
        where id = 1;
end;
$$;

-- Every number the tables give by themselves goes on after the highest one written.
create function alm_private.go_on_after_filled()
returns void
language plpgsql
set search_path = ''
as $$
declare
    v record;
begin
    for v in select * from (values ('products', 'ord'), ('product_lots', 'id'), ('sales', 'id'),
            ('stock_counts', 'id'), ('receipts', 'id'), ('supplier_prices', 'seq'),
            ('purchase_receipts', 'seq'), ('activity', 'id'), ('legacy_records', 'seq'),
            ('legacy_resolutions', 'seq')) as t(name, number)
    loop
        execute format('select setval(pg_get_serial_sequence(%L, %L), coalesce(max(%I), 0) + 1, false) from public.%I',
            'public.' || v.name, v.number, v.number, v.name);
    end loop;
    perform setval('alm_private.purchase_cost_seq',
        coalesce((select max(purchase_cost_seq) from public.products), 0) + 1, false);
end;
$$;

-- No device's copy is a base for changes any more: the revision is one that none can hold, and
-- nothing is known of the changes before it. The caller holds the checkpoint row and the pull lock.
create function alm_private.restart_changes(p_revision bigint)
returns void
language sql
set search_path = ''
as $$
    update public.authority_state set revision = p_revision where id = 1;
    delete from alm_private.projection_rows where true;
    delete from alm_private.projection_lists where true;
    delete from alm_private.projection_log where true;
    delete from public.projection_removals where true;
$$;

-- {"checkpoint", "digest", "rows"}: the revision the file was made at, and its rows as text with
-- their SHA-256.
create function alm_private.fill_from_backup_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_kept jsonb := p_terms - 'rows';
    v_done jsonb;
    v_holds text;
    v_rows jsonb;
    v_rev bigint;
    v_place text;
    v_words text;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'fill_from_backup', v_kept);
    if v_done is not null then
        return v_done;
    end if;
    -- `replay` holds the checkpoint row, which every command takes first: nothing comes in between.
    v_holds := alm_private.shop_records();
    if v_holds is not null then
        perform alm_private.not_filled('This server already holds ' || v_holds
            || ': only an empty server can be filled from a backup.');
    end if;
    begin
        if not coalesce(p_terms ->> 'checkpoint' ~ '^[0-9]{1,16}$'
                and (p_terms ->> 'checkpoint')::numeric <= 1000000000000000
                and p_terms ->> 'digest' = encode(sha256(convert_to(p_terms ->> 'rows', 'UTF8')),
                    'hex'), false) then
            perform alm_private.not_filled('The file does not hold the rows of a whole shop.');
        end if;
        v_rows := (p_terms ->> 'rows')::jsonb;
        if jsonb_typeof(v_rows #> '{owner,book}') is distinct from 'object' then
            perform alm_private.not_filled('The file does not hold the rows of a whole shop.');
        end if;
        -- A file from before the shop's details were kept leaves the server its own.
        if coalesce(jsonb_typeof(v_rows -> 'shop'), 'null') = 'null' then
            v_rows := v_rows || jsonb_build_object('shop', alm_private.shop_rows('owner'));
        end if;
        select greatest(revision, (p_terms ->> 'checkpoint')::bigint) + 1000000 into v_rev
            from public.authority_state where id = 1;

        perform set_config('alm.filling', 'on', true);
        perform alm_private.read_filling(v_rows #> '{owner,book}');
        perform alm_private.check_filling(v_rows);
        perform alm_private.write_filled_sales(v_rows, v_rev);
        perform alm_private.write_filled_books(v_rows, v_rev);
        perform set_config('alm.filling', '', true);

        analyze public.products, public.product_lots, public.customers, public.sales,
            public.sale_lines, public.sale_line_lots, public.sale_line_shorts, public.stock_counts,
            public.receipts, public.purchase_orders, public.purchase_lines, public.purchase_receipts,
            public.command_requests, alm_private.sale_marks;
        v_place := alm_private.row_difference((v_rows - 'sales') #- '{owner,sale_costs}',
            (alm_private.pull_list_edits(null) -> 'rows')::jsonb);
        if v_place is not null then
            perform alm_private.not_filled('The server''s rows would not be the file''s at '
                || v_place || '.');
        end if;
    exception
        when data_exception or integrity_constraint_violation or cardinality_violation
                or sqlstate 'ALM05' then
            if sqlerrm like '% Nothing was changed.' then
                raise;
            end if;
            -- A value or a record no table takes.
            v_words := sqlerrm;
            raise exception 'invalid_terms: The file does not hold the rows of a whole shop. Nothing was changed.'
                using errcode = 'ALM05', detail = v_words;
    end;
    perform alm_private.go_on_after_filled();
    perform alm_private.restart_changes(v_rev);
    update public.authority_state set filled_at = clock_timestamp() where id = 1;
    return alm_private.record(p_request_id, 'fill_from_backup', v_kept, '{"done": true}');
end;
$$;

create function public.fill_from_backup(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
set statement_timeout = '150s'
set lock_timeout = '60s'
set work_mem = '32MB'
as $$ begin perform alm_private.require_permission('fill_from_backup'); perform alm_private.manager_limits('fill_from_backup', p_request_id, p_terms); return alm_private.fill_from_backup_api(p_request_id, p_terms); end; $$;

-- A lookup on a filled server says that a request it does not know may be from before the loss.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.request_lookup_api(text,text,jsonb)'::regprocedure);
    v_seam text := $seam$        return jsonb_build_object('state', 'absent');$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'fill from backup: request_lookup_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$        return jsonb_build_object('state', 'absent')
            || case when exists (select 1 from public.authority_state
                    where id = 1 and filled_at is not null)
                then '{"filled": true}'::jsonb else '{}'::jsonb end;$new$);
end;
$migration$;

-- For a server put back from its own older backup (OPEN-019), run by its administrator: the devices
-- hold later revisions than it now has. p_above is the highest revision any of them shows; the
-- answer is the revision the server goes on from, far enough above it for a device not looked at.
create function public.restart_changes_above(p_above bigint)
returns bigint
language plpgsql
security definer
set search_path = ''
set lock_timeout = '60s'
as $$
declare
    v_rev bigint;
begin
    if p_above is null or p_above not between 0 and 1000000000000000 then
        perform alm_private.invalid('revision');
    end if;
    select greatest(revision, p_above) + 1000000 into v_rev
        from public.authority_state where id = 1 for update;
    perform alm_private.xact_lock(3, 'pull');
    perform alm_private.restart_changes(v_rev);
    return v_rev;
end;
$$;

revoke all on function alm_private.not_filled(text) from public, anon, authenticated;
revoke all on function alm_private.shop_records() from public, anon, authenticated;
revoke all on function alm_private.row_difference(jsonb, jsonb, text) from public, anon, authenticated;
revoke all on function alm_private.filling() from public, anon, authenticated;
revoke all on function alm_private.receipt_pack_snapshot() from public, anon, authenticated;
revoke all on function alm_private.component_whole_pieces() from public, anon, authenticated;
revoke all on function alm_private.ordered_whole_pieces() from public, anon, authenticated;
revoke all on function alm_private.read_filling(jsonb) from public, anon, authenticated;
revoke all on function alm_private.check_filling(jsonb) from public, anon, authenticated;
revoke all on function alm_private.write_filled_sales(jsonb, bigint) from public, anon, authenticated;
revoke all on function alm_private.write_filled_books(jsonb, bigint) from public, anon, authenticated;
revoke all on function alm_private.go_on_after_filled() from public, anon, authenticated;
revoke all on function alm_private.restart_changes(bigint) from public, anon, authenticated;
revoke all on function alm_private.fill_from_backup_api(text, jsonb) from public, anon, authenticated;
revoke all on function public.fill_from_backup(text, jsonb) from public, anon;
grant execute on function public.fill_from_backup(text, jsonb) to authenticated, service_role;
revoke all on function public.restart_changes_above(bigint) from public, anon, authenticated;
grant execute on function public.restart_changes_above(bigint) to service_role;
