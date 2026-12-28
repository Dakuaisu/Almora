-- Compact changes (20270109000000): what a caller of pull_changes that names format 2 holds after
-- applying each answer equals pull_projection for Owner and Manager after every kind of change,
-- the Sales list and the bills' costs follow from the book, an answer after one more bill does
-- not grow with the bills, and a caller that names no format gets the answer it always got.
begin;
set local client_min_messages = warning;
create extension if not exists pgtap with schema extensions;
select plan(64);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'compact-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;

-- p_rows without what a device computes.
create function pg_temp.sent(p_rows jsonb) returns jsonb language sql as $$
    select (p_rows - 'sales') #- '{owner,sale_costs}'
$$;

-- Every row of every list with its name: a hash of its text, numbered when the row repeats.
create function pg_temp.named(p_rows jsonb)
returns table (path text, ord bigint, name text, body jsonb) language sql as $$
    select h.path, h.ord,
        h.hash || case when h.nth > 1 then '.' || h.nth::text else '' end, h.body
    from (
        select r.path, e.ord, left(md5(e.value::text), 16) as hash, e.value as body,
            row_number() over (partition by r.path, left(md5(e.value::text), 16)
                order by e.ord) as nth
        from alm_private.deep_row_lists(p_rows) r
        cross join lateral jsonb_array_elements(r.items) with ordinality e(value, ord)
    ) h
$$;

create function pg_temp.names_of(p_rows jsonb) returns jsonb language sql as $$
    select coalesce(jsonb_object_agg(l.path, l.names), '{}'::jsonb)
    from (
        select n.path, jsonb_agg(n.name order by n.ord) as names
        from pg_temp.named(p_rows) n
        group by n.path
    ) l
$$;

create temp table held (role text primary key, checkpoint bigint not null, rows jsonb not null);
create temp table held_rows (role text, path text, ord bigint, name text, body jsonb);

create function pg_temp.hold(p_role text, p_answer jsonb) returns void language plpgsql as $$
begin
    insert into pg_temp.held (role, checkpoint, rows)
        values (p_role, (p_answer ->> 'checkpoint')::bigint, p_answer -> 'rows')
        on conflict (role) do update
            set checkpoint = excluded.checkpoint, rows = excluded.rows;
    delete from pg_temp.held_rows where role = p_role;
    insert into pg_temp.held_rows (role, path, ord, name, body)
        select p_role, n.path, n.ord, n.name, n.body from pg_temp.named(p_answer -> 'rows') n;
end;
$$;

-- Applies an answer to what p_role holds, mirroring alm_core::projection::stored.
create function pg_temp.apply_edits(p_role text, p_answer jsonb) returns jsonb
language plpgsql as $$
declare
    v_delta jsonb := p_answer -> 'delta';
    v_rows jsonb := v_delta -> 'rest';
    v_list record;
    v_items jsonb;
    v_names text;
    v_count bigint;
begin
    if p_answer ->> 'full' = 'true' then
        return p_answer -> 'rows';
    end if;
    if v_delta is null then
        return (select h.rows from pg_temp.held h where h.role = p_role);
    end if;
    if v_delta -> 'format' is distinct from '2'::jsonb then
        raise exception 'unexpected format %', v_delta -> 'format';
    end if;
    for v_list in
        select l.key as path, (l.value ->> 'n')::bigint as amount, l.value ->> 'sum' as checksum,
            coalesce(l.value -> 'gone', '[]'::jsonb) as gone,
            coalesce(l.value -> 'put', '[]'::jsonb) as put
        from jsonb_each(v_delta -> 'lists') l
    loop
        with came as (
            select (p.value ->> 0)::bigint as place, p.value ->> 1 as name, p.value -> 2 as body
            from jsonb_array_elements(v_list.put) p
        ), kept as (
            select row_number() over (order by h.ord) as nth, h.name, h.body
            from pg_temp.held_rows h
            where h.role = p_role and h.path = v_list.path
                and not (v_list.gone ? h.name)
                and not exists (select 1 from came c where c.name = h.name)
        ), free as (
            select row_number() over (order by g.place) as nth, g.place
            from generate_series(0::bigint, v_list.amount - 1) g(place)
            where not exists (select 1 from came c where c.place = g.place)
        ), list as (
            select c.place, c.name, c.body from came c
            union all
            select f.place, k.name, k.body from kept k full join free f on f.nth = k.nth
        )
        select coalesce(jsonb_agg(l.body order by l.place), '[]'::jsonb),
            coalesce(string_agg(l.name, ',' order by l.place), ''), count(*)
            into v_items, v_names, v_count
        from list l;
        if v_count <> v_list.amount
            or left(encode(sha256(convert_to(v_names, 'UTF8')), 'hex'), 16)
                is distinct from v_list.checksum then
            raise exception 'list % cannot be proved', v_list.path;
        end if;
        v_rows := jsonb_set(v_rows, string_to_array(v_list.path, '.'), v_items);
    end loop;
    return v_rows;
end;
$$;

-- The Sales list as a device computes it: a customer's balance of today is on each of the
-- customer's bills, a bill of no listed customer owes its own rest, a cancelled one nothing.
create function pg_temp.sales_of(p_rows jsonb) returns jsonb language sql as $$
    select coalesce(jsonb_agg(
        jsonb_build_object('draft_id', t.b -> 'draft', 'invoice', t.b -> 'invoice',
            'date', t.b -> 'date', 'customer', coalesce(t.b #> '{customer,name}', '""'::jsonb),
            'items', coalesce((
                    select jsonb_agg(i.value -> 1 order by i.nth)
                    from jsonb_array_elements(t.b -> 'items') with ordinality i(value, nth)
                    where i.nth <= jsonb_array_length(t.b -> 'lines')), '[]'::jsonb)
                || coalesce((
                    select jsonb_agg(r.value -> 'name' order by r.nth)
                    from jsonb_array_elements(t.b -> 'crate_rows') with ordinality r(value, nth)),
                    '[]'::jsonb),
            'lines', jsonb_array_length(t.b -> 'lines')
                + jsonb_array_length(t.b -> 'crate_rows'),
            'packets', t.b -> 'quantity', 'total', t.b -> 'total', 'paid', t.b -> 'received',
            'online', t.b -> 'online', 'cancelled', t.b -> 'cancelled',
            'balance', case when (t.b ->> 'cancelled')::boolean then 0
                else coalesce(c.balance,
                    (t.b ->> 'total')::bigint - (t.b ->> 'received')::bigint) end)
        || case when (t.b #>> '{payment,credit}')::boolean then '{"credit": true}'::jsonb
            else '{}'::jsonb end
        || case when t.b ? 'cancel_reason'
            then jsonb_build_object('cancel_reason', t.b -> 'cancel_reason')
            else '{}'::jsonb end
        order by t.ord desc), '[]'::jsonb)
    from jsonb_array_elements(p_rows #> '{owner,book,sales}') with ordinality t(b, ord)
    left join lateral (
        select (e.value ->> 'balance')::bigint as balance
        from jsonb_array_elements(p_rows -> 'customers') e
        where e.value ->> 'id' = t.b #>> '{customer,id}'
    ) c on true
$$;

-- Each bill's revenue and cost, likewise.
create function pg_temp.costs_of(p_rows jsonb) returns jsonb language sql as $$
    select coalesce(jsonb_agg(jsonb_build_array(t.b -> 'draft', (
            select sum(q.quantity * (t.b -> 'prices' ->> (q.nth - 1)::integer)::bigint)
            from (
                select row_number() over (order by u.part, u.nth) as nth, u.quantity
                from (
                    select 1 as part, l.nth, (l.value ->> 1)::bigint as quantity
                    from jsonb_array_elements(t.b -> 'lines') with ordinality l(value, nth)
                    union all
                    select 2, r.nth, (r.value ->> 'quantity')::bigint
                    from jsonb_array_elements(t.b -> 'crate_rows') with ordinality r(value, nth)
                ) u
            ) q
        ), t.b -> 'cost') order by t.ord desc), '[]'::jsonb)
    from jsonb_array_elements(p_rows #> '{owner,book,sales}') with ordinality t(b, ord)
    where not (t.b ->> 'cancelled')::boolean
$$;

-- For both roles: the changes applied to what is held, and all rows, equal pull_projection.
-- p_first_role pulls first, so that both roles meet bills that are not built yet.
create function pg_temp.verify_both(p_first_role text default 'owner') returns text
language plpgsql as $$
declare
    v_role text;
    v_held record;
    v_ref jsonb;
    v_answer jsonb;
    v_rows jsonb;
begin
    foreach v_role in array case when p_first_role = 'manager'
        then array['manager', 'owner'] else array['owner', 'manager'] end loop
        perform pg_temp.as_role(v_role);
        v_ref := public.pull_projection(null) -> 'rows';
        select * into v_held from pg_temp.held h where h.role = v_role;
        if found then
            v_answer := public.pull_changes(v_held.checkpoint, v_role, null, 2)::jsonb;
            if (v_answer ->> 'checkpoint')::bigint <> v_held.checkpoint
                and not (v_answer ? 'delta') then
                return v_role || ' got all rows instead of changes';
            end if;
            v_rows := pg_temp.apply_edits(v_role, v_answer);
            if v_rows is distinct from pg_temp.sent(v_ref) then
                return v_role || ' changes mismatch';
            end if;
            if v_role = 'manager' and v_answer::text ~ '"(cost|buy|margin|lots|line_units|allocations|shorts|sale_costs|stock_value|buy_rates|supplier_prices)"' then
                return 'manager changes hold a cost';
            end if;
        end if;
        v_answer := public.pull_changes(null, v_role, null, 2)::jsonb;
        if v_answer ->> 'full' is distinct from 'true'
            or v_answer -> 'format' is distinct from '2'::jsonb then
            return v_role || ' full answer does not name its format';
        end if;
        v_rows := v_answer -> 'rows';
        if v_rows is distinct from pg_temp.sent(v_ref) then
            return v_role || ' full mismatch';
        end if;
        if v_answer -> 'row_hashes' is distinct from pg_temp.names_of(v_rows) then
            return v_role || ' names mismatch';
        end if;
        if v_role = 'owner' and pg_temp.sales_of(v_rows) is distinct from v_ref -> 'sales' then
            return 'computed Sales list mismatch';
        end if;
        if v_role = 'owner'
            and pg_temp.costs_of(v_rows) is distinct from v_ref #> '{owner,sale_costs}' then
            return 'computed costs mismatch';
        end if;
        if exists (select 1 from alm_private.sale_marks) then
            return v_role || ' left marks';
        end if;
        perform pg_temp.hold(v_role, v_answer);
    end loop;
    perform pg_temp.as_role('owner');
    return 'ok';
end;
$$;

-- 1. The first pull of an empty shop.
select is(pg_temp.verify_both('owner'), 'ok', 'an empty shop');

-- 2. Products, lots, customers, a crate template and imported records.
select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, buy_minor, mrp_minor, stock, piece_qty,
        provisional_minor)
    values (1, 'Synthetic Lime', 125, 80, 150, 50, 50, 125),
           (2, 'Synthetic Soda', 600, 400, 120, 0, 0, 600),
           (3, 'Synthetic Short', 12050, 7000, 13000, 2, 2, 12050),
           (4, 'Synthetic Unpacked', 6000, 3000, 1000, 10, 10, 6000),
           (5, 'Synthetic Plenty', 100, 60, 120, 5000, 5000, 100);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (2, 6, 120, 600);
update public.products set stock = 10 where id = 2;
insert into public.product_lots (product_id, remaining, unit_cost_minor)
    values (1, 50, 80), (2, 10, 400), (3, 2, 7000), (4, 10, 3000), (5, 5000, 60);
insert into public.customers (id, name, mobile, addr1, addr2)
    values ('c1', 'Synthetic Customer', '90000 00001', '12 Lane', 'Kanpur'),
           ('c2', 'Synthetic Market', '', '', '');
insert into public.crate_templates (id, name, price_minor) values (1, 'Synthetic Crate', 500);
insert into public.crate_components (crate_id, position, product_id, quantity, piece)
    values (1, 0, 2, 2, true);
insert into public.legacy_manifests (id, digest, version, entries)
    values (1, 'synthetic-digest', '1', '[]');
insert into public.legacy_records (authority_id, kind, legacy_id, body, manifest)
    values ('synthetic-1', 'customer', 'l1', '{"name": "Synthetic Imported"}', 1);
select alm_private.bump();
select is(pg_temp.verify_both('manager'), 'ok', 'products, customers, crates and imported records');

-- 3. Every kind of bill.
select pg_temp.as_role('owner');
select public.post_sale('z-1', '{"draft_id":"tap:z-1","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"note":"deliver morning"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a bill with a note');
select public.post_sale('z-2', '{"draft_id":"tap:z-2","lines":[{"product_id":2,"quantity":3,"unit_price_minor":120,"piece":true}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0}');
select is(pg_temp.verify_both('manager'), 'ok', 'a bill with pieces');
select public.post_sale('z-3', '{"draft_id":"tap:z-3","lines":[],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"loading_minor":100,"crates":[{"name":"Synthetic Crate","rate_minor":500,"quantity":1,"components":[{"product_id":2,"quantity":2,"piece":true}]}]}');
select is(pg_temp.verify_both('owner'), 'ok', 'a bill with crates only');
select public.post_sale('z-4', '{"draft_id":"tap:z-4","lines":[{"product_id":1,"quantity":1,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"crates":[{"name":"Synthetic Crate","rate_minor":500,"quantity":1,"components":[{"product_id":2,"quantity":1,"piece":true}]}]}');
select is(pg_temp.verify_both('manager'), 'ok', 'a bill with items and crates');
select pg_temp.as_role('manager');
select public.post_sale('z-5', '{"draft_id":"tap:z-5","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer":"Local - Neighbor","date":"2026-01-01","paid_minor":250}');
select is(pg_temp.verify_both('owner'), 'ok', 'a walk-in bill');
select public.post_sale('z-6', '{"draft_id":"tap:z-6","lines":[{"product_id":1,"quantity":1,"unit_price_minor":125}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":25,"payment_mode":"credit"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a bill on credit');
select public.sell_crate('z-7', '{"draft_id":"tap:z-7","template":1,"quantity":1,"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-01","paid_minor":0,"rate_minor":500,"components":[{"product_id":2,"quantity":2,"piece":true}],"note":"gate 2"}');
select is(pg_temp.verify_both('manager'), 'ok', 'a crate sale');
select public.post_sale('z-8', '{"draft_id":"tap:z-8","lines":[{"product_id":3,"quantity":5,"unit_price_minor":12050}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-02","paid_minor":0}');
select is(pg_temp.verify_both('owner'), 'ok', 'a bill beyond the stock');

-- 4. A purchase order through its life.
create temp table short_po as
    select (public.save_purchase_order('z-po', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2026-01-02","note":"","lines":[{"item":"Synthetic Short","product_id":3,"ordered":10,"rate_minor":6500}]}') ->> 'created')::bigint as id;
select is(pg_temp.verify_both('owner'), 'ok', 'a purchase order');
select public.receive_purchase_order('z-recv', jsonb_build_object(
    'po', (select id from short_po), 'date', '2026-01-03', 'today', '2026-01-03',
    'lines', '[{"quantity":10,"rate_minor":6500}]'::jsonb, 'remaining', '[10]'::jsonb));
select is(pg_temp.verify_both('owner'), 'ok', 'an order received');
select public.delete_purchase_order('z-po-del', jsonb_build_object(
    'po', (select id from short_po),
    'edits', (select edits from public.purchase_orders where id = (select id from short_po))));
select is(pg_temp.verify_both('manager'), 'ok', 'an order deleted');

-- 5. Stock, edits, cancelling, packs and prices.
select public.count_stock('z-count', '{"product_id":3,"counted_piece_qty":5,"on_hand_piece_qty":-3,"date":"2026-01-04","reason":"count"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a stock count');
select public.edit_sale('z-edit', jsonb_build_object(
    'draft_id', 'tap:z-1', 'revision', (select edits from public.sales where draft_id = 'tap:z-1'),
    'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2026-01-01',
    'paid_minor', 100, 'note', '',
    'lines', '[{"product_id":1,"quantity":3,"unit_price_minor":125,"keep":0}]'::jsonb));
select is(pg_temp.verify_both('owner'), 'ok', 'an edited bill');
select public.set_sale_cancelled('z-cancel', '{"draft_id":"tap:z-1","cancel":true,"reason":"wrong order"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a cancelled bill');
select public.set_sale_cancelled('z-restore', '{"draft_id":"tap:z-1","cancel":false}');
select is(pg_temp.verify_both('manager'), 'ok', 'a restored bill');
select public.post_sale('z-9', '{"draft_id":"tap:z-9","lines":[{"product_id":4,"quantity":2,"unit_price_minor":6000}],"customer_id":"c1","customer":"Synthetic Customer","date":"2026-01-04","paid_minor":0}');
select public.save_product('z-pack', '{"id":4,"new":false,"item":"Synthetic Unpacked","brand":"","buy_minor":3000,"sell_minor":6000,"reorder":null,"reviewed":null,"pack":6}');
select is(pg_temp.verify_both('owner'), 'ok', 'a first pack after a bill');
select public.set_reorder_default('z-reorder', '{"level": 7}');
select is(pg_temp.verify_both('owner'), 'ok', 'a setting');

-- 6. Payments and customers.
select public.post_sale('z-10', '{"draft_id":"tap:z-10","lines":[{"product_id":1,"quantity":2,"unit_price_minor":125}],"customer_id":"c2","customer":"Synthetic Market","date":"2026-01-05","paid_minor":50}');
select public.record_receipt('z-pay-1', '{"customer_id":"c1","date":"2026-01-05","amount_minor":100,"online":false,"note":"part"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a payment changes the balance on every bill');
select public.save_opening('z-open', '{"customer_id":"c1","amount_minor":1000,"date":"2025-04-01"}');
select is(pg_temp.verify_both('manager'), 'ok', 'an opening balance');
select public.save_customer('z-rename', '{"id":"c1","name":"Synthetic Corner","was":"Synthetic Customer","mobile":"90000 00001","addr1":"12 Lane","addr2":"Kanpur"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a renamed customer');
select public.record_receipt('z-pay-2', '{"customer_id":"c2","date":"2026-01-05","amount_minor":200,"online":true}');
select public.delete_customer('z-del-c2', '{"id":"c2"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a deleted customer');

-- 7. Crate templates, the godown and the cash book.
select public.save_crate('z-crate', '{"id":null,"name":"Synthetic loose four","price_minor":4000,"components":[{"product_id":2,"quantity":4,"piece":true}]}');
select is(pg_temp.verify_both('owner'), 'ok', 'a crate template');
select public.delete_crate('z-crate-del', '{"id":2}');
select is(pg_temp.verify_both('manager'), 'ok', 'a crate template deleted');
select public.save_godown('z-godown', '{"item":"Synthetic Ice","cases":"2","note":""}');
select public.save_cash_day('z-day', '{"id":null,"date":"2026-01-05","amounts":{"cash":100,"paytm":0,"phonepe":0,"goods":0,"misc":0,"salary":0,"debt":0}}');
select is(pg_temp.verify_both('owner'), 'ok', 'a godown row and a cash day');

-- 8. Text with quotes, backslashes, a line break, Hindi and the marks of the other format.
select public.save_customer('z-special', jsonb_build_object(
    'id', null, 'name', E'Shop "A" \\ B\nनमस्ते {"$same": true}',
    'mobile', '', 'addr1', '', 'addr2', ''));
select public.post_sale('z-11', jsonb_build_object(
    'draft_id', 'tap:z-11',
    'lines', '[{"product_id":1,"quantity":1,"unit_price_minor":125}]'::jsonb,
    'customer_id', (select id from public.customers where name = E'Shop "A" \\ B\nनमस्ते {"$same": true}'),
    'customer', E'Shop "A" \\ B\nनमस्ते {"$same": true}',
    'date', '2026-01-06', 'paid_minor', 0,
    'note', E'Note "1" \\ 2\nधन्यवाद {"$rows": []}'));
select is(pg_temp.verify_both('owner'), 'ok', 'special characters');

-- 9. Equal rows in one list, then one of them pushed out by the cap of 200 entries.
insert into public.activity (at_ms, device, account, kind, subject, amount_minor, detail)
    select 1700000000000, 'test-dev', 'owner', 'note', 'twin', 1, '' from generate_series(1, 2);
select alm_private.bump();
select is(pg_temp.verify_both('owner'), 'ok', 'two equal rows');
select is((select count(*) from pg_temp.held_rows where role = 'owner'
        and path = 'owner.book.activity' and body ->> 'subject' = 'twin' and name like '%.2'),
    1::bigint,
    'the second of two equal rows is numbered');
insert into public.activity (at_ms, device, account, kind, subject, amount_minor, detail)
    select 1700000000000 + g, 'test-dev', 'owner', 'note', 'entry-' || g, g, ''
    from generate_series(1, 199) g;
select alm_private.bump();
select is(pg_temp.verify_both('owner'), 'ok', 'one of two equal rows went');
select is((select count(*) from pg_temp.held_rows where role = 'owner'
        and path = 'owner.book.activity'), 200::bigint, 'activity stays at 200 entries');

-- 10. Between two pulls of one device a row went, came back and went again, and other devices
-- pulled each time.
select public.save_customer('z-away-1', '{"id":"c1","name":"Synthetic Corner","was":"Synthetic Corner","mobile":"90000 00002","addr1":"12 Lane","addr2":"Kanpur"}');
select public.pull_changes(null, 'owner', null, 2);
select public.save_customer('z-back', '{"id":"c1","name":"Synthetic Corner","was":"Synthetic Corner","mobile":"90000 00001","addr1":"12 Lane","addr2":"Kanpur"}');
select public.pull_changes(null, 'owner', null, 2);
select public.save_customer('z-away-2', '{"id":"c1","name":"Synthetic Corner","was":"Synthetic Corner","mobile":"90000 00003","addr1":"12 Lane","addr2":"Kanpur"}');
select is(pg_temp.verify_both('owner'), 'ok', 'a row that went, came back and went again');

-- 11. Orders, crate templates and imported records stay out of the answer when a bill changes.
select public.save_purchase_order('z-po-2', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2026-01-06","note":"","lines":[{"item":"Synthetic Plenty","product_id":5,"ordered":10,"rate_minor":60}]}');
select is(pg_temp.verify_both('owner'), 'ok', 'an open order');
select public.post_sale('z-12', '{"draft_id":"tap:z-12","lines":[{"product_id":5,"quantity":1,"unit_price_minor":100}],"customer_id":"c1","customer":"Synthetic Corner","date":"2026-01-06","paid_minor":0}');
create temp table one_bill as select public.pull_changes(
    (select checkpoint from pg_temp.held where role = 'owner'), 'owner', null, 2)::jsonb as body;
select is((select count(*) from one_bill, unnest(array[
            'owner.purchase_orders', 'owner.book.purchasing.orders',
            'owner.book.purchasing.suppliers', 'owner.book.crates.templates',
            'owner.book.legacy.manifests', 'owner.book.legacy.records']) as l(path)
        where (body #>> array['delta', 'lists', l.path, 'n'])::bigint > 0
            and not (body #> array['delta', 'lists', l.path] ?| array['gone', 'put'])),
    6::bigint, 'unchanged orders, templates and imported records are counted, not sent');
select is((select jsonb_array_length(body #> array['delta', 'lists', 'owner.book.sales', 'put'])
    from one_bill), 1, 'one new bill is one row');
select ok((select not (body #> '{delta,lists}' ?| array['sales', 'owner.sale_costs'])
    from one_bill), 'the Sales list and the costs are not sent');
select is(pg_temp.verify_both('owner'), 'ok', 'a bill beside an open order');

-- 12. Nothing new.
select ok((select body -> 'rows' = 'null'::jsonb and not (body ? 'delta')
        and body ->> 'full' = 'false'
    from (select public.pull_changes((select checkpoint from pg_temp.held where role = 'owner'),
        'owner', null, 2)::jsonb as body) x), 'nothing new: no rows');

-- 13. A caller that names no format gets the answer it always got.
create temp table older (tag text primary key, body jsonb);
insert into older select 'full', public.pull_changes(null, 'owner')::jsonb;
select is((select body from older where tag = 'full'),
    alm_private.pull_changes_api(null, 'owner')::jsonb, 'all rows without a format');
select is((select body -> 'rows' from older where tag = 'full'),
    public.pull_projection(null) -> 'rows', 'with the Sales list and the costs');
select ok((select not (body ? 'format') from older where tag = 'full'), 'and no format named');
select public.post_sale('z-13', '{"draft_id":"tap:z-13","lines":[{"product_id":5,"quantity":1,"unit_price_minor":100}],"customer_id":"c1","customer":"Synthetic Corner","date":"2026-01-06","paid_minor":0}');
insert into older select 'changes', public.pull_changes(
    (select (body ->> 'checkpoint')::bigint from older where tag = 'full'), 'owner')::jsonb;
select is((select body from older where tag = 'changes'), alm_private.pull_changes_api(
    (select (body ->> 'checkpoint')::bigint from older where tag = 'full'), 'owner')::jsonb,
    'changes without a format');
select is((select array_agg(k order by k) from older,
        jsonb_object_keys(body -> 'delta') k where tag = 'changes'),
    array['added', 'base', 'removed', 'rows'], 'in the shape older apps read');
select is((select jsonb_array_length(body #> '{delta,rows,sales,$rows}') from older
    where tag = 'changes'), (select count(*)::integer from public.sales),
    'which names every bill of a changed list');
select is(public.pull_changes((select (body ->> 'checkpoint')::bigint from older
        where tag = 'full'), 'owner', null, f.format)::jsonb,
    (select body from older where tag = 'changes'), 'format ' || f.label || ' is that answer too')
    from (values (null::integer, 'null'), (0, '0'), (1, '1')) f(format, label);
select pg_temp.as_role('manager');
select is(public.pull_changes(null, 'manager')::jsonb -> 'rows',
    public.pull_projection(null) -> 'rows', 'a Manager without a format gets all rows');
select pg_temp.as_role('owner');
select is(pg_temp.verify_both('owner'), 'ok', 'both formats keep their own history');

-- 14. A later format than this server knows, and checkpoints it cannot follow.
select public.set_reorder_default('z-reorder-2', '{"level": 8}');
select is(public.pull_changes((select checkpoint from pg_temp.held where role = 'owner'),
    'owner', null, 3)::jsonb #> '{delta,format}', '2'::jsonb,
    'a later format gets the latest one here');
select is(public.pull_changes((select checkpoint from pg_temp.held where role = 'owner'),
    'manager', null, 2) ->> 'full', 'true', 'another role''s checkpoint gets all rows');
update alm_private.projection_log set keep = 0 where role = 'owner/2';
select public.set_reorder_default('z-reorder-3', '{"level": 9}');
select public.pull_changes(null, 'owner', null, 2);
select is(public.pull_changes((select checkpoint from pg_temp.held where role = 'owner'),
    'owner', null, 2) ->> 'full', 'true', 'a checkpoint older than the history gets all rows');
update alm_private.projection_log set keep = 10000 where role = 'owner/2';

-- 15. A Manager's day. The days are after the real one, on which the pulls above ran.
create or replace function alm_private.shop_today() returns date language sql stable
    set search_path = ''
    as $$ select pg_catalog.current_setting('alm.test_shop_day')::date $$;
select set_config('alm.test_shop_day', '2099-01-10', true);
select pg_temp.as_role('manager');
create temp table one_day as select public.pull_changes(null, 'manager', null, 2)::jsonb as body;
create function pg_temp.manager_pull(p_day text) returns jsonb language sql as $$
    select public.pull_changes((select (body ->> 'checkpoint')::bigint from pg_temp.one_day),
        'manager', (extract(epoch from (p_day || ' 12:00:00+05:30')::timestamptz) * 1000)::bigint,
        2)::jsonb
$$;
select ok((select body -> 'rows' = 'null'::jsonb and not (body ? 'delta')
    from (select pg_temp.manager_pull('2099-01-10') as body) x),
    'a Manager with today''s rows gets nothing new');
select is(pg_temp.manager_pull('2099-01-09') ->> 'full', 'true',
    'a Manager with yesterday''s rows gets all rows');
select pg_temp.as_role('owner');
select public.set_reorder_default('z-reorder-4', '{"level": 10}');
select pg_temp.as_role('manager');
select ok(pg_temp.manager_pull('2099-01-10') ? 'delta', 'and only changes on the same day');
select set_config('alm.test_shop_day', '2099-01-11', true);
select is(pg_temp.manager_pull('2099-01-10') ->> 'full', 'true',
    'a new day starts with all rows');

-- 16. The size of an answer after one more bill and one payment, with 20 and with 200 bills.
create function pg_temp.bill() returns void language plpgsql as $$
declare
    v_no text := (select count(*) + 1 from public.sales)::text;
begin
    perform public.post_sale('fill-' || v_no, jsonb_build_object('draft_id', 'tap:fill-' || v_no,
        'lines', '[{"product_id":5,"quantity":1,"unit_price_minor":100}]'::jsonb,
        'customer_id', 'c1', 'customer', 'Synthetic Corner', 'date', '2026-02-01',
        'paid_minor', 0));
end;
$$;
create temp table sizes (bills bigint, role text, kind text, bytes integer);
create function pg_temp.measure() returns void language plpgsql as $$
declare
    v_role text;
    v_kind text;
    v_bills bigint := (select count(*) from public.sales);
    v_checkpoint bigint;
    v_answer json;
begin
    foreach v_role in array array['owner', 'manager'] loop
        foreach v_kind in array array['bill', 'payment'] loop
            perform pg_temp.as_role(v_role);
            v_checkpoint := (public.pull_changes(null, v_role, null, 2) ->> 'checkpoint')::bigint;
            perform pg_temp.as_role('owner');
            if v_kind = 'bill' then
                perform pg_temp.bill();
            else
                perform public.record_receipt('size-' || v_bills || v_role,
                    '{"customer_id":"c1","date":"2026-02-02","amount_minor":100,"online":false}');
            end if;
            perform pg_temp.as_role(v_role);
            v_answer := public.pull_changes(v_checkpoint, v_role, null, 2);
            insert into pg_temp.sizes (bills, role, kind, bytes)
                select v_bills, v_role, v_kind,
                    case when v_answer ->> 'full' = 'false' then octet_length(v_answer::text) end;
        end loop;
    end loop;
    perform pg_temp.as_role('owner');
end;
$$;
select pg_temp.as_role('owner');
select pg_temp.bill() from generate_series((select count(*) from public.sales) + 1, 20);
select pg_temp.measure();
select pg_temp.bill() from generate_series((select count(*) from public.sales) + 1, 200);
select pg_temp.measure();
select is((select count(bytes) from sizes where bills in (20, 200)), 8::bigint,
    'changes only, with 20 and with 200 bills');
select ok((select max(bytes) < 8192 from sizes), 'an answer after one change is a few KB');
select ok((select bool_and(b.bytes - a.bytes < 200) from sizes a
        join sizes b on b.role = a.role and b.kind = a.kind and b.bills = 200
        where a.bills = 20),
    'and does not grow from 20 to 200 bills');

-- 17. Who may call what.
select is((select count(*) from pg_catalog.pg_proc
        where proname = 'pull_changes' and pronamespace = 'public'::regnamespace),
    1::bigint, 'one pull_changes, so a request fits exactly one');
select ok(not has_function_privilege('anon',
            'public.pull_changes(bigint, text, bigint, integer)', 'execute')
        and has_function_privilege('authenticated',
            'public.pull_changes(bigint, text, bigint, integer)', 'execute'),
    'signed-in callers only');
select is((select count(*) from pg_catalog.pg_proc p
            cross join unnest(array['anon', 'authenticated']) as r(name)
        where p.pronamespace = 'alm_private'::regnamespace
            and p.proname in ('deep_row_lists', 'without_row_lists', 'pull_list_edits')
            and has_function_privilege(r.name::name, p.oid, 'execute')),
    0::bigint, 'the functions behind it are not callable');
select ok((select proconfig @> array['statement_timeout=120s', 'lock_timeout=60s', 'work_mem=32MB']
        from pg_catalog.pg_proc
        where oid = 'public.pull_changes(bigint, text, bigint, integer)'::regprocedure),
    'its limits are kept');
select pg_temp.as_role('nobody');
select throws_ok($$select public.pull_changes(null, null, null, 2)$$, 'ALM06', 'denied',
    'and an account without a role is refused');

select * from finish();
rollback;
