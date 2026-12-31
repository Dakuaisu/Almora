-- Amounts below zero (20270113000000, DEC-044): goods that come back on a bill's line and in a
-- crate, sold again, edited, cancelled and restored; more than was ever sold; what the shortage was
-- owed; a purchase order deleted after a return; money given back on a bill in each mode, as a
-- payment and in the Cash Book; a GST line; the activity log's words; what is still refused; old
-- backups. Mirrors alm-core `tests/returns.rs` and the conformance cases of returns.
begin;
create extension if not exists pgtap with schema extensions;
select no_plan();

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'below-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.line(p_product bigint, p_quantity jsonb, p_price bigint,
    p_more jsonb default '{}') returns jsonb language sql as $$
    select jsonb_build_array(jsonb_build_object('product_id', p_product, 'quantity', p_quantity,
        'unit_price_minor', p_price) || p_more)
$$;
create function pg_temp.bill(p_draft text, p_lines jsonb, p_more jsonb default '{}')
    returns jsonb language sql as $$
    select jsonb_build_object('draft_id', 'tap:' || p_draft || '-1', 'lines', p_lines,
        'customer_id', 'c54', 'customer', 'Synthetic Return Buyer', 'date', '2026-02-01',
        'paid_minor', 0) || p_more
$$;
create function pg_temp.post(p_draft text, p_lines jsonb, p_more jsonb default '{}')
    returns jsonb language sql as $$
    select public.post_sale('below-' || p_draft, pg_temp.bill(p_draft, p_lines, p_more))
$$;
create function pg_temp.edit(p_draft text, p_tag text, p_lines jsonb) returns jsonb language sql as $$
    select public.edit_sale('below-' || p_draft || p_tag, pg_temp.bill(p_draft, p_lines)
        || jsonb_build_object('revision', (select edits from public.sales
            where draft_id = 'tap:' || p_draft || '-1')))
$$;
create function pg_temp.cancel(p_draft text, p_tag text, p_cancel boolean) returns jsonb
    language sql as $$
    select public.set_sale_cancelled('below-' || p_draft || p_tag,
        jsonb_build_object('draft_id', 'tap:' || p_draft || '-1', 'cancel', p_cancel))
$$;
-- Quantity, pieces, amount and cost of each line.
create function pg_temp.held(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(l.quantity, l.piece_qty, l.amount_minor, l.cost_minor)
            order by l.position)
        from public.sale_lines l join public.sales s on s.id = l.sale_id
        where s.draft_id = 'tap:' || p_draft || '-1'
$$;
-- The stock on hand and what each lot holds.
create function pg_temp.stock(p_product bigint) returns jsonb language sql as $$
    select jsonb_build_array((select piece_qty from public.products where id = p_product),
        (select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = p_product))
$$;
create function pg_temp.shorts(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(sh.piece_qty, sh.unit_cost_minor) order by sh.position)
        from public.sale_line_shorts sh join public.sales s on s.id = sh.sale_id
        where s.draft_id = 'tap:' || p_draft || '-1'
$$;
-- The newest entry of a kind: amount and detail.
create function pg_temp.logged(p_kind text) returns jsonb language sql as $$
    select jsonb_build_array(amount_minor, detail) from public.activity where kind = p_kind
        order by id desc limit 1
$$;
create function pg_temp.owes() returns bigint language sql as $$
    select alm_private.customer_balance('c54')
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, mrp_minor, buy_minor, stock, purchase_item) values
    (5401, 'Synthetic Return Cola', 24000, 1200, 14437, 0, 'Synthetic Return Cola'),
    (5402, 'Synthetic Return Juice', 10000, 2500, 5000, 0, 'Synthetic Return Juice'),
    (5403, 'Synthetic Return Order', 12050, null, 7000, 0, 'Synthetic Return Order'),
    (5404, 'Synthetic Return Loose', 1001, 300, 0, 0, null),
    (5405, 'Synthetic Return Short', 1000, null, 300, 0, null);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (5401, 24, 1200, 24000), (5402, 5, 2500, 10000), (5404, 4, 300, 1001);
update public.products set piece_qty = 240 where id = 5401;
update public.products set piece_qty = 50 where id = 5402;
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (5401, 0, 12000, 240, 24), (5402, 0, 4000, 50, 5);
insert into public.customers (id, name) values ('c54', 'Synthetic Return Buyer');

select is((select count(*) from pg_proc p where p.pronamespace = 'alm_private'::regnamespace
        and (has_function_privilege('anon', p.oid, 'execute')
            or has_function_privilege('authenticated', p.oid, 'execute'))), 0::bigint,
    'the API roles can call no private function');
select is((select count(*) from pg_proc where proname = 'patch_function'), 0::bigint,
    'the migration leaves no patching function');
select is((select array_agg(alm_private.floor_div(a, b) order by n) from unnest(
        array[3, -1, -3, -4, 0]::numeric[], array[2, 2, 2, 2, 3]::numeric[]) with ordinality t(a, b, n)),
    array[1, -1, -2, -2, 0]::numeric[], 'a division rounds down, also below zero');
select is((select array_agg(alm_private.term_signed(v) order by n)
        from unnest(array['-2', '"-0.5"', '2', '"0.5"', '-0.5', '"-0.50"', '"--1"', '"-2"', '"-"',
            '-4294967296', '0', 'null', 'false']::jsonb[]) with ordinality t(v, n)),
    array[-2, -0.5, 2, 0.5, null, null, null, null, null, null, 0, null, null]::numeric[],
    'a quantity below zero has one spelling too');

-- Goods sold come back into the lot they left, at its rate.
select pg_temp.post('sold', pg_temp.line(5401, '10', 24000));
select is(pg_temp.stock(5401), '[0, [0]]'::jsonb, 'ten packets of 24 are sold');
select pg_temp.as_role('manager');
select is(pg_temp.post('back', pg_temp.line(5401, '-4', 24000)) - 'draft_id' - 'invoice',
    '{"quantity": -4, "total_minor": -96000}'::jsonb, 'a Manager takes four back: a credit');
select is(pg_temp.logged('bill-save'), '[-96000, "returned ₹-960"]'::jsonb, 'the log says so');
select ok(not (public.pull_projection(null)::text ~ 'cost_basis|unit_cost_minor|cost_minor|-48000'),
    'and the Manager''s book carries no cost');
select pg_temp.as_role('owner');
select is(pg_temp.held('back'), '[[-4, -96, -96000, -48000]]'::jsonb,
    'the line, its pieces, its amount and its cost are below zero');
select is(pg_temp.stock(5401), '[96, [96]]'::jsonb,
    'the pieces are back in the lot, worth the 48000 the line''s cost gives up');
select is((select jsonb_agg(jsonb_build_array(a.quantity, a.piece_qty, a.cost_minor))
        from public.sale_line_lots a join public.sales s on s.id = a.sale_id
        where s.draft_id = 'tap:back-1'), '[[-4, -96, -48000]]'::jsonb, 'held as the line''s own');
select is((select e -> 'lines' from jsonb_array_elements(
        public.pull_projection(null) #> '{rows,owner,book,sales}') e where e ->> 'draft' = 'tap:back-1'),
    '[[5401, -4]]'::jsonb, 'the book names the quantity as entered');

-- Sold again, then cancelled and restored: no bill's cost moves.
select pg_temp.post('again', pg_temp.line(5401, '2', 24000));
select is(pg_temp.stock(5401), '[48, [48]]'::jsonb, 'two of the four are sold again');
select pg_temp.cancel('back', '-c', true);
select ok(pg_temp.stock(5401) = '[-48, [0]]'::jsonb and pg_temp.shorts('again') = '[[48, 12000]]'::jsonb,
    'cancelled, the later bill is short of what it took, at the lot''s rate');
select ok(pg_temp.held('again') = '[[2, 48, 48000, 24000]]'::jsonb
        and pg_temp.held('back') = '[[-4, -96, -96000, -48000]]'::jsonb, 'both bills keep their cost');
select pg_temp.cancel('back', '-r', false);
select ok(pg_temp.stock(5401) = '[48, [48]]'::jsonb and pg_temp.shorts('again') is null,
    'restored, the pieces are back and cover it');

-- Edited: fewer back, then a sale, then a return again.
select pg_temp.edit('back', '-e1', pg_temp.line(5401, '-1', 24000, '{"keep": 0}'));
select ok(pg_temp.held('back') = '[[-1, -24, -24000, -12000]]'::jsonb
        and pg_temp.stock(5401) = '[-24, [0]]'::jsonb and pg_temp.shorts('again') = '[[24, 12000]]'::jsonb,
    'one packet back instead of four takes three out again, one of them sold');
select pg_temp.edit('back', '-e2', pg_temp.line(5401, '1', 24000, '{"keep": 0}'));
select ok(pg_temp.held('back') = '[[1, 24, 24000, 12000]]'::jsonb
        and pg_temp.stock(5401) = '[-72, [0]]'::jsonb and pg_temp.shorts('again') = '[[48, 12000]]'::jsonb
        and pg_temp.shorts('back') = '[[24, 14437]]'::jsonb, 'as a sale it takes its own packet');
select is(pg_temp.logged('bill-edit'), '[24000, ""]'::jsonb, 'nothing of it is below zero now');
select pg_temp.edit('back', '-e3', pg_temp.line(5401, '-2', 24000, '{"keep": 0}'));
select ok(pg_temp.held('back') = '[[-2, -48, -48000, -24000]]'::jsonb
        and pg_temp.stock(5401) = '[0, [0, 0]]'::jsonb and pg_temp.shorts('again') is null
        and pg_temp.shorts('back') is null,
    'and as a return of two again it covers what the later bill is short');
select is(pg_temp.logged('bill-edit'), '[-48000, "returned ₹-480"]'::jsonb, 'the log says so');
select is((select jsonb_build_array(source, first_pieces, unit_cost_minor, received_on)
        from public.product_lots where product_id = 5401 order by id desc limit 1),
    '["return", 48, 12000, "2026-02-01"]'::jsonb, 'as a lot of its own at the shortage''s cost');

-- Half a crate and half a packet.
select is(pg_temp.post('crate', '[]', '{"loading_minor": 100, "crates": [{"name": "Synthetic Return Mix",
        "rate_minor": 30001, "quantity": "-0.5", "components": [
            {"product_id": 5401, "quantity": 1, "piece": false},
            {"product_id": 5401, "quantity": 6, "piece": true}]}]}') ->> 'total_minor', '-15062',
    'half a crate at 30001 is -15000, and loading at 100 on 0.625 packets -62: halves go up');
select is(pg_temp.held('crate'), '[[-12, -12, 0, -6000], [-3, -3, 0, -1500]]'::jsonb,
    'each component comes back at its cost');
select is(pg_temp.logged('bill-save'), '[-15062, "returned ₹-150"]'::jsonb, 'the crate''s amount is logged');
select pg_temp.post('half', pg_temp.line(5401, '"-0.5"', 24000));
select ok(pg_temp.held('half') = '[[-0.5, -12, -12000, -6000]]'::jsonb
        and pg_temp.stock(5401) = '[27, [27, 0]]'::jsonb, 'half a packet is 12 pieces back');
select is(pg_temp.post('paisa', pg_temp.line(5404, '"-0.5"', 1001)) ->> 'total_minor', '-500',
    'a line of -500.5 paise is -500');
create temp table saved_crate as select (public.save_crate('below-save-crate', '{"id": null,
    "name": "Synthetic Return Saved", "price_minor": 30000,
    "components": [{"product_id": 5401, "quantity": 1, "piece": false},
        {"product_id": 5401, "quantity": 2, "piece": true}]}') ->> 'created')::bigint as id;
update public.authority_state set loading_minor = 240 where id = 1;
create function pg_temp.sell(p_draft text, p_quantity integer, p_paid bigint) returns jsonb
    language sql as $$
    select public.sell_crate('below-' || p_draft, jsonb_build_object('draft_id', 'tap:' || p_draft || '-1',
        'template', c.id, 'quantity', p_quantity, 'customer_id', 'c54',
        'customer', 'Synthetic Return Buyer', 'date', '2026-02-01', 'paid_minor', p_paid,
        'rate_minor', 30000, 'components', '[{"product_id": 5401, "quantity": 1, "piece": false},
            {"product_id": 5401, "quantity": 2, "piece": true}]'::jsonb)) from saved_crate c
$$;
select pg_temp.as_role('manager');
select is(pg_temp.sell('saved', -1, -30260) ->> 'total_minor', '-30260',
    'a Manager takes a saved crate back and pays it out');
select pg_temp.as_role('owner');
select is(pg_temp.logged('bill-save'), '[-30260, "returned ₹-300, paid ₹-303"]'::jsonb,
    'the log names both');
select is((select sum(cost_minor) from public.sale_lines where product_id = 5401)::bigint
        + (select sum(piece_qty * unit_cost_minor / pack_size) from public.product_lots
            where product_id = 5401)::bigint, 120000::bigint,
    'the bills'' cost and the stock''s value still add up to the opening stock''s');

-- More than was ever sold: a lot of its own at the last buy price.
select pg_temp.post('more', pg_temp.line(5402, '-2', 10000));
select ok(pg_temp.held('more') = '[[-2, -10, -20000, -10000]]'::jsonb
        and pg_temp.stock(5402) = '[60, [50, 10]]'::jsonb, 'nothing was sold: stock rises all the same');
select pg_temp.cancel('more', '-c', true);
select is(pg_temp.stock(5402), '[50, [50, 0]]'::jsonb, 'a cancel takes the lot''s pieces out');
select pg_temp.cancel('more', '-r', false);
select is(pg_temp.stock(5402), '[60, [50, 10]]'::jsonb, 'and a restore puts them back');

-- A sale and a return of one product on one bill, with money given back.
select is(pg_temp.post('both', pg_temp.line(5402, '3', 10000) || pg_temp.line(5402, '-1', 10000),
        '{"paid_minor": -5000, "payment_mode": "online"}') - 'draft_id' - 'invoice',
    '{"quantity": 2, "total_minor": 20000}'::jsonb, 'three sold and one back is two packets');
select ok(pg_temp.held('both') = '[[3, 15, 30000, 12000], [-1, -5, -10000, -4000]]'::jsonb
        and pg_temp.stock(5402) = '[50, [40, 10]]'::jsonb, 'the one back goes into the lot the three left');
select is(pg_temp.logged('bill-save'), '[20000, "returned ₹-100, paid ₹-50"]'::jsonb,
    'the total alone would not show it');

-- What the shortage was owed comes back at what each short bill was costed.
select pg_temp.post('short-a', pg_temp.line(5405, '2', 1000));
update public.products set buy_minor = 400 where id = 5405;
select pg_temp.post('short-b', pg_temp.line(5405, '3', 1000));
select pg_temp.post('owed', pg_temp.line(5405, '-6', 1000));
select ok(pg_temp.stock(5405) = '[1, [0, 0, 1]]'::jsonb and pg_temp.shorts('short-a') is null
        and pg_temp.shorts('short-b') is null and pg_temp.held('owed') = '[[-6, -6, -6000, -2200]]'::jsonb,
    'two at 300, three at 400 and one more at the last buy price');

-- A purchase order deleted after a return: what came back is the shop's, not the order's.
create temp table ordered as select (public.save_purchase_order('below-po', '{
    "supplier": {"id": null, "name": "Synthetic Return Depot"}, "date": "2026-01-01", "note": "",
    "lines": [{"item": "Synthetic Return Order", "product_id": 5403, "ordered": 10,
        "rate_minor": 6500}]}') ->> 'created')::bigint as po;
select public.receive_purchase_order('below-receive', jsonb_build_object('po', po,
    'date', '2026-01-02', 'today', '2026-01-02', 'remaining', '[10]'::jsonb,
    'lines', '[{"quantity": 10, "rate_minor": 6500}]'::jsonb)) from ordered;
select pg_temp.post('from-order', pg_temp.line(5403, '6', 12050));
select pg_temp.post('to-order', pg_temp.line(5403, '-2', 12050));
select is(pg_temp.stock(5403), '[6, [6]]'::jsonb, 'two of the six sold are back in the order''s lot');
select public.delete_purchase_order('below-po-delete', jsonb_build_object('po', po,
    'edits', (select edits from public.purchase_orders where id = po))) from ordered;
select ok(pg_temp.stock(5403) = '[-4, [0, 0]]'::jsonb and pg_temp.shorts('from-order') = '[[4, 6500]]'::jsonb,
    'the order''s ten leave; the two that came back stay for the bill that is short');
select ok(pg_temp.held('from-order') = '[[6, 6, 72300, 39000]]'::jsonb
        and pg_temp.held('to-order') = '[[-2, -2, -24100, -13000]]'::jsonb
        and (select l.source from public.sale_line_lots a join public.product_lots l on l.id = a.lot_id
            join public.sales s on s.id = a.sale_id where s.draft_id = 'tap:to-order-1') = 'return',
    'both bills keep their cost, the return in a lot of its own');
select pg_temp.cancel('to-order', '-c', true);
select ok(pg_temp.stock(5403) = '[-6, [0, 0]]'::jsonb and pg_temp.shorts('from-order') = '[[6, 6500]]'::jsonb,
    'and a cancel of the return still takes them out');

-- Money given back on a bill, in each mode; a walk-in is paid out in full.
create temp table owed_before as select pg_temp.owes() as minor;
select pg_temp.as_role('manager');
select pg_temp.post('paid-cash', pg_temp.line(5402, '-1', 10000), '{"paid_minor": -10000}');
select pg_temp.post('paid-online', pg_temp.line(5402, '-1', 10000),
    '{"paid_minor": -4000, "payment_mode": "online"}');
select pg_temp.post('paid-credit', pg_temp.line(5402, '-1', 10000),
    '{"paid_minor": -1, "payment_mode": "credit"}');
select is(pg_temp.owes(), (select minor - 6000 - 9999 from owed_before),
    'what is not paid out stays to the customer''s credit');
create function pg_temp.walk_in(p_draft text, p_paid bigint, p_mode text) returns jsonb language sql as $$
    select pg_temp.post(p_draft, pg_temp.line(5402, '-1', 10000), jsonb_build_object('customer_id', null,
        'customer', 'Local - Neighbor', 'paid_minor', p_paid, 'payment_mode', p_mode))
$$;
select throws_ok($$select pg_temp.walk_in('walk-part', 0, 'cash')$$, 'ALM05',
    'invalid_terms: Local - Neighbor is a walk-in bill: enter the full bill amount as paid.',
    'a walk-in''s return is not left owing');
select throws_ok($$select pg_temp.walk_in('walk-credit', -10000, 'credit')$$, 'ALM05',
    'invalid_terms: A Local - Neighbor bill is paid in cash or online: choose Cash or Online.',
    'nor put on credit');
select is(pg_temp.walk_in('walk-cash', -10000, 'cash') ->> 'total_minor', '-10000', 'it is paid out in cash');
select is(pg_temp.walk_in('walk-online', -10000, 'online') ->> 'total_minor', '-10000', 'or online');

-- A payment below zero.
create temp table owed_payment as select pg_temp.owes() as minor;
select public.record_receipt('below-receipt-cash',
    '{"customer_id": "c54", "date": "2026-02-02", "amount_minor": -5050, "online": false}');
select is(pg_temp.logged('payment'), '[-5050, "Cash"]'::jsonb, 'cash given back is logged with its amount');
select public.record_receipt('below-receipt-online',
    '{"customer_id": "c54", "date": "2026-02-02", "amount_minor": -100, "online": true}');
select is(pg_temp.logged('payment'), '[-100, "Online"]'::jsonb, 'and so is money sent online');
select is(pg_temp.owes(), (select minor + 5150 from owed_payment), 'the customer owes that much more');
select throws_ok($$select public.record_receipt('below-receipt-none',
        '{"customer_id": "c54", "date": "2026-02-02", "amount_minor": 0, "online": false}')$$,
    'ALM05', null, 'a payment of nothing is refused');

-- A Cash Book day.
create function pg_temp.day(p_date text, p_cash bigint, p_goods bigint) returns jsonb language sql as $$
    select jsonb_build_object('id', null, 'date', p_date, 'amounts', jsonb_build_object('cash', p_cash,
        'paytm', 0, 'phonepe', 0, 'goods', p_goods, 'misc', 50, 'salary', 0, 'debt', 0))
$$;
select public.save_cash_day('below-day-today', pg_temp.day(alm_private.shop_today()::text, -150, 0));
select is((select detail from public.activity where kind = 'cash-day'), 'Cash ₹-1',
    'a Manager''s day with cash below zero is logged, halves up');
select pg_temp.as_role('owner');
select public.save_cash_day('below-day', pg_temp.day('2025-04-05', -50000, -2000));
select is((select jsonb_build_array(cash_minor, goods_minor, misc_minor) from public.cash_days
        where day = '2025-04-05'), '[-50000, -2000, 50]'::jsonb, 'a day keeps its amounts');
select is((select jsonb_build_array(subject, amount_minor, detail) from public.activity
        where kind = 'cash-day' order by id desc limit 1),
    '["Cash Book 05-Apr-2025", null, "Cash ₹-500, Goods Purchase ₹-20"]'::jsonb,
    'and the log names each one below zero');
select public.save_cash_day('below-day-plain', pg_temp.day('2025-04-06', 500, 0));
select is((select count(*) from public.activity where kind = 'cash-day'), 2::bigint,
    'a day with none has no entry, as before');

-- A GST line.
create function pg_temp.gst(p_unit text, p_quantity jsonb, p_amount bigint, p_rate bigint default 1001)
    returns jsonb language sql as $$
    select jsonb_build_object('bill', jsonb_build_object('id', 8054,
        'number', (select number from public.gst_bills where id = 'gst-8054'),
        'customer', 'Synthetic Return GST Buyer', 'date', '2026-02-04', 'cancelled', false,
        'lines', jsonb_build_array(jsonb_build_object('item', 'Synthetic Return Cola', 'unit', p_unit,
            'quantity', p_quantity, 'amount', p_amount, 'inclusive_rate', p_rate,
            'gst_basis_points', 1800, 'packet_qty', 24, 'hsn', ''))))
$$;
select public.allocate_gst_bill_number('gst-8054');
select throws_ok($$select public.save_gst_bill('below-gst-down', pg_temp.gst('Case', '"-2.5"', -2503))$$,
    'ALM05', 'invalid_terms: bill line amount', 'an amount of -2502.5 paise is not -2503');
select throws_ok($$select public.save_gst_bill('below-gst-zero', pg_temp.gst('Case', '0', 0))$$,
    'ALM05', 'invalid_terms: bill line amount', 'a line of none is refused');
select throws_ok($$select public.save_gst_bill('below-gst-rate', pg_temp.gst('Case', '-1', 1001, -1001))$$,
    'ALM05', 'invalid_terms: bill line amount', 'and so is a rate below zero');
select throws_ok($$select public.save_gst_bill('below-gst-piece', pg_temp.gst('Piece', '"-1.5"', -1501))$$,
    'ALM05', 'invalid_terms: A quantity of pieces must be a whole number', 'half a piece does not come back');
select public.save_gst_bill('below-gst', pg_temp.gst('Case', '"-2.5"', -2502));
select ok((select body #> '{lines,0,quantity}' from public.gst_bills where id = 'gst-8054') = '"-2.5"'::jsonb
        and pg_temp.logged('gst-save') = '[null, "returned ₹-25"]'::jsonb,
    'two cases and a half back are saved as typed, and logged');
select public.save_gst_bill('below-gst-edit', pg_temp.gst('Case', '-2', -2002) || '{"previous": 1}');
select is(pg_temp.logged('gst-edit'), '[null, "returned ₹-20"]'::jsonb, 'an edit is logged too');

-- What is refused still.
create temp table untouched as select pg_temp.stock(5401) as cola, pg_temp.stock(5402) as juice;
select throws_ok($$select pg_temp.post('zero', pg_temp.line(5401, '0', 24000))$$,
    'ALM05', 'invalid_terms: line', 'a line of none');
select throws_ok($$select pg_temp.post('rate', pg_temp.line(5401, '-1', -24000, '{"typed": true}'))$$,
    'ALM05', 'invalid_terms: line', 'a rate below zero');
select throws_ok($$select pg_temp.post('split', pg_temp.line(5402, '"-0.5"', 10000))$$, 'ALM05',
    'invalid_terms: Synthetic Return Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'a return that would split a piece');
select throws_ok($$select pg_temp.post('float', pg_temp.line(5401, '-0.5', 24000))$$,
    'ALM05', 'invalid_terms: line', 'a JSON number with decimals');
select throws_ok($$select pg_temp.post('loading', pg_temp.line(5401, '-1', 24000), '{"loading_minor": -1}')$$,
    'ALM05', 'invalid_terms', 'a loading rate below zero');
select throws_ok($$select pg_temp.post('component', '[]', '{"crates": [{"name": "Odd", "rate_minor": 100,
        "quantity": 1, "components": [{"product_id": 5401, "quantity": -1, "piece": false}]}]}')$$,
    'ALM05', 'invalid_terms: component terms', 'a crate''s component below zero');
select throws_ok($$select pg_temp.post('crate-rate', '[]', '{"crates": [{"name": "Odd", "rate_minor": -100,
        "quantity": -1, "components": [{"product_id": 5401, "quantity": 1, "piece": false}]}]}')$$,
    'ALM05', 'invalid_terms: crate row', 'a crate''s rate below zero');
select throws_ok($$select pg_temp.sell('none', 0, 0)$$, 'ALM05', 'invalid_terms', 'a saved crate of none');
select throws_ok($$select pg_temp.edit('sold', '-zero', pg_temp.line(5401, '0', 24000, '{"keep": 0}'))$$,
    'ALM05', 'invalid_terms: line', 'an edit to none');
select throws_ok($$select public.edit_sale('below-lines', '{"draft_id": "tap:both-1", "lines": [
        {"quantity": 3, "rate_minor": 10000}, {"quantity": 1, "rate_minor": 10000}]}')$$,
    'ALM05', 'invalid_terms: lines', 'an earlier app''s edit of a bill with a return');
select throws_ok($$select public.edit_sale('below-line', '{"draft_id": "tap:again-1", "lines": [
        {"quantity": -2, "rate_minor": 24000}]}')$$, 'ALM05', 'invalid_terms: line',
    'or one that would make a return');
select throws_ok($$select public.save_purchase_order('below-po-line', '{
        "supplier": {"id": null, "name": "Synthetic Return Depot"}, "date": "2026-01-01", "note": "",
        "lines": [{"item": "Synthetic Return Cola", "product_id": 5401, "ordered": -1, "rate_minor": 1}]}')$$,
    'ALM05', 'invalid_terms: line', 'an order below zero');
select throws_ok($$select public.save_crate('below-crate-line', '{"id": null, "name": "Odd",
        "price_minor": 100, "components": [{"product_id": 5401, "quantity": -1, "piece": false}]}')$$,
    'ALM05', null, 'a saved crate''s component below zero');
select throws_ok($$select public.save_godown('below-godown',
        '{"item": "Synthetic Return Ice", "cases": "-1", "note": ""}')$$,
    'ALM05', 'invalid_terms: Enter quantity (cases)', 'godown cases below zero');
select ok(pg_temp.stock(5401) = cola and pg_temp.stock(5402) = juice, 'and nothing refused moves stock')
    from untouched;
select throws_ok($$update public.sale_lines set quantity = 0 where product_id = 5401$$,
    '23514', null, 'the table refuses a line of none');
select throws_ok($$update public.sale_line_lots set piece_qty = 0
        where lot_id in (select id from public.product_lots where product_id = 5401)$$,
    '23514', null, 'and none of a lot');
select throws_ok($$update public.sale_lines set unit_price_minor = -1 where product_id = 5401$$,
    '23514', null, 'and a rate below zero');

-- An old backup: the mapping that takes what came back, and the earlier one.
create temp table returns_backup as select $backup${"meta":{"schema":3,"name":"Synthetic"},
    "products":[{"id":"p","item":"Cola","packetQty":24},{"id":"q","item":"Juice","packetQty":5}],
    "purchases":[{"id":"l","items":[{"item":"Cola","pid":"p","qty":-1.5}]}],
    "purchaseOrders":[{"id":"o","no":1,"items":[{"item":"Unlisted","ordered":-0.5}]}],
    "sales":[{"id":"s1","no":1,"items":[{"item":"Cola","pid":"p","unit":"Packet","packetQty":24,"qty":-0.5}]},
        {"id":"s2","no":2,"items":[{"item":"Juice","unit":"Packet","qty":-0.5}]}],
    "gstBills":[{"id":"t","no":1,"items":[{"item":"Cola","unit":"Case","qty":-2.5}]}],
    "godown":[{"id":"g","item":"Ice","qty":-2.25}]}$backup$::text as raw;
select is((select jsonb_object_agg(q ->> 'legacy_id', q ->> 'reason') from returns_backup,
        jsonb_array_elements(alm_private.legacy_exact_plan(raw, true, true) -> 'quarantine') q),
    '{"l": "qty -1.5 is not a quantity with up to three decimals",
        "o": "ordered -0.5 is not a quantity with up to three decimals",
        "s2": "qty -0.5 of Juice would split a piece: 5 in a packet",
        "g": "qty -2.25 is not a quantity with up to three decimals"}'::jsonb,
    'only a bill''s line and a GST line take a part quantity below zero');
select is((select jsonb_object_agg(r ->> 'legacy_id', r #> '{body,items,0,qty}') from returns_backup,
        jsonb_array_elements(alm_private.legacy_exact_plan(raw, true, true) -> 'records') r
        where r ->> 'kind' in ('sale', 'gst_bill')), '{"s1": "-0.5", "t": "-2.5"}'::jsonb,
    'and they are mapped as they are');
select is((select jsonb_object_agg(q ->> 'legacy_id', q ->> 'reason') from returns_backup,
        jsonb_array_elements(alm_private.legacy_exact_plan(raw, true) -> 'quarantine') q
        where q ->> 'legacy_id' in ('s1', 't')),
    '{"s1": "qty -0.5 is not a quantity with up to three decimals",
        "t": "qty -2.5 is not a quantity with up to three decimals"}'::jsonb,
    'the earlier mapping still sets both aside');
select lives_ok($$select public.import_legacy('below-legacy-3', alm_private.legacy_exact_plan(raw, true))
    from returns_backup$$, 'a plan of the earlier mapping is imported');
select is((select alm_private.legacy_exact_plan(raw, true, true) ->> 'version' from returns_backup),
    'legacy-map-4', 'the new mapping has its own version');
select lives_ok($$select public.import_legacy('below-legacy-4', alm_private.legacy_exact_plan(raw, true, true))
    from returns_backup$$, 'and its plan is imported after it');

select * from finish();
rollback;
