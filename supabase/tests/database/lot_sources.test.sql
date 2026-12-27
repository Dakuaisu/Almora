-- Where a lot came from (20270104000000): an undated lot is opening stock; a receipt names its
-- order, line and the line's receipt; a count that finds more is a lot at the shortage's cost;
-- each keeps the pieces first put in it, which a first Pcs/Packet declaration converts; the book
-- names both; lots from before are read back by backfill_lot_sources, which also gives them costs.
begin;
create extension if not exists pgtap with schema extensions;
select plan(10);

select set_config('request.jwt.claims', '{"sub":"lots-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, buy_minor, stock)
    values (98801, 'Synthetic Lot Product', 100, 60, 0);
update public.products set stock = 3 where id = 98801;
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (98801, 3, 55);
select is((select array[source, first_pieces::text] from public.product_lots where product_id = 98801),
    array['opening', '3'], 'an undated lot is opening stock with the pieces put in it');

select public.save_purchase_order('lots-po', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2026-01-01","note":"","lines":[{"item":"Synthetic Lot Product","product_id":98801,"ordered":10,"rate_minor":60}]}');
create temp table lot_po as select max(id) as id from public.purchase_orders;
select public.receive_purchase_order('lots-receive-1', jsonb_build_object('po', (select id from lot_po),
    'date', '2026-01-02', 'today', '2026-01-02', 'lines', '[{"quantity":4,"rate_minor":70}]'::jsonb,
    'remaining', '[10]'::jsonb));
select public.receive_purchase_order('lots-receive-2', jsonb_build_object('po', (select id from lot_po),
    'date', '2026-01-03', 'today', '2026-01-03', 'lines', '[{"quantity":2,"rate_minor":75}]'::jsonb,
    'remaining', '[6]'::jsonb));
select is((select jsonb_agg(jsonb_build_array(source, po_id, po_line, po_receipt, first_pieces,
            unit_cost_minor) order by id)
        from public.product_lots where product_id = 98801 and received_on is not null),
    jsonb_build_array(jsonb_build_array('receipt', (select id from lot_po), 0, 0, 4, 70),
        jsonb_build_array('receipt', (select id from lot_po), 0, 1, 2, 75)),
    'each receipt''s lot names its order, line and receipt');

select public.count_stock('lots-count', '{"product_id":98801,"counted_piece_qty":11,"on_hand_piece_qty":9,"date":"2026-01-04","reason":"count"}');
select is((select array[source, first_pieces::text, unit_cost_minor::text] from public.product_lots
        where product_id = 98801 order by id desc limit 1),
    array['count', '2', '75'], 'a count that finds more is a lot at the shortage''s cost, the buy price');
select is((select e -> 'lots' from jsonb_array_elements(alm_private.owner_book() -> 'products') e
        where (e ->> 'id')::bigint = 98801),
    jsonb_build_array(jsonb_build_array(null, 3, 55, 3, 1, 3, 'opening'),
        jsonb_build_array('2026-01-02', 4, 70, 4, 1, 4, jsonb_build_array((select id from lot_po), 0, 0)),
        jsonb_build_array('2026-01-03', 2, 75, 2, 1, 2, jsonb_build_array((select id from lot_po), 0, 1)),
        jsonb_build_array('2026-01-04', 2, 75, 2, 1, 2, 'count')),
    'the book names each lot''s pieces and source after its other figures');

insert into public.checkout_terms (product_id, pack, piece_minor, case_minor) values (98801, 6, 20, 100);
select is((select jsonb_agg(first_pieces order by id) from public.product_lots where product_id = 98801),
    '[18, 24, 12, 12]'::jsonb, 'a first Pcs/Packet declaration converts the pieces first put in');

-- Lots from before: a product whose dated, costed lots match its receipts; one whose do not.
insert into public.products (id, item, sell_minor, buy_minor, stock, purchase_avg_minor)
    values (98802, 'Synthetic Old Lots', 100, 40, 0, 45), (98803, 'Synthetic Odd Lots', 100, 0, 0, null);
select public.save_purchase_order('lots-po-old', '{"supplier":{"id":null,"name":"Synthetic Depot"},"date":"2026-01-01","note":"","lines":[{"item":"Synthetic Old Lots","product_id":98802,"ordered":10,"rate_minor":50},{"item":"Synthetic Odd Lots","product_id":98803,"ordered":10,"rate_minor":30}]}');
create temp table old_po as select max(id) as id from public.purchase_orders;
select public.receive_purchase_order('lots-receive-old-1', jsonb_build_object('po', (select id from old_po),
    'date', '2026-01-02', 'today', '2026-01-02', 'lines', '[{"quantity":3},{"quantity":1}]'::jsonb,
    'remaining', '[10, 10]'::jsonb));
select public.receive_purchase_order('lots-receive-old-2', jsonb_build_object('po', (select id from old_po),
    'date', '2026-01-03', 'today', '2026-01-03', 'lines', '[{"quantity":2},{"quantity":0}]'::jsonb,
    'remaining', '[7, 9]'::jsonb));
insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor) values
    (98802, null, 5, null), (98802, '2026-01-04', 1, null),
    (98803, '2026-01-05', 2, 35);
update public.product_lots set first_pieces = null, source = null, po_id = null, po_line = null,
    po_receipt = null where product_id in (98802, 98803);
create temp table short_before as select alm_private.short_unit(98802) as unit;
select alm_private.backfill_lot_sources();
select is((select jsonb_agg(jsonb_build_array(source, po_line, po_receipt, first_pieces) order by id)
        from public.product_lots where product_id = 98802 and received_on is not null
            and received_on < '2026-01-04'),
    '[["receipt", 0, 0, 3], ["receipt", 0, 1, 2]]'::jsonb,
    'a product''s dated, costed lots are its receipts in order, with the pieces each received');
select is((select jsonb_agg(jsonb_build_array(source, first_pieces) order by id)
        from public.product_lots where product_id = 98802 and (received_on is null or received_on = '2026-01-04')),
    '[["opening", null], ["count", null]]'::jsonb,
    'its undated lot is opening stock, its dated lot without a cost a count');
select is((select unit_cost_minor from public.product_lots where product_id = 98802 and received_on = '2026-01-04'),
    (select unit from short_before), 'the old count''s lot gets the shortage''s cost');
select is((select unit_cost_minor from public.product_lots where product_id = 98802 and received_on is null),
    45::bigint, 'the old opening lot gets the average cost');
select is((select count(*) from public.product_lots where product_id = 98803 and source is not null),
    0::bigint, 'where the numbers do not match, the product''s lots keep no source');

select * from finish();
rollback;
