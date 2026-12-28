-- Kept finished bill rows (20270108000000): pull_changes answers identically to pull_projection
-- for Owner and Manager across full pulls and deltas, clears marks, rebuilds only touched bills,
-- builds in blocks when lowered, notices tampered kept rows, checks row hashes, fingerprint,
-- manual block helper, activity cap, special characters, Manager unchanged pulls, bill deletion
-- and table truncation.
begin;
set local client_min_messages = warning;
create extension if not exists pgtap with schema extensions;
select plan(77);

create temp sequence book_calls;
create temp sequence bills_built;
alter function alm_private.owner_book_before_pieces() rename to owner_book_counted;
create function alm_private.owner_book_before_pieces() returns jsonb language plpgsql stable
    set search_path = '' as $$
declare
    v_out jsonb;
    v_n integer;
begin
    perform nextval('pg_temp.book_calls');
    v_out := alm_private.owner_book_counted();
    v_n := coalesce(jsonb_array_length(v_out -> 'sales'), 0);
    for i in 1..v_n loop
        perform nextval('pg_temp.bills_built');
    end loop;
    return v_out;
end;
$$;

create function pg_temp.reset_counts() returns void language plpgsql as $$
begin
    perform setval('pg_temp.book_calls', 1, false);
    perform setval('pg_temp.bills_built', 1, false);
end;
$$;

create function pg_temp.book_calls() returns bigint language sql as $$
    select nextval('pg_temp.book_calls') - 1
$$;

create function pg_temp.bills_built() returns bigint language sql as $$
    select nextval('pg_temp.bills_built') - 1
$$;

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'kept-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;

create function pg_temp.expected_hashes(p_rows jsonb) returns jsonb language sql as $$
    select coalesce(jsonb_object_agg(h.path, h.names), '{}'::jsonb)
    from (
        select r.path, jsonb_agg(left(md5(e.value::text), 16) order by e.ord) as names
        from alm_private.row_lists(p_rows) r
        cross join lateral jsonb_array_elements(r.items) with ordinality e(value, ord)
        group by r.path
    ) h
$$;

create temp table prev_pull (
    role text primary key,
    checkpoint bigint not null,
    rows jsonb not null
);

-- Applies a pull_changes answer (full, no-op or delta) to p_before, mirroring alm_sync::delta.
create function pg_temp.apply_delta(p_before jsonb, p_pull jsonb) returns jsonb language plpgsql as $$
declare
    v_rows jsonb;
    v_added jsonb;
    v_list record;
    v_path text[];
    v_slot jsonb;
    v_held jsonb;
    v_rebuilt jsonb;
begin
    if p_pull ->> 'full' = 'true' then
        return p_pull -> 'rows';
    end if;
    if p_pull -> 'delta' is null or pg_catalog.jsonb_typeof(p_pull -> 'delta') = 'null' then
        return p_before;
    end if;
    v_rows := p_pull #> '{delta,rows}';
    v_added := p_pull #> '{delta,added}';
    for v_list in select path, items from alm_private.row_lists(p_before) loop
        v_path := pg_catalog.string_to_array(v_list.path, '.');
        v_slot := v_rows #> v_path;
        if v_slot ? '$same' then
            v_rows := pg_catalog.jsonb_set(v_rows, v_path, v_list.items);
        elsif v_slot ? '$rows' then
            select coalesce(pg_catalog.jsonb_object_agg(
                    pg_catalog.left(pg_catalog.md5(e.value::text), 16), e.value), '{}'::jsonb)
                into v_held
            from pg_catalog.jsonb_array_elements(v_list.items) e;
            select coalesce(pg_catalog.jsonb_agg(
                    case when v_added ? h.val then v_added -> h.val
                         when v_held ? h.val then v_held -> h.val end
                    order by h.ord), '[]'::jsonb)
                into v_rebuilt
            from pg_catalog.jsonb_array_elements_text(v_slot -> '$rows')
                with ordinality h(val, ord);
            if exists (
                select 1 from pg_catalog.jsonb_array_elements_text(v_slot -> '$rows') h(val)
                where not (v_added ? h.val) and not (v_held ? h.val)
            ) then
                raise exception 'missing hash in delta for %', v_list.path;
            end if;
            v_rows := pg_catalog.jsonb_set(v_rows, v_path, v_rebuilt);
        else
            raise exception 'unexpected delta slot for %: %', v_list.path, v_slot;
        end if;
    end loop;
    return v_rows;
end;
$$;

-- Verifies full pull and delta pull equal pull_projection(null) for both roles, and that marks
-- are cleared afterwards. p_first_role runs first so both roles exercise building new rows.
create function pg_temp.verify_both(p_first_role text default 'owner') returns text language plpgsql as $$
declare
    v_roles text[];
    v_role text;
    v_prev record;
    v_ref jsonb;
    v_inc jsonb;
    v_full jsonb;
    v_applied jsonb;
    v_marks bigint;
begin
    v_roles := case when p_first_role = 'manager'
        then array['manager', 'owner'] else array['owner', 'manager'] end;
    foreach v_role in array v_roles loop
        perform pg_temp.as_role(v_role);
        v_ref := public.pull_projection(null) -> 'rows';
        select * into v_prev from pg_temp.prev_pull where role = v_role;
        if found then
            v_inc := public.pull_changes(v_prev.checkpoint, v_role)::jsonb;
            if (v_inc ->> 'checkpoint')::bigint <> v_prev.checkpoint
                and v_inc ->> 'full' is distinct from 'false' then
                return v_role || ' expected delta, got full=' || coalesce(v_inc ->> 'full', 'null');
            end if;
            v_applied := pg_temp.apply_delta(v_prev.rows, v_inc);
            if v_applied is distinct from v_ref then
                return v_role || ' delta mismatch';
            end if;
        end if;
        v_full := public.pull_changes(null, v_role)::jsonb;
        if (v_full -> 'rows') is distinct from v_ref then
            return v_role || ' full mismatch';
        end if;
        select count(*) into v_marks from alm_private.sale_marks;
        if v_marks <> 0 then
            return v_role || ' left ' || v_marks || ' mark(s)';
        end if;
        insert into pg_temp.prev_pull (role, checkpoint, rows)
            values (v_role, (v_full ->> 'checkpoint')::bigint, v_full -> 'rows')
            on conflict (role) do update
                set checkpoint = excluded.checkpoint, rows = excluded.rows;
    end loop;
    perform pg_temp.as_role('owner');
    return 'ok';
end;
$$;

-- 1. Empty shop baseline.
select is(pg_temp.verify_both('owner'), 'ok', 'empty shop matches pull_projection for both roles');

-- 2. Seed products, lots, customers and crate template.
select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, buy_minor, mrp_minor, stock, piece_qty,
        provisional_minor)
    values (1, 'Synthetic Lime', 125, 80, 150, 50, 50, 125),
           (2, 'Synthetic Soda', 600, 400, 120, 0, 0, 600),
           (3, 'Synthetic Short', 12050, 7000, 13000, 2, 2, 12050),
           (4, 'Synthetic Unpacked', 6000, 3000, 1000, 10, 10, 6000);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (2, 6, 120, 600);
update public.products set stock = 10 where id = 2;
insert into public.product_lots (product_id, remaining, unit_cost_minor)
    values (1, 50, 80), (2, 10, 400), (3, 2, 7000), (4, 10, 3000);
insert into public.customers (id, name, mobile, addr1, addr2)
    values ('c1', 'Synthetic Customer', '90000 00001', '12 Lane', 'Kanpur'),
           ('c2', 'Synthetic Market', '', '', '');
insert into public.crate_templates (id, name, price_minor) values (1, 'Synthetic Crate', 500);
insert into public.crate_components (crate_id, position, product_id, quantity, piece)
    values (1, 0, 2, 2, true);
select alm_private.bump();
select is(pg_temp.verify_both('owner'), 'ok', 'seeded shop matches for both roles');

-- 3. Bill with item lines and a bill note.
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-1', '{"draft_id":"tap:k-1","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"note":"deliver morning"}')$$,
    'bill with item lines and note posts');
select is(pg_temp.verify_both('owner'), 'ok', 'item bill with note matches for both roles');

-- 4. Pull without a change builds no bill.
select pg_temp.reset_counts();
select pg_temp.as_role('owner');
select public.pull_changes(null, 'owner');
select is(pg_temp.bills_built(), 0::bigint, 'unchanged Owner pull builds no bill');
select pg_temp.reset_counts();
select pg_temp.as_role('manager');
select public.pull_changes(null, 'manager');
select is(pg_temp.bills_built(), 0::bigint, 'unchanged Manager pull builds no bill');
select is((select count(*) from alm_private.sale_marks), 0::bigint, 'marks stay empty');

-- 5. Bill with pieces (Manager builds first).
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-2', '{"draft_id":"tap:k-2","lines":[{"product_id":2,"quantity":3,"unit_price_minor":120,"piece":true}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0}')$$,
    'bill with pieces posts');
select is(pg_temp.verify_both('manager'), 'ok', 'piece bill matches for both roles');

-- 6. Bill with crates only.
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-3', '{"draft_id":"tap:k-3","lines":[],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"loading_minor":100,"crates":[{"name":"Synthetic Crate","rate_minor":500,"quantity":1,"components":[{"product_id":2,"quantity":2,"piece":true}]}]}')$$,
    'crate-only bill posts');
select is(pg_temp.verify_both('owner'), 'ok', 'crate-only bill matches for both roles');

-- 7. Mixed bill (lines and crates, Manager builds first).
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-4', '{"draft_id":"tap:k-4","lines":[{"product_id":1,"quantity":1,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"crates":[{"name":"Synthetic Crate","rate_minor":500,"quantity":1,"components":[{"product_id":2,"quantity":1,"piece":true}]}]}')$$,
    'mixed bill posts');
select is(pg_temp.verify_both('manager'), 'ok', 'mixed bill matches for both roles');

-- 8. Walk-in bill.
select pg_temp.as_role('manager');
select lives_ok($$select public.post_sale('k-5', '{"draft_id":"tap:k-5","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer":"Local - Neighbor","date":"2026-01-01","paid_minor":250}')$$,
    'walk-in bill posts');
select is(pg_temp.verify_both('owner'), 'ok', 'walk-in bill matches for both roles');

-- 9. Bill on credit.
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-6', '{"draft_id":"tap:k-6","lines":[{"product_id":1,"quantity":1,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":25,"payment_mode":"credit"}')$$,
    'credit bill posts');
select is(pg_temp.verify_both('owner'), 'ok', 'credit bill matches for both roles');

-- 10. Only the touched bill goes through the chain.
select pg_temp.as_role('owner');
select public.post_sale('k-only', '{"draft_id":"tap:k-104","lines":[{"product_id":1,"quantity":1,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0}');
select pg_temp.reset_counts();
select public.pull_changes((select checkpoint from pg_temp.prev_pull where role = 'owner'), 'owner');
select is(pg_temp.bills_built(), 1::bigint, 'one new bill builds only that bill');
select is(pg_temp.book_calls(), 1::bigint, 'and calls the inner book once');
select is(pg_temp.verify_both('owner'), 'ok', 'single-bill pull matches for both roles');

-- 11. sell_crate with a note (Manager builds first).
select pg_temp.as_role('owner');
select lives_ok($$select public.sell_crate('k-sell-crate', '{"draft_id":"tap:k-103","template":1,"quantity":1,"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"rate_minor":500,"components":[{"product_id":2,"quantity":2,"piece":true}],"note":"gate 2"}')$$,
    'sell_crate posts');
select is(pg_temp.verify_both('manager'), 'ok', 'sell_crate matches for both roles');

-- 12. Sale beyond stock.
select pg_temp.as_role('owner');
select lives_ok($$select public.post_sale('k-short', '{"draft_id":"tap:k-102","lines":[{"product_id":3,"quantity":5,"unit_price_minor":12050}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-02","paid_minor":0}')$$,
    'sale beyond stock posts');
select is(pg_temp.verify_both('owner'), 'ok', 'shortage bill matches for both roles');

-- 13. Purchase order received covering the shortage.
select pg_temp.as_role('owner');
create temp table short_po as
    select (public.save_purchase_order('k-po', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2026-01-02","note":"","lines":[{"item":"Synthetic Short","product_id":3,"ordered":10,"rate_minor":6500}]}') ->> 'created')::bigint as id;
select public.receive_purchase_order('k-recv', jsonb_build_object(
    'po', (select id from short_po), 'date', '2026-01-03', 'today', '2026-01-03',
    'lines', '[{"quantity":10,"rate_minor":6500}]'::jsonb, 'remaining', '[10]'::jsonb));
select is(pg_temp.verify_both('owner'), 'ok', 'order receipt covering shortage matches for both roles');

-- 14. Purchase order deleted (moves pieces back to shortage, Manager builds first).
select pg_temp.as_role('owner');
select public.delete_purchase_order('k-po-del', jsonb_build_object(
    'po', (select id from short_po),
    'edits', (select edits from public.purchase_orders where id = (select id from short_po))));
select is(pg_temp.verify_both('manager'), 'ok', 'deleted purchase order matches for both roles');

-- 15. Stock count raising stock to cover shortage again.
select pg_temp.as_role('owner');
select public.count_stock('k-count', '{"product_id":3,"counted_piece_qty":5,"on_hand_piece_qty":-3,"date":"2026-01-04","reason":"count"}');
select is(pg_temp.verify_both('owner'), 'ok', 'stock count matches for both roles');

-- 16. Whole-bill edit (changing qty/paid and clearing the note): only 1 bill rebuilt.
select pg_temp.as_role('owner');
select public.edit_sale('k-edit', jsonb_build_object(
    'draft_id', 'tap:k-1', 'revision', (select edits from public.sales where draft_id = 'tap:k-1'),
    'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2026-01-01',
    'paid_minor', 100, 'note', '',
    'lines', '[{"product_id":1,"quantity":3,"unit_price_minor":125,"keep":0}]'::jsonb));
select pg_temp.reset_counts();
select public.pull_changes((select checkpoint from pg_temp.prev_pull where role = 'owner'), 'owner');
select is(pg_temp.bills_built(), 1::bigint, 'editing one bill rebuilds only that bill');
select is(pg_temp.verify_both('owner'), 'ok', 'edited bill matches for both roles');

-- 17. Cancel bill with a reason.
select pg_temp.as_role('owner');
select public.set_sale_cancelled('k-cancel', '{"draft_id":"tap:k-1","cancel":true,"reason":"wrong order"}');
select is(pg_temp.verify_both('owner'), 'ok', 'cancelled bill matches for both roles');

-- 18. Restore bill (Manager builds first).
select pg_temp.as_role('owner');
select public.set_sale_cancelled('k-restore', '{"draft_id":"tap:k-1","cancel":false}');
select is(pg_temp.verify_both('manager'), 'ok', 'restored bill matches for both roles');

-- 19. Product's first pack declared after a bill exists.
select pg_temp.as_role('owner');
select public.post_sale('k-prepack', '{"draft_id":"tap:k-101","lines":[{"product_id":4,"quantity":2,"unit_price_minor":6000}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-04","paid_minor":0}');
select pg_temp.verify_both('owner');
select public.save_product('k-pack', '{"id":4,"new":false,"item":"Synthetic Unpacked","brand":"","buy_minor":3000,"sell_minor":6000,"reorder":null,"reviewed":null,"pack":6}');
select is(pg_temp.verify_both('owner'), 'ok', 'first pack declaration matches for both roles');

-- 20. Payment changes customer balance without rebuilding any bill and writes only c2's kept row.
select pg_temp.as_role('owner');
select public.post_sale('k-c2', '{"draft_id":"tap:k-105","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer_id":"c2","customer":"Synthetic Market","date":"2026-01-05","paid_minor":50}');
select pg_temp.verify_both('owner');
create temp table kept_updates (sale_id bigint);
create function pg_temp.record_kept_update() returns trigger language plpgsql as $$
begin
    insert into pg_temp.kept_updates (sale_id) values (new.sale_id);
    return new;
end;
$$;
create trigger track_kept_updates before update on alm_private.kept_sale_rows
    for each row execute function pg_temp.record_kept_update();
select public.record_receipt('k-pay-1', '{"customer_id":"c2","date":"2026-01-05","amount_minor":100,"online":false,"note":"part"}');
select pg_temp.reset_counts();
select public.pull_changes((select checkpoint from pg_temp.prev_pull where role = 'owner'), 'owner');
select is(pg_temp.bills_built(), 0::bigint, 'a payment rebuilds no bill');
select is((select array_agg(sale_id order by sale_id) from pg_temp.kept_updates),
    (select array_agg(id order by id) from public.sales where customer_id = 'c2' and not cancelled),
    'a payment updates kept rows for that customer''s bills only');
drop trigger track_kept_updates on alm_private.kept_sale_rows;
select is(pg_temp.verify_both('owner'), 'ok', 'payment matches for both roles');

-- 21. Customer renamed.
select pg_temp.as_role('owner');
select public.save_customer('k-rename', '{"id":"c1","name":"Synthetic Corner","was":"Synthetic Customer","mobile":"90000 00001","addr1":"12 Lane","addr2":"Kanpur"}');
select is(pg_temp.verify_both('owner'), 'ok', 'renamed customer matches for both roles');

-- 22. Customer deleted (settle balance to 0 first, then delete): no bill rebuilt.
select pg_temp.as_role('owner');
select public.record_receipt('k-pay-2', '{"customer_id":"c2","date":"2026-01-05","amount_minor":100,"online":true}');
select pg_temp.verify_both('owner');
select public.delete_customer('k-del-c2', '{"id":"c2"}');
select pg_temp.reset_counts();
select public.pull_changes((select checkpoint from pg_temp.prev_pull where role = 'owner'), 'owner');
select is(pg_temp.bills_built(), 0::bigint, 'deleting a customer rebuilds no bill');
select is(pg_temp.verify_both('owner'), 'ok', 'deleted customer matches for both roles');

-- 23. row_hashes of a full answer match hashes computed from pull_projection for both roles.
select pg_temp.as_role('owner');
select is(public.pull_changes(null, 'owner')::jsonb -> 'row_hashes',
    pg_temp.expected_hashes(public.pull_projection(null) -> 'rows'),
    'Owner row_hashes match pull_projection list by list');
select pg_temp.as_role('manager');
select is(public.pull_changes(null, 'manager')::jsonb -> 'row_hashes',
    pg_temp.expected_hashes(public.pull_projection(null) -> 'rows'),
    'Manager row_hashes match pull_projection list by list');
select pg_temp.as_role('owner');

-- 24. A bill marked repeatedly is built only once in a pull.
insert into alm_private.sale_marks (sale_id)
    select (select min(id) from public.sales) from generate_series(1, 5);
select pg_temp.reset_counts();
select public.pull_changes(null, 'owner');
select is(pg_temp.bills_built(), 1::bigint, 'a bill marked five times is built once');
select is((select count(*) from alm_private.sale_marks), 0::bigint, 'all duplicate marks are removed');

-- 25. Special characters (quotes, backslashes, line break, Hindi, {"$same": true}).
select pg_temp.as_role('owner');
select lives_ok($$select public.save_customer('k-special-cust', jsonb_build_object(
    'id', null,
    'name', E'Shop "A" \\ B\nनमस्ते {"$same": true}',
    'mobile', '', 'addr1', '', 'addr2', ''))$$,
    'customer with special characters saves');
select lives_ok($$select public.save_product('k-special-prod', jsonb_build_object(
    'id', 5, 'new', true,
    'item', E'Item "X" \\ Y\nचाय {"$same": true}',
    'brand', '', 'buy_minor', 50, 'sell_minor', 100, 'reorder', null, 'reviewed', null))$$,
    'product with special characters saves');
select lives_ok($$select public.post_sale('k-special-bill', jsonb_build_object(
    'draft_id', 'tap:k-106',
    'lines', jsonb_build_array(jsonb_build_object('product_id', 5, 'quantity', 1, 'unit_price_minor', 100)),
    'customer_id', (select id from public.customers where name = E'Shop "A" \\ B\nनमस्ते {"$same": true}'),
    'customer', E'Shop "A" \\ B\nनमस्ते {"$same": true}',
    'date', '2026-01-06', 'paid_minor', 0,
    'note', E'Note "1" \\ 2\nधन्यवाद {"$same": true}'))$$,
    'bill with special characters posts');
select is(pg_temp.verify_both('owner'), 'ok', 'special characters survive full and delta pulls for both roles');

-- 26. Multiple blocks when block size is lowered (Owner and Manager).
select set_config('alm.sale_build_block', '2', true);
delete from alm_private.kept_sale_rows where sale_id > 0;
insert into alm_private.sale_marks (sale_id) select id from public.sales;
select pg_temp.reset_counts();
select pg_temp.as_role('owner');
create temp table block_owner as select public.pull_changes(null, 'owner')::jsonb -> 'rows' as rows;
select is(pg_temp.bills_built(), (select count(*) from public.sales),
    'Owner multi-block rebuild builds every bill');
select ok(pg_temp.book_calls() > 1, 'Owner multi-block rebuild uses more than one block');
select is((select rows from block_owner), public.pull_projection(null) -> 'rows',
    'Owner multi-block rebuild matches pull_projection');
delete from alm_private.kept_sale_rows where sale_id > 0;
insert into alm_private.sale_marks (sale_id) select id from public.sales;
select pg_temp.reset_counts();
select pg_temp.as_role('manager');
create temp table block_manager as select public.pull_changes(null, 'manager')::jsonb -> 'rows' as rows;
select is(pg_temp.bills_built(), (select count(*) from public.sales),
    'Manager multi-block rebuild builds every bill');
select ok(pg_temp.book_calls() > 1, 'Manager multi-block rebuild uses more than one block');
select is((select rows from block_manager), public.pull_projection(null) -> 'rows',
    'Manager multi-block rebuild matches pull_projection');
select set_config('alm.sale_build_block', '', true);
select pg_temp.as_role('owner');

-- 27. build_kept_sale_block called by hand until it returns 0.
delete from alm_private.kept_sale_rows where sale_id > 0;
update alm_private.kept_sale_state set fingerprint = null where id;
create temp table manual_total (built bigint);
do $$
declare
    v_n integer;
    v_total bigint := 0;
begin
    loop
        v_n := alm_private.build_kept_sale_block(2);
        exit when v_n = 0;
        v_total := v_total + v_n;
    end loop;
    insert into pg_temp.manual_total (built) values (v_total);
end;
$$;
select is((select built from pg_temp.manual_total), (select count(*) from public.sales),
    'manual block helper builds every bill');
select is((select count(*) from alm_private.kept_sale_rows), (select count(*) from public.sales),
    'every bill is kept after manual block helper');
select is((select count(*) from alm_private.sale_marks), 0::bigint,
    'no marks remain after manual block helper');
select pg_temp.reset_counts();
create temp table manual_pull as select public.pull_changes(null, 'owner')::jsonb -> 'rows' as rows;
select is(pg_temp.bills_built(), 0::bigint, 'pull after manual block helper builds no bill');
select is((select rows from manual_pull), public.pull_projection(null) -> 'rows',
    'pull after manual block helper matches pull_projection');

-- 28. Fingerprint change marks and rebuilds every bill; restoring heals cleanly.
create temp table orig_cancel_reasons as
    select pg_catalog.pg_get_functiondef('alm_private.sale_cancel_reasons(jsonb)'::regprocedure) as def;
create or replace function alm_private.sale_cancel_reasons(p_book jsonb)
returns jsonb language sql stable set search_path = '' as $$
    select jsonb_set(p_book, '{sales}', coalesce((select jsonb_agg(
            (case when s.cancel_reason is null then e
                else e || jsonb_build_object('cancel_reason', s.cancel_reason) end)
            || '{"probe": true}'::jsonb order by t.ord)
        from jsonb_array_elements(p_book -> 'sales') with ordinality t(e, ord)
        join public.sales s on s.draft_id = e ->> 'draft'), '[]'::jsonb));
$$;
select alm_private.bump();
select is(pg_temp.verify_both('owner'), 'ok', 'fingerprint change matches pull_projection for both roles');
select ok((select bool_and(e -> 'probe' = 'true'::jsonb)
        from jsonb_array_elements(public.pull_changes(null, 'owner')::jsonb #> '{rows,owner,book,sales}') e),
    'fingerprint change updates every kept bill');
select pg_temp.reset_counts();
select public.pull_changes(null, 'owner');
select is(pg_temp.bills_built(), 0::bigint, 'pull after fingerprint rebuild builds no bill');
do $$ begin execute (select def from pg_temp.orig_cancel_reasons); end $$;
select alm_private.bump();
select is(pg_temp.verify_both('owner'), 'ok', 'restored function matches pull_projection for both roles');

-- 29. A tampered kept row is noticed by the comparison against pull_projection.
update alm_private.kept_sale_rows set book_row = book_row || '{"note":"tampered"}'::jsonb
    where sale_id = (select min(id) from public.sales);
select pg_temp.as_role('owner');
select ok((public.pull_changes(null, 'owner')::jsonb -> 'rows')
        is distinct from (public.pull_projection(null) -> 'rows'),
    'tampered kept row is caught for Owner');
select pg_temp.as_role('manager');
select ok((public.pull_changes(null, 'manager')::jsonb -> 'rows')
        is distinct from (public.pull_projection(null) -> 'rows'),
    'tampered kept row is caught for Manager');
insert into alm_private.sale_marks (sale_id) select min(id) from public.sales;
select pg_temp.as_role('owner');
select is(public.pull_changes(null, 'owner')::jsonb -> 'rows', public.pull_projection(null) -> 'rows',
    're-marking the tampered bill heals it');

-- 30. Activity is capped at the last 200 entries, oldest first, with a 1-add / 1-remove delta.
insert into public.activity (at_ms, device, account, kind, subject, amount_minor, detail)
    select 1700000000000 + g, 'test-dev', 'owner', 'note', 'act-' || g, g, ''
    from generate_series(1, 205 - (select count(*) from public.activity)::integer) g;
select alm_private.bump();
create temp table act_full as
    select public.pull_changes(null, 'owner')::jsonb as pc,
           public.pull_projection(null) -> 'rows' as ref;
select is(jsonb_array_length((select pc #> '{rows,owner,book,activity}' from act_full)), 200,
    'pull_changes caps activity at 200 entries');
select is(jsonb_array_length((select ref #> '{owner,book,activity}' from act_full)), 200,
    'pull_projection caps activity at 200 entries');
select is((select pc #> '{rows,owner,book,activity}' from act_full),
    (select ref #> '{owner,book,activity}' from act_full),
    'both return the same last 200 activity entries in order');
insert into public.activity (at_ms, device, account, kind, subject, amount_minor, detail)
    values (1700000000999, 'test-dev', 'owner', 'note', 'act-extra', 999, '');
select alm_private.bump();
create temp table act_delta as
    select public.pull_changes((select (pc ->> 'checkpoint')::bigint from act_full), 'owner')::jsonb as body;
select is((select (select count(*) from jsonb_object_keys(body #> '{delta,added}')) from act_delta),
    1::bigint, 'one new activity entry adds one row');
select is((select jsonb_array_length(body #> '{delta,removed}' -> 'owner.book.activity') from act_delta),
    1, 'and removes the oldest entry');
select is(pg_temp.apply_delta((select pc -> 'rows' from act_full), (select body from act_delta)),
    public.pull_projection(null) -> 'rows',
    'activity delta matches pull_projection');

-- 31. Deleting a bill leaves no kept row and no mark behind.
create temp table gone_bill as select id from public.sales where draft_id = 'tap:k-104';
delete from public.sale_requests where sale_id = (select id from gone_bill);
delete from public.sale_line_lots where sale_id = (select id from gone_bill);
delete from public.sale_line_shorts where sale_id = (select id from gone_bill);
delete from public.sale_lines where sale_id = (select id from gone_bill);
delete from public.sales where id = (select id from gone_bill);
select ok(
    not exists (select 1 from alm_private.kept_sale_rows where sale_id = (select id from gone_bill))
        and not exists (select 1 from alm_private.sale_marks where sale_id = (select id from gone_bill))
        and (public.pull_changes(null, 'owner')::jsonb -> 'rows') = (public.pull_projection(null) -> 'rows'),
    'deleting a bill removes its kept row and marks');

-- 32. Manager unchanged pull with p_as_of_ms. The days are after the real one, on which the
-- pulls above ran: a shop day never goes back.
create or replace function alm_private.shop_today() returns date language sql stable set search_path = ''
    as $$ select pg_catalog.current_setting('alm.test_shop_day')::date $$;
select set_config('alm.test_shop_day', '2099-01-10', true);
select pg_temp.as_role('manager');
create temp table mgr_base as
    select public.pull_changes(null, 'manager')::jsonb as body;
select pg_temp.reset_counts();
create temp table mgr_same as
    select public.pull_changes(
        (select (body ->> 'checkpoint')::bigint from mgr_base),
        'manager',
        (extract(epoch from '2099-01-10 12:00:00+05:30'::timestamptz) * 1000)::bigint)::jsonb as body;
select ok((select body ->> 'role' = 'manager' and body ->> 'full' = 'false'
        and body -> 'rows' = 'null'::jsonb and not body ? 'delta'
        and (body ->> 'as_of_ms')::bigint = (extract(epoch from now()) * 1000)::bigint
        from mgr_same),
    'Manager pull with today''s as_of_ms returns nothing new with transaction time');
select is(pg_temp.bills_built(), 0::bigint, 'Manager unchanged pull builds no bill');
select is((select public.pull_changes(
        (select (body ->> 'checkpoint')::bigint from mgr_base),
        'manager',
        (extract(epoch from '2099-01-09 23:59:59+05:30'::timestamptz) * 1000)::bigint)::jsonb ->> 'full'),
    'true', 'Manager pull with yesterday''s as_of_ms returns full rows');
select is((select public.pull_changes(
        (select (body ->> 'checkpoint')::bigint from mgr_base),
        'manager')::jsonb ->> 'full'),
    'true', 'Manager pull without as_of_ms returns full rows');
select pg_temp.as_role('owner');
select public.set_reorder_default('k-mgr-chg', '{"level": 9}');
select pg_temp.as_role('manager');
select ok((select body ->> 'full' = 'false' and jsonb_typeof(body -> 'delta') = 'object'
        from (select public.pull_changes(
            (select (body ->> 'checkpoint')::bigint from mgr_base),
            'manager',
            (extract(epoch from '2099-01-10 12:00:00+05:30'::timestamptz) * 1000)::bigint)::jsonb as body) x),
    'Manager pull with today''s as_of_ms after a change returns delta');

-- 33. Truncating public.sales leaves no kept row and no mark behind.
select pg_temp.as_role('owner');
insert into alm_private.sale_marks (sale_id) select min(id) from public.sales;
truncate public.sales restart identity cascade;
select ok(
    (select count(*) from alm_private.kept_sale_rows) = 0
        and (select count(*) from alm_private.sale_marks) = 0
        and (public.pull_changes(null, 'owner')::jsonb -> 'rows') = (public.pull_projection(null) -> 'rows'),
    'truncating public.sales clears kept rows and marks');

select * from finish();
rollback;
