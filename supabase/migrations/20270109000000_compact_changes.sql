-- Changes that carry only the rows that went and came. A caller of public.pull_changes that names
-- p_format 2 gets, for every list, the number of its rows and a checksum of their names instead of
-- the names themselves, so an answer no longer grows with the shop's bills. Every array is a list,
-- at any depth, so purchase orders, crate templates and legacy records are followed row by row.
-- The Sales list and the bills' costs are not sent: a device computes them from the book. A caller
-- that names no format gets the answer of alm_private.pull_changes_api, which is not changed.

-- Every array of p_rows reached through objects alone: (path, rows).
create function alm_private.deep_row_lists(p_rows jsonb)
returns table (path text, items jsonb)
language sql
immutable
set search_path = ''
as $$
    with recursive node (path, value) as (
        select e.key, e.value from pg_catalog.jsonb_each(p_rows) e
        union all
        select n.path || '.' || e.key, e.value
        from node n
            cross join lateral pg_catalog.jsonb_each(
                case when pg_catalog.jsonb_typeof(n.value) = 'object' then n.value
                    else '{}'::jsonb end) e
    )
    select n.path, n.value from node n where pg_catalog.jsonb_typeof(n.value) = 'array';
$$;

-- p_rows without the arrays deep_row_lists finds in it.
create function alm_private.without_row_lists(p_rows jsonb)
returns jsonb
language plpgsql
immutable
set search_path = ''
as $$
begin
    return (
        select coalesce(pg_catalog.jsonb_object_agg(e.key,
            case when pg_catalog.jsonb_typeof(e.value) = 'object'
                then alm_private.without_row_lists(e.value) else e.value end), '{}'::jsonb)
        from pg_catalog.jsonb_each(p_rows) e
        where pg_catalog.jsonb_typeof(e.value) <> 'array'
    );
end;
$$;

-- Changes since p_checkpoint as list edits, or all rows. It keeps its own history (the role with
-- '/2'), because its lists and the names of repeated rows are not those of pull_changes_api.
create function alm_private.pull_list_edits(
    p_checkpoint bigint, p_role text default null, p_as_of_ms bigint default null)
returns json
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_role text := alm_private.app_role();
    v_key text;
    v_bills text;
    v_as_of_ms bigint := (extract(epoch from pg_catalog.now()) * 1000)::bigint;
    v_rev bigint;
    v_day date;
    v_block integer := coalesce(
        nullif(pg_catalog.current_setting('alm.sale_build_block', true), '')::integer, 500);
    v_marks bigint[];
    v_built jsonb;
    v_rest jsonb;
    v_rows jsonb;
    v_log alm_private.projection_log%rowtype;
    v_lists_text text;
    v_bills_text text;
    v_book_text text;
    v_role_text text;
    v_hashes_text text;
begin
    if v_role not in ('owner', 'manager') then
        raise exception 'denied' using errcode = 'ALM06';
    end if;
    if p_checkpoint is not null and (p_role is null or p_role = v_role)
        and (v_role = 'owner'
            or (v_role = 'manager'
                and p_as_of_ms is not null
                and p_as_of_ms >= 0
                and p_as_of_ms <= 8640000000000000
                and (pg_catalog.to_timestamp(p_as_of_ms::double precision / 1000.0)
                    at time zone 'Asia/Kolkata')::date = alm_private.shop_today()))
        and exists (select 1 from public.authority_state where id = 1 and revision = p_checkpoint)
    then
        return pg_catalog.json_build_object(
            'role', v_role, 'checkpoint', p_checkpoint, 'as_of_ms', v_as_of_ms,
            'full', false, 'rows', null, 'removed', '[]'::json);
    end if;
    if v_block < 1 then
        v_block := 500;
    end if;
    -- The same lock as pull_changes_api: both build the kept bills and clear their marks.
    perform alm_private.xact_lock(3, 'pull');
    perform alm_private.check_sale_fingerprint();
    while (select count(*) from (select distinct sale_id from alm_private.sale_marks
            limit v_block + 1) t) > v_block loop
        exit when alm_private.build_kept_sale_block(v_block) = 0;
    end loop;
    select r.mark_ids, r.built, r.rest into v_marks, v_built, v_rest
    from alm_private.pull_read() r;
    if pg_catalog.jsonb_array_length(v_built) > 0 then
        perform alm_private.keep_sale_rows(v_built);
    end if;
    if pg_catalog.cardinality(v_marks) > 0 then
        delete from alm_private.sale_marks where id = any(v_marks);
    end if;
    v_role := v_rest ->> 'role';
    v_rev := (v_rest ->> 'checkpoint')::bigint;
    v_key := v_role || '/2';
    v_bills := v_role || '.book.sales';
    v_rows := ((v_rest -> 'rows') - 'sales') #- '{owner,sale_costs}';
    if v_role = 'manager' then
        v_day := alm_private.shop_today();
        -- As in pull_changes_api: a checkpoint alone does not identify the day a Manager cached.
        if exists (select 1 from alm_private.projection_log where role = v_key
            and (shop_day is null or shop_day < v_day) and synced <= v_rev) then
            delete from alm_private.projection_rows where role = v_key;
            delete from alm_private.projection_log where role = v_key;
        end if;
    end if;
    create temp table if not exists projection_now (
        path text not null, ord bigint not null, hash text not null, body jsonb
    ) on commit drop;
    truncate pg_temp.projection_now;
    -- A row that repeats in its list is numbered, so that each name stands for one row.
    insert into pg_temp.projection_now (path, ord, hash, body)
        select x.path, x.ord,
            case when x.nth = 1 then x.hash else x.hash || '.' || x.nth::text end, x.body
        from (
            select h.path, h.ord, h.hash, h.body,
                row_number() over (partition by h.path, h.hash order by h.ord) as nth
            from (
                select r.path, e.ord, alm_private.row_hash(e.value) as hash, e.value as body
                from alm_private.deep_row_lists(v_rows) r
                    cross join lateral pg_catalog.jsonb_array_elements(r.items)
                        with ordinality e(value, ord)
                where r.path <> v_bills
            ) h
        ) x;
    insert into pg_temp.projection_now (path, ord, hash, body)
        select v_bills, row_number() over (order by k.sale_id),
            case when v_role = 'owner' then k.book_hash else k.manager_hash end, null
        from alm_private.kept_sale_rows k;
    create index if not exists projection_now_key on pg_temp.projection_now (path, hash);
    analyze pg_temp.projection_now;
    -- No list hashes are kept: every list below states its checksum.
    perform alm_private.sync_projection(v_key, v_rev, '{}'::jsonb);
    if v_role = 'manager' then
        update alm_private.projection_log set shop_day = v_day where role = v_key and synced = v_rev
            and (shop_day is null or shop_day < v_day);
    end if;
    select * into v_log from alm_private.projection_log where role = v_key;
    if p_checkpoint is not null and (p_role is null or p_role = v_role)
        and p_checkpoint <> v_rev
        and (v_role <> 'manager' or v_log.shop_day = v_day)
        and v_log.synced = v_rev
        and p_checkpoint >= v_log.floor
        and p_checkpoint <= v_log.synced
    then
        -- 'gone' also names rows first seen after the checkpoint: a row the caller holds may have
        -- gone, come back and gone again.
        select '{' || coalesce(pg_catalog.string_agg(
                pg_catalog.to_json(l.path)::text
                || ':{"n":' || coalesce(n.amount, 0)::text
                || ',"sum":"' || pg_catalog.left(pg_catalog.encode(pg_catalog.sha256(
                    pg_catalog.convert_to(coalesce(n.names, ''), 'UTF8')), 'hex'), 16) || '"'
                || coalesce(',"gone":[' || g.names || ']', '')
                || coalesce(',"put":[' || p.entries || ']', '')
                || '}', ','), '') || '}'
            into v_lists_text
        from alm_private.deep_row_lists(v_rows) l
        left join (
            select w.path, count(*) as amount,
                pg_catalog.string_agg(w.hash, ',' order by w.ord) as names
            from pg_temp.projection_now w
            group by w.path
        ) n on n.path = l.path
        left join (
            select r.path,
                pg_catalog.string_agg(pg_catalog.to_json(r.hash)::text, ',' order by r.hash)
                    as names
            from alm_private.projection_rows r
            where r.role = v_key and r.gone_at > p_checkpoint
            group by r.path
        ) g on g.path = l.path
        left join (
            select w.path, pg_catalog.string_agg(
                '[' || (w.ord - 1)::text || ',' || pg_catalog.to_json(w.hash)::text || ','
                || case
                    when w.body is not null then w.body::text
                    when v_role = 'owner' then (
                        select k.book_row::text from alm_private.kept_sale_rows k
                        where k.book_hash = w.hash limit 1)
                    else (
                        select (k.book_row - 'cost' - 'line_units' - 'allocations' - 'shorts')::text
                        from alm_private.kept_sale_rows k
                        where k.manager_hash = w.hash limit 1)
                end || ']', ',' order by w.ord) as entries
            from pg_temp.projection_now w
            where not exists (
                select 1 from alm_private.projection_rows r
                where r.role = v_key and r.path = w.path and r.hash = w.hash
                    and r.gone_at is null and r.first_seen <= p_checkpoint
            )
            group by w.path
        ) p on p.path = l.path;
        return (
            '{"role":' || pg_catalog.to_json(v_role)::text
            || ',"checkpoint":' || v_rev::text
            || ',"as_of_ms":' || v_as_of_ms::text
            || ',"full":false,"rows":null,"delta":{"format":2,"base":' || p_checkpoint::text
            || ',"rest":' || alm_private.without_row_lists(v_rows)::text
            || ',"lists":' || v_lists_text
            || '}}'
        )::json;
    end if;
    select '[' || coalesce(pg_catalog.string_agg(
            case when v_role = 'owner' then k.book_row
                else k.book_row - 'cost' - 'line_units' - 'allocations' - 'shorts' end::text, ','
            order by k.sale_id), '') || ']'
        into v_bills_text
    from alm_private.kept_sale_rows k;
    v_book_text := alm_private.json_object_with(
        v_rows #> array[v_role, 'book'], array['sales'], array[v_bills_text]);
    v_role_text := alm_private.json_object_with(
        v_rows -> v_role, array['book'], array[v_book_text]);
    select '{' || coalesce(pg_catalog.string_agg(
        pg_catalog.to_json(h.path)::text || ':[' || h.names || ']', ','), '') || '}'
        into v_hashes_text
    from (
        select w.path,
            pg_catalog.string_agg(pg_catalog.to_json(w.hash)::text, ',' order by w.ord) as names
        from pg_temp.projection_now w
        group by w.path
    ) h;
    return (
        '{"role":' || pg_catalog.to_json(v_role)::text
        || ',"checkpoint":' || v_rev::text
        || ',"as_of_ms":' || v_as_of_ms::text
        || ',"full":true,"format":2'
        || ',"rows":' || alm_private.json_object_with(v_rows, array[v_role], array[v_role_text])
        || ',"removed":' || coalesce((v_rest -> 'removed')::text, '[]')
        || ',"row_hashes":' || v_hashes_text
        || '}'
    )::json;
end;
$$;

-- One function with a default, not a second one beside it: PostgREST picks a function by the
-- names in the request, and a request without p_format must fit exactly one.
drop function public.pull_changes(bigint, text, bigint);

-- A caller that knows a later format than this server gets the latest one here, which the answer
-- names. The settings are those of the function this replaces.
create function public.pull_changes(
    p_checkpoint bigint, p_role text default null, p_as_of_ms bigint default null,
    p_format integer default null)
returns json
language plpgsql
security definer
set search_path = ''
set statement_timeout = '120s'
set lock_timeout = '60s'
set work_mem = '32MB'
as $$
begin
    perform alm_private.require_permission('pull_changes');
    if p_format >= 2 then
        return alm_private.pull_list_edits(p_checkpoint, p_role, p_as_of_ms);
    end if;
    return alm_private.pull_changes_api(p_checkpoint, p_role, p_as_of_ms);
end;
$$;

revoke all on function public.pull_changes(bigint, text, bigint, integer) from public, anon;
grant execute on function public.pull_changes(bigint, text, bigint, integer)
    to authenticated, service_role;

revoke all on function alm_private.deep_row_lists(jsonb) from public, anon, authenticated;
revoke all on function alm_private.without_row_lists(jsonb) from public, anon, authenticated;
revoke all on function alm_private.pull_list_edits(bigint, text, bigint)
    from public, anon, authenticated;
