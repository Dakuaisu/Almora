-- Amounts below zero, for returns and corrections (DEC-044). The same rules as the core:
--   * A bill's line, or a crate of it, may have a quantity below zero: goods that come back. Zero
--     is refused as before, and so is a rate or loading rate below zero.
--   * What comes back goes into the lots, held as the line's `sale_line_lots` below zero: first a
--     lot of its own (source 'return') for what the shortage was owed, at what those short pieces
--     were costed; then the lots sold last, up to what was first in each; the rest, more than was
--     ever sold, a lot of its own at the shortage's cost that day. The line's cost is the value put
--     back, below zero, so stock value and profit add up.
--   * A cancel, an edit or a dropped line takes returned pieces out again. What later bills took of
--     them turns short on those bills, newest first, and those bills keep their cost.
--   * An amount paid, a Cash Book amount and a GST line may be below zero; a payment could be.
--     Every such entry is in the activity log with its amount.
-- Purchase orders, receipts, crate templates, godown cases, opening stock and prices stay above
-- zero: `term_quantity` still refuses a quantity below it, and the line-only edit of earlier apps
-- neither returns goods nor touches a bill that does. Halves round up, also below zero.

-- The figures that may now be below zero; a quantity still is not zero. Each new check holds for
-- every row the one it replaces held for.
alter table public.sales
    drop constraint sales_total_minor_check,
    drop constraint sales_paid_minor_check;
alter table public.sale_lines
    drop constraint sale_lines_amount_minor_check,
    drop constraint sale_lines_quantity_check,
    drop constraint sale_lines_piece_qty_positive,
    add constraint sale_lines_quantity_check check (quantity <> 0),
    add constraint sale_lines_piece_qty_nonzero check (piece_qty <> 0);
alter table public.sale_line_lots
    drop constraint sale_line_lots_quantity_check,
    drop constraint sale_line_lots_piece_qty_positive,
    add constraint sale_line_lots_quantity_check check (quantity <> 0),
    add constraint sale_line_lots_piece_qty_nonzero check (piece_qty <> 0);
alter table public.product_lots
    drop constraint product_lots_source_check,
    add constraint product_lots_source_check
        check (source in ('opening', 'receipt', 'count', 'return'));
alter table public.cash_days
    drop constraint cash_days_cash_minor_check,
    drop constraint cash_days_paytm_minor_check,
    drop constraint cash_days_phonepe_minor_check,
    drop constraint cash_days_goods_minor_check,
    drop constraint cash_days_misc_minor_check,
    drop constraint cash_days_salary_minor_check,
    drop constraint cash_days_debt_minor_check;

-- a / b rounded down, exactly: `div` drops the part toward zero, which rounds a half below zero
-- the wrong way.
create function alm_private.floor_div(p_a numeric, p_b numeric)
returns numeric
language sql
immutable
set search_path = ''
as $$
    select div(p_a - mod(mod(p_a, p_b) + p_b, p_b), p_b)
$$;

-- A line's cost per piece; its pieces and its cost have one sign.
create function alm_private.unit_cost(p_cost bigint, p_pieces bigint)
returns bigint
language sql
immutable
set search_path = ''
as $$
    select div(2 * abs(p_cost)::numeric + abs(p_pieces), 2 * abs(p_pieces)::numeric)::bigint
$$;

-- `term_quantity` for a quantity that may be below zero: -2 or "-0.5".
create function alm_private.term_signed(p_value jsonb)
returns numeric
language sql
immutable
set search_path = ''
as $$
    select case when left(p_value #>> '{}', 1) = '-'
        then -alm_private.term_quantity(case when jsonb_typeof(p_value) = 'number'
            then to_jsonb(-(p_value #>> '{}')::numeric)
            else to_jsonb(substr(p_value #>> '{}', 2)) end)
        else alm_private.term_quantity(p_value) end
$$;

-- An exact cost [numerator, denominator] and `p_pieces` more at a packet's rate; null, unknown,
-- once a rate is.
create function alm_private.add_cost(p_cost numeric[], p_unit bigint, p_pieces bigint,
    p_pack integer)
returns numeric[]
language sql
immutable
strict
set search_path = ''
as $$
    select array[p_cost[1] * div(p_pack::numeric, c.g)
            + p_pieces::numeric * p_unit * div(p_cost[2], c.g),
        p_cost[2] * div(p_pack::numeric, c.g)]
    from (select gcd(p_cost[2], p_pack::numeric) as g) c
$$;

-- A line whose pieces move keeps its cost: its unit cost is frozen, as a first edit freezes it.
create function alm_private.freeze_line(p_sale bigint, p_position integer)
returns void
language sql
set search_path = ''
as $$
    update public.sale_lines set frozen = true,
            frozen_unit = alm_private.unit_cost(cost_minor, piece_qty)
        where sale_id = p_sale and position = p_position and not frozen
$$;

-- A lot of the line's own for pieces it returned.
create function alm_private.open_return(p_sale bigint, p_position integer, p_product bigint,
    p_pieces bigint, p_unit bigint, p_pack integer, p_date date)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_lot bigint;
begin
    insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor,
            piece_qty, pack_size, source)
        values (p_product, p_date, 0, p_unit, p_pieces, p_pack, 'return')
        returning id into v_lot;
    insert into public.sale_line_lots (sale_id, position, lot_id, quantity, piece_qty, pack_size)
        values (p_sale, p_position, v_lot, -1, -p_pieces, p_pack);
end;
$$;

-- Puts pieces a line returned into the lots; the line's cost, below zero. A lot takes back no more
-- than left it: a return's own lot, a deleted order's and one whose first pieces are not known
-- take none.
create function alm_private.give_back(p_sale bigint, p_position integer, p_product bigint,
    p_pieces bigint, p_date date)
returns bigint
language plpgsql
set search_path = ''
as $$
declare
    v_left bigint := p_pieces;
    v_take bigint;
    v_unit bigint;
    v_pack integer;
    v_cost numeric[] := array[0, 1];
    v_owed record;
    v_lot record;
begin
    if p_pieces is null or p_pieces <= 0 then
        raise exception 'invalid_terms: piece quantity' using errcode = 'ALM05';
    end if;
    perform 1 from public.products where id = p_product for update;
    if not found then
        raise exception 'not_found: product' using errcode = 'ALM07';
    end if;
    perform alm_private.settle_shorts(p_product);
    update public.products set piece_qty = piece_qty + p_pieces where id = p_product
        returning pack_size into v_pack;
    v_unit := alm_private.short_unit(p_product);
    -- The shortage in the order it is covered: the count's own, then each line's, oldest first.
    -- Neighbours at one rate and pack share a lot.
    for v_owed in
        select g.unit, g.pack, sum(g.pieces)::bigint as pieces
        from (select w.unit, w.pack, w.pieces,
                    count(*) filter (where w.other) over (order by w.seq) as part
                from (select o.unit, o.pack, o.pieces, o.seq,
                            (o.unit, o.pack) is distinct from (lag(o.unit) over (order by o.seq),
                                lag(o.pack) over (order by o.seq)) as other
                        from (select v_unit as unit, v_pack as pack, p.count_short_qty as pieces,
                                    -1::bigint as seq
                                from public.products p
                                where p.id = p_product and p.count_short_qty > 0
                            union all
                            select sh.unit_cost_minor, l.pack_size, sh.piece_qty, sh.seq
                                from public.sale_line_shorts sh
                                join public.sales s on s.id = sh.sale_id
                                join public.sale_lines l on l.sale_id = sh.sale_id
                                    and l.position = sh.position
                                where sh.product_id = p_product and not s.cancelled) o) w) g
        group by g.part, g.unit, g.pack order by g.part
    loop
        exit when v_left = 0;
        v_take := least(v_left, v_owed.pieces);
        perform alm_private.open_return(p_sale, p_position, p_product, v_take, v_owed.unit,
            v_owed.pack, p_date);
        v_cost := alm_private.add_cost(v_cost, v_owed.unit, v_take, v_owed.pack);
        v_left := v_left - v_take;
    end loop;
    perform alm_private.settle_shorts(p_product);
    for v_lot in select id, first_pieces - piece_qty as room, pack_size, unit_cost_minor
        from public.product_lots
        where product_id = p_product and first_pieces > piece_qty
            and source is distinct from 'return'
            and (source is distinct from 'receipt' or unit_cost_minor is not null)
        order by received_on desc nulls last, id desc for update
    loop
        exit when v_left = 0;
        v_take := least(v_left, v_lot.room);
        update public.product_lots set piece_qty = piece_qty + v_take where id = v_lot.id;
        insert into public.sale_line_lots (sale_id, position, lot_id, quantity, piece_qty, pack_size)
            values (p_sale, p_position, v_lot.id, -1, -v_take, v_lot.pack_size)
            on conflict (sale_id, position, lot_id) do update
            set piece_qty = public.sale_line_lots.piece_qty + excluded.piece_qty;
        v_cost := alm_private.add_cost(v_cost, v_lot.unit_cost_minor, v_take, v_lot.pack_size);
        v_left := v_left - v_take;
    end loop;
    if v_left > 0 then
        perform alm_private.open_return(p_sale, p_position, p_product, v_left, v_unit, v_pack, p_date);
        v_cost := alm_private.add_cost(v_cost, v_unit, v_left, v_pack);
    end if;
    update public.sale_lines set cost_basis_numerator = v_cost[1], cost_basis_denominator = v_cost[2]
        where sale_id = p_sale and position = p_position and cost_basis_pieces is null;
    return alm_private.floor_div(v_cost[2] - 2 * v_cost[1], 2 * v_cost[2])::bigint;
end;
$$;

-- Takes pieces a return put into a lot out of it. What the lot no longer holds later bills took:
-- their lines turn short at the lot's rate, newest bill first; what a count took is the count's
-- shortage. `p_except` is a bill whose own pieces are back in the lots. The caller settles.
create function alm_private.draw(p_lot bigint, p_pieces bigint, p_except bigint default null)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_lot public.product_lots%rowtype;
    v_left bigint;
    v_take bigint;
    v_held record;
begin
    select * into v_lot from public.product_lots where id = p_lot for update;
    v_take := least(p_pieces, v_lot.piece_qty);
    v_left := p_pieces - v_take;
    update public.product_lots set piece_qty = piece_qty - v_take where id = p_lot;
    update public.products set piece_qty = piece_qty - p_pieces where id = v_lot.product_id;
    for v_held in select a.sale_id, a.position, a.piece_qty, l.pack_size
        from public.sale_line_lots a join public.sales s on s.id = a.sale_id
        join public.sale_lines l on l.sale_id = a.sale_id and l.position = a.position
        where a.lot_id = p_lot and a.piece_qty > 0 and not s.cancelled
            and s.id is distinct from p_except
        order by s.invoice_no desc, a.position desc
    loop
        exit when v_left = 0;
        v_take := least(v_left, v_held.piece_qty);
        perform alm_private.freeze_line(v_held.sale_id, v_held.position);
        if v_take = v_held.piece_qty then
            delete from public.sale_line_lots where sale_id = v_held.sale_id
                and position = v_held.position and lot_id = p_lot;
        else
            update public.sale_line_lots set piece_qty = piece_qty - v_take
                where sale_id = v_held.sale_id and position = v_held.position and lot_id = p_lot;
        end if;
        perform alm_private.add_short(v_held.sale_id, v_held.position, v_lot.product_id, v_take,
            v_held.pack_size, coalesce(v_lot.unit_cost_minor, 0));
        v_left := v_left - v_take;
    end loop;
    if v_left > 0 then
        update public.products set count_short_qty = count_short_qty + v_left
            where id = v_lot.product_id;
    end if;
end;
$$;

-- Takes back out of the lots pieces of a line's return, oldest lot first. The caller settles.
create function alm_private.take_back(p_sale bigint, p_position integer, p_pieces bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_left bigint := p_pieces;
    v_take bigint;
    v_held record;
begin
    for v_held in select a.lot_id, -a.piece_qty as pieces from public.sale_line_lots a
        join public.product_lots l on l.id = a.lot_id
        where a.sale_id = p_sale and a.position = p_position and a.piece_qty < 0
        order by l.received_on nulls first, l.id
    loop
        exit when v_left = 0;
        v_take := least(v_left, v_held.pieces);
        if v_take = v_held.pieces then
            delete from public.sale_line_lots where sale_id = p_sale and position = p_position
                and lot_id = v_held.lot_id;
        else
            update public.sale_line_lots set piece_qty = piece_qty + v_take
                where sale_id = p_sale and position = p_position and lot_id = v_held.lot_id;
        end if;
        perform alm_private.draw(v_held.lot_id, v_take);
        v_left := v_left - v_take;
    end loop;
    if v_left <> 0 then
        raise exception 'invalid_terms: release' using errcode = 'ALM05';
    end if;
end;
$$;

-- Takes a new line's pieces from the lots, or puts what it returns into them; its cost.
create function alm_private.move_pieces(p_sale bigint, p_position integer, p_product bigint,
    p_pieces bigint, p_date date)
returns bigint
language plpgsql
set search_path = ''
as $$
begin
    if p_pieces < 0 then
        return alm_private.give_back(p_sale, p_position, p_product, -p_pieces, p_date);
    end if;
    return alm_private.allocate_pieces(p_sale, p_position, p_product, p_pieces);
end;
$$;

-- The words of the activity log. An amount in whole rupees, as the HTML's `moneyR`.
create function alm_private.money_r(p_amount bigint)
returns text
language sql
immutable
set search_path = ''
as $$
    select '₹' || alm_private.fmt_n(floor((p_amount::numeric + 50) / 100)::bigint)
$$;

-- What of a bill is below zero, the goods and then the money ("returned ₹-500, paid ₹-200"): its
-- total alone would not show it.
create function alm_private.bill_below_zero(p_draft text)
returns text
language sql
stable
set search_path = ''
as $$
    select concat_ws(', ',
        'returned ' || alm_private.money_r((select sum(b.amount)::bigint from (
            select l.amount_minor as amount from public.sale_lines l
                where l.sale_id = s.id and l.piece_qty < 0
            union all
            select alm_private.quantity_amount((r ->> 'rate')::bigint, (r ->> 'quantity')::numeric)
                from jsonb_array_elements(coalesce(s.crate_rows, '[]'::jsonb)) r
                where (r ->> 'quantity')::numeric < 0) b)),
        case when s.paid_minor < 0 then 'paid ' || alm_private.money_r(s.paid_minor) end)
    from public.sales s where s.draft_id = p_draft
$$;

create function alm_private.gst_returned(p_body jsonb)
returns text
language sql
immutable
set search_path = ''
as $$
    select 'returned ' || alm_private.money_r(sum((l ->> 'amount')::numeric)::bigint)
        from jsonb_array_elements(p_body -> 'lines') l where (l ->> 'quantity')::numeric < 0
$$;

-- The amounts below zero of a Cash Book day as saved, under the names of their columns; null when
-- there is none.
create function alm_private.cash_below_zero(p_terms jsonb)
returns text
language sql
immutable
set search_path = ''
as $$
    select string_agg(c.name || ' ' || alm_private.money_r((p_terms -> 'amounts' ->> c.key)::bigint),
            ', ' order by c.n)
        from (values (1, 'cash', 'Cash'), (2, 'paytm', 'Paytm'), (3, 'phonepe', 'PhonePe'),
            (4, 'debt', 'Debt'), (5, 'goods', 'Goods Purchase'), (6, 'misc', 'Misc Expense'),
            (7, 'salary', 'Salary')) c(n, key, name)
        where (p_terms -> 'amounts' ->> c.key)::bigint < 0
            and not coalesce((p_terms ->> 'delete')::boolean, false)
$$;

-- The functions that refused an amount below zero, or rounded one toward zero, are changed in
-- place. Each text to replace must be in its function exactly once.
create function alm_private.patch_function(p_function regprocedure, variadic p_edits text[])
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_source text := pg_get_functiondef(p_function);
    v_seam text;
begin
    for n in 1 .. array_length(p_edits, 1) by 2 loop
        v_seam := p_edits[n];
        if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
            raise exception 'below zero: % does not match %', p_function, v_seam;
        end if;
        v_source := replace(v_source, v_seam, p_edits[n + 1]);
    end loop;
    execute v_source;
end;
$$;

-- A begun packet counts whole, whichever way it went.
select alm_private.patch_function('alm_private.allocation_piece_sync()',
$seam$    -- The old allocation column has a positive constraint; fractional allocations round up.
    new.quantity := (1 + (new.piece_qty - 1) / new.pack_size)::integer;
$seam$, $new$    -- The old allocation column is never zero; a begun packet counts whole, with its sign.
    new.quantity :=(case when new.piece_qty < 0 then -1 else 1 end
        * ((abs(new.piece_qty) + new.pack_size - 1) / new.pack_size))::integer;
$new$);
select alm_private.patch_function('alm_private.crate_rows(jsonb)',
$seam$                (a.piece_qty + sl.pack_size - 1) / sl.pack_size,
$seam$, $new$                case when a.piece_qty < 0 then -1 else 1 end
                    * ((abs(a.piece_qty) + sl.pack_size - 1) / sl.pack_size),
$new$);
select alm_private.patch_function('alm_private.sale_line_lot_cost()',
$seam$            div(2 * new.piece_qty::numeric$seam$,
$new$            alm_private.floor_div(2 * new.piece_qty::numeric$new$);

select alm_private.patch_function('alm_private.kept_pieces(bigint, bigint, bigint)',
$seam$p_held > 0 and p_was > 0$seam$, $new$p_held <> 0 and p_was <> 0$new$);

-- Packets that come back take their loading charge back; the packets of a receipt are whole ones,
-- the part left out.
select alm_private.patch_function('alm_private.piece_loading(bigint, jsonb)',
$seam$ or p < 0 or q <= 0 $seam$, $new$ or q <= 0 $new$,
$seam$        a := n; b := d;
$seam$, $new$        a := abs(n); b := d;
$new$,
$seam$    return div(2 * p_rate::numeric * n + d, 2 * d)::bigint;
$seam$, $new$    return alm_private.floor_div(2 * p_rate::numeric * n + d, 2 * d)::bigint;
$new$);
select alm_private.patch_function('alm_private.piece_packet_count(jsonb)',
$seam$ or p < 0 or q <= 0 $seam$, $new$ or q <= 0 $new$,
$seam$        a := n; b := d;
$seam$, $new$        a := abs(n); b := d;
$new$);

-- New bills. A walk-in still pays the whole bill, which for a return is paid out to them.
select alm_private.patch_function('alm_private.post_piece_sale_body(text, jsonb, jsonb)',
$seam$            or coalesce(alm_private.term_quantity(v_row -> 'quantity'), 0) <= 0
$seam$, $new$            or coalesce(alm_private.term_signed(v_row -> 'quantity'), 0) = 0
$new$,
$seam$        v_quantity := alm_private.term_quantity(v_line -> 'quantity');
$seam$, $new$        v_quantity := alm_private.term_signed(v_line -> 'quantity');
$new$,
$seam$ or v_quantity is null or v_quantity <= 0 or $seam$,
$new$ or v_quantity is null or v_quantity = 0 or $new$,
$seam$            or (v_price > 0 and v_quantity > 9223372036854775807 / v_price) then
$seam$, $new$            or (v_price > 0 and abs(v_quantity) > 9223372036854775807 / v_price) then
$new$,
$seam$        or alm_private.text_date(p_terms -> 'date') is null or v_paid < 0 then$seam$,
$new$        or alm_private.text_date(p_terms -> 'date') is null then$new$,
$seam$        v_line_cost := alm_private.allocate_pieces(v_sale, v_position, (v_line ->> 'product_id')::bigint,
            (v_line ->> 'pieces')::bigint);
$seam$, $new$        v_line_cost := alm_private.move_pieces(v_sale, v_position, (v_line ->> 'product_id')::bigint,
            (v_line ->> 'pieces')::bigint, alm_private.text_date(p_terms -> 'date'));
$new$,
$seam$            cost_basis_pieces = piece_qty
$seam$, $new$            cost_basis_pieces = abs(piece_qty)
$new$);
select alm_private.patch_function('alm_private.sell_crate_api(text, jsonb)',
$seam$        or coalesce(alm_private.term_quantity(p_terms -> 'quantity'), 0) <= 0
$seam$, $new$        or coalesce(alm_private.term_signed(p_terms -> 'quantity'), 0) = 0
$new$);

-- The whole-bill edit: dropped lines and kept ones that shrink give their pieces back; then what a
-- return no longer brings leaves the lots it went into, a dropped line's first; then, in the
-- edited order, a line takes what it needs more or returns more.
select alm_private.patch_function('alm_private.edit_bill_body(text, jsonb)',
$seam$    v_split text;
$seam$, $new$    v_split text;
    v_returned jsonb := '[]';
$new$,
$seam$    if v_paid is null or v_paid < 0 then
$seam$, $new$    if v_paid is null then
$new$,
$seam$        v_quantity := alm_private.term_quantity(e -> 'quantity');
$seam$, $new$        v_quantity := alm_private.term_signed(e -> 'quantity');
$new$,
$seam$ or v_quantity is null or v_quantity <= 0 or $seam$,
$new$ or v_quantity is null or v_quantity = 0 or $new$,
$seam$            or (v_price > 0 and v_quantity > 9223372036854775807 / v_price) then
$seam$, $new$            or (v_price > 0 and abs(v_quantity) > 9223372036854775807 / v_price) then
$new$,
$seam$            or coalesce(alm_private.term_quantity(e -> 'quantity'), 0) <= 0
$seam$, $new$            or coalesce(alm_private.term_signed(e -> 'quantity'), 0) = 0
$new$,
$seam$            where a.sale_id = v_sale.id and a.position = o.position + 1000000
        loop
$seam$, $new$            where a.sale_id = v_sale.id and a.position = o.position + 1000000
            order by a.lot_id
        loop
            if v_held.piece_qty < 0 then
                v_returned := v_returned
                    || jsonb_build_array(jsonb_build_array(v_held.lot_id, -v_held.piece_qty));
                continue;
            end if;
$new$,
$seam$                    when o.cost_minor is null then null
                    else div(2 * o.cost_minor::numeric + o.piece_qty, 2 * o.piece_qty)::bigint end,
$seam$, $new$                    else alm_private.unit_cost(o.cost_minor, o.piece_qty) end,
$new$,
$seam$            if (d ->> 'pieces')::bigint < o.piece_qty then
                perform alm_private.release_pieces(v_sale.id, v_position, o.product_id,
                    o.piece_qty - (d ->> 'pieces')::bigint);
            end if;
$seam$, $new$            if greatest((d ->> 'pieces')::bigint, 0) < o.piece_qty then
                perform alm_private.release_pieces(v_sale.id, v_position, o.product_id,
                    o.piece_qty - greatest((d ->> 'pieces')::bigint, 0));
            end if;
$new$,
$seam$    v_position := 0;
    for d in select value from jsonb_array_elements(v_lines) loop
        if d ->> 'keep' is not null then
            o := v_old[(d ->> 'keep')::integer + 1];
            if (d ->> 'pieces')::bigint > o.piece_qty then
                perform alm_private.allocate_pieces(v_sale.id, v_position, o.product_id,
                    (d ->> 'pieces')::bigint - o.piece_qty);
                update public.sale_lines set cost_basis_numerator = o.cost_basis_numerator,
                        cost_basis_denominator = o.cost_basis_denominator
                    where sale_id = v_sale.id and position = v_position;
            end if;
$seam$, $new$    for v_held in select (r ->> 0)::bigint as lot_id, (r ->> 1)::bigint as piece_qty
        from jsonb_array_elements(v_returned) with ordinality t(r, n) order by n
    loop
        perform alm_private.draw(v_held.lot_id, v_held.piece_qty);
    end loop;
    v_position := 0;
    for d in select value from jsonb_array_elements(v_lines) loop
        if d ->> 'keep' is not null then
            o := v_old[(d ->> 'keep')::integer + 1];
            if least((d ->> 'pieces')::bigint, 0) > o.piece_qty then
                perform alm_private.take_back(v_sale.id, v_position,
                    least((d ->> 'pieces')::bigint, 0) - o.piece_qty);
            end if;
        end if;
        v_position := v_position + 1;
    end loop;
    v_position := 0;
    for d in select value from jsonb_array_elements(v_lines) loop
        if d ->> 'keep' is not null then
            o := v_old[(d ->> 'keep')::integer + 1];
            if (d ->> 'pieces')::bigint > greatest(o.piece_qty, 0) then
                perform alm_private.allocate_pieces(v_sale.id, v_position, o.product_id,
                    (d ->> 'pieces')::bigint - greatest(o.piece_qty, 0));
            elsif (d ->> 'pieces')::bigint < least(o.piece_qty, 0) then
                perform alm_private.give_back(v_sale.id, v_position, o.product_id,
                    least(o.piece_qty, 0) - (d ->> 'pieces')::bigint, v_date);
            end if;
            update public.sale_lines set cost_basis_numerator = o.cost_basis_numerator,
                    cost_basis_denominator = o.cost_basis_denominator
                where sale_id = v_sale.id and position = v_position;
$new$,
$seam$                then div(2 * o.cost_basis_numerator * (d ->> 'pieces')::bigint
$seam$, $new$                then alm_private.floor_div(2 * o.cost_basis_numerator * (d ->> 'pieces')::bigint
$new$,
$seam$            v_line_cost := alm_private.allocate_pieces(v_sale.id, v_position,
                (d ->> 'product')::bigint, (d ->> 'pieces')::bigint);
$seam$, $new$            v_line_cost := alm_private.move_pieces(v_sale.id, v_position,
                (d ->> 'product')::bigint, (d ->> 'pieces')::bigint, v_date);
$new$,
$seam$                    cost_basis_pieces = piece_qty, frozen = true,
                    frozen_unit = case when v_line_cost is null then null
                        else div(2 * v_line_cost::numeric + piece_qty, 2 * piece_qty)::bigint end
$seam$, $new$                    cost_basis_pieces = abs(piece_qty), frozen = true,
                    frozen_unit = alm_private.unit_cost(v_line_cost, piece_qty)
$new$);

-- The line-only edit an earlier app sends does not know of a return.
select alm_private.patch_function('alm_private.edit_sale_api(text, jsonb)',
$seam$    if p_terms ? 'revision' then
$seam$, $new$    if not p_terms ? 'revision' and exists (select 1 from public.sale_lines l
            join public.sales s on s.id = l.sale_id
            where s.draft_id = p_terms ->> 'draft_id' and l.piece_qty < 0) then
        perform alm_private.invalid('lines');
    end if;
    if p_terms ? 'revision' then
$new$);

-- A cancel takes what the bill returned out of its lots, also when it was sold again; the bill's
-- own sales of the product are back in the lots by then. A restore puts it back in first, and what
-- the bill then does not take covers what other bills are short.
select alm_private.patch_function('alm_private.set_sale_cancelled_body(text, jsonb)',
$seam$            where a.sale_id = v_sale.id order by a.position, a.lot_id
        loop
            update public.product_lots set piece_qty = piece_qty + v_held.piece_qty
$seam$, $new$            where a.sale_id = v_sale.id and a.piece_qty > 0 order by a.position, a.lot_id
        loop
            update public.product_lots set piece_qty = piece_qty + v_held.piece_qty
$new$,
$seam$            update public.products set piece_qty = piece_qty + v_held.pieces, rev = v_rev
                where id = v_held.product_id;
        end loop;
    else
$seam$, $new$            update public.products set piece_qty = piece_qty + v_held.pieces, rev = v_rev
                where id = v_held.product_id;
        end loop;
        for v_held in
            select a.lot_id, -a.piece_qty as piece_qty, l.product_id from public.sale_line_lots a
            join public.product_lots l on l.id = a.lot_id
            where a.sale_id = v_sale.id and a.piece_qty < 0 order by a.position, a.lot_id
        loop
            perform alm_private.draw(v_held.lot_id, v_held.piece_qty, v_sale.id);
            update public.products set rev = v_rev where id = v_held.product_id;
        end loop;
    else
        for v_held in
            select a.lot_id, -a.piece_qty as piece_qty, l.product_id from public.sale_line_lots a
            join public.product_lots l on l.id = a.lot_id
            where a.sale_id = v_sale.id and a.piece_qty < 0 order by a.position, a.lot_id
        loop
            update public.product_lots set piece_qty = piece_qty + v_held.piece_qty
                where id = v_held.lot_id;
            update public.products set piece_qty = piece_qty + v_held.piece_qty, rev = v_rev
                where id = v_held.product_id;
        end loop;
$new$,
$seam$            where a.sale_id = v_sale.id order by a.position, a.lot_id
        loop
            v_back := least(v_held.piece_qty,
$seam$, $new$            where a.sale_id = v_sale.id and a.piece_qty > 0 order by a.position, a.lot_id
        loop
            v_back := least(v_held.piece_qty,
$new$,
$seam$    if v_cancel then
        perform alm_private.settle_products(array(select product_id from public.sale_lines
            where sale_id = v_sale.id));
    end if;
$seam$, $new$    perform alm_private.settle_products(array(select product_id from public.sale_lines
        where sale_id = v_sale.id));
$new$);

-- A deleted order takes its goods out of stock; what customers returned into its lots is theirs
-- and moves to a lot of its own, at the cost it came back at.
select alm_private.patch_function('alm_private.delete_purchase_order_api(text, jsonb)',
$seam$    v_moved boolean := false;
$seam$, $new$    v_moved boolean := false;
    v_own bigint;
$new$,
$seam$            where a.lot_id = v_lot.id and not s.cancelled order by s.invoice_no, a.position
$seam$, $new$            where a.lot_id = v_lot.id and a.piece_qty > 0 and not s.cancelled
            order by s.invoice_no, a.position
$new$,
$seam$        update public.products set piece_qty = piece_qty - v_lot.first_pieces,
$seam$, $new$        for v_held in select a.sale_id, a.position, -a.piece_qty as piece_qty, s.cancelled
            from public.sale_line_lots a join public.sales s on s.id = a.sale_id
            where a.lot_id = v_lot.id and a.piece_qty < 0 order by s.invoice_no, a.position
        loop
            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor,
                    piece_qty, pack_size, first_pieces, source)
                values (v_lot.product_id, v_lot.received_on, 0, v_lot.unit_cost_minor,
                    case when v_held.cancelled then 0 else v_held.piece_qty end, v_lot.pack_size,
                    v_held.piece_qty, 'return')
                returning id into v_own;
            update public.sale_line_lots set lot_id = v_own where sale_id = v_held.sale_id
                and position = v_held.position and lot_id = v_lot.id;
        end loop;
        update public.products set piece_qty = piece_qty - v_lot.first_pieces,
$new$);

-- GST invoices.
select alm_private.patch_function('alm_private.check_gst_quantities(jsonb)',
$seam$            where alm_private.term_quantity(l -> 'quantity') is null) then
$seam$, $new$            where alm_private.term_signed(l -> 'quantity') is null) then
$new$,
$seam$                and mod(alm_private.term_quantity(l -> 'quantity'), 1) <> 0) then
$seam$, $new$                and mod(alm_private.term_signed(l -> 'quantity'), 1) <> 0) then
$new$);
select alm_private.patch_function('alm_private.save_gst_bill_api(text, jsonb)',
$seam$        where (l ->> 'quantity')::numeric <= 0
$seam$, $new$        where (l ->> 'quantity')::numeric = 0
$new$,
$seam$    if v_total > 9223372036854775807 then
$seam$, $new$    if abs(v_total) > 9223372036854775807 then
$new$);

-- The activity log. A payment's entry has its amount already; a Cash Book day has an entry only
-- when an amount in it is below zero.
select alm_private.patch_function('alm_private.on_command()',
$seam$        perform alm_private.log('bill-save', alm_private.bill_subject(v_terms ->> 'draft_id'),
            (new.outcome ->> 'total_minor')::bigint, '');
$seam$, $new$        perform alm_private.log('bill-save', alm_private.bill_subject(v_terms ->> 'draft_id'),
            (new.outcome ->> 'total_minor')::bigint,
            alm_private.bill_below_zero(v_terms ->> 'draft_id'));
$new$,
$seam$        perform alm_private.log('bill-edit', alm_private.bill_subject(v_terms ->> 'draft_id'),
            (new.outcome ->> 'total_minor')::bigint, '');
$seam$, $new$        perform alm_private.log('bill-edit', alm_private.bill_subject(v_terms ->> 'draft_id'),
            (new.outcome ->> 'total_minor')::bigint,
            alm_private.bill_below_zero(v_terms ->> 'draft_id'));
$new$,
$seam$    when 'record_receipt' then
$seam$, $new$    when 'save_cash_day' then
        if alm_private.cash_below_zero(v_terms) is not null then
            perform alm_private.log('cash-day',
                'Cash Book ' || to_char(alm_private.text_date(v_terms -> 'date'), 'DD-Mon-YYYY'),
                null, alm_private.cash_below_zero(v_terms));
        end if;
    when 'record_receipt' then
$new$);
select alm_private.patch_function('alm_private.on_sale_request()',
$seam$        (new.receipt ->> 'total_minor')::bigint, '');
$seam$, $new$        (new.receipt ->> 'total_minor')::bigint, alm_private.bill_below_zero(
            (select draft_id from public.sales where id = new.sale_id)));
$new$);
select alm_private.patch_function('alm_private.on_gst_bill()',
$seam$        perform alm_private.log('gst-save', v_subject, null, '');
$seam$, $new$        perform alm_private.log('gst-save', v_subject, null, alm_private.gst_returned(new.body));
$new$,
$seam$        perform alm_private.log('gst-edit', v_subject, null, '');
$seam$, $new$        perform alm_private.log('gst-edit', v_subject, null, alm_private.gst_returned(new.body));
$new$);

-- Old backups. `legacy-map-4` takes a part quantity below zero on a bill's line and a GST line, as
-- the core's `legacy::import` does (a whole one always was); `legacy-map-3` and `legacy-map-2`,
-- which earlier apps send, still set it aside.

-- A part quantity in an old file as the device sends it; null when it is whole, has a fourth
-- decimal, or is below zero where that is not taken.
create function alm_private.legacy_part(v jsonb, below_zero boolean)
returns jsonb
language plpgsql
immutable
set search_path = ''
as $$
declare
    n double precision := alm_private.legacy_map_num(v);
begin
    if n = trunc(n) or (n <= 0 and not below_zero) or abs(n) >= 4294967296
            or abs(n * 1000 - round(n * 1000)) > 1e-6 then
        return null;
    end if;
    return alm_private.quantity_json(round(n * 1000)::bigint * 0.001);
end;
$$;

select alm_private.patch_function('alm_private.legacy_map_body(jsonb, text, boolean)',
$seam$take_parts boolean DEFAULT false)$seam$,
$new$take_parts boolean DEFAULT false, take_returns boolean DEFAULT false)$new$,
$seam$'date:t supplier:t items:sale_line'$seam$, $new$'date:t supplier:t items:purchase_line'$new$,
$seam$        when 'sale_line' then 'item:t pid:T isCrate:b name:t components:component unit:t packSize:t uom:t packetQty:q mrp:m rate:m qty:p amount:m costAtSale:M'
$seam$, $new$        when 'sale_line' then 'item:t pid:T isCrate:b name:t components:component unit:t packSize:t uom:t packetQty:q mrp:m rate:m qty:s amount:m costAtSale:M'
        when 'purchase_line' then 'item:t pid:T isCrate:b name:t components:component unit:t packSize:t uom:t packetQty:q mrp:m rate:m qty:p amount:m costAtSale:M'
$new$,
$seam$hsn:t unit:t qty:p rate:m$seam$, $new$hsn:t unit:t qty:s rate:m$new$,
$seam$        elsif take_parts and tag = 'p' and alm_private.legacy_part(v) is not null then
            mapped := alm_private.legacy_part(v);
        elsif tag in ('p','q','Q','m','M','i') then
$seam$, $new$        elsif take_parts and tag in ('p','s')
                and alm_private.legacy_part(v, take_returns and tag = 's') is not null then
            mapped := alm_private.legacy_part(v, take_returns and tag = 's');
        elsif tag in ('p','s','q','Q','m','M','i') then
$new$,
$seam$            if tag in ('p','q','Q') and (n <> trunc(n) or abs(n) >= 9e15) then
$seam$, $new$            if tag in ('p','s','q','Q') and (n <> trunc(n) or abs(n) >= 9e15) then
$new$,
$seam$                    || case when take_parts and tag = 'p'
$seam$, $new$                    || case when take_parts and tag in ('p','s')
$new$,
$seam$alm_private.legacy_map_body(e.value, tag, take_parts)$seam$,
$new$alm_private.legacy_map_body(e.value, tag, take_parts, take_returns)$new$);
drop function alm_private.legacy_map_body(jsonb, text, boolean);
drop function alm_private.legacy_part(jsonb);

select alm_private.patch_function('alm_private.legacy_exact_plan(text, boolean)',
$seam$take_parts boolean DEFAULT false)$seam$,
$new$take_parts boolean DEFAULT false, take_returns boolean DEFAULT false)$new$,
$seam$alm_private.legacy_map_body(row_value, spec.kind, take_parts);
$seam$, $new$alm_private.legacy_map_body(row_value, spec.kind, take_parts,
                        take_returns);
$new$,
$seam$case when take_parts then 'legacy-map-3' else$seam$,
$new$case when take_returns then 'legacy-map-4'
            when take_parts then 'legacy-map-3' else$new$);
drop function alm_private.legacy_exact_plan(text, boolean);

select alm_private.patch_function('alm_private.import_legacy_api(text, jsonb)',
$seam$not in ('legacy-map-2', 'legacy-map-3') then
$seam$, $new$not in ('legacy-map-2', 'legacy-map-3',
            'legacy-map-4') then
$new$,
$seam$            p_terms ->> 'version' = 'legacy-map-3');
$seam$, $new$            p_terms ->> 'version' <> 'legacy-map-2', p_terms ->> 'version' = 'legacy-map-4');
$new$);

-- Products with a part of a packet on hand are listed by their exact stock, as in the core.
select alm_private.patch_function('alm_private.pull_projection_body(bigint)',
$seam$order by stock, ord)$seam$,
$new$order by piece_qty::numeric / pack_size, ord)$new$);

drop function alm_private.patch_function(regprocedure, text[]);

revoke all on function alm_private.floor_div(numeric, numeric), alm_private.unit_cost(bigint, bigint),
    alm_private.term_signed(jsonb), alm_private.add_cost(numeric[], bigint, bigint, integer),
    alm_private.freeze_line(bigint, integer),
    alm_private.open_return(bigint, integer, bigint, bigint, bigint, integer, date),
    alm_private.give_back(bigint, integer, bigint, bigint, date),
    alm_private.draw(bigint, bigint, bigint), alm_private.take_back(bigint, integer, bigint),
    alm_private.move_pieces(bigint, integer, bigint, bigint, date),
    alm_private.money_r(bigint), alm_private.bill_below_zero(text), alm_private.gst_returned(jsonb),
    alm_private.cash_below_zero(jsonb), alm_private.legacy_part(jsonb, boolean),
    alm_private.legacy_map_body(jsonb, text, boolean, boolean),
    alm_private.legacy_exact_plan(text, boolean, boolean) from public, anon, authenticated;
