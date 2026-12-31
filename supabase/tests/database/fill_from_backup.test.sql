-- Filling an empty server from the rows of a full backup, and restarting the changes of a server
-- put back from its own older backup (20270116000000). The conformance cases `filled` compare a shop
-- with every kind of record; here: what the tables hold again, that the numbers and triggers go on,
-- who may call what, what a device is sent next, and that a refusal leaves nothing. It needs a
-- server without shop data, which it leaves as it was. Each request ID is sent once, but those of
-- the repeated requests.
begin;
set local client_min_messages = warning;
create extension if not exists pgtap with schema extensions;
select no_plan();

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'fill-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create temp table new_server as select * from public.authority_state;
-- The server's data is gone, and it stands as it was before its first record.
create function pg_temp.lose() returns void language plpgsql as $$
begin
    set constraints all immediate;
    truncate public.products, public.customers, public.sales, public.sale_requests,
        public.receipts, public.cash_days, public.suppliers, public.purchase_orders,
        public.crate_templates, public.crate_piece_mrps, public.godown_rows, public.stock_counts,
        public.gst_bills, public.gst_deleted, public.command_requests, public.legacy_manifests,
        public.legacy_records, public.legacy_resolutions, public.legacy_sources, public.activity,
        public.projection_removals, alm_private.projection_rows, alm_private.projection_lists,
        alm_private.projection_log restart identity cascade;
    set constraints all deferred;
    perform setval('alm_private.purchase_cost_seq', 1, false);
    update public.invoice_counters set next_no = 1 where series = 'sale';
    delete from public.authority_state where id = 1;
    insert into public.authority_state select * from pg_temp.new_server;
end;
$$;
create function pg_temp.bill(p_draft text, p_product bigint, p_quantity jsonb, p_price bigint,
    p_more jsonb default '{}') returns jsonb language sql as $$
    select jsonb_build_object('draft_id', 'tap:' || p_draft || '-1', 'lines', jsonb_build_array(
            jsonb_build_object('product_id', p_product, 'quantity', p_quantity,
                'unit_price_minor', p_price) || coalesce(p_more -> 'line', '{}')),
        'customer_id', 'c57', 'customer', 'Synthetic Filled Buyer', 'date', '2026-02-01',
        'paid_minor', 0) || (p_more - 'line')
$$;
create function pg_temp.cancel(p_draft text, p_tag text, p_cancel boolean) returns jsonb
    language sql as $$
    select public.set_sale_cancelled('fill-' || p_draft || p_tag,
        jsonb_build_object('draft_id', 'tap:' || p_draft || '-1', 'cancel', p_cancel))
$$;
create function pg_temp.gst(p_id bigint, p_previous bigint default null) returns jsonb
    language sql as $$
    select jsonb_build_object('previous', p_previous, 'bill', jsonb_build_object('id', p_id,
        'number', (select number from public.gst_bills where id = 'gst-' || p_id),
        'customer', 'Synthetic Filled GST Buyer', 'date', '2026-02-04', 'cancelled', false,
        'lines', jsonb_build_array(jsonb_build_object('item', 'Synthetic Filled Cola',
            'unit', 'Case', 'quantity', 2, 'amount', 2002, 'inclusive_rate', 1001,
            'gst_basis_points', 1800, 'packet_qty', 24, 'hsn', ''))))
$$;
-- What a product has in stock and in its lots.
create function pg_temp.stock(p_product bigint) returns jsonb language sql as $$
    select jsonb_build_array((select piece_qty from public.products where id = p_product),
        (select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = p_product))
$$;
-- The rows a device is sent whole, which a full backup keeps.
create function pg_temp.sent() returns jsonb language sql as $$
    select public.pull_changes(null, 'owner', null, 2)::jsonb -> 'rows'
$$;
create function pg_temp.changes(p_role text, p_checkpoint bigint) returns text
language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return public.pull_changes(p_checkpoint, p_role, (extract(epoch from now()) * 1000)::bigint, 2)
        ::jsonb ->> 'full';
end;
$$;
create function pg_temp.history() returns bigint language sql as $$
    select (select count(*) from alm_private.projection_rows)
        + (select count(*) from alm_private.projection_lists)
        + (select count(*) from alm_private.projection_log)
        + (select count(*) from public.projection_removals)
$$;
-- Every table of the shop, without the numbers a row has only inside the server and a bill's
-- microseconds.
create function pg_temp.tables() returns jsonb language sql as $$
    select jsonb_build_object(
        'products', (select jsonb_agg(to_jsonb(t) - array['rev', 'ord', 'purchase_cost_seq']
            order by ord) from public.products t),
        'lots', (select jsonb_agg(to_jsonb(t) - 'id' order by product_id, id)
            from public.product_lots t),
        'counts', (select jsonb_agg(to_jsonb(t) order by id) from public.stock_counts t),
        'checkout', (select jsonb_agg(to_jsonb(t) order by product_id) from public.checkout_terms t),
        'customers', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.customers t),
        'bills', (select jsonb_agg(to_jsonb(t) - array['id', 'rev', 'posted_at', 'crate_rows',
            'crate_packs'] order by id) from public.sales t),
        'lines', (select jsonb_agg(jsonb_build_array(s.draft_id, t.position, t.product_id,
                t.quantity, t.piece_unit, t.unit_price_minor, t.amount_minor, t.cost_minor, t.item,
                t.piece_qty, t.pack_size) order by s.id, t.position)
            from public.sale_lines t join public.sales s on s.id = t.sale_id),
        'from-lots', (select jsonb_agg(jsonb_build_array(s.draft_id, t.position, t.quantity,
                t.piece_qty, t.pack_size, t.cost_minor) order by s.id, t.position, t.lot_id)
            from public.sale_line_lots t join public.sales s on s.id = t.sale_id),
        'shorts', (select jsonb_agg(jsonb_build_array(s.draft_id, t.position, t.product_id,
                t.piece_qty, t.pack_size, t.unit_cost_minor, t.seq) order by s.id, t.position)
            from public.sale_line_shorts t join public.sales s on s.id = t.sale_id),
        'receipts', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.receipts t),
        'suppliers', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.suppliers t),
        'prices', (select jsonb_agg(jsonb_build_array(product_id, supplier_id, rate_minor)
            order by seq) from public.supplier_prices),
        'orders', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.purchase_orders t),
        'order-lines', (select jsonb_agg(to_jsonb(t) order by po_id, position)
            from public.purchase_lines t),
        'order-receipts', (select jsonb_agg(to_jsonb(t) - 'seq' order by seq)
            from public.purchase_receipts t),
        'crates', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.crate_templates t),
        'components', (select jsonb_agg(to_jsonb(t) order by crate_id, position)
            from public.crate_components t),
        'godown', (select jsonb_agg(to_jsonb(t) - 'rev' order by key) from public.godown_rows t),
        'cash', (select jsonb_agg(to_jsonb(t) - 'rev' order by id) from public.cash_days t),
        'gst', (select jsonb_agg(to_jsonb(t) - array['rev', 'created_at'] order by id)
            from public.gst_bills t where body is not null),
        'gst-deleted', (select jsonb_agg(id order by id) from public.gst_deleted),
        'imports', (select jsonb_agg(to_jsonb(t) order by id) from public.legacy_manifests t),
        'imported', (select jsonb_agg(to_jsonb(t) order by seq) from public.legacy_records t),
        'log', (select jsonb_agg(to_jsonb(t) - 'id' order by id) from public.activity t),
        'next-bill', (select next_no from public.invoice_counters where series = 'sale'),
        'state', (select to_jsonb(t) - array['revision', 'filled_at'] from public.authority_state t))
$$;

-- A rollback does not put back a sequence, which a filling sets, so no shop may be here.
do $$
begin
    if alm_private.shop_records() is not null then
        raise exception 'this server holds a shop: run the checks on one without shop data';
    end if;
end;
$$;
select pg_temp.lose();

-- A shop: a part packet, an edited bill, a cancelled one, goods that came back, a sale beyond
-- stock, a payment, a received order, a rate, a count, a crate, Godown, Cash Book, GST invoices
-- saved, deleted and only begun, the shop's details and an old-app import.
select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, mrp_minor, buy_minor, stock, purchase_item,
        purchase_buy_minor) values
    (5701, 'Synthetic Filled Cola', 24000, 1200, 14000, 0, 'Synthetic Filled Cola', 14000),
    (5702, 'Synthetic Filled Juice', 1000, null, 300, 0, null, null);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (5701, 24, 1200, 24000);
update public.products set piece_qty = 240 where id = 5701;
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (5701, 0, 12000, 240, 24);
insert into public.customers (id, name) values ('c57', 'Synthetic Filled Buyer');
select public.save_customer('fill-customer', '{"id": null, "name": "Synthetic Filled Corner",
    "mobile": "9000000057", "addr1": "", "addr2": ""}');
select public.post_sale('fill-part', pg_temp.bill('part', 5701, '"0.5"', 24000));
select public.edit_sale('fill-part-edit', pg_temp.bill('part', 5701, '"1.25"', 24000,
    '{"line": {"keep": 0}}') || jsonb_build_object('revision',
        (select edits from public.sales where draft_id = 'tap:part-1')));
select public.post_sale('fill-gone', pg_temp.bill('gone', 5701, '2', 24000));
select pg_temp.cancel('gone', '-c', true);
select public.post_sale('fill-back', pg_temp.bill('back', 5701, '-1', 24000));
select public.count_stock('fill-count', '{"product_id": 5702, "counted_piece_qty": 2,
    "on_hand_piece_qty": 0, "date": "2026-02-02", "reason": "count"}');
select public.post_sale('fill-short', pg_temp.bill('short', 5702, '3', 1000));
select public.record_receipt('fill-pay', '{"customer_id": "c57", "date": "2026-02-03",
    "amount_minor": 700, "online": true, "note": "first"}');
select public.save_purchase_order('fill-order', '{"supplier": {"id": null,
    "name": "Synthetic Filled Depot"}, "date": "2026-02-03", "note": "", "lines": [
    {"item": "Synthetic Filled Cola", "product_id": 5701, "ordered": 10, "rate_minor": 13000}]}');
select public.receive_purchase_order('fill-receive', jsonb_build_object(
    'po', (select max(id) from public.purchase_orders), 'date', '2026-02-04', 'today', '2026-02-04',
    'lines', '[{"quantity": 4, "rate_minor": 13500}]'::jsonb, 'remaining', '[10]'::jsonb));
select public.set_supplier_prices('fill-rate', jsonb_build_object('product_id', 5701, 'rates',
    jsonb_build_array(jsonb_build_object('supplier_id', (select max(id) from public.suppliers),
        'rate_minor', 12900))));
select public.save_crate('fill-crate', '{"id": null, "name": "Synthetic Filled Crate",
    "price_minor": 30000, "components": [{"product_id": 5701, "quantity": "0.5", "piece": false},
        {"product_id": 5702, "quantity": 2, "piece": true}]}');
select public.save_godown('fill-godown', '{"item": "Synthetic Filled Ice", "cases": "2.5", "note": "rack"}');
select public.save_cash_day('fill-day', '{"id": null, "date": "2026-02-03", "amounts": {"cash": 500,
    "paytm": 0, "phonepe": 0, "goods": 0, "misc": 50, "salary": 0, "debt": 0}}');
select public.allocate_gst_bill_number('gst-5701');
select public.save_gst_bill('fill-gst', pg_temp.gst(5701));
select public.allocate_gst_bill_number('gst-5702');
select public.save_gst_bill('fill-gst-gone', pg_temp.gst(5702));
select public.set_gst_bill_state('fill-gst-delete', '{"id": 5702, "delete": true}');
select public.allocate_gst_bill_number('gst-5703');
select public.save_shop_details('fill-details', jsonb_build_object(
    'version', (select shop_version from public.authority_state where id = 1),
    'name', 'Synthetic Filled Drinks', 'tagline', '', 'owner', 'Synthetic Proprietor', 'mobile', '',
    'address', 'Shop 57', 'gstin', '', 'fssai', '', 'show_fssai', false, 'show_gstin', true,
    'loading_minor', 150, 'reorder_level', 12));
select public.import_legacy('fill-import', alm_private.legacy_exact_plan(
    '{"meta":{"schema":3,"name":"Synthetic"},"products":[{"id":"p","item":"Cola","packetQty":24}]}',
    true, true));

create temp table file as select public.pull_changes(null, 'owner', null, 2)::jsonb as answer;
create temp table shop as select pg_temp.tables() as tables, answer -> 'rows' as rows,
    (answer ->> 'checkpoint')::bigint as checkpoint from file;
create function pg_temp.terms(p_rows jsonb, p_checkpoint bigint default null) returns jsonb
    language sql as $$
    select jsonb_build_object('checkpoint', coalesce(p_checkpoint, checkpoint),
        'digest', encode(sha256(convert_to(p_rows::text, 'UTF8')), 'hex'), 'rows', p_rows::text)
        from pg_temp.shop
$$;
create function pg_temp.fill(p_tag text, p_rows jsonb, p_checkpoint bigint default null)
    returns jsonb language sql as $$
    select public.fill_from_backup('fill-from-' || p_tag, pg_temp.terms(p_rows, p_checkpoint))
$$;
-- The file with one value changed.
create function pg_temp.spoilt(p_tag text, p_path text[], p_value jsonb) returns jsonb
    language sql as $$
    select pg_temp.fill(p_tag, jsonb_set(rows, p_path, p_value)) from pg_temp.shop
$$;

select throws_ok($$select pg_temp.fill('held', rows) from shop$$, 'ALM05',
    'invalid_terms: This server already holds bills: only an empty server can be filled from a backup. Nothing was changed.',
    'a server with a shop is not filled');
select is(pg_temp.tables(), (select tables from shop), 'and keeps it');

-- The loss.
select pg_temp.lose();
select is(alm_private.shop_records(), null, 'the server lost its data');
select pg_temp.as_role('manager');
select throws_ok($$select pg_temp.fill('manager', rows) from shop$$, 'ALM06', 'denied',
    'a Manager fills none');
select set_config('request.jwt.claims', '', true);
select throws_ok($$select pg_temp.fill('nobody', rows) from shop$$, 'ALM06', null,
    'nor does a caller without a role');
select pg_temp.as_role('owner');

select throws_ok(format('select public.fill_from_backup(%L, %L)', 'fill-bad-' || n, b.terms),
        'ALM05', 'invalid_terms: The file does not hold the rows of a whole shop. Nothing was changed.',
        'refused: ' || b.what)
    from (select * from (
            select 1, 'no terms', '{}'::jsonb
            union all select 2, 'another digest', pg_temp.terms(rows) || '{"digest": "00"}' from shop
            union all select 3, 'no checkpoint', pg_temp.terms(rows) - 'checkpoint' from shop
            union all select 4, 'a checkpoint that is no number',
                pg_temp.terms(rows) || '{"checkpoint": "many"}' from shop
            union all select 5, 'no JSON', jsonb_build_object('checkpoint', 1, 'rows', '{"owner"',
                'digest', encode(sha256(convert_to('{"owner"', 'UTF8')), 'hex'))
            union all select 6, 'a Manager''s rows', pg_temp.terms(rows - 'owner') from shop
            union all select 7, 'a bill without its lines',
                pg_temp.terms(rows #- '{owner,book,sales,0,lines}') from shop
            union all select 8, 'a product without a name',
                pg_temp.terms(rows #- '{owner,book,products,0,details,item}') from shop
        ) t(n, what, terms)) b order by b.n;
select throws_ok($$select pg_temp.spoilt('total', '{owner,book,sales,0,total}', '1')$$, 'ALM05',
    'invalid_terms: Bill #1 in the file does not add up. Nothing was changed.',
    'a bill whose lines come to another total');
select throws_ok($$select pg_temp.spoilt('stock', '{owner,book,products,0,piece_qty}', '1')$$,
    'ALM05', 'invalid_terms: The stock of Synthetic Filled Cola in the file is not what its lots hold. Nothing was changed.',
    'stock that is not what the lots hold');
select throws_ok($$select pg_temp.spoilt('next', '{owner,book,settings,next_invoice}', '3')$$,
    'ALM05', 'invalid_terms: The file''s next bill number is already used. Nothing was changed.',
    'a next number that is used');
select throws_ok($$select pg_temp.spoilt('payer', '{owner,book,receipts,0,customer}', '"nobody"')$$,
    'ALM05', 'invalid_terms: The file names a customer it does not hold. Nothing was changed.',
    'a payment of nobody');
select throws_ok($$select pg_temp.spoilt('due', '{owner,book,sales,0,due}', '1')$$, 'ALM05',
    'invalid_terms: The server''s rows would not be the file''s at owner › book › sales › row 1 › due. Nothing was changed.',
    'a figure that follows from others and does not here');
select is(alm_private.shop_records(), null, 'none of them leaves a record');
select is((select to_jsonb(t) from public.authority_state t), (select to_jsonb(t) from new_server t),
    'or a setting');
select is(alm_private.filling(), false, 'and the tables judge every row again');

-- Filled.
select is((select pg_temp.fill('done', rows) from shop), '{"done": true}'::jsonb,
    'the empty server takes the shop');
select is(pg_temp.history(), 0::bigint, 'nothing is known of changes before it');
select is(alm_private.revision(), (select greatest(s.checkpoint, n.revision) + 1000000
    from shop s, new_server n), 'its revision is far above the file''s and its own');
select isnt((select filled_at from public.authority_state where id = 1), null, 'it knows that it was filled');
select is(pg_temp.tables(), (select tables from shop), 'every table holds what it held');
select is(pg_temp.sent(), (select rows from shop), 'a device is sent the rows of the file');
select is((public.pull_projection(null) -> 'rows') - 'sales' #- '{owner,sale_costs}',
    (select rows from shop), 'by the reference pull too');
select is(pg_temp.changes(r, c), 'true', r || ' with a copy from ' || w || ' takes a full one')
    from unnest(array['owner', 'manager']) r, (select checkpoint, 'the file''s day' from shop
        union all select checkpoint + 5000, 'after it' from shop) h(c, w);
select pg_temp.as_role('owner');

-- The answer may be lost, and requests may have waited since before the loss.
select is((select pg_temp.fill('done', rows) from shop), '{"done": true}'::jsonb,
    'the same request returns its first outcome');
select throws_ok($$select pg_temp.fill('done', rows, 1) from shop$$, 'ALM01', null,
    'its ID is not used for another file');
select throws_ok($$select pg_temp.fill('again', rows) from shop$$, 'ALM05', null,
    'a second filling finds the shop');
select is((select public.request_lookup('fill-from-done', 'fill_from_backup',
    pg_temp.terms(rows) - 'rows') from shop), '{"state": "committed", "outcome": {"done": true}}'::jsonb,
    'a lookup knows it by the digest of the rows');
select is((select terms ? 'rows' from public.command_requests where request_id = 'fill-from-done'),
    false, 'the rows are not kept a second time');
select is(public.request_lookup('fill-part', 'post_sale', pg_temp.bill('part', 5701, '"0.5"', 24000)),
    '{"state": "absent", "filled": true}'::jsonb,
    'a request from before the loss is not known, and is told from one never sent');
select throws_ok($$select public.post_sale('fill-waited', pg_temp.bill('part', 5701, '"0.5"', 24000))$$,
    'ALM02', null, 'its bill is not saved twice');
select pg_temp.as_role('manager');
select is(public.request_lookup('fill-other', 'post_sale', '{}'),
    '{"state": "absent", "filled": true}'::jsonb, 'a Manager is told the same');
select pg_temp.as_role('owner');

-- The shop goes on: every number after the highest one, every rule as before.
select is((public.post_sale('fill-next', pg_temp.bill('next', 5701, '1', 24000)) ->> 'invoice')::bigint,
    (select (tables ->> 'next-bill')::bigint from shop), 'the next bill has the next number');
select is(public.save_customer('fill-next-customer', '{"id": null, "name": "Synthetic Filled Next",
    "mobile": "", "addr1": "", "addr2": ""}'), '{"created": 2}'::jsonb, 'and so has a customer');
select is(public.allocate_gst_bill_number('gst-5704'), 2::bigint,
    'a GST invoice goes on after the highest one that was saved');
select is(public.allocate_gst_bill_number('gst-5701'), 1::bigint, 'an old one keeps its own');
select lives_ok($$select public.save_gst_bill('fill-gst-edit', pg_temp.gst(5701, 1))$$,
    'and is edited as before');
select throws_ok($$select public.save_gst_bill('fill-gst-back', pg_temp.gst(5702))$$, 'ALM08', null,
    'a deleted one does not come back');
select lives_ok($$select public.record_receipt('fill-next-pay', '{"customer_id": "c57",
    "date": "2026-02-05", "amount_minor": 100, "online": false}')$$, 'a payment is taken');
select lives_ok($$select public.receive_purchase_order('fill-next-receive', jsonb_build_object(
    'po', (select max(id) from public.purchase_orders), 'date', '2026-02-05', 'today', '2026-02-05',
    'lines', '[{"quantity": 1, "rate_minor": 13500}]'::jsonb, 'remaining', '[6]'::jsonb))$$,
    'and the rest of an order');
select is((select inventory_product from public.purchase_receipts order by seq desc limit 1),
    5701::bigint, 'which names its product');
select throws_ok($$select public.save_crate('fill-split', '{"id": null, "name": "Odd",
    "price_minor": 100, "components": [{"product_id": 5702, "quantity": "0.5", "piece": false}]}')$$,
    'ALM05', null, 'a crate that would split a piece is refused');

create temp table before_cancel as select pg_temp.stock(5701) as cola;
select pg_temp.cancel('part', '-c', true);
select is((pg_temp.stock(5701) ->> 0)::bigint, (select (cola ->> 0)::bigint + 30 from before_cancel),
    'an old bill is cancelled: its 30 pieces come back');
select pg_temp.cancel('part', '-r', false);
select is(pg_temp.stock(5701), (select cola from before_cancel), 'and restored into the same lots');

-- A file from before the shop's details were kept.
select pg_temp.lose();
select pg_temp.as_role('owner');
select is((select pg_temp.fill('older', rows - 'shop') from shop), '{"done": true}'::jsonb,
    'a file without the shop''s details fills a server');
select is(pg_temp.sent() - 'shop', (select rows - 'shop' from shop), 'with all it holds');
select ok((select a.shop_details is not distinct from b.shop_details
        and a.shop_version = b.shop_version from public.authority_state a, new_server b),
    'and leaves the details the server has');

-- A server put back from its own older backup, while a device holds a later copy.
create temp table put_back as select alm_private.revision() as revision, pg_temp.sent() as rows;
select ok(pg_temp.history() > 0, 'a pull leaves a history');
select is(public.restart_changes_above((select revision + 7 from put_back)),
    (select revision + 1000007 from put_back), 'the revision goes far above the device''s');
select is(alm_private.revision(), (select revision + 1000007 from put_back), 'and stays there');
select is(pg_temp.history(), 0::bigint, 'the history of changes is gone');
select is(pg_temp.changes(r, revision + 7), 'true', r || ': the device takes a full copy')
    from put_back, unnest(array['owner', 'manager']) r;
select pg_temp.as_role('owner');
select is(pg_temp.sent(), (select rows from put_back), 'of the shop as it is');
select is(public.restart_changes_above(0), (select revision + 2000007 from put_back),
    'a number below the server''s own does not lower it');
select throws_ok(format('select public.restart_changes_above(%s)', v), 'ALM05', null, 'refused: ' || v)
    from unnest(array['null', '-1', '1000000000000001']) v;

-- Who may call what.
select is((select jsonb_object_agg(r || ' ' || f, has_function_privilege(r, f, 'execute'))
        from unnest(array['anon', 'authenticated', 'service_role']) r,
            unnest(array['public.fill_from_backup(text, jsonb)',
                'public.restart_changes_above(bigint)']) f),
    '{"anon public.fill_from_backup(text, jsonb)": false,
        "authenticated public.fill_from_backup(text, jsonb)": true,
        "service_role public.fill_from_backup(text, jsonb)": true,
        "anon public.restart_changes_above(bigint)": false,
        "authenticated public.restart_changes_above(bigint)": false,
        "service_role public.restart_changes_above(bigint)": true}'::jsonb,
    'a signed-in device may fill, only the administrator restarts the changes');
select is((select count(*) from pg_proc p where p.pronamespace = 'alm_private'::regnamespace
        and (has_function_privilege('anon', p.oid, 'execute')
            or has_function_privilege('authenticated', p.oid, 'execute'))), 0::bigint,
    'the API roles can call no private function');
select is((select proconfig @> array['statement_timeout=150s', 'lock_timeout=60s']
        from pg_proc where oid = 'public.fill_from_backup(text, jsonb)'::regprocedure), true,
    'a filling has longer than the account''s 8 seconds');

select * from finish();
rollback;
