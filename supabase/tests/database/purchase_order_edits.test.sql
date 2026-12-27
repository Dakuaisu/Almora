-- A purchase order's edits count (20270106000000): save_purchase_order with a `po` saves the PO
-- form over a Pending order opened at that count; a stale count or an order no longer Pending is
-- a stale review and nothing is saved; a receipt, a close and a supplier rename each raise the
-- count once; both roles' books name it once above 0. Mirrors alm-core `edit_purchase_order`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(14);

select set_config('request.jwt.claims', '{"sub":"edits-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, buy_minor, stock)
    values (98821, 'Synthetic Edit Lime', 100, 60, 0), (98822, 'Synthetic Edit Soda', 100, 60, 0);
create function pg_temp.order_row() returns jsonb language sql as $$
    select e from jsonb_array_elements(alm_private.owner_book() #> '{purchasing,orders}') e
        where (e ->> 'id')::bigint = (select max(id) from public.purchase_orders)
$$;
create function pg_temp.edit(p_request text, p_edits integer, p_supplier text) returns jsonb
    language sql as $$
    select public.save_purchase_order(p_request, jsonb_build_object('po',
        (select max(id) from public.purchase_orders), 'edits', p_edits,
        'supplier', jsonb_build_object('id', null, 'name', p_supplier), 'date', '2026-01-02',
        'note', 'edited', 'lines', '[{"item":"Synthetic Edit Soda","product_id":98822,"ordered":6,"rate_minor":40},
            {"item":"","product_id":null,"ordered":1,"rate_minor":0}]'::jsonb))
$$;

select public.save_purchase_order('edits-new', '{"supplier":{"id":null,"name":"Synthetic Edit Depot"},"date":"2026-01-01","note":"","lines":[{"item":"Synthetic Edit Lime","product_id":98821,"ordered":4,"rate_minor":60}]}');
select ok(not pg_temp.order_row() ? 'edits', 'a new order names no edits count');
select is(pg_temp.edit('edits-1', 0, 'Synthetic Edit Wholesale'), '{"done": true}'::jsonb,
    'the form saves over a Pending order opened at its count');
select is((select jsonb_build_array(o.supplier_name, o.order_date, o.note, o.edits, jsonb_agg(
            jsonb_build_array(l.item, l.ordered, l.rate_minor) order by l.position))
        from public.purchase_orders o join public.purchase_lines l on l.po_id = o.id
        where o.id = (select max(id) from public.purchase_orders)
        group by o.id),
    '["Synthetic Edit Wholesale", "2026-01-02", "edited", 1, [["Synthetic Edit Soda", 6, 40]]]'::jsonb,
    'its supplier, date, note and lines are the form''s, a blank row dropped, and the count rises');
select is(pg_temp.edit('edits-1', 0, 'Synthetic Edit Wholesale'), '{"done": true}'::jsonb,
    'the same request replays as saved');
select is((select edits from public.purchase_orders where id = (select max(id) from public.purchase_orders)),
    1::bigint, 'a replay changes nothing');
select throws_ok($$select pg_temp.edit('edits-stale', 0, 'Synthetic Other')$$, 'ALM03', null,
    'an order changed since the form opened is a stale review');
select is((select supplier_name from public.purchase_orders where id = (select max(id) from public.purchase_orders)),
    'Synthetic Edit Wholesale', 'and nothing is saved');
select throws_ok($$select public.save_purchase_order('edits-uncounted', jsonb_build_object('po',
        (select max(id) from public.purchase_orders), 'supplier', '{"id":null,"name":"Synthetic Other"}'::jsonb,
        'date', '2026-01-02', 'note', '', 'lines', '[{"item":"Synthetic Edit Soda","product_id":98822,"ordered":1,"rate_minor":40}]'::jsonb))$$,
    'ALM03', null, 'an edit without a count is a stale review');
select throws_ok($$select public.save_purchase_order('edits-null', jsonb_build_object('po',
        (select max(id) from public.purchase_orders), 'edits', null,
        'supplier', '{"id":null,"name":"Synthetic Other"}'::jsonb,
        'date', '2026-01-02', 'note', '', 'lines', '[{"item":"Synthetic Edit Soda","product_id":98822,"ordered":1,"rate_minor":40}]'::jsonb))$$,
    'ALM03', null, 'an edit with a null count is a stale review');

select public.receive_purchase_order('edits-receive', jsonb_build_object('po',
    (select max(id) from public.purchase_orders), 'date', '2026-01-03', 'today', '2026-01-03',
    'lines', '[{"quantity":2,"rate_minor":0}]'::jsonb, 'remaining', '[6]'::jsonb));
select is(pg_temp.order_row() -> 'edits', '2'::jsonb, 'a receipt raises the count, and the book names it');
select throws_ok($$select pg_temp.edit('edits-received', 2, 'Synthetic Edit Wholesale')$$, 'ALM03', null,
    'an order no longer Pending is a stale review');
select public.close_purchase_order('edits-close', jsonb_build_object('po',
    (select max(id) from public.purchase_orders), 'remaining', '[4]'::jsonb));
select is((select edits from public.purchase_orders where id = (select max(id) from public.purchase_orders)),
    3::bigint, 'closing the rest raises it');
select public.add_supplier('edits-rename', jsonb_build_object('id',
    (select supplier_id from public.purchase_orders where id = (select max(id) from public.purchase_orders)),
    'name', 'Synthetic Edit Renamed', 'mobile', '', 'note', ''));
select is((select edits from public.purchase_orders where id = (select max(id) from public.purchase_orders)),
    4::bigint, 'renaming its supplier raises it');

select set_config('request.jwt.claims', '{"sub":"edits-manager","app_metadata":{"role":"manager"}}', true);
select is((select e -> 'edits' from jsonb_array_elements(
        public.pull_projection(null) #> '{rows,manager,book,purchasing,orders}') e
        where (e ->> 'id')::bigint = (select max(id) from public.purchase_orders)),
    '4'::jsonb, 'a Manager''s book names it too');

select * from finish();
rollback;
