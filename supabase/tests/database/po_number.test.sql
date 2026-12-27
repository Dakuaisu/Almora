-- The activity log's order numbers (20270106010000): "PO-" and the order's id + 1, padded to
-- three digits and never cut, as the core and poNoStr (L6248) write them.
begin;
create extension if not exists pgtap with schema extensions;
select plan(3);

select is(alm_private.po_number(0), 'PO-001', 'a short number is padded to three digits');
select is(alm_private.po_number(999), 'PO-1000', 'a long number is not cut');

select set_config('request.jwt.claims', '{"sub":"po-number-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, buy_minor, stock)
    values (98831, 'Synthetic Long Order Item', 100, 60, 0);
insert into public.suppliers (id, name) values (98831, 'Synthetic Long Depot');
insert into public.purchase_orders (id, supplier_id, supplier_name, order_date)
    values (999, 98831, 'Synthetic Long Depot', '2026-01-01');
insert into public.purchase_lines (po_id, position, item, product_id, ordered, rate_minor)
    values (999, 0, 'Synthetic Long Order Item', 98831, 4, 60);
select public.receive_purchase_order('po-number-receive', jsonb_build_object('po', 999,
    'date', '2026-01-02', 'today', '2026-01-02', 'lines', '[{"quantity":1,"rate_minor":60}]'::jsonb,
    'remaining', '[4]'::jsonb));
select is((select subject from public.activity where kind = 'grn' order by id desc limit 1),
    'PO-1000 Synthetic Long Depot', 'the receipt''s log line names the whole number');

select * from finish();
rollback;
