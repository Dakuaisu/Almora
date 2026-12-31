-- The shop's details (OPEN-020): the Settings Business Profile form, saved by the Owner once for
-- every device. They stand in the shop's one row of settings beside the New Bill loading charge
-- and the default reorder level, which the form holds too. A save names the version it was made
-- from and is refused on any other; each of the two older commands, which save one field of the
-- form, makes a form opened before it outdated as well. The rules are the core's
-- `ShopDetails::save`: every text as typed, GSTIN and FSSAI trimmed. A pull carries them as
-- `rows.shop`, an object without lists, so all change formats send it whole and an earlier app
-- passes over it. A Manager is sent what is printed, without the proprietor's name.
alter table public.authority_state
    add column shop_version bigint not null default 0 check (shop_version >= 0),
    add column shop_details jsonb check (jsonb_typeof(shop_details) = 'object');

-- A device that is up to date asks for changes only past its own revision: this one brings it the
-- `shop` object.
update public.authority_state set revision = revision + 1 where id = 1;

insert into alm_private.permissions (function_name, manager) values ('save_shop_details', false);

-- {"version", "name", "tagline", "owner", "mobile", "address", "gstin", "fssai", "show_fssai",
--  "show_gstin", "loading_minor", "reorder_level"}
create function alm_private.save_shop_details_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_field record;
    v_value numeric;
    -- What the core's trim takes off.
    v_blank constant text := U&'\0009\000A\000B\000C\000D\0020\0085\00A0\1680\2000\2001\2002\2003\2004\2005\2006\2007\2008\2009\200A\2028\2029\202F\205F\3000';
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'save_shop_details', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    for v_field in
        select * from (values ('name', 'string'), ('tagline', 'string'), ('owner', 'string'),
            ('mobile', 'string'), ('address', 'string'), ('gstin', 'string'), ('fssai', 'string'),
            ('show_fssai', 'boolean'), ('show_gstin', 'boolean')) f(key, kind)
    loop
        if jsonb_typeof(p_terms -> v_field.key) is distinct from v_field.kind then
            perform alm_private.invalid('shop details, ' || v_field.key);
        end if;
    end loop;
    for v_field in
        select * from (values ('loading_minor', 'loading charge', 9223372036854775807::numeric),
            ('reorder_level', 'reorder level', 2147483647::numeric),
            ('version', 'version', 9223372036854775807::numeric)) f(key, name, high)
    loop
        v_value := case when jsonb_typeof(p_terms -> v_field.key) = 'number'
            then (p_terms ->> v_field.key)::numeric end;
        if v_value is null or v_value < 0 or v_value > v_field.high
            or v_value <> trunc(v_value) then
            perform alm_private.invalid(v_field.name);
        end if;
    end loop;
    if (select shop_version from public.authority_state where id = 1)
        <> (p_terms ->> 'version')::numeric then
        raise exception 'stale_review: shop details' using errcode = 'ALM03';
    end if;
    perform alm_private.bump();
    update public.authority_state set
            shop_version = shop_version + 1,
            shop_details = jsonb_build_object(
                'name', p_terms -> 'name',
                'tagline', p_terms -> 'tagline',
                'owner', p_terms -> 'owner',
                'mobile', p_terms -> 'mobile',
                'address', p_terms -> 'address',
                'gstin', btrim(p_terms ->> 'gstin', v_blank),
                'fssai', btrim(p_terms ->> 'fssai', v_blank),
                'show_fssai', p_terms -> 'show_fssai',
                'show_gstin', p_terms -> 'show_gstin'),
            bill_loading_minor = (p_terms ->> 'loading_minor')::numeric::bigint,
            reorder_default = (p_terms ->> 'reorder_level')::numeric::integer
        where id = 1;
    -- What was typed stays out of the log.
    perform alm_private.log('shop-details', 'Shop details saved', null, '');
    return alm_private.record(p_request_id, 'save_shop_details', p_terms, '{"done": true}');
end;
$$;

create function public.save_shop_details(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$ begin perform alm_private.require_permission('save_shop_details'); perform alm_private.manager_limits('save_shop_details', p_request_id, p_terms); return alm_private.save_shop_details_api(p_request_id, p_terms); end; $$;

-- The two older commands, as they were but for `shop_version`.
create or replace function alm_private.set_reorder_default_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_level integer;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'set_reorder_default', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if jsonb_typeof(p_terms -> 'level') is distinct from 'number'
        or (p_terms ->> 'level')::numeric < 0 or (p_terms ->> 'level')::numeric > 2147483647
        or (p_terms ->> 'level')::numeric <> trunc((p_terms ->> 'level')::numeric) then
        perform alm_private.invalid('reorder level');
    end if;
    v_level := (p_terms ->> 'level')::integer;
    perform alm_private.bump();
    update public.authority_state set reorder_default = v_level, shop_version = shop_version + 1
        where id = 1;
    return alm_private.record(p_request_id, 'set_reorder_default', p_terms, '{"done": true}');
end;
$$;

create or replace function alm_private.set_loading_default_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
begin
    v_done := alm_private.replay(p_request_id, 'set_loading_default', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if jsonb_typeof(p_terms -> 'rate_minor') is distinct from 'number'
        or (p_terms ->> 'rate_minor')::numeric < 0
        or (p_terms ->> 'rate_minor')::numeric <> trunc((p_terms ->> 'rate_minor')::numeric)
        or (p_terms ->> 'rate_minor')::numeric > 9223372036854775807 then
        perform alm_private.invalid('loading charge');
    end if;
    perform alm_private.bump();
    update public.authority_state set bill_loading_minor = (p_terms ->> 'rate_minor')::bigint,
            shop_version = shop_version + 1
        where id = 1;
    return alm_private.record(p_request_id, 'set_loading_default', p_terms, '{"done": true}');
end;
$$;

-- The `shop` object of p_role's rows: `saved` is false until an Owner has saved the details. The
-- version and the loading charge are for the Owner's form; a Manager's charge is beside its book.
create function alm_private.shop_rows(p_role text)
returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select jsonb_build_object('saved', a.shop_details is not null)
        || case when p_role = 'owner'
            then coalesce(a.shop_details, '{}'::jsonb)
                || jsonb_build_object('version', a.shop_version, 'loading', a.bill_loading_minor)
            else coalesce(a.shop_details - 'owner', '{}'::jsonb) end
    from public.authority_state a where a.id = 1;
$$;

alter function alm_private.pull_projection_api(bigint) rename to pull_projection_before_shop_details;

create function alm_private.pull_projection_api(p_checkpoint bigint)
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    v_out jsonb := alm_private.pull_projection_before_shop_details(p_checkpoint);
begin
    if jsonb_typeof(v_out -> 'rows') = 'object' then
        v_out := jsonb_set(v_out, '{rows,shop}', alm_private.shop_rows(v_out ->> 'role'));
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.save_shop_details_api(text, jsonb) from public, anon, authenticated;
revoke all on function public.save_shop_details(text, jsonb) from public, anon;
grant execute on function public.save_shop_details(text, jsonb) to authenticated, service_role;
revoke all on function alm_private.set_reorder_default_api(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.set_loading_default_api(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.shop_rows(text) from public, anon, authenticated;
revoke all on function alm_private.pull_projection_before_shop_details(bigint)
    from public, anon, authenticated;
revoke all on function alm_private.pull_projection_api(bigint) from public, anon, authenticated;
