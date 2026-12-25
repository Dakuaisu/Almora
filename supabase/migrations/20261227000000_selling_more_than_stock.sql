-- DEC-041: a sale, an edit and a restored bill are never refused for lack of stock, for the
-- Owner and a Manager, as the HTML's saveBill (L4022-4132). Pieces come from the lots oldest
-- first; the rest are short: the line holds them in `sale_line_shorts`, costed per packet as
-- fifoCostOf costs a shortfall (L1290-1299: the last buy price, else the newest lot's rate,
-- else 0), and the bill keeps that frozen cost. `products.piece_qty` is the stock on hand: the
-- lots' pieces less the open short pieces, so it goes below zero; while it is, the lots are
-- empty. Pieces that reach the lots (goods received, a count that raises stock, pieces a cancel
-- or an edit gives back) cover the shortage first: a count's own (`count_short_qty`), then each
-- open line's oldest first (`seq`, from `authority_state.next_short`); a covered piece becomes
-- the line's piece of that lot (`sale_line_lots`), so a later cancel returns it there. A cancel
-- gives a line's short pieces back to the shortage; the rows stay with the cancelled bill, and a
-- restore takes those pieces again, oldest lot first and the rest short. A count may set stock
-- below zero, as the HTML's adjustStock; what the lots do not hold is the count's own shortage.
-- Stock value counts only pieces left in lots. This is the same rule as the core catalog and
-- the development simulation; `alm_private.require_stock` and `insufficient_stock` are gone.

alter table public.products drop constraint products_piece_qty_nonnegative;
alter table public.products drop constraint products_stock_check;
alter table public.products add column count_short_qty bigint not null default 0
    constraint products_count_short_qty_check check (count_short_qty >= 0);
alter table public.stock_counts drop constraint stock_counts_piece_qty_nonnegative;
alter table public.authority_state add column next_short bigint not null default 0
    constraint authority_state_next_short_check check (next_short >= 0);

-- Pieces one line took beyond the lots that no receipt or count has covered. Owner-only.
create table public.sale_line_shorts (
    sale_id bigint not null references public.sales (id),
    position integer not null,
    product_id bigint not null references public.products (id),
    piece_qty bigint not null constraint sale_line_shorts_piece_qty_positive check (piece_qty > 0),
    pack_size integer not null constraint sale_line_shorts_pack_size_positive check (pack_size > 0),
    unit_cost_minor bigint not null
        constraint sale_line_shorts_unit_cost_minor_check check (unit_cost_minor >= 0),
    seq bigint not null,
    primary key (sale_id, position)
);
alter table public.sale_line_shorts enable row level security;
revoke all on public.sale_line_shorts from public, anon, authenticated;

-- Whole packets round down below zero, as the HTML's stockLabel (−15 pieces of six: −3).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.product_piece_sync()'::regprocedure);
    v_seam text := $seam$    new.stock := (new.piece_qty / new.pack_size)::integer;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'selling beyond stock: product_piece_sync does not match';
    end if;
    execute replace(v_source, v_seam,
        $new$    new.stock := floor(new.piece_qty::numeric / new.pack_size)::integer;$new$);
end;
$migration$;

create or replace function alm_private.count_quantity_label(p_pieces bigint, p_pack integer)
returns text
language sql
immutable
set search_path = ''
as $$
    select alm_private.fmt_n(floor(p_pieces::numeric / p_pack)::bigint)
        || case when mod(mod(p_pieces, p_pack) + p_pack, p_pack) <> 0
            then ' + ' || alm_private.fmt_n(mod(mod(p_pieces, p_pack) + p_pack, p_pack)) || 'pc'
            else '' end;
$$;

-- fifoCostOf's cost per packet for pieces beyond the lots: the last buy price, else the newest
-- lot's rate (a count's lot and an opening of unknown cost have none), else 0.
create function alm_private.short_unit(p_product bigint)
returns bigint
language sql
stable
set search_path = ''
as $$
    select coalesce(nullif((select buy_minor from public.products where id = p_product), 0),
        (select unit_cost_minor from public.product_lots
            where product_id = p_product and unit_cost_minor is not null
            order by received_on desc nulls last, id desc limit 1), 0);
$$;

-- Adds pieces beyond the lots to the line's short entry; a new entry is the newest.
create function alm_private.add_short(p_sale bigint, p_position integer, p_product bigint,
    p_pieces bigint, p_pack integer, p_unit bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_seq bigint;
begin
    update public.sale_line_shorts set piece_qty = piece_qty + p_pieces
        where sale_id = p_sale and position = p_position and product_id = p_product;
    if not found then
        update public.authority_state set next_short = next_short + 1 where id = 1
            returning next_short - 1 into v_seq;
        insert into public.sale_line_shorts (sale_id, position, product_id, piece_qty, pack_size,
            unit_cost_minor, seq)
        values (p_sale, p_position, p_product, p_pieces, p_pack, p_unit, v_seq);
    end if;
end;
$$;

-- Covers the product's shortage from what its lots hold, oldest lot first: a count's own first,
-- then each open line's in the order it arose. The stock on hand does not change.
create function alm_private.settle_shorts(p_product bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_count bigint;
    v_short record;
    v_lot record;
    v_need bigint;
    v_take bigint;
begin
    select count_short_qty into v_count from public.products where id = p_product for update;
    if v_count > 0 then
        for v_lot in select id, piece_qty from public.product_lots
            where product_id = p_product and piece_qty > 0
            order by received_on nulls first, id for update
        loop
            exit when v_count = 0;
            v_take := least(v_count, v_lot.piece_qty);
            update public.product_lots set piece_qty = piece_qty - v_take where id = v_lot.id;
            v_count := v_count - v_take;
        end loop;
        update public.products set count_short_qty = v_count where id = p_product;
        if v_count > 0 then
            return;
        end if;
    end if;
    for v_short in select sh.sale_id, sh.position, sh.piece_qty from public.sale_line_shorts sh
        join public.sales s on s.id = sh.sale_id
        where sh.product_id = p_product and not s.cancelled
        order by sh.seq for update of sh
    loop
        v_need := v_short.piece_qty;
        for v_lot in select id, piece_qty, pack_size from public.product_lots
            where product_id = p_product and piece_qty > 0
            order by received_on nulls first, id for update
        loop
            exit when v_need = 0;
            v_take := least(v_need, v_lot.piece_qty);
            update public.product_lots set piece_qty = piece_qty - v_take where id = v_lot.id;
            insert into public.sale_line_lots (sale_id, position, lot_id, quantity, piece_qty, pack_size)
                values (v_short.sale_id, v_short.position, v_lot.id, 1, v_take, v_lot.pack_size)
                on conflict (sale_id, position, lot_id) do update
                set piece_qty = public.sale_line_lots.piece_qty + excluded.piece_qty;
            v_need := v_need - v_take;
        end loop;
        if v_need = 0 then
            delete from public.sale_line_shorts
                where sale_id = v_short.sale_id and position = v_short.position;
        elsif v_need < v_short.piece_qty then
            update public.sale_line_shorts set piece_qty = v_need
                where sale_id = v_short.sale_id and position = v_short.position;
        end if;
        exit when v_need > 0;
    end loop;
end;
$$;

-- Settles each product, in product order.
create function alm_private.settle_products(p_products bigint[])
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_product bigint;
begin
    for v_product in select distinct x from unnest(p_products) x where x is not null order by 1 loop
        perform alm_private.settle_shorts(v_product);
    end loop;
end;
$$;

revoke all on function alm_private.short_unit(bigint) from public;
revoke all on function alm_private.add_short(bigint, integer, bigint, bigint, integer, bigint)
    from public;
revoke all on function alm_private.settle_shorts(bigint) from public;
revoke all on function alm_private.settle_products(bigint[]) from public;

-- Pieces from the lots oldest first and the rest short; never refused for stock.
create or replace function alm_private.allocate_pieces(p_sale bigint, p_position integer,
    p_product bigint, p_pieces bigint)
returns bigint
language plpgsql
set search_path = ''
as $$
declare
    l record;
    remaining bigint := p_pieces;
    taken bigint;
    n numeric := 0;
    d numeric := 1;
    a numeric;
    b numeric;
    t numeric;
    known boolean := true;
    v_pack integer;
    v_unit bigint;
begin
    if p_pieces is null or p_pieces <= 0 then
        raise exception 'invalid_terms: piece quantity' using errcode = 'ALM05';
    end if;
    perform 1 from public.products where id = p_product for update;
    if not found then
        raise exception 'not_found: product' using errcode = 'ALM07';
    end if;
    for l in select id, piece_qty, pack_size, unit_cost_minor from public.product_lots
        where product_id = p_product and piece_qty > 0 order by received_on nulls first, id for update
    loop
        exit when remaining = 0;
        taken := least(remaining, l.piece_qty);
        update public.product_lots set piece_qty = piece_qty - taken where id = l.id;
        insert into public.sale_line_lots (sale_id, position, lot_id, quantity, piece_qty, pack_size)
            values (p_sale, p_position, l.id, 1, taken, l.pack_size)
            on conflict (sale_id, position, lot_id) do update
            set piece_qty = public.sale_line_lots.piece_qty + excluded.piece_qty;
        if l.unit_cost_minor is null then
            known := false;
        else
            a := d; b := l.pack_size;
            while b <> 0 loop t := mod(a, b); a := b; b := t; end loop;
            n := n * div(l.pack_size, a) + taken::numeric * l.unit_cost_minor * div(d, a);
            d := d * div(l.pack_size, a);
        end if;
        remaining := remaining - taken;
    end loop;
    if remaining > 0 then
        v_pack := coalesce((select pack_size from public.sale_lines
                where sale_id = p_sale and position = p_position),
            (select pack_size from public.products where id = p_product));
        v_unit := alm_private.short_unit(p_product);
        a := d; b := v_pack;
        while b <> 0 loop t := mod(a, b); a := b; b := t; end loop;
        n := n * div(v_pack, a) + remaining::numeric * v_unit * div(d, a);
        d := d * div(v_pack, a);
        perform alm_private.add_short(p_sale, p_position, p_product, remaining, v_pack, v_unit);
    end if;
    update public.products set piece_qty = piece_qty - p_pieces where id = p_product;
    update public.sale_lines set cost_basis_numerator = case when known then n end,
        cost_basis_denominator = case when known then d end
        where sale_id = p_sale and position = p_position and cost_basis_pieces is null;
    return case when known then div(2 * n + d, 2 * d)::bigint end;
end;
$$;

-- Short pieces went out last: they come back first, and only reduce the shortage.
create or replace function alm_private.release_pieces(p_sale bigint, p_position integer,
    p_product bigint, p_pieces bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    l record;
    remaining bigint := p_pieces;
    returned bigint;
    v_short bigint;
begin
    if p_pieces is null or p_pieces <= 0 then
        raise exception 'invalid_terms: piece quantity' using errcode = 'ALM05';
    end if;
    perform 1 from public.products where id = p_product for update;
    select piece_qty into v_short from public.sale_line_shorts
        where sale_id = p_sale and position = p_position and product_id = p_product for update;
    if found then
        returned := least(remaining, v_short);
        if returned = v_short then
            delete from public.sale_line_shorts where sale_id = p_sale and position = p_position;
        else
            update public.sale_line_shorts set piece_qty = piece_qty - returned
                where sale_id = p_sale and position = p_position;
        end if;
        remaining := remaining - returned;
    end if;
    for l in select a.lot_id, a.piece_qty from public.sale_line_lots a
        join public.product_lots lot on lot.id = a.lot_id
        where a.sale_id = p_sale and a.position = p_position and lot.product_id = p_product
        order by lot.received_on desc nulls last, lot.id desc for update of lot, a
    loop
        exit when remaining = 0;
        returned := least(remaining, l.piece_qty);
        update public.product_lots set piece_qty = piece_qty + returned where id = l.lot_id;
        if returned = l.piece_qty then
            delete from public.sale_line_lots where sale_id = p_sale and position = p_position and lot_id = l.lot_id;
        else
            update public.sale_line_lots set piece_qty = piece_qty - returned
                where sale_id = p_sale and position = p_position and lot_id = l.lot_id;
        end if;
        remaining := remaining - returned;
    end loop;
    if remaining <> 0 then raise exception 'invalid_terms: release' using errcode = 'ALM05'; end if;
    update public.products set piece_qty = piece_qty + p_pieces where id = p_product;
end;
$$;

-- The packet allocation of bills from before piece billing (the line-only edit): the line's
-- packets as pieces, oldest lot first and the rest short; the line keeps its cost basis.
create or replace function alm_private.allocate(p_sale bigint, p_position integer,
    p_product bigint, p_quantity integer)
returns bigint
language plpgsql
set search_path = ''
as $$
declare
    v_numerator numeric;
    v_denominator numeric;
    v_cost bigint;
begin
    select cost_basis_numerator, cost_basis_denominator into v_numerator, v_denominator
        from public.sale_lines where sale_id = p_sale and position = p_position;
    v_cost := alm_private.allocate_pieces(p_sale, p_position, p_product,
        p_quantity::bigint * coalesce((select pack_size from public.sale_lines
                where sale_id = p_sale and position = p_position),
            (select pack_size from public.products where id = p_product)));
    update public.sale_lines set cost_basis_numerator = v_numerator,
            cost_basis_denominator = v_denominator
        where sale_id = p_sale and position = p_position;
    return v_cost;
end;
$$;

create or replace function alm_private.release(p_sale bigint, p_position integer,
    p_product bigint, p_quantity integer)
returns void
language plpgsql
set search_path = ''
as $$
begin
    perform alm_private.release_pieces(p_sale, p_position, p_product,
        p_quantity::bigint * coalesce((select pack_size from public.sale_lines
                where sale_id = p_sale and position = p_position),
            (select pack_size from public.products where id = p_product)));
end;
$$;

drop function alm_private.require_stock(bigint, bigint);

-- A count that lowers stock takes the oldest lots; what they do not hold, the count found
-- missing beyond them.
create or replace function alm_private.take_lot_pieces(p_product bigint, p_piece_qty bigint)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_lot record;
    v_left bigint := p_piece_qty;
    v_take bigint;
begin
    if v_left < 0 then
        raise exception 'invalid_terms: piece quantity' using errcode = 'ALM05';
    end if;
    for v_lot in select id, piece_qty from public.product_lots
        where product_id = p_product and piece_qty > 0
        order by received_on nulls first, id for update
    loop
        exit when v_left = 0;
        v_take := least(v_left, v_lot.piece_qty);
        update public.product_lots set piece_qty = piece_qty - v_take where id = v_lot.id;
        v_left := v_left - v_take;
    end loop;
    if v_left > 0 then
        update public.products set count_short_qty = count_short_qty + v_left where id = p_product;
    end if;
end;
$$;

-- The stock a count reviewed, the counted figure and the stock it sets may be below zero (the
-- HTML's adjustStock takes any number); DEC-036's two fields, blank loose and stale review stay.
-- A rise is a new lot of unknown cost that covers the shortage first.
create or replace function alm_private.count_stock_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_product public.products%rowtype;
    v_counted bigint;
    v_packets numeric;
    v_loose numeric;
    v_total numeric;
    v_expected text;
    v_pack text;
    v_value text;
    v_fridge integer;
    v_date date;
    v_reason text;
    v_rev bigint;
begin
    perform alm_private.require_member();
    v_done := alm_private.replay(p_request_id, 'count_stock', p_terms);
    if v_done is not null then return v_done; end if;
    select * into v_product from public.products where id = (p_terms ->> 'product_id')::bigint for update;
    if not found then raise exception 'not_found: product' using errcode = 'ALM07'; end if;

    v_expected := p_terms ->> 'on_hand_piece_qty';
    v_pack := p_terms ->> 'pack_size';
    if (v_expected is not null and (case when v_expected ~ '^-?[0-9]{1,19}$'
            then v_expected::numeric <> v_product.piece_qty else true end))
        or (v_pack is not null and (case when v_pack ~ '^[0-9]{1,19}$'
            then v_pack::numeric <> v_product.pack_size else true end))
        or (v_expected is null and v_pack is null and (case when p_terms ->> 'on_hand' ~ '^-?[0-9]{1,19}$'
            then (p_terms ->> 'on_hand')::numeric <> v_product.stock else true end)) then
        raise exception 'stale_review' using errcode = 'ALM03';
    end if;

    v_date := alm_private.text_date(p_terms -> 'date');
    if v_date is null then perform alm_private.invalid('date'); end if;
    if p_terms ->> 'counted_piece_qty' is not null and p_terms ->> 'loose_piece_qty' is not null then
        perform alm_private.invalid('count');
    end if;
    v_value := p_terms ->> 'counted_piece_qty';
    if v_value is not null then
        if v_value !~ '^-?[0-9]{1,19}$' then perform alm_private.invalid('count'); end if;
        v_total := v_value::numeric;
    else
        v_value := p_terms ->> 'counted';
        if v_value is null or v_value !~ '^-?[0-9]{1,19}$' then
            perform alm_private.invalid('count');
        end if;
        v_packets := v_value::numeric;
        v_value := p_terms ->> 'loose_piece_qty';
        if v_value is null then
            if v_product.pack_size = 1 then
                v_total := v_packets;
            elsif v_packets = v_product.stock then
                v_total := v_product.piece_qty;
            else
                perform alm_private.invalid('Enter loose pieces (0 if none).');
            end if;
        else
            if v_value !~ '^[0-9]{1,19}$' then perform alm_private.invalid('Loose pieces must be a whole number.'); end if;
            v_loose := v_value::numeric;
            if v_loose > 4294967295 then perform alm_private.invalid('Loose pieces must be a whole number.'); end if;
            v_total := v_packets * v_product.pack_size::numeric + v_loose;
        end if;
    end if;
    -- The exact bigint columns, the derived integer packet columns and a rise's lot must fit.
    if abs(v_total) > 4294967295::numeric
        or abs(floor(v_total / v_product.pack_size)) > 2147483647
        or v_total - v_product.piece_qty > 4294967295::numeric
        or floor((v_total - v_product.piece_qty) / v_product.pack_size) > 2147483647 then
        perform alm_private.invalid('count');
    end if;
    v_counted := v_total::bigint;
    v_value := p_terms ->> 'fridge';
    if v_value is not null then
        if v_value !~ '^[0-9]{1,10}$' then perform alm_private.invalid('count'); end if;
        if v_value::numeric > 2147483647 then perform alm_private.invalid('count'); end if;
        v_fridge := v_value::integer;
    end if;

    v_rev := alm_private.bump();
    if v_counted <> v_product.piece_qty then
        perform alm_private.move();
        insert into public.stock_counts (product_id, count_date, from_qty, to_qty, reason, note,
            from_piece_qty, to_piece_qty, pack_size)
        values (v_product.id, v_date, v_product.stock,
            floor(v_counted::numeric / v_product.pack_size)::integer, p_terms ->> 'reason',
            p_terms ->> 'note', v_product.piece_qty, v_counted, v_product.pack_size);
        if v_counted > v_product.piece_qty then
            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor, piece_qty, pack_size)
            values (v_product.id, v_date, 0, null, v_counted - v_product.piece_qty, v_product.pack_size);
        else
            perform alm_private.take_lot_pieces(v_product.id, v_product.piece_qty - v_counted);
        end if;
        v_reason := case p_terms ->> 'reason'
            when 'count' then 'Count correction'
            when 'damage' then 'Damage / leakage'
            when 'expired' then 'Expired'
            when 'theft' then 'Theft / unknown'
            when 'own-use' then 'Own use / sample'
            else case when p_terms ->> 'reason' is not null then 'Other' end end;
        perform alm_private.log('adjust', v_product.item, null,
            alm_private.count_quantity_label(v_product.piece_qty, v_product.pack_size) || ' → '
            || alm_private.count_quantity_label(v_counted, v_product.pack_size)
            || coalesce(' (' || v_reason || ')', ''));
    end if;
    update public.products set piece_qty = v_counted,
        fridge = coalesce(v_fridge, fridge), rev = v_rev where id = v_product.id;
    if v_counted > v_product.piece_qty then
        perform alm_private.settle_shorts(v_product.id);
    end if;
    return alm_private.record(p_request_id, 'count_stock', p_terms, '{"done": true}');
end;
$$;

-- Goods received cover the shortage first.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.receive_purchase_order_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$                coalesce(nullif(v_line.rate_minor, 0),
                    (select coalesce(purchase_avg_minor, purchase_buy_minor) from public.products where id = v_product), 0));
        end if;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'selling beyond stock: receive_purchase_order_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$                coalesce(nullif(v_line.rate_minor, 0),
                    (select coalesce(purchase_avg_minor, purchase_buy_minor) from public.products where id = v_product), 0));
            perform alm_private.settle_shorts(v_product);
        end if;$new$);
end;
$migration$;

-- applyReceiptCost blends from `Math.max(0, stockOf(item).onHand)` (L1010).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.receive_purchase_order_api(text,jsonb)'::regprocedure);
    v_before text := $seam$        v_on_hand := (v_stock ->> v_product.id::text)::numeric;$seam$;
    v_running text := $seam$        v_stock := jsonb_set(v_stock, array[v_product.id::text],
            to_jsonb(v_on_hand + v_added));$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_before, ''))) / length(v_before) <> 1
        or (length(v_source) - length(replace(v_source, v_running, ''))) / length(v_running) <> 1 then
        raise exception 'selling beyond stock: receive_purchase_order_api does not match';
    end if;
    execute replace(replace(v_source, v_before,
        $new$        v_on_hand := greatest((v_stock ->> v_product.id::text)::numeric, 0);$new$),
        v_running, $new$        v_stock := jsonb_set(v_stock, array[v_product.id::text],
            to_jsonb((v_stock ->> v_product.id::text)::numeric + v_added));$new$);
end;
$migration$;

-- A cancel gives the bill's short pieces back to the shortage and settles its products after
-- the bill is marked; a restore takes them again with the pieces its lots no longer hold.
-- Replaced whole: its stock check is removed.
create or replace function alm_private.set_sale_cancelled_body(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_sale public.sales%rowtype;
    v_cancel boolean := (p_terms ->> 'cancel')::boolean;
    v_reason text;
    v_held record;
    v_back bigint;
    v_rev bigint;
    v_short jsonb := '[]';
    v_numerator numeric;
    v_denominator numeric;
begin
    perform alm_private.require_member();
    v_done := alm_private.replay(p_request_id, 'set_sale_cancelled', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if coalesce(jsonb_typeof(p_terms -> 'reason'), 'string') <> 'string' then
        perform alm_private.invalid('reason');
    end if;
    -- The HTML trims the Reason; a blank one is none. Only a cancel stores it.
    v_reason := nullif(btrim(p_terms ->> 'reason', E' \t\n\r\f'), '');
    select * into v_sale from public.sales where draft_id = p_terms ->> 'draft_id' for update;
    if not found or v_cancel is null then
        raise exception 'not_found: sale' using errcode = 'ALM07';
    end if;
    v_rev := alm_private.bump();
    if v_sale.cancelled = v_cancel then
        return alm_private.record(p_request_id, 'set_sale_cancelled', p_terms, '{"done": true}');
    end if;
    perform 1 from public.products where id in (select product_id from public.sale_lines
        where sale_id = v_sale.id) order by id for update;
    if v_cancel then
        for v_held in
            select a.lot_id, a.piece_qty, l.product_id from public.sale_line_lots a
            join public.product_lots l on l.id = a.lot_id
            where a.sale_id = v_sale.id order by a.position, a.lot_id
        loop
            update public.product_lots set piece_qty = piece_qty + v_held.piece_qty
                where id = v_held.lot_id;
            update public.products set piece_qty = piece_qty + v_held.piece_qty, rev = v_rev
                where id = v_held.product_id;
        end loop;
        for v_held in
            select product_id, sum(piece_qty)::bigint as pieces from public.sale_line_shorts
            where sale_id = v_sale.id group by product_id order by product_id
        loop
            update public.products set piece_qty = piece_qty + v_held.pieces, rev = v_rev
                where id = v_held.product_id;
        end loop;
    else
        for v_held in
            select position, product_id, piece_qty from public.sale_line_shorts
            where sale_id = v_sale.id order by position
        loop
            v_short := v_short || jsonb_build_array(jsonb_build_array(v_held.position,
                v_held.product_id, v_held.piece_qty));
        end loop;
        delete from public.sale_line_shorts where sale_id = v_sale.id;
        for v_held in
            select a.position, a.lot_id, a.piece_qty, l.product_id from public.sale_line_lots a
            join public.product_lots l on l.id = a.lot_id
            where a.sale_id = v_sale.id order by a.position, a.lot_id
        loop
            v_back := least(v_held.piece_qty,
                (select piece_qty from public.product_lots where id = v_held.lot_id for update));
            update public.product_lots set piece_qty = piece_qty - v_back where id = v_held.lot_id;
            update public.products set piece_qty = piece_qty - v_back, rev = v_rev
                where id = v_held.product_id;
            if v_back < v_held.piece_qty then
                if v_back = 0 then
                    delete from public.sale_line_lots where sale_id = v_sale.id
                        and position = v_held.position and lot_id = v_held.lot_id;
                else
                    update public.sale_line_lots set piece_qty = v_back where sale_id = v_sale.id
                        and position = v_held.position and lot_id = v_held.lot_id;
                end if;
                v_short := v_short || jsonb_build_array(jsonb_build_array(v_held.position,
                    v_held.product_id, v_held.piece_qty - v_back));
            end if;
        end loop;
        -- A line whose pieces move to other lots is frozen at its cost per piece, as a first
        -- edit freezes it; its cost and cost basis stay as they are.
        update public.sale_lines set frozen = true, frozen_unit = case when cost_minor is null
                then null else div(2 * cost_minor::numeric + piece_qty, 2 * piece_qty)::bigint end
            where sale_id = v_sale.id and not frozen
                and position in (select (e ->> 0)::integer from jsonb_array_elements(v_short) e);
        for v_held in
            select (e ->> 0)::integer as position, (e ->> 1)::bigint as product_id,
                sum((e ->> 2)::bigint)::bigint as pieces
            from jsonb_array_elements(v_short) e group by 1, 2 order by 1, 2
        loop
            select cost_basis_numerator, cost_basis_denominator into v_numerator, v_denominator
                from public.sale_lines where sale_id = v_sale.id and position = v_held.position;
            perform alm_private.allocate_pieces(v_sale.id, v_held.position, v_held.product_id,
                v_held.pieces);
            update public.sale_lines set cost_basis_numerator = v_numerator,
                    cost_basis_denominator = v_denominator
                where sale_id = v_sale.id and position = v_held.position;
            update public.products set rev = v_rev where id = v_held.product_id;
        end loop;
    end if;
    update public.sales set cancelled = v_cancel,
            cancel_reason = case when v_cancel then v_reason end,
            rev = v_rev, epoch = alm_private.move()
        where id = v_sale.id;
    if v_cancel then
        perform alm_private.settle_products(array(select product_id from public.sale_lines
            where sale_id = v_sale.id));
    end if;
    return alm_private.record(p_request_id, 'set_sale_cancelled', p_terms, '{"done": true}');
end;
$$;

-- The whole-bill edit: short pieces move with their line, a dropped line's go back to the
-- shortage, and the edit settles every product it touched at the end.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_bill_body(text,jsonb)'::regprocedure);
    v_shift text := $seam$    update public.sale_line_lots set position = position + 1000000 where sale_id = v_sale.id;$seam$;
    v_dropped text := $seam$        delete from public.sale_line_lots
            where sale_id = v_sale.id and position = o.position + 1000000;
        update public.products set rev = v_rev where id = o.product_id;$seam$;
    v_kept text := $seam$            update public.sale_line_lots set position = v_position
                where sale_id = v_sale.id and position = o.position + 1000000;$seam$;
    v_end text := $seam$    update public.sales set customer_id = p_terms ->> 'customer_id',$seam$;
    v_seam text;
begin
    foreach v_seam in array array[v_shift, v_dropped, v_kept, v_end] loop
        if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
            raise exception 'selling beyond stock: edit_bill_body does not match';
        end if;
    end loop;
    v_source := replace(v_source, v_shift, v_shift || $new$
    update public.sale_line_shorts set position = position + 1000000 where sale_id = v_sale.id;$new$);
    v_source := replace(v_source, v_dropped, $new$        delete from public.sale_line_lots
            where sale_id = v_sale.id and position = o.position + 1000000;
        update public.products set piece_qty = piece_qty + coalesce((select piece_qty
                from public.sale_line_shorts
                where sale_id = v_sale.id and position = o.position + 1000000), 0)
            where id = o.product_id;
        delete from public.sale_line_shorts
            where sale_id = v_sale.id and position = o.position + 1000000;
        update public.products set rev = v_rev where id = o.product_id;$new$);
    v_source := replace(v_source, v_kept, v_kept || $new$
            update public.sale_line_shorts set position = v_position
                where sale_id = v_sale.id and position = o.position + 1000000;$new$);
    v_source := replace(v_source, v_end, $new$    perform alm_private.settle_products(array(select l.product_id from unnest(v_old) l)
        || array(select product_id from public.sale_lines where sale_id = v_sale.id));
$new$ || v_end);
    execute v_source;
end;
$migration$;

-- The line-only edits settle the bill's products at the end; the three packet ones also cost a
-- line not yet frozen with its short pieces (and a line of short pieces only is known).
do $migration$
declare
    v_body text;
    v_source text;
    v_cost text := $seam$            select case when bool_and(l.unit_cost_minor is not null)
                    then sum(a.quantity * l.unit_cost_minor) end
                into v_line_cost$seam$;
    v_end text := $seam$    update public.sales set total_minor = v_total, rev = v_rev, epoch = alm_private.move(),$seam$;
begin
    foreach v_body in array array['edit_sale_body', 'edit_crate_sale_body',
        'edit_mixed_sale_packets_body'] loop
        v_source := pg_catalog.pg_get_functiondef(
            ('alm_private.' || v_body || '(text,jsonb)')::regprocedure);
        if (length(v_source) - length(replace(v_source, v_cost, ''))) / length(v_cost) <> 1
            or (length(v_source) - length(replace(v_source, v_end, ''))) / length(v_end) <> 1 then
            raise exception 'selling beyond stock: % does not match', v_body;
        end if;
        v_source := replace(v_source, v_cost, $new$            select case when coalesce(bool_and(l.unit_cost_minor is not null), true)
                    then coalesce(sum(a.quantity * l.unit_cost_minor), 0)
                        + coalesce((select sum(div(2 * sh.piece_qty * sh.unit_cost_minor
                            + sh.pack_size, 2 * sh.pack_size)) from public.sale_line_shorts sh
                            where sh.sale_id = v_sale.id and sh.position = v_line.position), 0) end
                into v_line_cost$new$);
        v_source := replace(v_source, v_end, $new$    perform alm_private.settle_products(array(select product_id from public.sale_lines
        where sale_id = v_sale.id));
$new$ || v_end);
        execute v_source;
    end loop;
    v_source := pg_catalog.pg_get_functiondef(
        'alm_private.edit_mixed_sale_body(text,jsonb)'::regprocedure);
    v_end := $seam$    update public.sales set total_minor = total, cost_minor = case when known then total_cost end,$seam$;
    if (length(v_source) - length(replace(v_source, v_end, ''))) / length(v_end) <> 1 then
        raise exception 'selling beyond stock: edit_mixed_sale_body does not match';
    end if;
    execute replace(v_source, v_end, $new$    perform alm_private.settle_products(array(select product_id from public.sale_lines
        where sale_id = s.id));
$new$ || v_end);
end;
$migration$;

-- A first Pcs/Packet declaration converts short pieces as it converts stock and lots.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.checkout_pack_sync()'::regprocedure);
    v_counts text := $seam$        update public.stock_counts set from_piece_qty = from_piece_qty * new.pack,
            to_piece_qty = to_piece_qty * new.pack, pack_size = new.pack where product_id = new.product_id;$seam$;
    v_product text := $seam$        update public.products set piece_qty = piece_qty * new.pack, pack_size = new.pack
            where id = new.product_id;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_counts, ''))) / length(v_counts) <> 1
        or (length(v_source) - length(replace(v_source, v_product, ''))) / length(v_product) <> 1 then
        raise exception 'selling beyond stock: checkout_pack_sync does not match';
    end if;
    execute replace(replace(v_source, v_counts, v_counts || $new$
        update public.sale_line_shorts set piece_qty = piece_qty * new.pack, pack_size = new.pack
            where product_id = new.product_id;$new$),
        v_product, $new$        update public.products set piece_qty = piece_qty * new.pack, pack_size = new.pack,
                count_short_qty = count_short_qty * new.pack
            where id = new.product_id;$new$);
end;
$migration$;

-- The book: a count's open shortage on its product, each sale's short entries (kept while it is
-- cancelled, for its restore) and the next entry's order, each named only when there is one, so
-- every other row is as before.
create function alm_private.shortage_rows(p_book jsonb)
returns jsonb
language sql
stable
set search_path = ''
as $$
    select jsonb_set(jsonb_set(jsonb_set(p_book,
        '{settings}', (p_book -> 'settings') || coalesce((select jsonb_build_object('next_short',
                a.next_short) from public.authority_state a where a.id = 1 and a.next_short > 0),
            '{}'::jsonb)),
        '{products}', coalesce((select jsonb_agg(case when p.count_short_qty > 0
                then e || jsonb_build_object('count_short', p.count_short_qty) else e end
                order by t.ord)
            from jsonb_array_elements(p_book -> 'products') with ordinality t(e, ord)
            join public.products p on p.id = (e ->> 'id')::bigint), '[]'::jsonb)),
        '{sales}', coalesce((select jsonb_agg(e || coalesce((select jsonb_build_object('shorts',
                    jsonb_agg(jsonb_build_array(sh.position, sh.product_id, sh.piece_qty,
                        sl.pack_size, sh.unit_cost_minor, sh.seq,
                        case when sl.cost_basis_numerator is not null
                                and sl.cost_basis_denominator is not null
                            then jsonb_build_array(
                                sl.cost_basis_numerator::numeric(1000,0)::text,
                                sl.cost_basis_denominator::numeric(1000,0)::text,
                                sl.cost_basis_pieces) end)
                        order by sh.position))
                from public.sale_line_shorts sh
                join public.sale_lines sl on sl.sale_id = sh.sale_id and sl.position = sh.position
                where sh.sale_id = s.id having count(*) > 0), '{}'::jsonb) order by t.ord)
            from jsonb_array_elements(p_book -> 'sales') with ordinality t(e, ord)
            join public.sales s on s.draft_id = e ->> 'draft'), '[]'::jsonb));
$$;

revoke all on function alm_private.shortage_rows(jsonb) from public;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_api(bigint)'::regprocedure);
    v_owner text := $seam$            alm_private.sale_cancel_reasons(
                alm_private.sale_line_terms(v_out #> '{rows,owner,book}')));$seam$;
    v_manager text := $seam$                alm_private.sale_cancel_reasons(
                    alm_private.sale_line_terms(v_owner #> '{rows,owner,book}')),$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_owner, ''))) / length(v_owner) <> 1
        or (length(v_source) - length(replace(v_source, v_manager, ''))) / length(v_manager) <> 1 then
        raise exception 'selling beyond stock: pull_projection_api does not match';
    end if;
    execute replace(replace(v_source, v_owner, $new$            alm_private.shortage_rows(alm_private.sale_cancel_reasons(
                alm_private.sale_line_terms(v_out #> '{rows,owner,book}'))));$new$),
        v_manager, $new$                alm_private.shortage_rows(alm_private.sale_cancel_reasons(
                    alm_private.sale_line_terms(v_owner #> '{rows,owner,book}'))),$new$);
end;
$migration$;

-- A Manager's book holds no short entry: each carries its cost.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.manager_book(jsonb,date)'::regprocedure);
    v_seam text := $seam$s - 'cost' - 'line_units' - 'allocations'$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'selling beyond stock: manager_book does not match';
    end if;
    execute replace(v_source, v_seam, v_seam || $new$ - 'shorts'$new$);
end;
$migration$;
