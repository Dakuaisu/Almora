-- Kept finished bill rows and text-assembled pulls: pull_changes keeps each bill's finished
-- Owner book row, Sales row (without the customer's balance), cost entry and content hashes in
-- alm_private, marks bills on change or source fingerprint change, builds them in blocks, and
-- returns text-assembled json (with work_mem = '32MB' and Manager p_as_of_ms unchanged pulls).
-- activity_rows keeps the last 200 entries; public.pull_projection stays the reference.

-- No foreign key to public.sales: writing kept rows must not take FOR KEY SHARE locks on
-- public.sales, which would conflict with FOR UPDATE in edit_bill_body and set_sale_cancelled_body.
create table alm_private.kept_sale_rows (
    sale_id bigint primary key,
    customer_id text,
    cancelled boolean not null,
    due bigint not null,
    book_row jsonb not null,
    book_hash text not null,
    manager_hash text not null,
    sale_row jsonb not null,
    balance bigint not null,
    sale_hash text not null,
    sale_cost jsonb,
    cost_hash text
);
create index kept_sale_rows_book_hash_idx on alm_private.kept_sale_rows (book_hash);
create index kept_sale_rows_manager_hash_idx on alm_private.kept_sale_rows (manager_hash);
create index kept_sale_rows_sale_hash_idx on alm_private.kept_sale_rows (sale_hash);
create index kept_sale_rows_cost_hash_idx on alm_private.kept_sale_rows (cost_hash)
    where cost_hash is not null;

-- Append-only for commands: no unique constraint on sale_id, so commands never wait for a pull
-- or conflict with each other when marking bills.
create table alm_private.sale_marks (
    id bigint generated always as identity primary key,
    sale_id bigint not null
);
create index sale_marks_sale_idx on alm_private.sale_marks (sale_id);

-- Holds a fingerprint of every function source in alm_private. When it differs from the stored
-- one, the pull marks every bill before building: this triggers the first build after this
-- migration and guarantees a later migration that changes any layer never leaves old rows behind.
create table alm_private.kept_sale_state (
    id boolean primary key default true check (id),
    fingerprint text
);
insert into alm_private.kept_sale_state (id, fingerprint) values (true, null);

-- Lets crate_rows find sell_crate requests by draft without scanning command_requests.
create index command_requests_sell_crate_draft_idx
    on public.command_requests ((terms ->> 'draft_id'))
    where command = 'sell_crate';

revoke all on table alm_private.kept_sale_rows, alm_private.sale_marks,
    alm_private.kept_sale_state from public, anon, authenticated;
revoke all on sequence alm_private.sale_marks_id_seq from public, anon, authenticated;

-- Deleting a bill removes its kept row and any marks (including those added just before when its
-- lines, lots and shorts were deleted). No shop command deletes from public.sales.
create function alm_private.mark_sale_row()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if tg_op = 'DELETE' then
        delete from alm_private.kept_sale_rows where sale_id = old.id;
        delete from alm_private.sale_marks where sale_id = old.id;
        return old;
    end if;
    insert into alm_private.sale_marks (sale_id) values (new.id);
    return new;
end;
$$;

create function alm_private.mark_sale_part()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if tg_op = 'DELETE' then
        insert into alm_private.sale_marks (sale_id) values (old.sale_id);
        return old;
    end if;
    insert into alm_private.sale_marks (sale_id) values (new.sale_id);
    if tg_op = 'UPDATE' and old.sale_id <> new.sale_id then
        insert into alm_private.sale_marks (sale_id) values (old.sale_id);
    end if;
    return new;
end;
$$;

-- Test fixtures truncate all of public; clear kept rows and marks with public.sales.
create function alm_private.on_sales_truncate()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    truncate alm_private.kept_sale_rows, alm_private.sale_marks;
    return null;
end;
$$;

-- If a child table is truncated alone, mark every remaining bill. When truncated together with
-- public.sales, public.sales is already empty before AFTER TRUNCATE fires, so nothing is added.
create function alm_private.on_sale_part_truncate()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    insert into alm_private.sale_marks (sale_id) select id from public.sales;
    return null;
end;
$$;

create trigger kept_sale_mark after insert or update or delete on public.sales
    for each row execute function alm_private.mark_sale_row();
create trigger kept_sale_mark after insert or update or delete on public.sale_lines
    for each row execute function alm_private.mark_sale_part();
create trigger kept_sale_mark after insert or update or delete on public.sale_line_lots
    for each row execute function alm_private.mark_sale_part();
create trigger kept_sale_mark after insert or update or delete on public.sale_line_shorts
    for each row execute function alm_private.mark_sale_part();

create trigger kept_sale_truncate after truncate on public.sales
    for each statement execute function alm_private.on_sales_truncate();
create trigger kept_sale_truncate after truncate on public.sale_lines
    for each statement execute function alm_private.on_sale_part_truncate();
create trigger kept_sale_truncate after truncate on public.sale_line_lots
    for each statement execute function alm_private.on_sale_part_truncate();
create trigger kept_sale_truncate after truncate on public.sale_line_shorts
    for each statement execute function alm_private.on_sale_part_truncate();

-- Both the app and the HTML show only the last 200 activity entries; the table keeps everything.
create or replace function alm_private.activity_rows(p_out jsonb)
returns jsonb
language sql
stable
set search_path = ''
as $$
    select pg_catalog.jsonb_set(p_out, '{rows,owner,book,activity}', coalesce((
        select pg_catalog.jsonb_agg(
            pg_catalog.jsonb_build_object('at_ms', at_ms, 'device', device, 'account', account,
                'kind', kind, 'subject', subject, 'amount', amount_minor, 'detail', detail)
            order by id)
        from (select * from public.activity order by id desc limit 200) a), '[]'::jsonb));
$$;

create function alm_private.row_hash(p_row jsonb)
returns text
language sql
immutable
set search_path = ''
as $$
    select pg_catalog.left(pg_catalog.md5(p_row::text), 16);
$$;

-- Serialises a small jsonb object with selected keys' values replaced by prebuilt JSON texts.
-- Avoids string markers so arbitrary customer, item or note text passes through safely.
-- Uses array_position instead of a join so long list texts never spill to temporary files.
create function alm_private.json_object_with(p_object jsonb, p_keys text[], p_texts text[])
returns text
language sql
immutable
set search_path = ''
as $$
    select '{' || coalesce(pg_catalog.string_agg(
        pg_catalog.to_json(e.key)::text || ':'
            || coalesce(p_texts[pg_catalog.array_position(p_keys, e.key)], e.value::text),
        ','), '') || '}'
    from pg_catalog.jsonb_each(p_object) e;
$$;

-- Fingerprint over every function source in alm_private in fixed order.
-- Orders by proname and proargtypes::text rather than regprocedure::text to avoid catalog cost.
create function alm_private.chain_fingerprint()
returns text
language sql
stable
set search_path = ''
as $$
    select pg_catalog.md5(coalesce(pg_catalog.string_agg(
        pg_catalog.md5(coalesce(p.prosrc, '')), ''
        order by p.proname, p.proargtypes::text), ''))
    from pg_catalog.pg_proc p
    where p.pronamespace = 'alm_private'::regnamespace;
$$;

-- Marks every bill whenever any function in alm_private changes. Caller holds the pull lock.
create function alm_private.check_sale_fingerprint()
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_fp text := alm_private.chain_fingerprint();
    v_old text;
begin
    select fingerprint into v_old from alm_private.kept_sale_state where id;
    if v_old is distinct from v_fp then
        insert into alm_private.sale_marks (sale_id) select id from public.sales;
        insert into alm_private.kept_sale_state (id, fingerprint) values (true, v_fp)
            on conflict (id) do update set fingerprint = excluded.fingerprint;
    end if;
end;
$$;

-- Restricts the bill chain to alm.sale_ids when set. Unset or empty string means every bill, so
-- public.pull_projection is unchanged. '{}' returns no rows without scanning public.sales.
create function alm_private.scoped_sales()
returns setof public.sales
language plpgsql
stable
set search_path = ''
as $$
declare
    v_ids bigint[] := nullif(pg_catalog.current_setting('alm.sale_ids', true), '')::bigint[];
begin
    if v_ids is null then
        return query select * from public.sales;
    elsif pg_catalog.cardinality(v_ids) = 0 then
        return;
    else
        return query select s.* from public.sales s where s.id = any(v_ids);
    end if;
end;
$$;

-- Restrict the four places where the bill chain starts from public.sales. Every layer after
-- those walks only the rows they produce. Ledger sums in owner_book_before_pieces stay on
-- public.sales so totals always cover every bill.
do $migration$
declare
    v_patch record;
    v_source text;
begin
    for v_patch in select * from (values
        ('owner_book_before_pieces()',
            $seam$                order by s.id)
            from public.sales s), '[]'),$seam$,
            $new$                order by s.id)
            from alm_private.scoped_sales() s), '[]'),$new$),
        ('pull_projection_body(bigint)',
            $seam$                    order by id desc)
                from public.sales s where rev > v_since), '[]'),$seam$,
            $new$                    order by id desc)
                from alm_private.scoped_sales() s where rev > v_since), '[]'),$new$),
        ('pull_projection_body(bigint)',
            $seam$                        s.cost_minor) order by s.id desc)
                    from public.sales s where not s.cancelled and s.rev > v_since), '[]')));$seam$,
            $new$                        s.cost_minor) order by s.id desc)
                    from alm_private.scoped_sales() s where not s.cancelled and s.rev > v_since), '[]')));$new$),
        ('crate_rows_before_pieces(jsonb)',
            $seam$        from public.sales s
        where s.crate_row is not null or s.crate_rows is not null$seam$,
            $new$        from alm_private.scoped_sales() s
        where s.crate_row is not null or s.crate_rows is not null$new$)
    ) as t(signature, seam, replacement) loop
        v_source := pg_catalog.pg_get_functiondef(
            ('alm_private.' || v_patch.signature)::regprocedure);
        if (length(v_source) - length(replace(v_source, v_patch.seam, '')))
            / length(v_patch.seam) <> 1 then
            raise exception 'kept sale rows: % does not match seam', v_patch.signature;
        end if;
        execute replace(v_source, v_patch.seam, v_patch.replacement);
    end loop;
end;
$migration$;

-- Builds finished Owner book rows, Sales rows (without the customer's balance), sale-cost
-- entries (NULL when cancelled) and current bill metadata for p_ids, for either role.
create function alm_private.build_sale_rows(p_ids bigint[])
returns table (
    sale_id bigint,
    customer_id text,
    cancelled boolean,
    due bigint,
    book_row jsonb,
    sale_row jsonb,
    sale_cost jsonb
)
language plpgsql
stable
set search_path = ''
as $$
declare
    v_prev text := coalesce(pg_catalog.current_setting('alm.sale_ids', true), '');
    v_out jsonb;
    v_book jsonb;
begin
    perform pg_catalog.set_config('alm.sale_ids', coalesce(p_ids, '{}'::bigint[])::text, true);
    v_out := pg_catalog.jsonb_build_object('rows', pg_catalog.jsonb_build_object(
        'sales', coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
                'draft_id', s.draft_id, 'invoice', s.invoice_no, 'date', s.sale_date,
                'customer', s.customer_name,
                'items', (select coalesce(pg_catalog.jsonb_agg(l.item order by l.position), '[]'::jsonb)
                    from public.sale_lines l where l.sale_id = s.id),
                'lines', (select count(*) from public.sale_lines l where l.sale_id = s.id),
                'packets', (select coalesce(sum(l.quantity), 0) from public.sale_lines l
                    where l.sale_id = s.id),
                'total', s.total_minor, 'paid', s.paid_minor,
                'online', s.payment_mode = 'online', 'cancelled', s.cancelled)
                || case when s.payment_mode = 'credit' then '{"credit": true}'::jsonb
                    else '{}'::jsonb end
                || case when s.cancel_reason is not null
                    then pg_catalog.jsonb_build_object('cancel_reason', s.cancel_reason)
                    else '{}'::jsonb end
                order by s.id desc)
            from alm_private.scoped_sales() s), '[]'::jsonb),
        'owner', pg_catalog.jsonb_build_object(
            'sale_costs', coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_array(
                    s.draft_id,
                    (select sum(l.amount_minor) from public.sale_lines l where l.sale_id = s.id),
                    s.cost_minor) order by s.id desc)
                from alm_private.scoped_sales() s where not s.cancelled), '[]'::jsonb),
            'book', alm_private.owner_book())));
    v_out := alm_private.crate_rows(v_out);
    v_book := alm_private.shortage_rows(alm_private.sale_cancel_reasons(
        alm_private.sale_line_terms(v_out #> '{rows,owner,book}')));
    perform pg_catalog.set_config('alm.sale_ids', v_prev, true);
    return query
        with book_rows as (
            select s.id as sid, s.customer_id as cid, s.cancelled as is_cancelled,
                s.total_minor - s.paid_minor as amount_due, e as row_val
            from pg_catalog.jsonb_array_elements(v_book -> 'sales') e
            join public.sales s on s.draft_id = e ->> 'draft'
        ), sale_rows as (
            select s.id as sid, e as row_val
            from pg_catalog.jsonb_array_elements(v_out #> '{rows,sales}') e
            join public.sales s on s.draft_id = e ->> 'draft_id'
        ), cost_rows as (
            select s.id as sid, e as row_val
            from pg_catalog.jsonb_array_elements(v_out #> '{rows,owner,sale_costs}') e
            join public.sales s on s.draft_id = e ->> 0
        )
        select b.sid, b.cid, b.is_cancelled, b.amount_due, b.row_val, r.row_val, c.row_val
        from book_rows b
        join sale_rows r on r.sid = b.sid
        left join cost_rows c on c.sid = b.sid
        order by b.sid;
end;
$$;

-- Reads up to p_limit distinct marked bills and builds them in one statement snapshot.
create function alm_private.read_mark_block(p_limit integer)
returns table (mark_ids bigint[], built jsonb, picked integer)
language plpgsql
stable
set search_path = ''
as $$
declare
    v_batch bigint[];
    v_marks bigint[];
    v_built jsonb;
begin
    select coalesce(pg_catalog.array_agg(t.sale_id order by t.sale_id), '{}'::bigint[])
        into v_batch
    from (
        select distinct m.sale_id from alm_private.sale_marks m order by 1 limit p_limit
    ) t;
    if pg_catalog.cardinality(v_batch) = 0 then
        return query select '{}'::bigint[], '[]'::jsonb, 0;
        return;
    end if;
    v_marks := coalesce((select pg_catalog.array_agg(m.id) from alm_private.sale_marks m
        where m.sale_id = any(v_batch)), '{}'::bigint[]);
    v_built := coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
            'sale_id', r.sale_id, 'customer_id', r.customer_id, 'cancelled', r.cancelled,
            'due', r.due, 'book_row', r.book_row, 'sale_row', r.sale_row,
            'sale_cost', r.sale_cost) order by r.sale_id)
        from alm_private.build_sale_rows(v_batch) r), '[]'::jsonb);
    return query select v_marks, v_built, pg_catalog.cardinality(v_batch);
end;
$$;

-- Writes built bill rows with balance 0; the Owner pull refreshes balances right after.
create function alm_private.keep_sale_rows(p_built jsonb)
returns integer
language plpgsql
set search_path = ''
as $$
declare
    v_count integer;
begin
    if coalesce(pg_catalog.jsonb_array_length(p_built), 0) = 0 then
        return 0;
    end if;
    insert into alm_private.kept_sale_rows (
        sale_id, customer_id, cancelled, due,
        book_row, book_hash, manager_hash,
        sale_row, balance, sale_hash,
        sale_cost, cost_hash)
    select
        (e ->> 'sale_id')::bigint,
        e ->> 'customer_id',
        (e ->> 'cancelled')::boolean,
        (e ->> 'due')::bigint,
        e -> 'book_row',
        alm_private.row_hash(e -> 'book_row'),
        alm_private.row_hash(
            (e -> 'book_row') - 'cost' - 'line_units' - 'allocations' - 'shorts'),
        e -> 'sale_row',
        0,
        alm_private.row_hash((e -> 'sale_row') || '{"balance": 0}'::jsonb),
        case when pg_catalog.jsonb_typeof(e -> 'sale_cost') = 'null' then null
            else e -> 'sale_cost' end,
        case when pg_catalog.jsonb_typeof(e -> 'sale_cost') = 'null' then null
            else alm_private.row_hash(e -> 'sale_cost') end
    from pg_catalog.jsonb_array_elements(p_built) e
    on conflict (sale_id) do update set
        customer_id = excluded.customer_id,
        cancelled = excluded.cancelled,
        due = excluded.due,
        book_row = excluded.book_row,
        book_hash = excluded.book_hash,
        manager_hash = excluded.manager_hash,
        sale_row = excluded.sale_row,
        balance = excluded.balance,
        sale_hash = excluded.sale_hash,
        sale_cost = excluded.sale_cost,
        cost_hash = excluded.cost_hash;
    get diagnostics v_count = row_count;
    return v_count;
end;
$$;

-- Builds and stores one block of marked bills under the pull lock, returning how many live bills
-- were written (0 when no marked live bills remain). May be called directly after an import.
create function alm_private.build_kept_sale_block(p_limit integer default 500)
returns integer
language plpgsql
set search_path = ''
as $$
declare
    v_limit integer := case when p_limit is null or p_limit < 1 then 500 else p_limit end;
    v_marks bigint[];
    v_built jsonb;
    v_picked integer;
    v_count integer;
begin
    perform alm_private.xact_lock(3, 'pull');
    perform alm_private.check_sale_fingerprint();
    loop
        select r.mark_ids, r.built, r.picked into v_marks, v_built, v_picked
        from alm_private.read_mark_block(v_limit) r;
        if v_picked = 0 then
            return 0;
        end if;
        v_count := alm_private.keep_sale_rows(v_built);
        if pg_catalog.cardinality(v_marks) > 0 then
            delete from alm_private.sale_marks where id = any(v_marks);
        end if;
        if v_count > 0 then
            return v_count;
        end if;
    end loop;
end;
$$;

-- In READ COMMITTED every statement of a volatile function takes its own snapshot, while STABLE
-- functions called inside one statement share that statement's. pull_read is STABLE, so reading
-- sale_marks, building touched bills, reading bill metadata (customer_id, cancelled, due), and
-- calling pull_projection_api(null) (which reads the revision and customers) all see one
-- snapshot. Afterwards pull_changes_api keeps those built rows and deletes only the exact
-- mark_ids seen here, so a bill committed during a pull stays marked for the next pull and the
-- checkpoint returned is never newer than any row it carries.
create function alm_private.pull_read()
returns table (mark_ids bigint[], built jsonb, rest jsonb)
language plpgsql
stable
set search_path = ''
as $$
declare
    v_role text := alm_private.app_role();
    v_prev text := coalesce(pg_catalog.current_setting('alm.sale_ids', true), '');
    v_marks bigint[];
    v_todo bigint[];
    v_built jsonb := '[]'::jsonb;
    v_out jsonb;
begin
    if v_role not in ('owner', 'manager') then
        raise exception 'denied' using errcode = 'ALM06';
    end if;
    v_marks := coalesce((select pg_catalog.array_agg(m.id) from alm_private.sale_marks m),
        '{}'::bigint[]);
    v_todo := coalesce((select pg_catalog.array_agg(distinct m.sale_id order by m.sale_id)
        from alm_private.sale_marks m where m.id = any(v_marks)), '{}'::bigint[]);
    if v_role = 'owner' then
        perform pg_catalog.set_config('alm.sale_ids', v_todo::text, true);
        v_out := alm_private.pull_projection_api(null);
        perform pg_catalog.set_config('alm.sale_ids', v_prev, true);
        if pg_catalog.cardinality(v_todo) > 0 then
            v_built := coalesce((
                with book_rows as (
                    select s.id as sid, s.customer_id as cid, s.cancelled as is_cancelled,
                        s.total_minor - s.paid_minor as amount_due, e as row_val
                    from pg_catalog.jsonb_array_elements(v_out #> '{rows,owner,book,sales}') e
                    join public.sales s on s.draft_id = e ->> 'draft'
                ), sale_rows as (
                    select s.id as sid, e - 'balance' as row_val
                    from pg_catalog.jsonb_array_elements(v_out #> '{rows,sales}') e
                    join public.sales s on s.draft_id = e ->> 'draft_id'
                ), cost_rows as (
                    select s.id as sid, e as row_val
                    from pg_catalog.jsonb_array_elements(v_out #> '{rows,owner,sale_costs}') e
                    join public.sales s on s.draft_id = e ->> 0
                )
                select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
                    'sale_id', b.sid, 'customer_id', b.cid, 'cancelled', b.is_cancelled,
                    'due', b.amount_due, 'book_row', b.row_val,
                    'sale_row', r.row_val, 'sale_cost', c.row_val) order by b.sid)
                from book_rows b
                join sale_rows r on r.sid = b.sid
                left join cost_rows c on c.sid = b.sid
            ), '[]'::jsonb);
        end if;
    else
        if pg_catalog.cardinality(v_todo) > 0 then
            v_built := coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
                    'sale_id', r.sale_id, 'customer_id', r.customer_id,
                    'cancelled', r.cancelled, 'due', r.due, 'book_row', r.book_row,
                    'sale_row', r.sale_row, 'sale_cost', r.sale_cost) order by r.sale_id)
                from alm_private.build_sale_rows(v_todo) r), '[]'::jsonb);
        end if;
        perform pg_catalog.set_config('alm.sale_ids', '{}', true);
        v_out := alm_private.pull_projection_api(null);
        perform pg_catalog.set_config('alm.sale_ids', v_prev, true);
    end if;
    return query select v_marks, v_built, v_out;
end;
$$;

-- Records p_role's row hashes (in pg_temp.projection_now) at p_rev. Skips live rows already in
-- projection_rows so a pull with a few changes does not send every row through ON CONFLICT.
create or replace function alm_private.sync_projection(p_role text, p_rev bigint, p_rows jsonb)
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_log alm_private.projection_log%rowtype;
    v_floor bigint;
begin
    select * into v_log from alm_private.projection_log where role = p_role for update;
    if not found then
        insert into alm_private.projection_log (role, floor) values (p_role, p_rev)
            returning * into v_log;
    end if;
    if v_log.synced >= p_rev then
        return;
    end if;
    insert into alm_private.projection_lists as l (role, path, list_hash, changed_at)
        select p_role, r.path, pg_catalog.md5(coalesce(x.hashes, '')), p_rev
        from alm_private.row_lists(p_rows) r
        left join (
            select n.path, pg_catalog.string_agg(n.hash, ',' order by n.ord) as hashes
            from pg_temp.projection_now n
            group by n.path
        ) x on x.path = r.path
        on conflict (role, path) do update set list_hash = excluded.list_hash,
            changed_at = excluded.changed_at
        where l.list_hash <> excluded.list_hash;
    delete from alm_private.projection_lists l
        where l.role = p_role
            and not exists (select 1 from alm_private.row_lists(p_rows) r where r.path = l.path);
    update alm_private.projection_rows r set gone_at = p_rev
        where r.role = p_role and r.gone_at is null
            and not exists (select 1 from pg_temp.projection_now n
                where n.path = r.path and n.hash = r.hash);
    insert into alm_private.projection_rows as r (role, path, hash, first_seen)
        select distinct p_role, n.path, n.hash, p_rev
        from pg_temp.projection_now n
        where not exists (
            select 1 from alm_private.projection_rows e
            where e.role = p_role and e.path = n.path and e.hash = n.hash and e.gone_at is null
        )
        on conflict (role, path, hash) do update set first_seen = p_rev, gone_at = null
        where r.gone_at is not null;
    v_floor := greatest(v_log.floor, p_rev - v_log.keep);
    delete from alm_private.projection_rows r
        where r.role = p_role and r.gone_at is not null and r.gone_at < v_floor;
    update alm_private.projection_log set floor = v_floor, synced = p_rev where role = p_role;
end;
$$;

drop function alm_private.projection_delta(text, bigint, jsonb);
drop function public.pull_changes(bigint, text);
drop function alm_private.pull_changes_api(bigint, text);

-- Returns the answer as json assembled from text, never as one large jsonb.
-- p_as_of_ms lets a Manager holding today's rows at the current checkpoint receive "nothing new".
-- Both as_of_ms and shop_today() use the transaction timestamp now().
create function alm_private.pull_changes_api(
    p_checkpoint bigint, p_role text default null, p_as_of_ms bigint default null)
returns json
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_role text := alm_private.app_role();
    v_as_of_ms bigint := (extract(epoch from pg_catalog.now()) * 1000)::bigint;
    v_rev bigint;
    v_day date;
    v_block integer := coalesce(
        nullif(pg_catalog.current_setting('alm.sale_build_block', true), '')::integer, 500);
    v_marks bigint[];
    v_built jsonb;
    v_rest jsonb;
    v_log alm_private.projection_log%rowtype;
    v_changed text[] := '{}';
    v_list record;
    v_slot text;
    v_top_keys text[] := '{}';
    v_top_vals text[] := '{}';
    v_role_keys text[] := '{}';
    v_role_vals text[] := '{}';
    v_book_keys text[] := '{}';
    v_book_vals text[] := '{}';
    v_book_text text;
    v_role_obj_text text;
    v_rows_text text;
    v_sales_text text;
    v_costs_text text;
    v_book_sales_text text;
    v_added_text text;
    v_removed_text text;
    v_row_hashes_text text;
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
    -- One pull lock serialises all pulls without blocking commands.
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
    -- Only the Owner pull carries rows.sales, so only it refreshes balances from rows.customers.
    -- Only bills whose balance actually changed are written again.
    if v_role = 'owner' then
        update alm_private.kept_sale_rows k
        set balance = b.now,
            sale_hash = alm_private.row_hash(
                k.sale_row || pg_catalog.jsonb_build_object('balance', b.now))
        from (
            select x.sale_id,
                case when x.cancelled then 0
                    when c.bal is null then x.due
                    else c.bal end as now
            from alm_private.kept_sale_rows x
            left join (
                select e ->> 'id' as id, (e ->> 'balance')::bigint as bal
                from pg_catalog.jsonb_array_elements(v_rest #> '{rows,customers}') e
            ) c on c.id = x.customer_id
        ) b
        where b.sale_id = k.sale_id and b.now <> k.balance;
    end if;
    v_role := v_rest ->> 'role';
    v_rev := (v_rest ->> 'checkpoint')::bigint;
    if v_role = 'manager' then
        v_day := alm_private.shop_today();
        -- A checkpoint alone does not identify the day a Manager cached. A day rollover
        -- starts a new history at this revision, and an equal checkpoint gets a full refresh.
        if exists (select 1 from alm_private.projection_log where role = v_role
            and (shop_day is null or shop_day < v_day) and synced <= v_rev) then
            delete from alm_private.projection_rows where role = v_role;
            delete from alm_private.projection_lists where role = v_role;
            delete from alm_private.projection_log where role = v_role;
        end if;
    end if;
    create temp table if not exists projection_now (
        path text not null, ord bigint not null, hash text not null, body jsonb
    ) on commit drop;
    truncate pg_temp.projection_now;
    insert into pg_temp.projection_now (path, ord, hash, body)
        select r.path, e.ord, alm_private.row_hash(e.value), e.value
        from alm_private.row_lists(v_rest -> 'rows') r
            cross join lateral pg_catalog.jsonb_array_elements(r.items) with ordinality e(value, ord)
        where r.path not in ('sales', 'owner.sale_costs', 'owner.book.sales', 'manager.book.sales');
    if v_role = 'owner' then
        insert into pg_temp.projection_now (path, ord, hash, body)
            select 'owner.book.sales', row_number() over (order by sale_id), book_hash, null
            from alm_private.kept_sale_rows;
        insert into pg_temp.projection_now (path, ord, hash, body)
            select 'sales', row_number() over (order by sale_id desc), sale_hash, null
            from alm_private.kept_sale_rows;
        insert into pg_temp.projection_now (path, ord, hash, body)
            select 'owner.sale_costs', row_number() over (order by sale_id desc), cost_hash, null
            from alm_private.kept_sale_rows
            where cost_hash is not null;
    else
        insert into pg_temp.projection_now (path, ord, hash, body)
            select 'manager.book.sales', row_number() over (order by sale_id), manager_hash, null
            from alm_private.kept_sale_rows;
    end if;
    create index if not exists projection_now_key on pg_temp.projection_now (path, hash);
    analyze pg_temp.projection_now;
    perform alm_private.sync_projection(v_role, v_rev, v_rest -> 'rows');
    if v_role = 'manager' then
        update alm_private.projection_log set shop_day = v_day where role = v_role and synced = v_rev
            and (shop_day is null or shop_day < v_day);
    end if;
    select * into v_log from alm_private.projection_log where role = v_role;
    if p_checkpoint is not null and (p_role is null or p_role = v_role)
        and p_checkpoint <> v_rev
        and (v_role <> 'manager' or v_log.shop_day = v_day)
        and v_log.synced = v_rev
        and p_checkpoint >= v_log.floor
        and p_checkpoint <= v_log.synced
    then
        for v_list in
            select r.path, l.changed_at
            from alm_private.row_lists(v_rest -> 'rows') r
            left join alm_private.projection_lists l on l.role = v_role and l.path = r.path
        loop
            if v_list.changed_at is not null and v_list.changed_at <= p_checkpoint then
                v_slot := '{"$same":true}';
            else
                v_changed := v_changed || v_list.path;
                v_slot := '{"$rows":[' || coalesce((
                    select pg_catalog.string_agg(pg_catalog.to_json(w.hash)::text, ','
                        order by w.ord)
                    from pg_temp.projection_now w
                    where w.path = v_list.path), '') || ']}';
            end if;
            if v_list.path like v_role || '.book.%' then
                v_book_keys := v_book_keys || substring(v_list.path from length(v_role || '.book.') + 1);
                v_book_vals := v_book_vals || v_slot;
            elsif v_list.path like v_role || '.%' then
                v_role_keys := v_role_keys || substring(v_list.path from length(v_role || '.') + 1);
                v_role_vals := v_role_vals || v_slot;
            else
                v_top_keys := v_top_keys || v_list.path;
                v_top_vals := v_top_vals || v_slot;
            end if;
        end loop;
        v_book_text := alm_private.json_object_with(
            v_rest #> array['rows', v_role, 'book'], v_book_keys, v_book_vals);
        v_role_obj_text := alm_private.json_object_with(
            v_rest #> array['rows', v_role],
            v_role_keys || 'book'::text, v_role_vals || v_book_text);
        v_rows_text := alm_private.json_object_with(
            v_rest -> 'rows',
            v_top_keys || v_role, v_top_vals || v_role_obj_text);
        select '{' || coalesce(pg_catalog.string_agg(
            pg_catalog.to_json(a.hash)::text || ':' || a.body_text, ','), '') || '}'
            into v_added_text
        from (
            select distinct on (f.hash) f.hash,
                case
                    when w.body is not null then w.body::text
                    when f.path = 'owner.book.sales' then b.book_row::text
                    when f.path = 'manager.book.sales' then
                        (mb.book_row - 'cost' - 'line_units' - 'allocations' - 'shorts')::text
                    when f.path = 'sales' then
                        (sr.sale_row || pg_catalog.jsonb_build_object('balance', sr.balance))::text
                    when f.path = 'owner.sale_costs' then sc.sale_cost::text
                end as body_text
            from alm_private.projection_rows f
            left join pg_temp.projection_now w
                on w.path = f.path and w.hash = f.hash and w.body is not null
            left join alm_private.kept_sale_rows b
                on f.path = 'owner.book.sales' and b.book_hash = f.hash
            left join alm_private.kept_sale_rows mb
                on f.path = 'manager.book.sales' and mb.manager_hash = f.hash
            left join alm_private.kept_sale_rows sr
                on f.path = 'sales' and sr.sale_hash = f.hash
            left join alm_private.kept_sale_rows sc
                on f.path = 'owner.sale_costs' and sc.cost_hash = f.hash
            where f.role = v_role and f.path = any(v_changed)
                and f.first_seen > p_checkpoint and f.gone_at is null
            order by f.hash
        ) a
        where a.body_text is not null;
        select '{' || coalesce(pg_catalog.string_agg(
            pg_catalog.to_json(g.path)::text || ':[' || g.hashes || ']', ','), '') || '}'
            into v_removed_text
        from (
            select r.path,
                pg_catalog.string_agg(pg_catalog.to_json(r.hash)::text, ',' order by r.hash)
                    as hashes
            from alm_private.projection_rows r
            where r.role = v_role and r.gone_at > p_checkpoint and r.first_seen <= p_checkpoint
            group by r.path
        ) g;
        return (
            '{"role":' || pg_catalog.to_json(v_role)::text
            || ',"checkpoint":' || v_rev::text
            || ',"as_of_ms":' || v_as_of_ms::text
            || ',"full":false,"rows":null,"delta":{"base":' || p_checkpoint::text
            || ',"rows":' || v_rows_text
            || ',"added":' || v_added_text
            || ',"removed":' || v_removed_text
            || '}}'
        )::json;
    end if;
    if v_role = 'owner' then
        select '[' || coalesce(pg_catalog.string_agg(
                (k.sale_row || pg_catalog.jsonb_build_object('balance', k.balance))::text, ','
                order by k.sale_id desc), '') || ']'
            into v_sales_text
        from alm_private.kept_sale_rows k;
        select '[' || coalesce(pg_catalog.string_agg(k.sale_cost::text, ','
                order by k.sale_id desc), '') || ']'
            into v_costs_text
        from alm_private.kept_sale_rows k
        where k.sale_cost is not null;
        select '[' || coalesce(pg_catalog.string_agg(k.book_row::text, ','
                order by k.sale_id), '') || ']'
            into v_book_sales_text
        from alm_private.kept_sale_rows k;
        v_book_text := alm_private.json_object_with(
            v_rest #> '{rows,owner,book}', array['sales'], array[v_book_sales_text]);
        v_role_obj_text := alm_private.json_object_with(
            v_rest #> '{rows,owner}',
            array['book', 'sale_costs'], array[v_book_text, v_costs_text]);
        v_rows_text := alm_private.json_object_with(
            v_rest -> 'rows',
            array['owner', 'sales'], array[v_role_obj_text, v_sales_text]);
    else
        select '[' || coalesce(pg_catalog.string_agg(
                (k.book_row - 'cost' - 'line_units' - 'allocations' - 'shorts')::text, ','
                order by k.sale_id), '') || ']'
            into v_book_sales_text
        from alm_private.kept_sale_rows k;
        v_book_text := alm_private.json_object_with(
            v_rest #> '{rows,manager,book}', array['sales'], array[v_book_sales_text]);
        v_role_obj_text := alm_private.json_object_with(
            v_rest #> '{rows,manager}', array['book'], array[v_book_text]);
        v_rows_text := alm_private.json_object_with(
            v_rest -> 'rows', array['manager'], array[v_role_obj_text]);
    end if;
    select '{' || coalesce(pg_catalog.string_agg(
        pg_catalog.to_json(h.path)::text || ':[' || h.hashes || ']', ','), '') || '}'
        into v_row_hashes_text
    from (
        select n.path,
            pg_catalog.string_agg(pg_catalog.to_json(n.hash)::text, ',' order by n.ord) as hashes
        from pg_temp.projection_now n
        group by n.path
    ) h;
    return (
        '{"role":' || pg_catalog.to_json(v_role)::text
        || ',"checkpoint":' || v_rev::text
        || ',"as_of_ms":' || v_as_of_ms::text
        || ',"full":true'
        || ',"rows":' || v_rows_text
        || ',"removed":' || coalesce((v_rest -> 'removed')::text, '[]')
        || ',"row_hashes":' || v_row_hashes_text
        || '}'
    )::json;
end;
$$;

-- A first build may exceed PostgREST's 8 s statement timeout and concurrent pulls wait on the
-- pull lock; set longer limits on public.pull_changes alone. Pulls run one at a time, so
-- work_mem = '32MB' is used once and keeps full answers out of temporary files.
create function public.pull_changes(
    p_checkpoint bigint, p_role text default null, p_as_of_ms bigint default null)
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
    return alm_private.pull_changes_api(p_checkpoint, p_role, p_as_of_ms);
end;
$$;

revoke all on function public.pull_changes(bigint, text, bigint) from public, anon;
grant execute on function public.pull_changes(bigint, text, bigint) to authenticated, service_role;

revoke all on function alm_private.mark_sale_row() from public, anon, authenticated;
revoke all on function alm_private.mark_sale_part() from public, anon, authenticated;
revoke all on function alm_private.on_sales_truncate() from public, anon, authenticated;
revoke all on function alm_private.on_sale_part_truncate() from public, anon, authenticated;
revoke all on function alm_private.activity_rows(jsonb) from public, anon, authenticated;
revoke all on function alm_private.row_hash(jsonb) from public, anon, authenticated;
revoke all on function alm_private.json_object_with(jsonb, text[], text[]) from public, anon, authenticated;
revoke all on function alm_private.chain_fingerprint() from public, anon, authenticated;
revoke all on function alm_private.check_sale_fingerprint() from public, anon, authenticated;
revoke all on function alm_private.scoped_sales() from public, anon, authenticated;
revoke all on function alm_private.build_sale_rows(bigint[]) from public, anon, authenticated;
revoke all on function alm_private.read_mark_block(integer) from public, anon, authenticated;
revoke all on function alm_private.keep_sale_rows(jsonb) from public, anon, authenticated;
revoke all on function alm_private.build_kept_sale_block(integer) from public, anon, authenticated;
revoke all on function alm_private.pull_read() from public, anon, authenticated;
revoke all on function alm_private.sync_projection(text, bigint, jsonb) from public, anon, authenticated;
revoke all on function alm_private.pull_changes_api(bigint, text, bigint) from public, anon, authenticated;
revoke all on function alm_private.owner_book_before_pieces() from public, anon, authenticated;
revoke all on function alm_private.pull_projection_body(bigint) from public, anon, authenticated;
revoke all on function alm_private.crate_rows_before_pieces(jsonb) from public, anon, authenticated;
