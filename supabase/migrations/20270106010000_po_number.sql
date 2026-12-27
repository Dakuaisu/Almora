-- The activity log's order numbers (poNoStr L6248): "PO-" and the order's id + 1, padded to three
-- digits but never cut, so PO-1000 is not logged as "PO-100", another order's number. The
-- receipt line ('grn') takes it; the delete line ('po-delete') will too.
create function alm_private.po_number(p_id bigint)
returns text
language sql
immutable
set search_path = ''
as $$
    select 'PO-' || lpad((p_id + 1)::text, greatest(3, length((p_id + 1)::text)), '0');
$$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.on_command()'::regprocedure);
    v_seam text := $seam$'PO-' || lpad(((v_terms ->> 'po')::bigint + 1)::text, 3, '0') || ' '$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'po number: on_command does not match';
    end if;
    execute replace(v_source, v_seam,
        $new$alm_private.po_number((v_terms ->> 'po')::bigint) || ' '$new$);
end;
$migration$;

revoke all on function alm_private.po_number(bigint) from public, anon, authenticated;
