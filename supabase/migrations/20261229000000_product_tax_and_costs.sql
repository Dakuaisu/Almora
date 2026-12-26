-- Products: GST %, Cess % and HSN / SAC (blank = auto), Avg Cost and Opening Stock Cost, as the
-- HTML's editProduct saves them (L7657-7684, L7805-7814). Owner only (DEC-034: costs). The same
-- rules as the core's `save_product_entry` and `set_product_costs`:
--   * `tax` {gst_rate, cess, hsn}: the overrides the products row already holds (basis points,
--     null for automatic; HSN trimmed, blank for automatic). HSN is free text, as in the HTML
--     (OPEN-012: not validated or redesigned).
--   * `costs` {avg_minor, opening_minor}: Avg Cost is the running average a receipt blends from
--     (`applyReceiptCost`); blank or 0 keeps none, so the buy price stands in (`avgCostOf`), and
--     a later receipt starts it again at the end of the book's list. Opening Stock Cost sets the
--     cost per packet of the opening stock still on hand (the lots with no receipt date);
--     blank leaves it. Bills keep the cost they were sold at.
-- A save without these keys, as every earlier device sends, changes neither.
--
-- A bill keeps the cost it was sold at: each piece a line takes from a lot now records its cost
-- (`sale_line_lots.cost_minor`) when the pieces are taken or their number changes, as the core's
-- allocation records do (a first Pcs/Packet declaration converts the pieces and keeps their
-- cost), and the book and the line-only edits read it from there rather than
-- from the lot, whose opening cost can now change. Rows from before are costed at their lot's
-- cost, which could not change until now.

alter table public.sale_line_lots add column cost_minor bigint;

update public.sale_line_lots a set cost_minor = case when l.unit_cost_minor is not null then
        div(2 * a.piece_qty::numeric * l.unit_cost_minor + l.pack_size, 2 * l.pack_size)::bigint end
    from public.product_lots l where l.id = a.lot_id;

create function alm_private.sale_line_lot_cost()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    -- A first Pcs/Packet declaration (`checkout_pack_sync`) converts the pieces with their
    -- pack: the same goods at the cost they were sold at, whatever the lot costs now.
    if tg_op = 'UPDATE' and new.pack_size is distinct from old.pack_size then
        new.cost_minor := old.cost_minor;
        return new;
    end if;
    select case when l.unit_cost_minor is not null then
            div(2 * new.piece_qty::numeric * l.unit_cost_minor + l.pack_size,
                2 * l.pack_size)::bigint end
        into new.cost_minor
        from public.product_lots l where l.id = new.lot_id;
    return new;
end;
$$;

create trigger sale_line_lot_cost
    before insert or update of piece_qty on public.sale_line_lots
    for each row execute function alm_private.sale_line_lot_cost();

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.crate_rows(jsonb)'::regprocedure);
    v_seam text := $seam$                case when l.unit_cost_minor is not null then
                    div(2 * a.piece_qty::numeric * l.unit_cost_minor + l.pack_size,
                        2 * l.pack_size)::bigint end,$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'product costs: crate_rows does not match';
    end if;
    execute replace(v_source, v_seam, $new$                a.cost_minor,$new$);
end;
$migration$;

do $migration$
declare
    v_body text;
    v_source text;
    v_known text := $seam$            select case when coalesce(bool_and(l.unit_cost_minor is not null), true)
                    then coalesce(sum(a.quantity * l.unit_cost_minor), 0)$seam$;
begin
    foreach v_body in array array['edit_sale_body', 'edit_crate_sale_body',
        'edit_mixed_sale_packets_body'] loop
        v_source := pg_catalog.pg_get_functiondef(
            ('alm_private.' || v_body || '(text,jsonb)')::regprocedure);
        if (length(v_source) - length(replace(v_source, v_known, ''))) / length(v_known) <> 1 then
            raise exception 'product costs: % does not match', v_body;
        end if;
        execute replace(v_source, v_known, $new$            select case when coalesce(bool_and(a.cost_minor is not null), true)
                    then coalesce(sum(a.cost_minor), 0)$new$);
    end loop;
end;
$migration$;

alter function alm_private.save_product_api(text, jsonb) rename to save_product_before_costs;

create function alm_private.save_product_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_out jsonb;
    v_id bigint;
    v_rate text;
    v_average bigint;
begin
    perform alm_private.require_owner();
    v_out := alm_private.replay(p_request_id, 'save_product', p_terms);
    if v_out is not null then return v_out; end if;
    if p_terms ? 'tax' then
        foreach v_rate in array array['gst_rate', 'cess'] loop
            if coalesce(jsonb_typeof(p_terms #> array['tax', v_rate]), 'null') not in ('null', 'number')
                or (jsonb_typeof(p_terms #> array['tax', v_rate]) = 'number'
                    and (p_terms #>> array['tax', v_rate]) !~ '^[0-9]{1,9}$') then
                perform alm_private.invalid('GST % and Cess % must be percentages (0 or more), or blank.');
            end if;
        end loop;
        if coalesce(jsonb_typeof(p_terms #> '{tax,hsn}'), 'null') not in ('null', 'string') then
            perform alm_private.invalid('HSN');
        end if;
    end if;
    if p_terms ? 'costs' then
        foreach v_rate in array array['avg_minor', 'opening_minor'] loop
            if coalesce(jsonb_typeof(p_terms #> array['costs', v_rate]), 'null') not in ('null', 'number')
                or (jsonb_typeof(p_terms #> array['costs', v_rate]) = 'number'
                    and (p_terms #>> array['costs', v_rate]) !~ '^[0-9]{1,18}$') then
                perform alm_private.invalid('Costs must be amounts in rupees (0 or more), or blank.');
            end if;
        end loop;
    end if;
    v_out := alm_private.save_product_before_costs(p_request_id, p_terms);
    v_id := (p_terms ->> 'id')::bigint;
    if p_terms ? 'tax' then
        update public.products set gst_rate = (p_terms #>> '{tax,gst_rate}')::integer,
                cess = (p_terms #>> '{tax,cess}')::integer,
                hsn = nullif(btrim(p_terms #>> '{tax,hsn}'), '')
            where id = v_id;
    end if;
    if p_terms ? 'costs' then
        v_average := nullif((p_terms #>> '{costs,avg_minor}')::bigint, 0);
        update public.products set purchase_avg_minor = v_average,
                purchase_cost_seq = case when v_average is null then null
                    else coalesce(purchase_cost_seq, nextval('alm_private.purchase_cost_seq')) end
            where id = v_id;
        if p_terms #>> '{costs,opening_minor}' is not null then
            update public.product_lots set unit_cost_minor = (p_terms #>> '{costs,opening_minor}')::bigint
                where product_id = v_id and received_on is null and piece_qty > 0;
        end if;
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.sale_line_lot_cost() from public, anon, authenticated;
revoke all on function alm_private.save_product_before_costs(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.save_product_api(text, jsonb) from public, anon, authenticated;
