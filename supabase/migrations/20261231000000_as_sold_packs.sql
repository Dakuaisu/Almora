-- DEC-035: a sale keeps the pack it was made with. A first Pcs/Packet declaration
-- (`checkout_pack_sync`) converts the pieces bills hold into pieces of the new pack and rewrites
-- each line's pack_size with them; the pack a line was sold with now stays in `sold_pack` (null:
-- pack_size is still it). A Piece line converted before this works it out (pack_size *
-- quantity / piece_qty); a Packet line converted before this cannot be told apart. The book
-- reports each line's pack as sold, as the core's reviews hold it. Every edit counts a kept
-- line's pieces from what the bill holds now, scaled to its new quantity (`kept_pieces`), so an
-- unchanged line moves nothing and loading stays by the pack it was sold with; a line the edit
-- adds uses today's pack. Mirrors the core's `kept_pieces` and `set_checkout_product`.

alter table public.sale_lines add column sold_pack integer
    check (sold_pack is null or sold_pack > 0);

-- What a kept line holds (`p_held`), scaled from its posted quantity as pieces at its current
-- pack (`p_was`) to the edited one (`p_now`); `p_now` when they do not divide exactly.
create function alm_private.kept_pieces(p_held bigint, p_was bigint, p_now bigint)
returns bigint
language sql
immutable
set search_path = ''
as $$
    select case when p_held > 0 and p_was > 0 and mod(p_held * p_now, p_was) = 0
        then p_held * p_now / p_was else p_now end
$$;

revoke all on function alm_private.kept_pieces(bigint, bigint, bigint)
    from public, anon, authenticated;

-- A first declaration records the pack each converted line was sold with.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.checkout_pack_sync()'::regprocedure);
    v_seam text := $seam$        update public.sale_lines set piece_qty = piece_qty * new.pack, pack_size = new.pack,
            cost_basis_pieces = cost_basis_pieces * new.pack where product_id = new.product_id;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'as-sold packs: checkout_pack_sync does not match';
    end if;
    execute replace(v_source, v_seam, $new$        update public.sale_lines set sold_pack = pack_size
            where product_id = new.product_id and sold_pack is null and pack_size <> new.pack;
$new$ || v_seam);
end;
$migration$;

-- The whole-bill edit: a kept line's and a kept crate's pieces scale what the bill holds, a
-- kept crate keeps the packs it was sold with, and a kept line its `sold_pack`.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_bill_body(text,jsonb)'::regprocedure);
    v_line text := $seam$        v_pieces := v_quantity::bigint * case when v_piece then 1 else v_pack end;
$seam$;
    v_component text := $seam$            v_pieces := (c ->> 'quantity')::bigint * (e ->> 'quantity')::bigint
                * case when (c ->> 'piece')::boolean then 1 else v_pack end;
$seam$;
    v_crate_pack text := $seam$            v_packs := v_packs || to_jsonb(case when (c ->> 'piece')::boolean then v_pack else 1 end);$seam$;
    v_columns text := $seam$                cost_basis_numerator, cost_basis_denominator, piece_unit, pack_label, uom,
                mrp_minor)$seam$;
    v_values text := $seam$                o.piece_unit, o.pack_label, o.uom, o.mrp_minor);$seam$;
    v_seam text;
begin
    foreach v_seam in array array[v_line, v_component, v_crate_pack, v_columns, v_values] loop
        if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
            raise exception 'as-sold packs: edit_bill_body does not match';
        end if;
    end loop;
    v_source := replace(v_source, v_line, v_line || $new$        if v_keep is not null then
            v_pieces := alm_private.kept_pieces(o.piece_qty,
                o.quantity::bigint * case when v_piece then 1 else v_pack end, v_pieces);
        end if;
$new$);
    v_source := replace(v_source, v_component, v_component || $new$            if v_keep is not null then
                v_pieces := alm_private.kept_pieces(o.piece_qty, (c ->> 'quantity')::bigint
                    * (v_old_crates -> v_keep ->> 'quantity')::bigint
                    * case when (c ->> 'piece')::boolean then 1 else v_pack end, v_pieces);
            end if;
$new$);
    v_source := replace(v_source, v_crate_pack, $new$            v_packs := v_packs || coalesce(case when v_keep is not null
                    then v_sale.crate_packs -> (v_starts[v_keep + 1] + v_index - v_ordinary) end,
                to_jsonb(case when (c ->> 'piece')::boolean then v_pack else 1 end));$new$);
    v_source := replace(v_source, v_columns, $new$                cost_basis_numerator, cost_basis_denominator, piece_unit, pack_label, uom,
                mrp_minor, sold_pack)$new$);
    v_source := replace(v_source, v_values, $new$                o.piece_unit, o.pack_label, o.uom, o.mrp_minor, o.sold_pack);$new$);
    execute v_source;
end;
$migration$;

-- The line-only edit scales what each line holds too.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.edit_mixed_sale_body(text,jsonb)'::regprocedure);
    v_line text := $seam$        pieces := quantity::bigint * case when l.piece_unit then 1 else l.pack end;
$seam$;
    v_component text := $seam$            select sl.pack_size as pack into strict l from public.sale_lines sl
                where sl.sale_id = s.id and sl.position = jsonb_array_length(targets);
            pieces := (c ->> 1)::bigint * quantity * case when (c ->> 2)::boolean then 1 else l.pack end;
$seam$;
    v_seam text;
begin
    foreach v_seam in array array[v_line, v_component] loop
        if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
            raise exception 'as-sold packs: edit_mixed_sale_body does not match';
        end if;
    end loop;
    v_source := replace(v_source, v_line, v_line || $new$        pieces := alm_private.kept_pieces(l.pieces,
            l.quantity::bigint * case when l.piece_unit then 1 else l.pack end, pieces);
$new$);
    v_source := replace(v_source, v_component, $new$            select sl.pack_size as pack, sl.piece_qty as pieces into strict l
                from public.sale_lines sl
                where sl.sale_id = s.id and sl.position = jsonb_array_length(targets);
            pieces := (c ->> 1)::bigint * quantity * case when (c ->> 2)::boolean then 1 else l.pack end;
            pieces := alm_private.kept_pieces(l.pieces, (c ->> 1)::bigint * (r ->> 'quantity')::bigint
                * case when (c ->> 2)::boolean then 1 else l.pack end, pieces);
$new$);
    execute v_source;
end;
$migration$;

-- The book: a piece-billed crate's contents report the packs they were sold with (a crate
-- content's quantity is its pieces, so one converted before this works its pack out too).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.crate_rows(jsonb)'::regprocedure);
    v_seam text := $seam$                (select jsonb_agg(l.pack_size order by l.position) from public.sale_lines l$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'as-sold packs: crate_rows does not match';
    end if;
    execute replace(v_source, v_seam, $new$                (select jsonb_agg(coalesce(l.sold_pack, case when l.piece_qty > 0
                        and mod(l.pack_size::bigint * l.quantity, l.piece_qty) = 0
                    then (l.pack_size::bigint * l.quantity / l.piece_qty)::integer
                    else l.pack_size end) order by l.position) from public.sale_lines l$new$);
end;
$migration$;

-- The book: each line's pack as sold, whenever a line is sold by Piece or was converted.
create or replace function alm_private.sale_line_terms(p_book jsonb)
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
                'line_packs', case when coalesce(bool_or(l.piece_unit or l.sold_pack is not null)
                        filter (where l.position < n.ordinary), false)
                    then jsonb_agg(coalesce(l.sold_pack, case when l.piece_unit and l.piece_qty > 0
                            and mod(l.pack_size::bigint * l.quantity, l.piece_qty) = 0
                        then (l.pack_size::bigint * l.quantity / l.piece_qty)::integer
                        else l.pack_size end) order by l.position)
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
