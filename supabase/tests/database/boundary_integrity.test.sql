begin;
select plan(12);
select set_config('request.jwt.claims', '{"sub":"boundary-owner","app_metadata":{"role":"owner"}}', true);

-- A priced packet is received when half a packet is still on hand.
insert into public.products (id, item, sell_minor, stock, purchase_item, purchase_buy_minor)
    values (8001, 'Synthetic six-pack', 15000, 0, 'Synthetic six-pack', 6000);
insert into public.checkout_terms values (8001, 6, 2500, 15000);
update public.products set piece_qty = 3 where id = 8001;
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (8001, 0, 6000, 3, 6);
select public.save_purchase_order('avg-po', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2025-04-30","note":"","lines":[{"item":"Synthetic six-pack","product_id":8001,"ordered":2,"rate_minor":12000}]}');
select throws_ok($$ select public.delete_product('in-use', '{"id":8001}') $$,
    'ALM08', 'invalid_state: product in use', 'a product awaiting receipt retains its identity');
select public.receive_purchase_order('avg-receive', jsonb_build_object('po',
    (select max(id) from public.purchase_orders), 'date', '2025-04-30',
    'lines', '[{"quantity":1,"rate_minor":12000}]'::jsonb, 'remaining', '[2]'::jsonb));
select is((select purchase_avg_minor from public.products where id = 8001), 10000::bigint,
    'average weights 3 pieces at 60 and 6 pieces at 120');
select public.save_purchase_order('fallback-po', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2025-04-30","note":"","lines":[{"item":"Synthetic six-pack","product_id":8001,"ordered":1,"rate_minor":0}]}');
select public.receive_purchase_order('fallback-receive', jsonb_build_object('po',
    (select max(id) from public.purchase_orders), 'date', '2025-04-30',
    'lines', '[{"quantity":1,"rate_minor":0}]'::jsonb, 'remaining', '[1]'::jsonb));
select is((select unit_cost_minor from public.product_lots where product_id = 8001 order by id desc limit 1),
    10000::bigint, 'the later unpriced order receives a lot at the exact average');
select set_config('request.jwt.claims', '{"sub":"boundary-manager","app_metadata":{"role":"manager"}}', true);
select public.receive_purchase_order('qty-receive', jsonb_build_object('po',
    (select min(id) from public.purchase_orders), 'date', '2025-04-30',
    'lines', '[{"quantity":1}]'::jsonb, 'remaining', '[1]'::jsonb));
select is((select sum(rate_minor * quantity) from public.purchase_receipts where po_id = (select min(id) from public.purchase_orders)),
    24000::numeric, 'both receipts against the priced order contribute the order rate');

select set_config('request.jwt.claims', '{"sub":"boundary-owner","app_metadata":{"role":"owner"}}', true);
select public.allocate_gst_bill_number('gst-8003');
create temp table gst_fixture as select jsonb_build_object('bill', jsonb_build_object('id', 8003,
    'number', (select number from public.gst_bills where id = 'gst-8003'), 'customer', 'Synthetic GST Buyer',
    'date', '2025-04-30', 'cancelled', false, 'lines',
    '[{"item":"Synthetic Soda","unit":"Piece","quantity":1,"amount":6250,"inclusive_rate":6250,"gst_basis_points":1800,"packet_qty":1,"hsn":""}]'::jsonb)) terms;
select lives_ok($$ select public.save_gst_bill('fractional-gst', terms) from gst_fixture $$,
    'a total with paise saves: the invoice rounds it off');
select is((select (body #>> '{lines,0,amount}')::bigint from public.gst_bills where id = 'gst-8003'),
    6250::bigint, 'the paise are kept as typed');
update gst_fixture set terms = jsonb_set(jsonb_set(terms, '{bill,lines,0,amount}', '6300'), '{bill,lines,0,inclusive_rate}', '6300');
select throws_ok($$ select public.save_gst_bill('other-gst-create', terms) from gst_fixture $$,
    'ALM03', 'stale_review', 'a second create cannot replace a saved body');
select lives_ok($$ select public.save_gst_bill('edit-gst', jsonb_set(terms, '{previous}', '1')) from gst_fixture $$,
    'an edit from the version it saw saves');

-- A deterministic test clock in this rolled-back fixture, without changing the ledger revision.
create or replace function alm_private.shop_today() returns date language sql stable set search_path = ''
    as $$ select pg_catalog.current_setting('alm.test_shop_day')::date $$;
select public.save_cash_day('day-one', '{"id":null,"date":"2025-04-30","amounts":{"cash":100,"paytm":0,"phonepe":0,"goods":0,"misc":0,"salary":0,"debt":0}}');
select public.save_cash_day('day-two', '{"id":null,"date":"2025-05-01","amounts":{"cash":200,"paytm":0,"phonepe":0,"goods":0,"misc":0,"salary":0,"debt":0}}');
select set_config('request.jwt.claims', '{"sub":"boundary-manager","app_metadata":{"role":"manager"}}', true);
select set_config('alm.test_shop_day', '2025-04-30', true);
create temp table held as select public.pull_changes(null, 'manager') as body;
select is((select body #>> '{rows,manager,book,cash_days,0,date}' from held), '2025-04-30', 'first Manager day');
select set_config('alm.test_shop_day', '2025-05-01', true);
select is((select public.pull_changes((body ->> 'checkpoint')::bigint, 'manager') #>> '{rows,manager,book,cash_days,0,date}' from held),
    '2025-05-01', 'equal checkpoint after midnight contains the new permitted day');
select set_config('alm.test_shop_day', '2025-05-02', true);
select is((select public.pull_changes((body ->> 'checkpoint')::bigint, 'manager')::jsonb #> '{rows,manager,book,cash_days}' from held),
    '[]'::jsonb, 'an open day retains no stale cash figures');
select set_config('request.jwt.claims', '{"sub":"boundary-owner","app_metadata":{"role":"owner"}}', true);
select is(jsonb_array_length(public.pull_changes(null, 'owner')::jsonb #> '{rows,owner,book,cash_days}'), 2, 'Owner history is unchanged');
select * from finish();
rollback;
