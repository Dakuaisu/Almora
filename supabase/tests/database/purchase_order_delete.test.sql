-- Deleting a purchase order (20270107000000): nothing received, received and unsold, partly
-- sold, sold out, counted down since, a cancelled bill restored afterwards, and stock ending
-- below zero, each with stock, the bill's cost and so its profit checked; the cost of a later
-- shortage; a product deleted since; the refusals; the log line, the books and the pulled rows.
-- Each case has its own product: 50 opening pieces at ₹70, an order received at ₹65, a later one
-- at ₹68. Mirrors alm-core tests/purchase_order_delete.rs.
begin;
create extension if not exists pgtap with schema extensions;
select plan(33);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'po-delete-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
select pg_temp.as_role('owner');
insert into public.customers (id, name) values ('po-delete-buyer', 'Synthetic Delete Buyer');
insert into public.products (id, item, sell_minor, buy_minor, stock)
    select id, 'Synthetic Delete ' || id, 12050, 7000, 0 from generate_series(98841, 98847) id;
update public.products set stock = 50 where id between 98841 and 98847;
insert into public.product_lots (product_id, remaining, unit_cost_minor)
    select id, 50, 7000 from generate_series(98841, 98847) id;

create function pg_temp.po(p_product bigint, p_tag text) returns bigint language sql as $$
    select (public.save_purchase_order('po-delete-' || p_tag, jsonb_build_object(
        'supplier', '{"id":null,"name":"Synthetic Delete Depot"}'::jsonb, 'date', '2026-01-01',
        'note', '', 'lines', jsonb_build_array(jsonb_build_object('item', 'Synthetic Delete ' || p_product,
            'product_id', p_product, 'ordered', 30, 'rate_minor', 6500)))) ->> 'created')::bigint
$$;
create function pg_temp.receive(p_po bigint, p_quantity integer, p_rate bigint, p_tag text)
    returns jsonb language sql as $$
    select public.receive_purchase_order('po-delete-' || p_tag, jsonb_build_object('po', p_po,
        'date', '2026-01-02', 'today', '2026-01-02',
        'lines', jsonb_build_array(jsonb_build_object('quantity', p_quantity, 'rate_minor', p_rate)),
        'remaining', jsonb_build_array((select ordered - received - closed from public.purchase_lines
            where po_id = p_po and position = 0))))
$$;
create function pg_temp.bill(p_product bigint, p_quantity integer, p_draft text) returns jsonb
    language sql as $$
    select public.post_sale('po-delete-' || p_draft, jsonb_build_object('draft_id', 'tap:' || p_draft || '-1',
        'lines', jsonb_build_array(jsonb_build_object('product_id', p_product,
            'quantity', p_quantity, 'unit_price_minor', 12050)),
        'customer_id', 'po-delete-buyer', 'customer', 'Synthetic Delete Buyer', 'date', '2026-01-03'))
$$;
create function pg_temp.delete(p_po bigint, p_tag text) returns jsonb language sql as $$
    select public.delete_purchase_order('po-delete-' || p_tag, jsonb_build_object('po', p_po,
        'edits', (select edits from public.purchase_orders where id = p_po)))
$$;
create function pg_temp.stock(p_product bigint) returns jsonb language sql as $$
    select jsonb_build_array((select piece_qty from public.products where id = p_product),
        (select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = p_product))
$$;
create function pg_temp.sold(p_draft text) returns jsonb language sql as $$
    select jsonb_build_array(total_minor, cost_minor) from public.sales where draft_id = 'tap:' || p_draft || '-1'
$$;
create function pg_temp.shorts(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(sh.position, sh.piece_qty, sh.unit_cost_minor) order by sh.position)
        from public.sale_line_shorts sh join public.sales s on s.id = sh.sale_id
        where s.draft_id = 'tap:' || p_draft || '-1'
$$;

-- Nothing received.
create temp table nothing as select pg_temp.po(98841, 'nothing') as po;
select is(pg_temp.delete((select po from nothing), 'nothing-delete'), '{"done": true}'::jsonb,
    'an order nothing was received on is deleted');
select ok((select deleted and edits = 1 from public.purchase_orders where id = (select po from nothing))
        and pg_temp.stock(98841) = '[50, [50]]'::jsonb,
    'it is kept, flagged, its count raised, and stock is not affected');
select throws_ok($$select pg_temp.delete((select po from nothing), 'nothing-again')$$, 'ALM07', null,
    'a deleted order is not found');
select is((select subject from public.activity where kind = 'po-delete' order by id desc limit 1),
    alm_private.po_number((select po from nothing)) || ' Synthetic Delete Depot',
    'the log names the order and its supplier');

-- Received and unsold.
create temp table unsold as select pg_temp.po(98842, 'unsold') as po;
select pg_temp.receive((select po from unsold), 10, 6500, 'unsold-receive');
select pg_temp.delete((select po from unsold), 'unsold-delete');
select is(pg_temp.stock(98842), '[50, [50, 0]]'::jsonb,
    'received and unsold: stock goes back down, the lot stays empty');
select throws_ok($$select pg_temp.receive((select po from unsold), 1, 6500, 'unsold-after')$$,
    'ALM07', null, 'a deleted order takes no receipt');
select throws_ok($$select public.close_purchase_order('po-delete-unsold-close',
        jsonb_build_object('po', (select po from unsold), 'remaining', '[20]'::jsonb))$$,
    'ALM07', null, 'nor a close');

-- Partly sold, a later lot covering the bill's pieces.
create temp table partly as select pg_temp.po(98843, 'partly') as po;
select pg_temp.receive((select po from partly), 10, 6500, 'partly-receive');
select pg_temp.bill(98843, 55, 'partly-bill');
create temp table partly_sold as select pg_temp.sold('partly-bill') as sold;
select is((select sold from partly_sold) -> 1, to_jsonb(50 * 7000 + 5 * 6500),
    'the bill took 50 opening pieces and 5 of the order''s');
select pg_temp.receive(pg_temp.po(98843, 'partly-later'), 20, 6800, 'partly-later-receive');
select pg_temp.delete((select po from partly), 'partly-delete');
select is(pg_temp.stock(98843), '[15, [0, 0, 15]]'::jsonb,
    'partly sold: the order''s 10 leave stock and the later lot gives the bill its 5');
select is(pg_temp.shorts('partly-bill'), null, 'the bill is short of nothing');
select is(pg_temp.sold('partly-bill'), (select sold from partly_sold),
    'the bill keeps its total and cost, and so its profit');
select ok((select frozen from public.sale_lines l join public.sales s on s.id = l.sale_id
        where s.draft_id = 'tap:partly-bill-1' and l.position = 0), 'the moved line is frozen');

-- Sold out.
create temp table sold_out as select pg_temp.po(98844, 'out') as po;
select pg_temp.receive((select po from sold_out), 10, 6500, 'out-receive');
select pg_temp.bill(98844, 60, 'out-bill');
create temp table out_sold as select pg_temp.sold('out-bill') as sold;
select pg_temp.receive(pg_temp.po(98844, 'out-later'), 20, 6800, 'out-later-receive');
select pg_temp.delete((select po from sold_out), 'out-delete');
select is(pg_temp.stock(98844), '[10, [0, 0, 10]]'::jsonb,
    'sold out: the later lot covers the 10 the bill took');
select is(pg_temp.sold('out-bill'), (select sold from out_sold), 'the bill keeps its cost');

-- Counted down since.
select pg_temp.bill(98845, 50, 'counted-bill');
create temp table counted as select pg_temp.po(98845, 'counted') as po;
select pg_temp.receive((select po from counted), 10, 6500, 'counted-receive');
select public.count_stock('po-delete-count', '{"product_id":98845,"counted_piece_qty":7,"on_hand_piece_qty":10,"date":"2026-01-04","reason":"count"}');
create temp table counted_sold as select pg_temp.sold('counted-bill') as sold;
select pg_temp.delete((select po from counted), 'counted-delete');
select is((select jsonb_build_array(piece_qty, count_short_qty) from public.products where id = 98845),
    '[-3, 3]'::jsonb, 'counted down since: the 3 the count took are the count''s shortage');
select is(pg_temp.sold('counted-bill'), (select sold from counted_sold), 'the bill keeps its cost');

-- A bill cancelled before the delete and restored after it.
create temp table restored as select pg_temp.po(98846, 'restored') as po;
select pg_temp.receive((select po from restored), 10, 6500, 'restored-receive');
select pg_temp.bill(98846, 55, 'restored-bill');
create temp table restored_sold as select pg_temp.sold('restored-bill') as sold;
select public.set_sale_cancelled('po-delete-restored-cancel', '{"draft_id":"tap:restored-bill-1","cancel":true}');
select pg_temp.delete((select po from restored), 'restored-delete');
select is(pg_temp.stock(98846), '[50, [50, 0]]'::jsonb,
    'the cancelled bill''s pieces were back in the lot, and go with it');
select public.set_sale_cancelled('po-delete-restored-restore', '{"draft_id":"tap:restored-bill-1","cancel":false}');
select is(pg_temp.stock(98846), '[-5, [0, 0]]'::jsonb,
    'restored, the bill takes its 50 back and is short of the 5 the empty lot held');
select is(pg_temp.shorts('restored-bill'), jsonb_build_array(jsonb_build_array(0, 5,
        alm_private.short_unit(98846))), 'at the shortage''s cost');
select is(pg_temp.sold('restored-bill'), (select sold from restored_sold), 'the bill keeps its cost');

-- Stock ending below zero.
create temp table below as select pg_temp.po(98847, 'below') as po;
select pg_temp.receive((select po from below), 10, 6500, 'below-receive');
select pg_temp.bill(98847, 58, 'below-bill');
create temp table below_sold as select pg_temp.sold('below-bill') as sold;
select pg_temp.delete((select po from below), 'below-delete');
select is(pg_temp.stock(98847), '[-8, [0, 0]]'::jsonb, 'stock ends below zero');
select is(pg_temp.shorts('below-bill'), '[[0, 8, 6500]]'::jsonb,
    'the bill''s pieces are short at the cost they were sold at');
select is(pg_temp.sold('below-bill'), (select sold from below_sold), 'the bill keeps its cost');

-- The order's rate goes with it: a product without a buy price prices a shortage at its newest
-- lot's rate, which is the opening stock's again.
insert into public.products (id, item, sell_minor, buy_minor, stock)
    values (98848, 'Synthetic Delete 98848', 12050, 0, 0), (98849, 'Synthetic Delete 98849', 12050, 0, 0);
update public.products set stock = 50 where id = 98848;
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (98848, 50, 2000);
create temp table priced as select pg_temp.po(98848, 'priced') as po;
select pg_temp.receive((select po from priced), 10, 0, 'priced-receive');
select is(alm_private.short_unit(98848), 6500::bigint,
    'received at no rate, a shortage costs the order''s');
select pg_temp.delete((select po from priced), 'priced-delete');
select is(alm_private.short_unit(98848), 2000::bigint,
    'once it is deleted, a shortage costs the opening stock''s rate');

-- A product deleted since its goods were received has no stock to give back.
create temp table gone as select pg_temp.po(98849, 'gone') as po;
select pg_temp.receive((select po from gone), 30, 6500, 'gone-receive');
select lives_ok($$select public.delete_product('po-delete-gone-product', '{"id":98849}')$$,
    'a product whose order is complete is deleted');
select is(pg_temp.delete((select po from gone), 'gone-delete'), '{"done": true}'::jsonb,
    'and then its order');

-- Refusals.
create temp table stale as select pg_temp.po(98847, 'stale') as po;
select throws_ok($$select public.delete_purchase_order('po-delete-stale-count',
        jsonb_build_object('po', (select po from stale), 'edits', 3))$$, 'ALM03', null,
    'another count is a stale review');
select throws_ok($$select public.delete_purchase_order('po-delete-uncounted',
        jsonb_build_object('po', (select po from stale)))$$, 'ALM03', null, 'and so is none');
select pg_temp.receive((select po from stale), 2, 6500, 'stale-receive');
update public.product_lots set source = null, po_id = null, po_line = null, po_receipt = null
    where source = 'receipt' and po_id = (select po from stale);
select throws_ok($$select pg_temp.delete((select po from stale), 'untraceable')$$, 'ALM05',
    'invalid_terms: This order''s goods can''t be traced in stock, so it can''t be deleted.',
    'an order whose goods cannot be traced is refused in the HTML''s words');
select pg_temp.as_role('manager');
select throws_ok($$select pg_temp.delete((select po from stale), 'manager')$$, 'ALM06', null,
    'a Manager may not delete an order');
select pg_temp.as_role('owner');

-- The books and the pulled rows.
select is((select e -> 'deleted' from jsonb_array_elements(alm_private.owner_book() #> '{purchasing,orders}') e
        where (e ->> 'id')::bigint = (select po from below)), 'true'::jsonb,
    'the Owner''s book names the deleted order');
select ok(not exists (select 1 from jsonb_array_elements(public.pull_projection(null) #> '{rows,owner,purchase_orders}') e
        where (e ->> 'id')::bigint in (select po from below union select po from nothing)),
    'and the Owner''s order rows leave it out');

select * from finish();
rollback;
