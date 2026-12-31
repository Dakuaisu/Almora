-- Half crates and part packets (DEC-044). The same rules as the core's `Quantity`:
--   * A quantity of packets, cases or crates may have up to three decimals; a quantity of pieces
--     stays a whole number.
--   * It is taken only when it comes to whole pieces for every product in it, else it is refused
--     by the product's name and pack size. Nothing is rounded to fit.
--   * Stock, lots, what a line took from a lot, shorts and counts stay in whole pieces.
--   * An amount is rounded to the paisa on its line, halves up; loading follows DEC-035.
-- Columns are plain `numeric`: a fixed scale would round a fourth decimal instead of refusing it.
-- In JSON a whole quantity is the number it always was and a part one is text ("0.5"), so that no
-- reader turns it into a float. Nothing here refuses a quantity for being below zero that was not
-- refused before.

alter table public.sale_lines alter column quantity type numeric;
alter table public.sale_lines add constraint sale_lines_whole_pieces check (
    quantity = round(quantity, 3)
        and mod(quantity * case when piece_unit then 1 else pack_size end, 1) = 0);

alter table public.crate_components alter column quantity type numeric;
alter table public.crate_components add constraint crate_components_exact check (
    quantity = round(quantity, 3) and (not piece or quantity = trunc(quantity)));

alter table public.purchase_lines
    alter column ordered type numeric,
    alter column received type numeric,
    alter column closed type numeric;
alter table public.purchase_lines add constraint purchase_lines_exact check (
    ordered = round(ordered, 3) and received = round(received, 3) and closed = round(closed, 3));

-- A line without a product has no pack size, and its receipt none either.
alter table public.purchase_receipts alter column quantity type numeric;
alter table public.purchase_receipts add constraint purchase_receipts_whole_pieces check (
    quantity = round(quantity, 3) and mod(quantity * pack_size, 1) = 0);

alter table public.godown_rows alter column cases type numeric;
alter table public.godown_rows add constraint godown_rows_exact check (cases = round(cases, 3));

-- A quantity in a request: a whole JSON number, or a part one as text; null when it is absent or
-- anything else, a JSON number with decimals too.
create function alm_private.term_quantity(p_value jsonb)
returns numeric
language sql
immutable
set search_path = ''
as $$
    select case
        when jsonb_typeof(p_value) = 'number' and (p_value #>> '{}') ~ '^[0-9]{1,10}$'
            or jsonb_typeof(p_value) = 'string'
                and (p_value #>> '{}') ~ '^(0|[1-9][0-9]{0,9})[.][0-9]{0,2}[1-9]$'
        then (select q from (select (p_value #>> '{}')::numeric as q) n where q < 4294967296) end
$$;

-- The next two have no `search_path`, so that the queries that read a whole book inline them.
create function alm_private.quantity_json(p_quantity numeric)
returns jsonb
language sql
stable
as $$
    select case when p_quantity = trunc(p_quantity) then to_jsonb(trunc(p_quantity))
        else to_jsonb(trim_scale(p_quantity)::text) end
$$;

create function alm_private.quantity_amount(p_rate bigint, p_quantity numeric)
returns bigint
language sql
immutable
as $$
    select floor(p_rate * p_quantity + 0.5)::bigint
$$;

-- Why a quantity cannot be taken, in the core's words; null when it comes to whole pieces.
create function alm_private.quantity_refusal(p_item text, p_each numeric, p_piece boolean,
    p_pack integer, p_crates numeric default 1)
returns text
language sql
immutable
set search_path = ''
as $$
    select case
        when p_piece and p_each <> trunc(p_each) then
            'Pieces of ' || p_item || ' must be a whole number.'
        when mod(p_crates * p_each * case when p_piece then 1 else p_pack end, 1) <> 0 then
            p_item || ' has ' || p_pack || case when p_pack = 1 then ' piece' else ' pieces' end
                || ' in a packet: this quantity would split a piece.'
                || ' Enter one that comes to whole pieces.'
    end
$$;

-- The pieces in this many packets of a product at its pack now; null for an unknown product.
create function alm_private.packet_pieces(p_product bigint, p_packets numeric)
returns bigint
language plpgsql
stable
set search_path = ''
as $$
declare
    v_item text;
    v_pack integer;
    v_refusal text;
begin
    select item, pack_size into v_item, v_pack from public.products where id = p_product;
    v_refusal := alm_private.quantity_refusal(v_item, p_packets, false, v_pack);
    if v_refusal is not null then
        perform alm_private.invalid(v_refusal);
    end if;
    return (p_packets * v_pack)::bigint;
end;
$$;

-- An order's quantities are judged before the order itself, as in the core.
create function alm_private.check_ordered(p_lines jsonb)
returns void
language plpgsql
stable
set search_path = ''
as $$
declare
    v_line jsonb;
    v_ordered numeric;
begin
    for v_line in select value from jsonb_array_elements(p_lines) with ordinality
        where btrim(coalesce(value ->> 'item', '')) <> '' order by ordinality
    loop
        v_ordered := alm_private.term_quantity(v_line -> 'ordered');
        if v_ordered is null or v_ordered <= 0 then
            perform alm_private.invalid('line');
        end if;
        perform alm_private.packet_pieces(coalesce((v_line ->> 'product_id')::bigint,
            (select id from public.products where item = v_line ->> 'item')), v_ordered);
    end loop;
end;
$$;

-- A GST invoice does not touch stock: its cases are kept as typed, and only a part of a piece is
-- refused.
create function alm_private.check_gst_quantities(p_lines jsonb)
returns void
language plpgsql
immutable
set search_path = ''
as $$
begin
    if exists (select 1 from jsonb_array_elements(p_lines) l
            where alm_private.term_quantity(l -> 'quantity') is null) then
        perform alm_private.invalid('bill line');
    end if;
    if exists (select 1 from jsonb_array_elements(p_lines) l
            where l ->> 'unit' = 'Piece'
                and mod(alm_private.term_quantity(l -> 'quantity'), 1) <> 0) then
        perform alm_private.invalid('A quantity of pieces must be a whole number');
    end if;
end;
$$;

-- What a table's own check cannot see: another table's pack size, or a line inside a body.
create function alm_private.component_whole_pieces()
returns trigger
language plpgsql
set search_path = ''
as $$
declare
    v_refusal text := (select alm_private.quantity_refusal(item, new.quantity, new.piece, pack_size)
        from public.products where id = new.product_id);
begin
    if v_refusal is not null then
        perform alm_private.invalid(v_refusal);
    end if;
    return new;
end;
$$;
create trigger component_whole_pieces before insert or update on public.crate_components
    for each row execute function alm_private.component_whole_pieces();

create function alm_private.ordered_whole_pieces()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    perform alm_private.packet_pieces(new.product_id, new.ordered);
    return new;
end;
$$;
create trigger ordered_whole_pieces before insert or update of product_id, ordered
    on public.purchase_lines
    for each row execute function alm_private.ordered_whole_pieces();

create function alm_private.gst_quantities()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if jsonb_typeof(new.body -> 'lines') = 'array'
            and (tg_op = 'INSERT' or new.body -> 'lines' is distinct from old.body -> 'lines') then
        -- An imported invoice may have a line without a quantity.
        perform alm_private.check_gst_quantities((select coalesce(jsonb_agg(l), '[]'::jsonb)
            from jsonb_array_elements(new.body -> 'lines') l where l ? 'quantity'));
    end if;
    return new;
end;
$$;
create trigger gst_quantities before insert or update of body on public.gst_bills
    for each row execute function alm_private.gst_quantities();

-- The functions that read or write a quantity are changed in place. Each text to replace must be
-- in its function exactly once.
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
            raise exception 'part quantities: % does not match %', p_function, v_seam;
        end if;
        v_source := replace(v_source, v_seam, p_edits[n + 1]);
    end loop;
    execute v_source;
end;
$$;

-- Bills. A split is refused before a stale price when a bill is posted and after one when it is
-- edited, as in the core.
select alm_private.patch_function('alm_private.post_piece_sale_body(text, jsonb, jsonb)',
$seam$    v_quantity integer;
$seam$, $new$    v_quantity numeric;
    v_split text;
    v_stale boolean := false;
$new$,
$seam$            or (v_row ->> 'quantity')::integer is null or (v_row ->> 'quantity')::integer <= 0
$seam$, $new$            or coalesce(alm_private.term_quantity(v_row -> 'quantity'), 0) <= 0
$new$,
$seam$        v_quantity := (v_line ->> 'quantity')::integer;
$seam$, $new$        v_quantity := alm_private.term_quantity(v_line -> 'quantity');
$new$,
$seam$                raise exception 'stale_review' using errcode = 'ALM03';
            end if;
        end if;
$seam$, $new$                v_stale := true;
            end if;
        end if;
$new$,
$seam$        v_pieces := v_quantity::bigint * case when v_piece then 1 else v_pack end;
$seam$, $new$        v_split := coalesce(v_split,
            alm_private.quantity_refusal(v_product.item, v_quantity, v_piece, v_pack));
        continue when v_split is not null;
        v_pieces := (v_quantity * case when v_piece then 1 else v_pack end)::bigint;
$new$,
$seam$        v_total := v_total + v_price * v_quantity;
$seam$, $new$        v_total := v_total + alm_private.quantity_amount(v_price, v_quantity);
$new$,
$seam$            if not found or (v_comp ->> 'quantity')::integer is null
                or (v_comp ->> 'quantity')::integer <= 0 or (v_comp ->> 'piece')::boolean is null then
$seam$, $new$            if not found or coalesce(alm_private.term_quantity(v_comp -> 'quantity'), 0) <= 0
                or (v_comp ->> 'piece')::boolean is null then
$new$,
$seam$            v_pieces := (v_comp ->> 'quantity')::bigint * (v_row ->> 'quantity')::bigint
                * case when (v_comp ->> 'piece')::boolean then 1 else v_pack end;
$seam$, $new$            v_split := coalesce(v_split, alm_private.quantity_refusal(v_product.item,
                (v_comp ->> 'quantity')::numeric, (v_comp ->> 'piece')::boolean, v_pack,
                (v_row ->> 'quantity')::numeric));
            continue when v_split is not null;
            v_pieces := ((v_comp ->> 'quantity')::numeric * (v_row ->> 'quantity')::numeric
                * case when (v_comp ->> 'piece')::boolean then 1 else v_pack end)::bigint;
$new$,
$seam$        v_total := v_total + (v_row ->> 'rate_minor')::bigint * (v_row ->> 'quantity')::bigint;
        v_rows := v_rows || jsonb_build_array(jsonb_build_object('quantity', (v_row ->> 'quantity')::integer,
            'components', (select jsonb_agg(jsonb_build_array((c ->> 'product_id')::bigint,
                (c ->> 'quantity')::integer, (c ->> 'piece')::boolean) order by n)
$seam$, $new$        v_total := v_total + alm_private.quantity_amount((v_row ->> 'rate_minor')::bigint,
            (v_row ->> 'quantity')::numeric);
        v_rows := v_rows || jsonb_build_array(jsonb_build_object('quantity', v_row -> 'quantity',
            'components', (select jsonb_agg(jsonb_build_array((c ->> 'product_id')::bigint,
                c -> 'quantity', (c ->> 'piece')::boolean) order by n)
$new$,
$seam$    v_total := v_total + alm_private.piece_loading(v_loading, v_loading_demands);
$seam$, $new$    if v_split is not null then
        perform alm_private.invalid(v_split);
    end if;
    if v_stale then
        raise exception 'stale_review' using errcode = 'ALM03';
    end if;
    v_total := v_total + alm_private.piece_loading(v_loading, v_loading_demands);
$new$,
$seam$        select v_sale, v_position, (v_line ->> 'product_id')::bigint, (v_line ->> 'quantity')::integer,
            (v_line ->> 'price')::bigint, (v_line ->> 'price')::bigint * (v_line ->> 'quantity')::bigint, item,
$seam$, $new$        select v_sale, v_position, (v_line ->> 'product_id')::bigint, (v_line ->> 'quantity')::numeric,
            (v_line ->> 'price')::bigint, alm_private.quantity_amount((v_line ->> 'price')::bigint,
                (v_line ->> 'quantity')::numeric), item,
$new$);

select alm_private.patch_function('alm_private.edit_bill_body(text, jsonb)',
$seam$    v_quantity integer;
$seam$, $new$    v_quantity numeric;
    v_split text;
$new$,
$seam$        v_quantity := (e ->> 'quantity')::integer;
$seam$, $new$        v_quantity := alm_private.term_quantity(e -> 'quantity');
$new$,
$seam$        v_pieces := v_quantity::bigint * case when v_piece then 1 else v_pack end;
$seam$, $new$        v_split := coalesce(v_split,
            alm_private.quantity_refusal(p.item, v_quantity, v_piece, v_pack));
        continue when v_split is not null;
        v_pieces := (v_quantity * case when v_piece then 1 else v_pack end)::bigint;
$new$,
$seam$                o.quantity::bigint * case when v_piece then 1 else v_pack end, v_pieces);
$seam$, $new$                (o.quantity * case when v_piece then 1 else v_pack end)::bigint, v_pieces);
$new$,
$seam$        v_total := v_total + v_price * v_quantity;
$seam$, $new$        v_total := v_total + alm_private.quantity_amount(v_price, v_quantity);
$new$,
$seam$            or (e ->> 'quantity')::integer is null or (e ->> 'quantity')::integer <= 0
$seam$, $new$            or coalesce(alm_private.term_quantity(e -> 'quantity'), 0) <= 0
$new$,
$seam$                (x ->> 'quantity')::integer, (x ->> 'piece')::boolean) order by n)
$seam$, $new$                x -> 'quantity', (x ->> 'piece')::boolean) order by n)
$new$,
$seam$(select jsonb_agg(jsonb_build_array((x ->> 0)::bigint, (x ->> 1)::integer,
$seam$, $new$(select jsonb_agg(jsonb_build_array((x ->> 0)::bigint, x -> 1,
$new$,
$seam$            if not found or (c ->> 'quantity')::integer is null
                or (c ->> 'quantity')::integer <= 0 or (c ->> 'piece')::boolean is null then
$seam$, $new$            if not found or coalesce(alm_private.term_quantity(c -> 'quantity'), 0) <= 0
                or (c ->> 'piece')::boolean is null then
$new$,
$seam$            v_pieces := (c ->> 'quantity')::bigint * (e ->> 'quantity')::bigint
                * case when (c ->> 'piece')::boolean then 1 else v_pack end;
$seam$, $new$            v_split := coalesce(v_split, alm_private.quantity_refusal(p.item,
                (c ->> 'quantity')::numeric, (c ->> 'piece')::boolean, v_pack,
                (e ->> 'quantity')::numeric));
            continue when v_split is not null;
            v_pieces := ((c ->> 'quantity')::numeric * (e ->> 'quantity')::numeric
                * case when (c ->> 'piece')::boolean then 1 else v_pack end)::bigint;
$new$,
$seam$                v_pieces := alm_private.kept_pieces(o.piece_qty, (c ->> 'quantity')::bigint
                    * (v_old_crates -> v_keep ->> 'quantity')::bigint
                    * case when (c ->> 'piece')::boolean then 1 else v_pack end, v_pieces);
$seam$, $new$                v_pieces := alm_private.kept_pieces(o.piece_qty, ((c ->> 'quantity')::numeric
                    * (v_old_crates -> v_keep ->> 'quantity')::numeric
                    * case when (c ->> 'piece')::boolean then 1 else v_pack end)::bigint, v_pieces);
$new$,
$seam$        v_total := v_total + (e ->> 'rate_minor')::bigint * (e ->> 'quantity')::bigint;
        v_rows := v_rows || jsonb_build_array(jsonb_build_object(
            'quantity', (e ->> 'quantity')::integer, 'components', v_components,
$seam$, $new$        v_total := v_total + alm_private.quantity_amount((e ->> 'rate_minor')::bigint,
            (e ->> 'quantity')::numeric);
        v_rows := v_rows || jsonb_build_array(jsonb_build_object(
            'quantity', e -> 'quantity', 'components', v_components,
$new$,
$seam$    if jsonb_array_length(v_lines) = 0 then
$seam$, $new$    if v_split is not null then
        perform alm_private.invalid(v_split);
    end if;
    if jsonb_array_length(v_lines) = 0 then
$new$,
$seam$            values (v_sale.id, v_position, o.product_id, (d ->> 'quantity')::integer,
                (d ->> 'price')::bigint, (d ->> 'price')::bigint * (d ->> 'quantity')::bigint,
$seam$, $new$            values (v_sale.id, v_position, o.product_id, (d ->> 'quantity')::numeric,
                (d ->> 'price')::bigint, alm_private.quantity_amount((d ->> 'price')::bigint,
                    (d ->> 'quantity')::numeric),
$new$,
$seam$            select v_sale.id, v_position, id, (d ->> 'quantity')::integer, (d ->> 'price')::bigint,
                (d ->> 'price')::bigint * (d ->> 'quantity')::bigint, item, (d ->> 'pieces')::bigint,
$seam$, $new$            select v_sale.id, v_position, id, (d ->> 'quantity')::numeric, (d ->> 'price')::bigint,
                alm_private.quantity_amount((d ->> 'price')::bigint, (d ->> 'quantity')::numeric),
                item, (d ->> 'pieces')::bigint,
$new$);

-- The edit an earlier app sends still has whole quantities; the crates it edits may hold part ones.
select alm_private.patch_function('alm_private.edit_mixed_sale_body(text, jsonb)',
$seam$    known boolean := true;
$seam$, $new$    known boolean := true;
    refusal text;
$new$,
$seam$            l.quantity::bigint * case when l.piece_unit then 1 else l.pack end, pieces);
$seam$, $new$            (l.quantity * case when l.piece_unit then 1 else l.pack end)::bigint, pieces);
$new$,
$seam$            pieces := (c ->> 1)::bigint * quantity * case when (c ->> 2)::boolean then 1 else l.pack end;
            pieces := alm_private.kept_pieces(l.pieces, (c ->> 1)::bigint * (r ->> 'quantity')::bigint
                * case when (c ->> 2)::boolean then 1 else l.pack end, pieces);
$seam$, $new$            refusal := alm_private.quantity_refusal((select item from public.products
                where id = (c ->> 0)::bigint), (c ->> 1)::numeric, (c ->> 2)::boolean, l.pack, quantity);
            if refusal is not null then
                perform alm_private.invalid(refusal);
            end if;
            pieces := ((c ->> 1)::numeric * quantity
                * case when (c ->> 2)::boolean then 1 else l.pack end)::bigint;
            pieces := alm_private.kept_pieces(l.pieces, ((c ->> 1)::numeric * (r ->> 'quantity')::numeric
                * case when (c ->> 2)::boolean then 1 else l.pack end)::bigint, pieces);
$new$);

-- Bills from before piece billing hold whole packets: the column's type is all that changes here.
select alm_private.patch_function('alm_private.edit_sale_body(text, jsonb)',
$seam$            v_unit := (v_line_cost * 2 + v_line.quantity) / (v_line.quantity * 2);
$seam$, $new$            v_unit := div(v_line_cost * 2 + v_line.quantity, v_line.quantity * 2);
$new$,
$seam$                v_quantity - v_line.quantity);
$seam$, $new$                (v_quantity - v_line.quantity)::integer);
$new$,
$seam$                v_line.quantity - v_quantity);
$seam$, $new$                (v_line.quantity - v_quantity)::integer);
$new$);
select alm_private.patch_function('alm_private.edit_crate_sale_body(text, jsonb)',
$seam$            v_unit := (v_line_cost * 2 + v_line.quantity) / (v_line.quantity * 2);
$seam$, $new$            v_unit := div(v_line_cost * 2 + v_line.quantity, v_line.quantity * 2);
$new$,
$seam$                v_quantity - v_line.quantity);
$seam$, $new$                (v_quantity - v_line.quantity)::integer);
$new$,
$seam$                v_line.quantity - v_quantity);
$seam$, $new$                (v_line.quantity - v_quantity)::integer);
$new$);
select alm_private.patch_function('alm_private.edit_mixed_sale_packets_body(text, jsonb)',
$seam$            v_unit := (v_line_cost * 2 + v_line.quantity) / (v_line.quantity * 2);
$seam$, $new$            v_unit := div(v_line_cost * 2 + v_line.quantity, v_line.quantity * 2);
$new$,
$seam$                v_quantity - v_line.quantity);
$seam$, $new$                (v_quantity - v_line.quantity)::integer);
$new$,
$seam$                v_line.quantity - v_quantity);
$seam$, $new$                (v_line.quantity - v_quantity)::integer);
$new$);

select alm_private.patch_function('alm_private.sale_line_piece_sync()',
$seam$        new.piece_qty := coalesce(new.piece_qty, new.quantity::bigint * new.pack_size);
$seam$, $new$        new.piece_qty := coalesce(new.piece_qty, (new.quantity * new.pack_size)::bigint);
$new$,
$seam$            new.piece_qty := old.piece_qty + (new.quantity::bigint - old.quantity) * old.pack_size;
$seam$, $new$            new.piece_qty := old.piece_qty
                + ((new.quantity - old.quantity) * old.pack_size)::bigint;
$new$);

-- Crates.
select alm_private.patch_function('alm_private.sell_crate_api(text, jsonb)',
$seam$        or (p_terms ->> 'quantity')::integer is null or (p_terms ->> 'quantity')::integer <= 0
$seam$, $new$        or coalesce(alm_private.term_quantity(p_terms -> 'quantity'), 0) <= 0
$new$,
$seam$    select coalesce(jsonb_agg(jsonb_build_object('product_id', product_id, 'quantity', quantity,
$seam$, $new$    select coalesce(jsonb_agg(jsonb_build_object('product_id', product_id,
        'quantity', alm_private.quantity_json(quantity),
$new$,
$seam$'quantity', (p_terms ->> 'quantity')::integer,
$seam$, $new$'quantity', p_terms -> 'quantity',
$new$);
select alm_private.patch_function('alm_private.save_crate_body(text, jsonb)',
$seam$        if coalesce((v_c ->> 'quantity')::integer, 0) <= 0
$seam$, $new$        if coalesce(alm_private.term_quantity(v_c -> 'quantity'), 0) <= 0
$new$,
$seam$            (v_c ->> 'product_id')::bigint, (v_c ->> 'quantity')::integer,
$seam$, $new$            (v_c ->> 'product_id')::bigint, (v_c ->> 'quantity')::numeric,
$new$);

-- Purchase orders and what is received on them.
select alm_private.patch_function('alm_private.save_purchase_order_new(text, jsonb)',
$seam$        perform alm_private.invalid('Pick the order date');
    end if;
$seam$, $new$        perform alm_private.invalid('Pick the order date');
    end if;
    perform alm_private.check_ordered(p_terms -> 'lines');
$new$,
$seam$        if coalesce((v_line ->> 'ordered')::integer, 0) <= 0 or (v_line ->> 'rate_minor')::bigint < 0 then
$seam$, $new$        if (v_line ->> 'rate_minor')::bigint < 0 then
$new$,
$seam$                (v_line ->> 'ordered')::integer, (v_line ->> 'rate_minor')::bigint);
$seam$, $new$                (v_line ->> 'ordered')::numeric, (v_line ->> 'rate_minor')::bigint);
$new$);
select alm_private.patch_function('alm_private.save_purchase_order_api(text, jsonb)',
$seam$        perform alm_private.invalid('Pick the order date');
    end if;
$seam$, $new$        perform alm_private.invalid('Pick the order date');
    end if;
    perform alm_private.check_ordered(p_terms -> 'lines');
$new$,
$seam$        if coalesce((v_line ->> 'ordered')::integer, 0) <= 0 or (v_line ->> 'rate_minor')::bigint < 0 then
$seam$, $new$        if (v_line ->> 'rate_minor')::bigint < 0 then
$new$,
$seam$                (v_line ->> 'ordered')::integer, (v_line ->> 'rate_minor')::bigint);
$seam$, $new$                (v_line ->> 'ordered')::numeric, (v_line ->> 'rate_minor')::bigint);
$new$);
select alm_private.patch_function('alm_private.check_remaining(bigint, jsonb)',
$seam$jsonb_agg(ordered - received - closed order by position)$seam$,
$new$jsonb_agg(alm_private.quantity_json(ordered - received - closed) order by position)$new$);

-- The pieces are what a receipt adds: the packets of a lot and of a product follow from them.
select alm_private.patch_function('alm_private.receive_purchase_order_body(text, jsonb)',
$seam$    v_quantity integer;
$seam$, $new$    v_quantity numeric;
    v_pieces bigint;
$new$,
$seam$        v_quantity := least(coalesce((v_input ->> 'quantity')::integer, 0),
            v_line.ordered - v_line.received - v_line.closed);
        if v_quantity < 0 then
            perform alm_private.invalid('Invalid receipt');
        end if;
$seam$, $new$        v_quantity := case when v_input ->> 'quantity' is null then 0
            else alm_private.term_quantity(v_input -> 'quantity') end;
        if v_quantity is null then
            perform alm_private.invalid('Invalid receipt');
        end if;
        v_quantity := least(v_quantity, v_line.ordered - v_line.received - v_line.closed);
$new$,
$seam$        if v_product is not null then
$seam$, $new$        if v_product is not null then
            v_pieces := alm_private.packet_pieces(v_product, v_quantity);
$new$,
$seam$            update public.products set stock = stock + v_quantity, rev = v_rev where id = v_product;
            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor,
                    source, po_id, po_line, po_receipt)
                values (v_product, v_day, v_quantity,
$seam$, $new$            update public.products set piece_qty = piece_qty + v_pieces, rev = v_rev
                where id = v_product;
            insert into public.product_lots (product_id, received_on, remaining, piece_qty,
                    unit_cost_minor, source, po_id, po_line, po_receipt)
                values (v_product, v_day, 0, v_pieces,
$new$);
select alm_private.patch_function('alm_private.receive_purchase_order_api(text, jsonb)',
$seam$    v_quantity integer;
$seam$, $new$    v_quantity numeric;
$new$,
$seam$(v_received ->> v_line.position::text)::integer;
$seam$, $new$(v_received ->> v_line.position::text)::numeric;
$new$);
select alm_private.patch_function('alm_private.backfill_lot_sources()',
$seam$r.quantity::bigint * r.pack_size
$seam$, $new$(r.quantity * r.pack_size)::bigint
$new$);

-- The Godown list has no pack size: its cases are kept as typed.
select alm_private.patch_function('alm_private.save_godown_api(text, jsonb)',
$seam$    if v_cases !~ '^[0-9]{1,9}$' then
        perform alm_private.invalid('Enter quantity (whole cases)');
$seam$, $new$    if v_cases !~ '^([0-9]{1,9}([.][0-9]{0,3})?|[.][0-9]{1,3})$' then
        perform alm_private.invalid('Enter quantity (cases)');
$new$,
$seam$v_cases::integer$seam$, $new$v_cases::numeric$new$);
select alm_private.patch_function('alm_private.rename_godown_row(text, text)',
$seam$least(kept.cases::bigint + excluded.cases, 999999999)::integer,
$seam$, $new$least(kept.cases + excluded.cases, 999999999),
$new$);

-- GST invoices.
select alm_private.patch_function('alm_private.save_gst_bill_api(text, jsonb)',
$seam$            or jsonb_typeof(l -> 'quantity') is distinct from 'number'
$seam$, $new$$new$,
$seam$        perform alm_private.invalid('bill line');
    end if;
$seam$, $new$        perform alm_private.invalid('bill line');
    end if;
    perform alm_private.check_gst_quantities(v_bill -> 'lines');
$new$,
$seam$        where (l ->> 'quantity')::numeric not between 1 and 4294967295
            or (l ->> 'quantity')::numeric <> trunc((l ->> 'quantity')::numeric)
$seam$, $new$        where (l ->> 'quantity')::numeric <= 0
$new$,
$seam$(l ->> 'amount')::numeric <> (l ->> 'quantity')::numeric * (l ->> 'inclusive_rate')::numeric) then
$seam$, $new$(l ->> 'amount')::numeric
                <> floor((l ->> 'quantity')::numeric * (l ->> 'inclusive_rate')::numeric + 0.5)) then
$new$);

-- What the devices read.
select alm_private.patch_function('alm_private.sale_line_terms(jsonb)',
$seam$jsonb_build_array(l.product_id, l.quantity, true)
$seam$, $new$jsonb_build_array(l.product_id,
                            alm_private.quantity_json(l.quantity), true)
$new$,
$seam$jsonb_build_array(l.product_id, l.quantity) end
$seam$, $new$jsonb_build_array(l.product_id,
                            alm_private.quantity_json(l.quantity)) end
$new$);
select alm_private.patch_function('alm_private.crate_rows_before_pieces(jsonb)',
$seam$sum((r ->> 'rate')::bigint * (r ->> 'quantity')::bigint)
$seam$, $new$sum(alm_private.quantity_amount((r ->> 'rate')::bigint,
                        (r ->> 'quantity')::numeric))
$new$);
select alm_private.patch_function('alm_private.owner_book_before_pieces()',
$seam$                            'product', l.product_id, 'ordered', l.ordered,
                            'received', l.received, 'closed', l.closed, 'rate', l.rate_minor,
$seam$, $new$                            'product', l.product_id,
                            'ordered', alm_private.quantity_json(l.ordered),
                            'received', alm_private.quantity_json(l.received),
                            'closed', alm_private.quantity_json(l.closed), 'rate', l.rate_minor,
$new$,
$seam$                            c.quantity, c.piece) order by c.position)
$seam$, $new$                            alm_private.quantity_json(c.quantity), c.piece) order by c.position)
$new$,
$seam$'item', item, 'cases', cases,
$seam$, $new$'item', item,
                'cases', alm_private.quantity_json(cases),
$new$);
select alm_private.patch_function('alm_private.owner_book_before_supplier_contacts()',
$seam$                jsonb_build_array(r.receipt_date, r.quantity, r.rate_minor,
$seam$, $new$                jsonb_build_array(r.receipt_date, alm_private.quantity_json(r.quantity), r.rate_minor,
$new$);
select alm_private.patch_function('alm_private.pull_projection_body(bigint)',
$seam$'item', item, 'cases', cases,
$seam$, $new$'item', item,
                    'cases', alm_private.quantity_json(cases),
$new$,
$seam$                                'product', product_id, 'ordered', ordered, 'received', received,
                                'remaining', ordered - received - closed, 'rate', rate_minor)
$seam$, $new$                                'product', product_id,
                                'ordered', alm_private.quantity_json(ordered),
                                'received', alm_private.quantity_json(received),
                                'remaining', alm_private.quantity_json(ordered - received - closed),
                                'rate', rate_minor)
$new$);

-- Old backups. `legacy-map-3` takes a part quantity that comes to whole pieces, as the core's
-- `legacy::import` does; `legacy-map-2`, which the earlier app sends, still sets every one aside.

-- A part quantity in an old file as the device sends it; null when it is whole, below zero or has
-- a fourth decimal.
create function alm_private.legacy_part(v jsonb)
returns jsonb
language plpgsql
immutable
set search_path = ''
as $$
declare
    n double precision := alm_private.legacy_map_num(v);
begin
    if n = trunc(n) or n <= 0 or n >= 4294967296 or abs(n * 1000 - round(n * 1000)) > 1e-6 then
        return null;
    end if;
    return alm_private.quantity_json(round(n * 1000)::bigint * 0.001);
end;
$$;

-- The pieces in each product's packet, by its ID and by its name, as the HTML finds a line's
-- product (L1046, L1056); 1 for a product that has none.
create function alm_private.legacy_packs(products jsonb)
returns jsonb
language sql
immutable
set search_path = ''
as $$
    select coalesce(jsonb_object_agg(k.key, case when n = trunc(n) and n between 1 and 4294967295
            then n::bigint else 1 end order by p.ord desc), '{}'::jsonb)
    from jsonb_array_elements(products) with ordinality as p(value, ord)
    cross join lateral (select alm_private.legacy_map_num(p.value -> 'packetQty') as n) q
    cross join lateral (values ('id:' || alm_private.legacy_map_string(p.value -> 'id')),
        ('name:' || alm_private.legacy_map_string(p.value -> 'item'))) as k(key)
    where jsonb_typeof(p.value) = 'object' and k.key is not null
$$;

create function alm_private.legacy_pack(line jsonb, packs jsonb)
returns bigint
language sql
immutable
set search_path = ''
as $$
    select coalesce(packs ->> ('id:' || (line ->> 'pid')), packs ->> ('name:' || (line ->> 'item')))::bigint
$$;

-- Why one mapped quantity cannot be taken: an empty list, or a list of one reason.
create function alm_private.legacy_split(field text, line jsonb, crates jsonb, each jsonb, pack bigint)
returns jsonb
language sql
immutable
set search_path = ''
as $$
    select case
        when line ->> 'unit' = 'Piece' and jsonb_typeof(each) = 'string' then
            jsonb_build_array(field || ' ' || (each #>> '{}') || ' of ' || (line ->> 'item')
                || ' is a part of a piece')
        when mod((crates #>> '{}')::numeric * (each #>> '{}')::numeric
                * case when line ->> 'unit' = 'Piece' then 1 else pack end, 1) <> 0 then
            jsonb_build_array(field || ' ' || case when crates = '1'::jsonb then ''
                    else (crates #>> '{}') || ' x ' end || (each #>> '{}') || ' of '
                || (line ->> 'item') || ' would split a piece: ' || pack || ' in a packet')
        else '[]'::jsonb end
$$;

create function alm_private.legacy_splits(kind text, body jsonb, packs jsonb)
returns jsonb
language plpgsql
immutable
set search_path = ''
as $$
declare
    issues jsonb := '[]'::jsonb;
    line jsonb;
    part jsonb;
    field text;
    pack bigint;
begin
    if kind = 'crate' then
        for part in select value from jsonb_array_elements(body -> 'components')
            with ordinality order by ordinality loop
            issues := issues || alm_private.legacy_split('qty', part, '1', part -> 'qty',
                coalesce(alm_private.legacy_pack(part, packs), 1));
        end loop;
    end if;
    if kind not in ('sale', 'purchase', 'purchase_order', 'gst_bill') then
        return issues;
    end if;
    for line in select value from jsonb_array_elements(body -> 'items')
        with ordinality order by ordinality loop
        pack := alm_private.legacy_pack(line, packs);
        if kind = 'gst_bill' then
            -- Its cases are kept as typed.
            if line ->> 'unit' = 'Piece' then
                issues := issues || alm_private.legacy_split('qty', line, '1', line -> 'qty', 1);
            end if;
        elsif kind = 'purchase_order' then
            -- A line without a product has no pack size.
            continue when pack is null;
            foreach field in array array['ordered', 'received', 'cancelled'] loop
                issues := issues || alm_private.legacy_split(field, line, '1', line -> field, pack);
            end loop;
            for part in select value from jsonb_array_elements(line -> 'receipts')
                with ordinality order by ordinality loop
                issues := issues || alm_private.legacy_split('qty', line, '1', part -> 'qty', pack);
            end loop;
        elsif line -> 'isCrate' = 'true'::jsonb then
            for part in select value from jsonb_array_elements(line -> 'components')
                with ordinality order by ordinality loop
                issues := issues || alm_private.legacy_split('qty', part, line -> 'qty', part -> 'qty',
                    coalesce(alm_private.legacy_pack(part, packs), 1));
            end loop;
        else
            issues := issues || alm_private.legacy_split('qty', line, '1', line -> 'qty',
                case when (line ->> 'packetQty')::bigint > 0 then (line ->> 'packetQty')::bigint
                    else coalesce(pack, 1) end);
        end if;
    end loop;
    return issues;
end;
$$;

select alm_private.patch_function('alm_private.legacy_map_body(jsonb, text)',
$seam$legacy_map_body(row_value jsonb, shape text)$seam$,
$new$legacy_map_body(row_value jsonb, shape text, take_parts boolean default false)$new$,
$seam$'item:t qty:q note:t'$seam$, $new$'item:t qty:p note:t'$new$,
$seam$packetQty:q mrp:m rate:m qty:q amount:m costAtSale:M'$seam$,
$new$packetQty:q mrp:m rate:m qty:p amount:m costAtSale:M'$new$,
$seam$'item:t pid:T unit:t qty:q'$seam$, $new$'item:t pid:T unit:t qty:p'$new$,
$seam$ordered:q received:q cancelled:q$seam$, $new$ordered:p received:p cancelled:p$new$,
$seam$'date:t qty:q rate:m'$seam$, $new$'date:t qty:p rate:m'$new$,
$seam$hsn:t unit:t qty:q rate:m$seam$, $new$hsn:t unit:t qty:p rate:m$new$,
$seam$        elsif tag in ('q','Q','m','M','i') then
$seam$, $new$        elsif take_parts and tag = 'p' and alm_private.legacy_part(v) is not null then
            mapped := alm_private.legacy_part(v);
        elsif tag in ('p','q','Q','m','M','i') then
$new$,
$seam$            if tag in ('q','Q') and (n <> trunc(n) or abs(n) >= 9e15) then
                issues := issues || jsonb_build_array(key || ' ' || alm_private.legacy_map_decimal(n) || ' is not a whole quantity');
$seam$, $new$            if tag in ('p','q','Q') and (n <> trunc(n) or abs(n) >= 9e15) then
                issues := issues || jsonb_build_array(key || ' ' || alm_private.legacy_map_decimal(n)
                    || case when take_parts and tag = 'p'
                        then ' is not a quantity with up to three decimals'
                        else ' is not a whole quantity' end);
$new$,
$seam$alm_private.legacy_map_body(e.value, tag)$seam$,
$new$alm_private.legacy_map_body(e.value, tag, take_parts)$new$);
drop function alm_private.legacy_map_body(jsonb, text);

select alm_private.patch_function('alm_private.legacy_exact_plan(text)',
$seam$legacy_exact_plan(raw text)$seam$,
$new$legacy_exact_plan(raw text, take_parts boolean default false)$new$,
$seam$    marker text := '_alm_source_position';
$seam$, $new$    marker text := '_alm_source_position';
    packs jsonb;
$new$,
$seam$    db := alm_private.legacy_map_repair(src, marker, stamp);
$seam$, $new$    db := alm_private.legacy_map_repair(src, marker, stamp);
    if take_parts then
        packs := alm_private.legacy_packs(db -> 'products');
    end if;
$new$,
$seam$                    encoded := alm_private.legacy_map_body(row_value, spec.kind);
$seam$, $new$                    encoded := alm_private.legacy_map_body(row_value, spec.kind, take_parts);
                    if take_parts then
                        encoded := jsonb_set(encoded, '{issues}', (encoded -> 'issues')
                            || alm_private.legacy_splits(spec.kind, encoded -> 'body', packs));
                    end if;
$new$,
$seam$        'version', 'legacy-map-2', $seam$,
$new$        'version', case when take_parts then 'legacy-map-3' else 'legacy-map-2' end, $new$);
drop function alm_private.legacy_exact_plan(text);

select alm_private.patch_function('alm_private.import_legacy_api(text, jsonb)',
$seam$    if p_terms ->> 'version' is distinct from 'legacy-map-2' then
$seam$, $new$    if coalesce(p_terms ->> 'version', '') not in ('legacy-map-2', 'legacy-map-3') then
$new$,
$seam$alm_private.legacy_exact_plan(p_terms ->> 'source');
$seam$, $new$alm_private.legacy_exact_plan(p_terms ->> 'source',
            p_terms ->> 'version' = 'legacy-map-3');
$new$);

drop function alm_private.patch_function(regprocedure, text[]);

revoke all on function alm_private.term_quantity(jsonb), alm_private.quantity_json(numeric),
    alm_private.quantity_amount(bigint, numeric),
    alm_private.quantity_refusal(text, numeric, boolean, integer, numeric),
    alm_private.packet_pieces(bigint, numeric), alm_private.check_ordered(jsonb),
    alm_private.check_gst_quantities(jsonb), alm_private.component_whole_pieces(),
    alm_private.ordered_whole_pieces(), alm_private.gst_quantities(),
    alm_private.legacy_part(jsonb), alm_private.legacy_packs(jsonb),
    alm_private.legacy_pack(jsonb, jsonb),
    alm_private.legacy_split(text, jsonb, jsonb, jsonb, bigint),
    alm_private.legacy_splits(text, jsonb, jsonb),
    alm_private.legacy_map_body(jsonb, text, boolean),
    alm_private.legacy_exact_plan(text, boolean) from public, anon, authenticated;
