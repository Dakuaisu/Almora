-- Taking a row off the manual Godown list (✕, L11080-11087), the Owner's alone. The same rule as
-- the core's `delete_manual_godown`: the row is found by its name in any letters, as
-- `save_godown` keeps it, and billing stock is neither read nor changed. A name without a row is
-- refused in words the app shows. As in the HTML, the activity log gets nothing. Every device
-- is told that the row is gone the way a renamed product's old row is, which an app of today
-- already reads; the row comes back when the name is saved again.
insert into alm_private.permissions (function_name, manager) values ('delete_godown', false);

-- {"item"}
create function alm_private.delete_godown_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_key text := lower(btrim(coalesce(p_terms ->> 'item', '')));
    v_rev bigint;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'delete_godown', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    -- The revision before the row, as `save_godown` takes them, so that the two never wait for
    -- each other; a refusal takes both back.
    v_rev := alm_private.bump();
    delete from public.godown_rows where key = v_key;
    if not found then
        perform alm_private.invalid('This item is not in the godown list any more.');
    end if;
    perform alm_private.removed(v_rev, 'godown', v_key);
    return alm_private.record(p_request_id, 'delete_godown', p_terms, '{"done": true}');
end;
$$;

create function public.delete_godown(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$ begin perform alm_private.require_permission('delete_godown'); perform alm_private.manager_limits('delete_godown', p_request_id, p_terms); return alm_private.delete_godown_api(p_request_id, p_terms); end; $$;

revoke all on function alm_private.delete_godown_api(text, jsonb) from public, anon, authenticated;
revoke all on function public.delete_godown(text, jsonb) from public, anon;
grant execute on function public.delete_godown(text, jsonb) to authenticated, service_role;
