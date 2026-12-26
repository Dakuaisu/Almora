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

revoke all on function alm_private.save_product_before_costs(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.save_product_api(text, jsonb) from public, anon, authenticated;
