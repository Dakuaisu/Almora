-- DEC-039: Pack Size (text), Unit and MRP are stored with the product, and a New Bill line is
-- sold by Packet or by Piece at its unit's default rate (the sell rate for a Packet, the MRP for
-- a Piece) or at a rate typed on the line.
--
-- * products: `pack_label`, `uom` and `mrp_minor` (exact paise, never negative, null when not
--   set). A save naming `label` (`{"pack_size", "uom", "mrp_minor"}`) writes them; a save
--   without it, as older devices send, leaves them alone. The piece price of declared checkout
--   terms is the MRP (zero while none is set), no longer the sell rate divided by the pack.
-- * sale_lines: `piece_unit` (sold by Piece: the quantity counts pieces) and the pack text, unit
--   and MRP the line was sold with. Lines posted before this keep null and show none.
-- * post_sale: a line may carry `"piece": true` and `"typed": true`. A typed rate posts as it
--   is (never negative); an untouched rate must still be the current price (the MRP for a
--   Piece, which must be set). Stock, FIFO and loading stay exact in pieces (DEC-035).
-- * edit_sale keeps each line's unit; the owner book and both roles' pulls carry the unit, the
--   frozen packs, the line snapshots and the product details.
-- Each function body is patched at seams found exactly once, as earlier migrations do.

alter table public.products
    add column pack_label text not null default '',
    add column uom text not null default '',
    add column mrp_minor bigint check (mrp_minor >= 0);

alter table public.sale_lines
    add column piece_unit boolean not null default false,
    add column pack_label text,
    add column uom text,
    add column mrp_minor bigint check (mrp_minor >= 0);

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.save_product_api(text,jsonb)'::regprocedure);
    v_pack text := $seam$    if v_pack is not null then
        select * into v_product from public.products where id = v_id;$seam$;
    v_piece text := $seam$(v_product.sell_minor + v_pack / 2) / v_pack$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_pack, ''))) / length(v_pack) <> 1
        or (length(v_source) - length(replace(v_source, v_piece, ''))) / length(v_piece) <> 1 then
        raise exception 'product details: save_product_api does not match';
    end if;
    v_source := replace(v_source, v_piece, $new$coalesce(v_product.mrp_minor, 0)$new$);
    execute replace(v_source, v_pack, $new$    if p_terms ? 'label' and jsonb_typeof(p_terms -> 'label') <> 'null' then
        if jsonb_typeof(p_terms -> 'label') <> 'object'
            or jsonb_typeof(p_terms #> '{label,pack_size}') is distinct from 'string'
            or jsonb_typeof(p_terms #> '{label,uom}') is distinct from 'string'
            or coalesce(jsonb_typeof(p_terms #> '{label,mrp_minor}'), 'null') not in ('null', 'number')
            or (jsonb_typeof(p_terms #> '{label,mrp_minor}') = 'number'
                and (p_terms #>> '{label,mrp_minor}') !~ '^[0-9]{1,18}$') then
            perform alm_private.invalid('MRP must be an amount in rupees (0 or more), or blank.');
        end if;
        update public.products set pack_label = btrim(p_terms #>> '{label,pack_size}'),
                uom = btrim(p_terms #>> '{label,uom}'),
                mrp_minor = (p_terms #>> '{label,mrp_minor}')::bigint
            where id = v_id;
        update public.checkout_terms set piece_minor = coalesce(
                (select mrp_minor from public.products where id = v_id), 0)
            where product_id = v_id;
    end if;
$new$ || v_pack);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.post_piece_sale_body(text,jsonb,jsonb)'::regprocedure);
    v_declare text := $seam$    v_receipt jsonb;
begin
$seam$;
    v_line text := $seam$        if v_price <> v_product.sell_minor then
            raise exception 'stale_review' using errcode = 'ALM03';
        end if;
        v_pack := coalesce((select pack from public.checkout_terms where product_id = v_product.id), 1);
        v_pieces := v_quantity::bigint * v_pack;
        v_demands := v_demands || jsonb_build_array(jsonb_build_object('product_id', v_product.id,
            'quantity', v_quantity, 'pieces', v_pieces, 'pack', v_pack, 'price', v_price));$seam$;
    v_insert text := $seam$            piece_qty, pack_size, piece_billing)
        select v_sale, v_position, (v_line ->> 'product_id')::bigint, (v_line ->> 'quantity')::integer,
            (v_line ->> 'price')::bigint, (v_line ->> 'price')::bigint * (v_line ->> 'quantity')::bigint, item,
            (v_line ->> 'pieces')::bigint, (v_line ->> 'pack')::integer, true
        from public.products$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_declare, ''))) / length(v_declare) <> 1
        or (length(v_source) - length(replace(v_source, v_line, ''))) / length(v_line) <> 1
        or (length(v_source) - length(replace(v_source, v_insert, ''))) / length(v_insert) <> 1 then
        raise exception 'loose pieces: post_piece_sale_body does not match';
    end if;
    v_source := replace(v_source, v_declare, $new$    v_receipt jsonb;
    v_piece boolean;
begin
$new$);
    v_source := replace(v_source, v_line, $new$        if coalesce(jsonb_typeof(v_line -> 'piece'), 'boolean') <> 'boolean'
            or coalesce(jsonb_typeof(v_line -> 'typed'), 'boolean') <> 'boolean' or v_price < 0
            or (v_price > 0 and v_quantity > 9223372036854775807 / v_price) then
            raise exception 'invalid_terms: line' using errcode = 'ALM05';
        end if;
        v_piece := coalesce((v_line ->> 'piece')::boolean, false);
        -- A typed rate posts as typed; an untouched one is still the current price.
        if not coalesce((v_line ->> 'typed')::boolean, false) then
            if v_piece and coalesce(v_product.mrp_minor, 0) = 0 then
                perform alm_private.invalid('Enter a rate for the Piece line: this item has no MRP to sell a piece at.');
            end if;
            if v_price <> (case when v_piece then v_product.mrp_minor else v_product.sell_minor end) then
                raise exception 'stale_review' using errcode = 'ALM03';
            end if;
        end if;
        v_pack := coalesce((select pack from public.checkout_terms where product_id = v_product.id), 1);
        v_pieces := v_quantity::bigint * case when v_piece then 1 else v_pack end;
        v_demands := v_demands || jsonb_build_array(jsonb_build_object('product_id', v_product.id,
            'quantity', v_quantity, 'pieces', v_pieces, 'pack', v_pack, 'price', v_price,
            'piece', v_piece));$new$);
    execute replace(v_source, v_insert, $new$            piece_qty, pack_size, piece_billing, piece_unit, pack_label, uom, mrp_minor)
        select v_sale, v_position, (v_line ->> 'product_id')::bigint, (v_line ->> 'quantity')::integer,
            (v_line ->> 'price')::bigint, (v_line ->> 'price')::bigint * (v_line ->> 'quantity')::bigint, item,
            (v_line ->> 'pieces')::bigint, (v_line ->> 'pack')::integer, true,
            coalesce((v_line ->> 'piece')::boolean, false), pack_label, uom, mrp_minor
        from public.products$new$);
end;
$migration$;

-- An edited Piece line keeps counting pieces.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.edit_mixed_sale_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$        pieces := quantity::bigint * l.pack;
$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'loose pieces: edit_mixed_sale_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$        pieces := quantity::bigint * case when l.piece_unit then 1 else l.pack end;
$new$);
end;
$migration$;

-- The owner book's product details carry Pack Size, Unit and MRP.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.owner_book_before_pieces()'::regprocedure);
    v_seam text := $seam$                    'hsn', p.hsn),$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'product details: owner_book_before_pieces does not match';
    end if;
    execute replace(v_source, v_seam, $new$                    'hsn', p.hsn, 'pack_size', p.pack_label, 'uom', p.uom,
                    'mrp', p.mrp_minor),$new$);
end;
$migration$;

-- Each book sale's ordinary lines with their unit, the packs frozen when any is a Piece line,
-- and every line's snapshot of the pack text, unit and MRP it was sold with.
create function alm_private.sale_line_terms(p_book jsonb)
returns jsonb
language sql
stable
set search_path = ''
as $$
    select jsonb_set(p_book, '{sales}', coalesce((select jsonb_agg(e || (
            select jsonb_build_object(
                'lines', coalesce(jsonb_agg(case when l.piece_unit
                        then jsonb_build_array(l.product_id, l.quantity, true)
                        else jsonb_build_array(l.product_id, l.quantity) end
                    order by l.position) filter (where l.position < n.ordinary), '[]'::jsonb),
                'line_packs', case when coalesce(bool_or(l.piece_unit)
                        filter (where l.position < n.ordinary), false)
                    then jsonb_agg(l.pack_size order by l.position)
                        filter (where l.position < n.ordinary) end,
                'items', coalesce(jsonb_agg(case when l.pack_label is null
                        then jsonb_build_array(l.product_id, l.item)
                        else jsonb_build_array(l.product_id, l.item, l.pack_label, l.uom,
                            l.mrp_minor) end
                    order by l.position), '[]'::jsonb))
            from public.sale_lines l where l.sale_id = s.id) order by t.ord)
        from jsonb_array_elements(p_book -> 'sales') with ordinality t(e, ord)
        join public.sales s on s.draft_id = e ->> 'draft'
        cross join lateral (select jsonb_array_length(e -> 'lines') as ordinary) n), '[]'::jsonb));
$$;

revoke all on function alm_private.sale_line_terms(jsonb) from public;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_body(bigint)'::regprocedure);
    v_catalog text := $seam$'id', id, 'name', item, 'rate', coalesce(provisional_minor, sell_minor)) order by id)$seam$;
    v_products text := $seam$                    'brand', brand, 'sell', sell_minor, 'reorder_level', reorder_level)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_catalog, ''))) / length(v_catalog) <> 1
        or (length(v_source) - length(replace(v_source, v_products, ''))) / length(v_products) <> 1 then
        raise exception 'product details: pull_projection_body does not match';
    end if;
    v_source := replace(v_source, v_catalog, $new$'id', id, 'name', item, 'rate', coalesce(provisional_minor, sell_minor),
            'pack_size', pack_label, 'uom', uom, 'mrp', mrp_minor, 'pack', pack_size) order by id)$new$);
    execute replace(v_source, v_products, $new$                    'brand', brand, 'sell', sell_minor, 'reorder_level', reorder_level,
                    'pack_size', pack_label, 'uom', uom, 'mrp', mrp_minor)$new$);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_api(bigint)'::regprocedure);
    v_owner text := $seam$        v_out := alm_private.crate_rows(v_out);
$seam$;
    v_manager text := $seam$            'book', alm_private.manager_book(v_owner #> '{rows,owner,book}',$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_owner, ''))) / length(v_owner) <> 1
        or (length(v_source) - length(replace(v_source, v_manager, ''))) / length(v_manager) <> 1 then
        raise exception 'loose pieces: pull_projection_api does not match';
    end if;
    v_source := replace(v_source, v_owner, v_owner || $new$        v_out := jsonb_set(v_out, '{rows,owner,book}',
            alm_private.sale_line_terms(v_out #> '{rows,owner,book}'));
$new$);
    execute replace(v_source, v_manager, $new$            'book', alm_private.manager_book(
                alm_private.sale_line_terms(v_owner #> '{rows,owner,book}'),$new$);
end;
$migration$;
