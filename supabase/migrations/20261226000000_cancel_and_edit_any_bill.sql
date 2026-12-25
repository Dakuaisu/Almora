-- Any posted bill can be cancelled, restored and edited as the HTML allows (cancelSale
-- L6190-6226, undoCancelSale L6228-6239, editBill L4137-4198 → buildBillForm → saveBill
-- L4022-4132).
-- Cancel: any bill not already cancelled, paid or not, whatever stock moved since; its pieces go
-- back to the lots they came from. An optional Reason (`reason` in the terms, sent only when
-- given) is stored, logged and named in the Owner's book and Sales rows; a restore removes it.
-- Restore (Owner only): the same pieces from the same lots, the rest oldest lot first from what
-- is left; the bill's frozen cost does not change. A product short in total refuses it.
-- Edit: terms with the bill's `revision` (its edits so far) replace the whole bill: date, listed
-- customer, Payment Mode, amount paid, loading, lines and crate rows. A kept line (`keep`) keeps
-- its frozen unit cost, pack and Pack Size, Unit and MRP; a new line is costed FIFO at save time
-- at its typed rate or the current price. An edit from an older copy is stale. The line-only
-- edit queued before this keeps its terms and its handling.
-- The stock rule a sale, an edit and a restore share is `alm_private.require_stock`.
-- The movement epoch is still recorded; nothing is refused by it any more.

alter table public.sales add column cancel_reason text
    constraint sales_cancel_reason_check check (cancel_reason is null or cancelled);

-- The one stock rule: a sale, an edit or a restore never takes more pieces than the product
-- holds. The HTML has no such check; change it here only.
create function alm_private.require_stock(p_product bigint, p_pieces bigint)
returns void
language plpgsql
set search_path = ''
as $$
begin
    perform 1 from public.products where id = p_product and piece_qty >= p_pieces for update;
    if not found then
        raise exception 'insufficient_stock' using errcode = 'ALM04';
    end if;
end;
$$;

revoke all on function alm_private.require_stock(bigint, bigint) from public;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.allocate_pieces(bigint,integer,bigint,bigint)'::regprocedure);
    v_seam text := $seam$    perform 1 from public.products where id = p_product and piece_qty >= p_pieces for update;
    if not found then raise exception 'insufficient_stock' using errcode = 'ALM04'; end if;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: allocate_pieces does not match';
    end if;
    execute replace(v_source, v_seam, $new$    perform alm_private.require_stock(p_product, p_pieces);$new$);
end;
$migration$;

-- The packet allocation of bills from before piece billing, reached by the line-only edit.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.allocate(bigint,integer,bigint,integer)'::regprocedure);
    v_seam text := $seam$begin
    for v_lot in
        select id, remaining, unit_cost_minor from public.product_lots$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: allocate does not match';
    end if;
    execute replace(v_source, v_seam, $new$begin
    perform alm_private.require_stock(p_product,
        p_quantity::bigint * (select pack_size from public.products where id = p_product));
    for v_lot in
        select id, remaining, unit_cost_minor from public.product_lots$new$);
end;
$migration$;

-- Replaced whole: it held the two refusals removed here (bills paid nothing; any stock moved
-- since the bill changed) and restore now takes from other lots.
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
    perform 1 from public.products where id in (select l.product_id from public.sale_line_lots a
        join public.product_lots l on l.id = a.lot_id where a.sale_id = v_sale.id)
        order by id for update;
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
    else
        for v_held in
            select l.product_id, sum(a.piece_qty)::bigint as pieces from public.sale_line_lots a
            join public.product_lots l on l.id = a.lot_id where a.sale_id = v_sale.id
            group by l.product_id order by l.product_id
        loop
            perform alm_private.require_stock(v_held.product_id, v_held.pieces);
        end loop;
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
        end loop;
    end if;
    update public.sales set cancelled = v_cancel,
            cancel_reason = case when v_cancel then v_reason end,
            rev = v_rev, epoch = alm_private.move()
        where id = v_sale.id;
    return alm_private.record(p_request_id, 'set_sale_cancelled', p_terms, '{"done": true}');
end;
$$;

-- The whole-bill edit. Every posted line the edit drops gives its pieces back to its lots and a
-- kept line gives back what it no longer needs (its newest lots first); then, in the edited
-- order, a kept line takes what it needs more and a new line takes its pieces oldest lot first.
create function alm_private.edit_bill_body(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
set search_path = ''
as $$
declare
    v_sale public.sales%rowtype;
    v_old public.sale_lines[];
    o public.sale_lines;
    p public.products%rowtype;
    v_old_crates jsonb;
    v_ordinary integer;
    v_starts integer[] := '{}';
    v_kept integer[] := '{}';
    v_kept_crates integer[] := '{}';
    v_kept_positions integer[] := '{}';
    v_lines jsonb := '[]';
    v_loads jsonb := '[]';
    v_rows jsonb := '[]';
    v_packs jsonb := '[]';
    v_components jsonb;
    e jsonb;
    c jsonb;
    d jsonb;
    v_keep integer;
    v_quantity integer;
    v_price bigint;
    v_piece boolean;
    v_pack integer;
    v_pieces bigint;
    v_index integer;
    v_position integer;
    v_total bigint := 0;
    v_date date;
    v_paid bigint;
    v_loading bigint;
    v_mode text := coalesce(p_terms ->> 'payment_mode', 'cash');
    v_rev bigint;
    v_held record;
    v_line_cost bigint;
    v_cost bigint := 0;
    v_known boolean := true;
begin
    perform alm_private.require_member();
    select * into v_sale from public.sales where draft_id = p_terms ->> 'draft_id' for update;
    if not found then
        raise exception 'not_found: sale' using errcode = 'ALM07';
    end if;
    v_date := alm_private.text_date(p_terms -> 'date');
    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
            and name = p_terms ->> 'customer') or v_date is null then
        raise exception 'invalid_terms: customer, date or amount paid' using errcode = 'ALM05';
    end if;
    if v_sale.cancelled then
        raise exception 'invalid_state' using errcode = 'ALM08';
    end if;
    if jsonb_typeof(p_terms -> 'revision') is distinct from 'number' then
        perform alm_private.invalid('revision');
    end if;
    if (p_terms ->> 'revision')::numeric is distinct from v_sale.edits then
        raise exception 'stale_review' using errcode = 'ALM03';
    end if;
    v_paid := (p_terms ->> 'paid_minor')::bigint;
    v_loading := coalesce((p_terms ->> 'loading_minor')::bigint, 0);
    if v_paid is null or v_paid < 0 then
        raise exception 'invalid_terms: customer, date or amount paid' using errcode = 'ALM05';
    end if;
    if v_loading < 0 then
        perform alm_private.invalid('loading');
    end if;
    if v_mode not in ('cash', 'online', 'credit') then
        perform alm_private.invalid('payment mode');
    end if;
    if jsonb_typeof(p_terms -> 'lines') is distinct from 'array'
        or coalesce(jsonb_typeof(p_terms -> 'crates'), 'array') <> 'array' then
        perform alm_private.invalid('lines');
    end if;
    v_old := array(select l from public.sale_lines l where l.sale_id = v_sale.id order by l.position);
    v_old_crates := coalesce(v_sale.crate_rows, case when v_sale.crate_row is not null
        then jsonb_build_array(v_sale.crate_row) end, '[]'::jsonb);
    v_ordinary := coalesce(array_length(v_old, 1), 0) - alm_private.crate_components(v_old_crates);
    v_position := v_ordinary;
    for e in select value from jsonb_array_elements(v_old_crates) loop
        v_starts := v_starts || v_position;
        v_position := v_position + jsonb_array_length(e -> 'components');
    end loop;
    for e in select value from jsonb_array_elements(p_terms -> 'lines') loop
        select * into p from public.products where id = (e ->> 'product_id')::bigint;
        v_quantity := (e ->> 'quantity')::integer;
        v_price := (e ->> 'unit_price_minor')::bigint;
        if not found or v_quantity is null or v_quantity <= 0 or v_price is null or v_price < 0
            or coalesce(jsonb_typeof(e -> 'piece'), 'boolean') <> 'boolean'
            or coalesce(jsonb_typeof(e -> 'typed'), 'boolean') <> 'boolean'
            or coalesce(jsonb_typeof(e -> 'keep'), 'number') <> 'number'
            or (v_price > 0 and v_quantity > 9223372036854775807 / v_price) then
            perform alm_private.invalid('line');
        end if;
        v_piece := coalesce((e ->> 'piece')::boolean, false);
        v_keep := (e ->> 'keep')::integer;
        if v_keep is not null then
            if v_keep < 0 or v_keep >= v_ordinary or v_keep = any(v_kept) then
                perform alm_private.invalid('line');
            end if;
            o := v_old[v_keep + 1];
            if o.product_id <> p.id or o.piece_unit <> v_piece then
                perform alm_private.invalid('line');
            end if;
            v_kept := v_kept || v_keep;
            v_pack := o.pack_size;
        else
            -- A typed rate saves as typed; an untouched one is still the current price.
            if not coalesce((e ->> 'typed')::boolean, false) then
                if v_piece and coalesce(p.mrp_minor, 0) = 0 then
                    perform alm_private.invalid('Enter a rate for the Piece line: this item has no MRP to sell a piece at.');
                end if;
                if v_price <> (case when v_piece then p.mrp_minor else p.sell_minor end) then
                    raise exception 'stale_review' using errcode = 'ALM03';
                end if;
            end if;
            v_pack := coalesce((select pack from public.checkout_terms where product_id = p.id), 1);
        end if;
        v_pieces := v_quantity::bigint * case when v_piece then 1 else v_pack end;
        v_lines := v_lines || jsonb_build_array(jsonb_build_object('keep', v_keep,
            'product', p.id, 'quantity', v_quantity, 'pieces', v_pieces, 'pack', v_pack,
            'price', v_price, 'piece', v_piece));
        v_loads := v_loads || jsonb_build_array(jsonb_build_array(v_pieces, v_pack));
        v_total := v_total + v_price * v_quantity;
    end loop;
    for e in select value from jsonb_array_elements(coalesce(p_terms -> 'crates', '[]'::jsonb)) loop
        if e ->> 'name' is null or (e ->> 'rate_minor')::bigint is null
            or (e ->> 'rate_minor')::bigint < 0
            or (e ->> 'quantity')::integer is null or (e ->> 'quantity')::integer <= 0
            or jsonb_typeof(e -> 'components') is distinct from 'array'
            or jsonb_array_length(e -> 'components') = 0
            or coalesce(jsonb_typeof(e -> 'keep'), 'number') <> 'number' then
            perform alm_private.invalid('crate row');
        end if;
        v_components := (select jsonb_agg(jsonb_build_array((x ->> 'product_id')::bigint,
                (x ->> 'quantity')::integer, (x ->> 'piece')::boolean) order by n)
            from jsonb_array_elements(e -> 'components') with ordinality t(x, n));
        v_keep := (e ->> 'keep')::integer;
        if v_keep is not null then
            if v_keep < 0 or v_keep >= jsonb_array_length(v_old_crates)
                or v_keep = any(v_kept_crates)
                or (select jsonb_agg(jsonb_build_array((x ->> 0)::bigint, (x ->> 1)::integer,
                        coalesce((x ->> 2)::boolean, false)) order by n)
                    from jsonb_array_elements(v_old_crates -> v_keep -> 'components')
                        with ordinality t(x, n)) is distinct from v_components then
                perform alm_private.invalid('crate row');
            end if;
            v_kept_crates := v_kept_crates || v_keep;
        end if;
        v_index := 0;
        for c in select value from jsonb_array_elements(e -> 'components') loop
            select * into p from public.products where id = (c ->> 'product_id')::bigint;
            if not found or (c ->> 'quantity')::integer is null
                or (c ->> 'quantity')::integer <= 0 or (c ->> 'piece')::boolean is null then
                perform alm_private.invalid('component terms');
            end if;
            if v_keep is not null then
                o := v_old[v_starts[v_keep + 1] + v_index + 1];
                v_pack := o.pack_size;
            else
                v_pack := coalesce((select pack from public.checkout_terms where product_id = p.id), 1);
            end if;
            v_pieces := (c ->> 'quantity')::bigint * (e ->> 'quantity')::bigint
                * case when (c ->> 'piece')::boolean then 1 else v_pack end;
            v_lines := v_lines || jsonb_build_array(jsonb_build_object('keep',
                case when v_keep is not null then v_starts[v_keep + 1] + v_index end,
                'product', p.id, 'quantity', v_pieces, 'pieces', v_pieces, 'pack', v_pack,
                'price', 0, 'piece', false));
            v_loads := v_loads || jsonb_build_array(jsonb_build_array(v_pieces, v_pack));
            v_packs := v_packs || to_jsonb(case when (c ->> 'piece')::boolean then v_pack else 1 end);
            v_index := v_index + 1;
        end loop;
        v_total := v_total + (e ->> 'rate_minor')::bigint * (e ->> 'quantity')::bigint;
        v_rows := v_rows || jsonb_build_array(jsonb_build_object(
            'quantity', (e ->> 'quantity')::integer, 'components', v_components,
            'name', e ->> 'name', 'rate', (e ->> 'rate_minor')::bigint));
    end loop;
    if jsonb_array_length(v_lines) = 0 then
        perform alm_private.invalid('lines');
    end if;
    v_total := v_total + alm_private.piece_loading(v_loading, v_loads);
    v_kept_positions := array(select (x ->> 'keep')::integer from jsonb_array_elements(v_lines) x
        where x ->> 'keep' is not null);
    perform 1 from public.products where id in (select l.product_id from unnest(v_old) l
        union select (x ->> 'product')::bigint from jsonb_array_elements(v_lines) x)
        order by id for update;
    v_rev := alm_private.bump();
    update public.sale_line_lots set position = position + 1000000 where sale_id = v_sale.id;
    delete from public.sale_lines where sale_id = v_sale.id;
    for v_index in 1 .. coalesce(array_length(v_old, 1), 0) loop
        o := v_old[v_index];
        continue when o.position = any(v_kept_positions);
        for v_held in select a.lot_id, a.piece_qty from public.sale_line_lots a
            where a.sale_id = v_sale.id and a.position = o.position + 1000000
        loop
            update public.product_lots set piece_qty = piece_qty + v_held.piece_qty
                where id = v_held.lot_id;
            update public.products set piece_qty = piece_qty + v_held.piece_qty
                where id = o.product_id;
        end loop;
        delete from public.sale_line_lots
            where sale_id = v_sale.id and position = o.position + 1000000;
        update public.products set rev = v_rev where id = o.product_id;
    end loop;
    v_position := 0;
    for d in select value from jsonb_array_elements(v_lines) loop
        if d ->> 'keep' is not null then
            o := v_old[(d ->> 'keep')::integer + 1];
            insert into public.sale_lines (sale_id, position, product_id, quantity,
                unit_price_minor, amount_minor, cost_minor, item, frozen, frozen_unit, piece_qty,
                pack_size, piece_billing, cost_basis_minor, cost_basis_pieces,
                cost_basis_numerator, cost_basis_denominator, piece_unit, pack_label, uom,
                mrp_minor)
            values (v_sale.id, v_position, o.product_id, (d ->> 'quantity')::integer,
                (d ->> 'price')::bigint, (d ->> 'price')::bigint * (d ->> 'quantity')::bigint,
                o.cost_minor, o.item, true, case when o.frozen then o.frozen_unit
                    when o.cost_minor is null then null
                    else div(2 * o.cost_minor::numeric + o.piece_qty, 2 * o.piece_qty)::bigint end,
                (d ->> 'pieces')::bigint, o.pack_size, true, o.cost_basis_minor,
                o.cost_basis_pieces, o.cost_basis_numerator, o.cost_basis_denominator,
                o.piece_unit, o.pack_label, o.uom, o.mrp_minor);
            update public.sale_line_lots set position = v_position
                where sale_id = v_sale.id and position = o.position + 1000000;
            if (d ->> 'pieces')::bigint < o.piece_qty then
                perform alm_private.release_pieces(v_sale.id, v_position, o.product_id,
                    o.piece_qty - (d ->> 'pieces')::bigint);
            end if;
        else
            insert into public.sale_lines (sale_id, position, product_id, quantity,
                unit_price_minor, amount_minor, item, piece_qty, pack_size, piece_billing,
                piece_unit, pack_label, uom, mrp_minor)
            select v_sale.id, v_position, id, (d ->> 'quantity')::integer, (d ->> 'price')::bigint,
                (d ->> 'price')::bigint * (d ->> 'quantity')::bigint, item, (d ->> 'pieces')::bigint,
                (d ->> 'pack')::integer, true, (d ->> 'piece')::boolean, pack_label, uom, mrp_minor
            from public.products where id = (d ->> 'product')::bigint;
        end if;
        v_position := v_position + 1;
    end loop;
    v_position := 0;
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
            -- A kept line keeps its frozen cost: its cost basis (else unit cost) per piece.
            v_line_cost := case when o.cost_basis_numerator is not null
                    and o.cost_basis_denominator is not null and o.cost_basis_pieces is not null
                then div(2 * o.cost_basis_numerator * (d ->> 'pieces')::bigint
                    + o.cost_basis_denominator * o.cost_basis_pieces,
                    2 * o.cost_basis_denominator * o.cost_basis_pieces)::bigint
                else (select frozen_unit from public.sale_lines
                    where sale_id = v_sale.id and position = v_position) * (d ->> 'pieces')::bigint
                end;
        else
            v_line_cost := alm_private.allocate_pieces(v_sale.id, v_position,
                (d ->> 'product')::bigint, (d ->> 'pieces')::bigint);
            update public.sale_lines set cost_basis_minor = v_line_cost,
                    cost_basis_pieces = piece_qty, frozen = true,
                    frozen_unit = case when v_line_cost is null then null
                        else div(2 * v_line_cost::numeric + piece_qty, 2 * piece_qty)::bigint end
                where sale_id = v_sale.id and position = v_position;
        end if;
        update public.sale_lines set cost_minor = v_line_cost
            where sale_id = v_sale.id and position = v_position;
        update public.products set rev = v_rev where id = (d ->> 'product')::bigint;
        if v_line_cost is null then
            v_known := false;
        else
            v_cost := v_cost + v_line_cost;
        end if;
        v_position := v_position + 1;
    end loop;
    update public.sales set customer_id = p_terms ->> 'customer_id',
            customer_name = p_terms ->> 'customer', sale_date = v_date, paid_minor = v_paid,
            payment_mode = v_mode, loading_minor = v_loading, total_minor = v_total,
            cost_minor = case when v_known then v_cost end, crate_rows = v_rows,
            crate_row = null, crate_packs = v_packs, rev = v_rev, epoch = alm_private.move()
        where id = v_sale.id;
    return alm_private.record(p_request_id, 'edit_sale', p_terms,
        jsonb_build_object('draft_id', v_sale.draft_id, 'invoice', v_sale.invoice_no,
            'quantity', alm_private.piece_packet_count(v_loads), 'total_minor', v_total));
end;
$$;

revoke all on function alm_private.edit_bill_body(text, jsonb) from public;

-- Terms with the bill's `revision` are a whole-bill edit; the line-only edit is as before.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_sale_api(text,jsonb)'::regprocedure);
    v_seam text := $seam$    if exists (select 1 from public.sales where draft_id = p_terms ->> 'draft_id'
            and crate_row is not null) then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: edit_sale_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if p_terms ? 'revision' then
        v_out := alm_private.edit_bill_body(p_request_id, p_terms);
    elsif exists (select 1 from public.sales where draft_id = p_terms ->> 'draft_id'
            and crate_row is not null) then$new$);
end;
$migration$;

-- The activity log's bill-cancel entry names the Reason, as the HTML's `logAct` does.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.on_sale_state()'::regprocedure);
    v_seam text := $seam$            new.total_minor, '');$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: on_sale_state does not match';
    end if;
    execute replace(v_source, v_seam, $new$            new.total_minor, coalesce(new.cancel_reason, ''));$new$);
end;
$migration$;

-- A bill sold through `sell_crate` carries its crate checkout only while it holds crate rows
-- alone: an edit may add item lines to it.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.crate_rows(jsonb)'::regprocedure);
    v_seam text := $seam$                where r.command = 'sell_crate' and r.terms ->> 'draft_id' = s.draft_id)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: crate_rows does not match';
    end if;
    execute replace(v_source, v_seam, v_seam || $new$
                and (select count(*) from public.sale_lines l where l.sale_id = s.id)
                    = alm_private.crate_components(
                        coalesce(s.crate_rows, jsonb_build_array(s.crate_row)))$new$);
end;
$migration$;

-- Each book sale cancelled with a Reason names it; every other sale is as before.
create function alm_private.sale_cancel_reasons(p_book jsonb)
returns jsonb
language sql
stable
set search_path = ''
as $$
    select jsonb_set(p_book, '{sales}', coalesce((select jsonb_agg(case
            when s.cancel_reason is null then e
            else e || jsonb_build_object('cancel_reason', s.cancel_reason) end order by t.ord)
        from jsonb_array_elements(p_book -> 'sales') with ordinality t(e, ord)
        join public.sales s on s.draft_id = e ->> 'draft'), '[]'::jsonb));
$$;

revoke all on function alm_private.sale_cancel_reasons(jsonb) from public;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_api(bigint)'::regprocedure);
    v_owner text := $seam$            alm_private.sale_line_terms(v_out #> '{rows,owner,book}'));$seam$;
    v_manager text := $seam$                alm_private.sale_line_terms(v_owner #> '{rows,owner,book}'),$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_owner, ''))) / length(v_owner) <> 1
        or (length(v_source) - length(replace(v_source, v_manager, ''))) / length(v_manager) <> 1 then
        raise exception 'any bill: pull_projection_api does not match';
    end if;
    v_source := replace(v_source, v_owner, $new$            alm_private.sale_cancel_reasons(
                alm_private.sale_line_terms(v_out #> '{rows,owner,book}')));$new$);
    execute replace(v_source, v_manager, $new$                alm_private.sale_cancel_reasons(
                    alm_private.sale_line_terms(v_owner #> '{rows,owner,book}')),$new$);
end;
$migration$;

-- The Owner's Sales rows: `cancel_reason` on a bill cancelled with one only.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_body(bigint)'::regprocedure);
    v_seam text := $seam$                    || case when payment_mode = 'credit' then '{"credit": true}'::jsonb
                        else '{}'::jsonb end
                    order by id desc)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'any bill: pull_projection_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$                    || case when payment_mode = 'credit' then '{"credit": true}'::jsonb
                        else '{}'::jsonb end
                    || case when cancel_reason is not null
                        then jsonb_build_object('cancel_reason', cancel_reason)
                        else '{}'::jsonb end
                    order by id desc)$new$);
end;
$migration$;
