-- A renamed product's Godown row, an automatic Opening Stock Cost and an unnamed crate, as the
-- HTML saves them. The same rules as the core's `rename_manual_godown`, `set_product_costs` and
-- `crate_name`:
--   * A product saved under a new name takes the Godown row of its old one along
--     (renameProductRefs L734-750), unless another product still has the old name. Where a row
--     of the new name exists already the two are one row: their cases are added, at most
--     999999999 as a row can be saved with, and both notes are kept.
--   * `costs.opening_minor` 0 is automatic (L1234, L7806): the opening stock on hand costs the
--     average, else the buy price. Null still leaves it, as every earlier device sends.
--   * A crate saved without a name is called 'Crate' (L10316), in the activity log too.

create function alm_private.rename_godown_row(p_old text, p_new text)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_row public.godown_rows%rowtype;
    v_rev bigint := alm_private.revision();
begin
    select * into v_row from public.godown_rows where key = lower(p_old) and item = p_old
        for update;
    if not found then
        return;
    end if;
    delete from public.godown_rows where key = v_row.key;
    if v_row.key <> lower(p_new) then
        perform alm_private.removed(v_rev, 'godown', v_row.key);
    end if;
    insert into public.godown_rows as kept (key, item, cases, note, rev)
        values (lower(p_new), p_new, v_row.cases, v_row.note, v_rev)
        on conflict (key) do update set item = excluded.item,
            cases = least(kept.cases::bigint + excluded.cases, 999999999)::integer,
            note = case when kept.note = excluded.note then kept.note
                else nullif(concat_ws(', ', kept.note, excluded.note), '') end,
            rev = excluded.rev;
end;
$$;

-- As in 20261229000000, with the old name read before the save and the two rules above.
create or replace function alm_private.save_product_api(p_request_id text, p_terms jsonb)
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
    v_opening bigint;
    v_old text;
    v_item text;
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
    v_id := (p_terms ->> 'id')::bigint;
    select item into v_old from public.products where id = v_id for update;
    v_out := alm_private.save_product_before_costs(p_request_id, p_terms);
    select item into v_item from public.products where id = v_id;
    if v_old <> v_item
        and not exists (select 1 from public.products where id <> v_id and item = v_old) then
        perform alm_private.rename_godown_row(v_old, v_item);
    end if;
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
        v_opening := (p_terms #>> '{costs,opening_minor}')::bigint;
        if v_opening is not null then
            if v_opening = 0 then
                select coalesce(v_average, buy_minor) into v_opening
                    from public.products where id = v_id;
            end if;
            update public.product_lots set unit_cost_minor = v_opening
                where product_id = v_id and received_on is null and piece_qty > 0;
        end if;
    end if;
    return v_out;
end;
$$;

create function alm_private.crate_name(p_name text)
returns text
language sql
immutable
set search_path = ''
as $$
    select coalesce(nullif(btrim(p_name), ''), 'Crate');
$$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.save_crate_body(text,jsonb)'::regprocedure);
    v_refusal text := $seam$    if btrim(coalesce(p_terms ->> 'name', '')) = ''
        or jsonb_array_length($seam$;
    v_name text := $seam$btrim(p_terms ->> 'name')$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_refusal, ''))) / length(v_refusal) <> 1
        or (length(v_source) - length(replace(v_source, v_name, ''))) / length(v_name) <> 2 then
        raise exception 'crate name: save_crate_body does not match';
    end if;
    execute replace(replace(v_source, v_refusal, $new$    if jsonb_array_length($new$),
        v_name, $new$alm_private.crate_name(p_terms ->> 'name')$new$);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.on_command()'::regprocedure);
    v_seam text := $seam$btrim(v_terms ->> 'name')$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'crate name: on_command does not match';
    end if;
    execute replace(v_source, v_seam, $new$alm_private.crate_name(v_terms ->> 'name')$new$);
end;
$migration$;

revoke all on function alm_private.rename_godown_row(text, text) from public, anon, authenticated;
revoke all on function alm_private.crate_name(text) from public, anon, authenticated;
revoke all on function alm_private.save_product_api(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.save_crate_body(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.on_command() from public, anon, authenticated;
