-- Every command takes the checkpoint row (authority_state, which `bump` advances) right after
-- its request lock and before anything else, so all commands lock in one order. A customer edit
-- or delete and a bill or payment for that customer, or a cancel and a bill of the same product,
-- no longer take the same rows in opposite orders (deadlock detected, 40P01), and each command
-- reads what the one before it committed: a bill is never saved for a customer deleted while
-- it waited, nor under a name changed meanwhile. `replay` serves every command but two:
-- `post_sale_api` takes its own request lock, and `allocate_gst_bill_number_api` takes the GST
-- number lock that `import_gst_bill` takes after its request. Pulls take no such lock.
-- The bodies are patched at seams found exactly once, as earlier migrations do.

do $migration$
declare
    v_lock text := $seam$    perform alm_private.xact_lock(1, 'sale_request:' || p_request_id);$seam$;
    v_function text;
    v_source text;
begin
    foreach v_function in array array['alm_private.replay(text,text,jsonb)',
            'alm_private.post_sale_api(text,jsonb)'] loop
        v_source := pg_catalog.pg_get_functiondef(v_function::regprocedure);
        if (length(v_source) - length(replace(v_source, v_lock, ''))) / length(v_lock) <> 1 then
            raise exception 'checkpoint first: % does not match', v_function;
        end if;
        execute replace(v_source, v_lock, v_lock || $new$
    perform 1 from public.authority_state where id = 1 for update;$new$);
    end loop;
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.allocate_gst_bill_number_api(text)'::regprocedure);
    v_seam text := $seam$    perform pg_advisory_xact_lock(hashtextextended('gst_bill_numbers', 0));$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'checkpoint first: allocate_gst_bill_number_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$    perform 1 from public.authority_state where id = 1 for update;
$new$ || v_seam);
end;
$migration$;
