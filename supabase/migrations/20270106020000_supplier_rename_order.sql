-- A renamed supplier's quotes go last in each product's list, as renameSupplierRefs moves them
-- (L759: the old key is deleted and the new one added last) and as the core does. bestSupplier
-- (L7935) names the first supplier at the lowest price, so on a tie this order decides who
-- Reorder and the Order Planner name. The seam is found exactly once, as earlier migrations do.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.add_supplier_api(text,jsonb)'::regprocedure);
    v_seam text := $seam$                where supplier_name = v_supplier.name;
        end if;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'supplier rename order: add_supplier_api does not match';
    end if;
    -- DEFAULT gives an identity column its sequence's next value.
    execute replace(v_source, v_seam, $new$                where supplier_name = v_supplier.name;
            update public.supplier_prices set seq = default where supplier_id = v_supplier.id;
        end if;$new$);
end;
$migration$;
