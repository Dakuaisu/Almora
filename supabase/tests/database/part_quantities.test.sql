-- Half crates and part packets (20270112000000, DEC-044): a quantity of packets, cases or crates
-- has up to three decimals and is taken only when it comes to whole pieces; a refusal names the
-- product and its pack size; stock stays in whole pieces; an amount is rounded to the paisa on its
-- line, halves up. Mirrors alm-core `tests/part_quantities.rs` and the conformance cases
-- `part_packet_over_two_lots`, `part_crates`, `part_purchase_orders`, `part_godown`, `part_gst`.
begin;
create extension if not exists pgtap with schema extensions;
select no_plan();

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'part-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.line(p_product bigint, p_quantity jsonb, p_price bigint,
    p_piece boolean default false) returns jsonb language sql as $$
    select jsonb_build_object('product_id', p_product, 'quantity', p_quantity,
        'unit_price_minor', p_price, 'piece', p_piece)
$$;
create function pg_temp.bill(p_draft text, p_lines jsonb, p_loading bigint default 0,
    p_crates jsonb default '[]') returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft, 'lines', p_lines, 'crates', p_crates,
        'customer_id', 'c53', 'customer', 'Synthetic Part Buyer', 'date', '2026-02-01',
        'paid_minor', 0, 'loading_minor', p_loading)
$$;
create function pg_temp.edited(p_draft text, p_lines jsonb, p_loading bigint default 0,
    p_crates jsonb default '[]') returns jsonb language sql as $$
    select pg_temp.bill(p_draft, p_lines, p_loading, p_crates)
        || jsonb_build_object('revision', (select edits from public.sales where draft_id = p_draft))
$$;
create function pg_temp.held_lines(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(l.quantity, l.piece_qty, l.pack_size, l.amount_minor,
            l.cost_minor) order by l.position)
        from public.sale_lines l join public.sales s on s.id = l.sale_id where s.draft_id = p_draft
$$;
create function pg_temp.lots(p_product bigint) returns jsonb language sql as $$
    select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = p_product
$$;
create function pg_temp.stock(p_product bigint) returns bigint language sql as $$
    select piece_qty from public.products where id = p_product
$$;
create function pg_temp.book_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,owner,book,sales}') e
        where e ->> 'draft' = p_draft
$$;
create function pg_temp.order_lines() returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(l -> 'ordered', l -> 'received', l -> 'closed') order by n)
        from jsonb_array_elements(public.pull_projection(null) #> '{rows,owner,book,purchasing,orders}') o
        cross join lateral jsonb_array_elements(o -> 'lines') with ordinality t(l, n)
        where (o ->> 'id')::bigint = (select max(id) from public.purchase_orders)
$$;
create function pg_temp.order_terms(p_lines jsonb) returns jsonb language sql as $$
    select jsonb_build_object('supplier', '{"id": null, "name": "Synthetic Part Depot"}'::jsonb,
        'date', '2026-02-02', 'note', '', 'lines', p_lines)
$$;
create function pg_temp.receipt_terms(p_lines jsonb, p_remaining jsonb) returns jsonb
    language sql as $$
    select jsonb_build_object('po', (select max(id) from public.purchase_orders),
        'date', '2026-02-03', 'today', '2026-02-03', 'lines', p_lines, 'remaining', p_remaining)
$$;
create function pg_temp.gst_terms(p_unit text, p_quantity jsonb, p_amount bigint) returns jsonb
    language sql as $$
    select jsonb_build_object('bill', jsonb_build_object('id', 8053,
        'number', (select number from public.gst_bills where id = 'gst-8053'),
        'customer', 'Synthetic Part GST Buyer', 'date', '2026-02-04', 'cancelled', false,
        'lines', jsonb_build_array(jsonb_build_object('item', 'Synthetic Part Cola', 'unit', p_unit,
            'quantity', p_quantity, 'amount', p_amount, 'inclusive_rate', 1001,
            'gst_basis_points', 1800, 'packet_qty', 24, 'hsn', ''))))
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, mrp_minor, stock, purchase_item) values
    (5301, 'Synthetic Part Cola', 24000, 1200, 0, 'Synthetic Part Cola'),
    (5302, 'Synthetic Part Juice', 10000, 2500, 0, 'Synthetic Part Juice'),
    (5303, 'Synthetic Part Loose', 1001, 300, 0, null),
    (5304, 'Synthetic Part Single', 500, 500, 0, null);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (5301, 24, 1200, 24000), (5302, 5, 2500, 10000), (5303, 4, 300, 1001);
update public.products set piece_qty = 490 where id = 5301;
update public.products set piece_qty = 50 where id = 5302;
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (5301, 0, 12000, 10, 24), (5301, 0, 14400, 480, 24), (5302, 0, 5000, 50, 5);
insert into public.customers (id, name) values ('c53', 'Synthetic Part Buyer');

select is((select count(*) from information_schema.columns
        where table_schema = 'public' and data_type = 'numeric' and numeric_scale is null
            and table_name::text || '.' || column_name::text in ('sale_lines.quantity',
                'crate_components.quantity', 'purchase_lines.ordered', 'purchase_lines.received',
                'purchase_lines.closed', 'purchase_receipts.quantity', 'godown_rows.cases')), 7::bigint,
    'the columns keep a quantity exactly, with no scale to round it to');
select is((select count(*) from pg_proc p where p.pronamespace = 'alm_private'::regnamespace
        and (has_function_privilege('anon', p.oid, 'execute')
            or has_function_privilege('authenticated', p.oid, 'execute'))), 0::bigint,
    'the API roles can call no private function');
select is((select count(*) from pg_proc where proname = 'patch_function'), 0::bigint,
    'the migration leaves no patching function');

-- How a quantity is sent: whole as ever, a part one as text and nothing else.
select is((select jsonb_agg(alm_private.quantity_json(q) order by n)
        from unnest(array[2, 2.0, 2.000, 0.5, 2.250, 0.125]::numeric[]) with ordinality t(q, n)),
    '[2, 2, 2, "0.5", "2.25", "0.125"]'::jsonb, 'a whole quantity stays the number it was');
select is((select array_agg(alm_private.term_quantity(v) order by n)
        from unnest(array['2', '"0.5"', '"12.125"', '0.5', '"0.50"', '"0.1255"', '"-0.5"', '-1',
            '"2"', '"1e3"', '"4294967296.5"', 'null', 'true']::jsonb[]) with ordinality t(v, n)),
    array[2, 0.5, 12.125, null, null, null, null, null, null, null, null, null, null]::numeric[],
    'and only its own spelling is read back');

-- A part packet over two lots, then an edit, a cancel and a restore.
select is(public.post_sale('part-1', pg_temp.bill('tap:part-1',
        jsonb_build_array(pg_temp.line(5301, '"0.5"', 24000)))) ->> 'total_minor', '12000',
    'half a packet of 24 is sold at half its price');
select is(pg_temp.held_lines('tap:part-1'), '[[0.5, 12, 24, 12000, 6200]]'::jsonb,
    'it is 12 pieces: 10 at the first lot''s rate and 2 at the second''s');
select ok(pg_temp.lots(5301) = '[0, 478]'::jsonb and pg_temp.stock(5301) = 478,
    'both lots and the stock lose whole pieces');
select is(pg_temp.book_sale('tap:part-1') -> 'lines', '[[5301, "0.5"]]'::jsonb,
    'the book names the quantity as entered');
select public.post_sale('part-whole', pg_temp.bill('tap:part-6',
    jsonb_build_array(pg_temp.line(5302, '2', 10000))));
select is((pg_temp.book_sale('tap:part-6') -> 'lines')::text, '[[5302, 2]]',
    'a whole quantity is written as it always was');
select is(public.edit_sale('part-edit', pg_temp.edited('tap:part-1', jsonb_build_array(
        pg_temp.line(5301, '"1.25"', 24000) || '{"keep": 0}'))) ->> 'total_minor', '30000',
    'the bill is edited to one packet and a quarter');
select ok(pg_temp.held_lines('tap:part-1') = '[[1.25, 30, 24, 30000, 15500]]'::jsonb
        and pg_temp.lots(5301) = '[0, 460]'::jsonb and pg_temp.stock(5301) = 460,
    'the kept line takes 18 more pieces at the cost it was sold at');
select throws_ok($$select public.edit_sale('part-edit-split', pg_temp.edited('tap:part-1',
        jsonb_build_array(pg_temp.line(5301, '"1.33"', 24000) || '{"keep": 0}')))$$,
    'ALM05', 'invalid_terms: Synthetic Part Cola has 24 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'an edit that would split a piece is refused by name');
select is(pg_temp.held_lines('tap:part-1'), '[[1.25, 30, 24, 30000, 15500]]'::jsonb,
    'and the bill stays as it was');
select public.set_sale_cancelled('part-cancel', '{"draft_id": "tap:part-1", "cancel": true}');
select ok(pg_temp.lots(5301) = '[10, 480]'::jsonb and pg_temp.stock(5301) = 490,
    'a cancel gives every piece back to its lot');
select public.set_sale_cancelled('part-restore', '{"draft_id": "tap:part-1", "cancel": false}');
select ok(pg_temp.held_lines('tap:part-1') = '[[1.25, 30, 24, 30000, 15500]]'::jsonb
        and pg_temp.lots(5301) = '[0, 460]'::jsonb and pg_temp.stock(5301) = 460,
    'a restore takes the same pieces back at the same cost');

-- What is refused when a bill is posted.
select throws_ok($$select public.post_sale('part-split', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5302, '"0.5"', 10000))))$$,
    'ALM05', 'invalid_terms: Synthetic Part Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'half a packet of 5 is refused by name and pack size');
select throws_ok($$select public.post_sale('part-single', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5304, '"0.5"', 500))))$$,
    'ALM05', 'invalid_terms: Synthetic Part Single has 1 piece in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'a product without a pack size is sold whole');
select throws_ok($$select public.post_sale('part-piece', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5301, '"0.5"', 1200, true))))$$,
    'ALM05', 'invalid_terms: Pieces of Synthetic Part Cola must be a whole number.',
    'half a piece is refused');
select throws_ok($$select public.post_sale('part-float', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5301, '0.5', 24000))))$$,
    'ALM05', 'invalid_terms: line', 'a JSON number with decimals is no quantity');
select throws_ok($$select public.post_sale('part-fourth', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5301, '"0.5005"', 24000))))$$,
    'ALM05', 'invalid_terms: line', 'nor is one with a fourth decimal: it is not rounded');
select throws_ok($$select public.post_sale('part-split-stale', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5301, '1', 23999), pg_temp.line(5302, '"0.5"', 10000))))$$,
    'ALM05', 'invalid_terms: Synthetic Part Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'a split is told before a changed price');
select throws_ok($$select public.post_sale('part-stale', pg_temp.bill('tap:part-3',
        jsonb_build_array(pg_temp.line(5301, '"0.5"', 23999))))$$,
    'ALM03', 'stale_review', 'a changed price alone is a stale review');
select ok(not exists (select 1 from public.sales where draft_id = 'tap:part-3')
        and pg_temp.stock(5301) = 460 and pg_temp.stock(5302) = 40, 'a refused bill takes nothing');

select is(public.post_sale('part-half-paisa', pg_temp.bill('tap:part-2',
        jsonb_build_array(pg_temp.line(5303, '"0.5"', 1001)), 149)) ->> 'total_minor', '576',
    'a line of 500.5 paise is 501, and loading on half a packet at 149 is 75');

-- Half a crate with a repeated product.
create temp table mixed as select '[{"product_id": 5301, "quantity": 1, "piece": false},
    {"product_id": 5301, "quantity": 6, "piece": true},
    {"product_id": 5303, "quantity": 1, "piece": false}]'::jsonb as components;
create function pg_temp.crate(p_quantity jsonb, p_keep jsonb default '{}') returns jsonb
    language sql as $$
    select jsonb_build_array(jsonb_build_object('name', 'Synthetic Part Mix', 'rate_minor', 30001,
        'quantity', p_quantity, 'components', components) || p_keep) from mixed
$$;
select is(public.post_sale('part-crate', pg_temp.bill('tap:part-4', '[]', 100,
        pg_temp.crate('"0.5"'))) ->> 'total_minor', '15114',
    'half a crate at 30001 is 15001, and its loading on 1.125 packets at 100 is 113');
select is((select jsonb_agg(e - 3 - 3 order by n) from jsonb_array_elements(
        pg_temp.held_lines('tap:part-4')) with ordinality t(e, n)),
    '[[12, 12, 24], [3, 3, 24], [2, 2, 4]]'::jsonb,
    'each component is whole pieces, the repeated product on its own two lines');
select ok(pg_temp.stock(5301) = 445 and pg_temp.stock(5303) = -4,
    'both lines of the repeated product leave its stock');
select is(pg_temp.book_sale('tap:part-4') #> '{crate_rows,0,quantity}', '"0.5"'::jsonb,
    'the book names half a crate');
select is(public.edit_sale('part-crate-edit', pg_temp.edited('tap:part-4', '[]', 100,
        pg_temp.crate('"1.5"', '{"keep": 0}'))) ->> 'total_minor', '45340',
    'the crate is edited to one and a half');
select ok(pg_temp.stock(5301) = 415 and pg_temp.stock(5303) = -8, 'and takes three times the pieces');
select throws_ok($$select public.post_sale('part-crate-split', pg_temp.bill('tap:part-3', '[]', 0,
        jsonb_build_array(jsonb_build_object('name', 'Odd', 'rate_minor', 100, 'quantity', '"0.5"'::jsonb,
            'components', '[{"product_id": 5303, "quantity": 1, "piece": false},
                {"product_id": 5301, "quantity": 5, "piece": true}]'::jsonb))))$$,
    'ALM05', 'invalid_terms: Synthetic Part Cola has 24 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'half a crate is refused when any product in it would be split');
select is(public.edit_sale('part-crate-earlier', '{"draft_id": "tap:part-4",
        "lines": [{"quantity": 1, "rate_minor": 30001}]}') ->> 'total_minor', '30226',
    'the edit an earlier app sends still takes a whole crate');

-- A saved crate.
select throws_ok($$select public.save_crate('part-save-split', '{"id": null, "name": "Odd",
        "price_minor": 100, "components": [{"product_id": 5302, "quantity": "0.5", "piece": false}]}')$$,
    'ALM05', 'invalid_terms: Synthetic Part Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'a saved crate is refused for a component that would split');
select throws_ok($$select public.save_crate('part-save-piece', '{"id": null, "name": "Odd",
        "price_minor": 100, "components": [{"product_id": 5302, "quantity": "1.5", "piece": true}]}')$$,
    'ALM05', 'invalid_terms: Pieces of Synthetic Part Juice must be a whole number.',
    'and for a part of a piece');
create temp table saved_crate as select (public.save_crate('part-save', '{"id": null,
    "name": "Synthetic Part Saved", "price_minor": 30000,
    "components": [{"product_id": 5301, "quantity": "0.5", "piece": false},
        {"product_id": 5301, "quantity": 2, "piece": true}]}') ->> 'created')::bigint as id;
select is((select e -> 'components' from jsonb_array_elements(
        public.pull_projection(null) #> '{rows,owner,book,crates,templates}') e, saved_crate c
        where (e ->> 'id')::bigint = c.id), '[[5301, "0.5", false], [5301, 2, true]]'::jsonb,
    'a crate is saved with half a packet in it');
update public.authority_state set loading_minor = 240 where id = 1;
select pg_temp.as_role('manager');
select is((select public.sell_crate('part-sell', jsonb_build_object('draft_id', 'tap:part-5',
        'template', c.id, 'quantity', '"0.5"'::jsonb, 'customer_id', 'c53',
        'customer', 'Synthetic Part Buyer', 'date', '2026-02-01', 'paid_minor', 0, 'rate_minor', 30000,
        'components', '[{"product_id": 5301, "quantity": "0.5", "piece": false},
            {"product_id": 5301, "quantity": 2, "piece": true}]'::jsonb)) ->> 'total_minor'
        from saved_crate c), '15070', 'a Manager sells half of it: 7 pieces, and their loading');

-- An order and what is received on it.
select pg_temp.as_role('owner');
select throws_ok($$select public.save_purchase_order('part-po-split', pg_temp.order_terms(
        '[{"item": "Synthetic Part Juice", "product_id": null, "ordered": "0.5", "rate_minor": 5000}]'))$$,
    'ALM05', 'invalid_terms: Synthetic Part Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'an order that would split a piece is refused, its product found by name');
select throws_ok($$select public.save_purchase_order('part-po-zero', pg_temp.order_terms(
        '[{"item": "Synthetic Part Cola", "product_id": 5301, "ordered": 0, "rate_minor": 5000}]'))$$,
    'ALM05', 'invalid_terms: line', 'an order for none is refused');
select public.save_purchase_order('part-po', pg_temp.order_terms(
    '[{"item": "Synthetic Part Cola", "product_id": 5301, "ordered": "2.5", "rate_minor": 14400},
        {"item": "Synthetic Part Unlisted", "product_id": null, "ordered": "1.125", "rate_minor": 100}]'));
select is(pg_temp.order_lines(), '[["2.5", 0, 0], ["1.125", 0, 0]]'::jsonb,
    'an order keeps part packets, and any decimals of an item with no product');
create temp table before_receipt as select pg_temp.stock(5301) as pieces;
select pg_temp.as_role('manager');
select public.receive_purchase_order('part-receive', pg_temp.receipt_terms(
    '[{"quantity": "0.5"}, {"quantity": "1.125"}]', '["2.5", "1.125"]'));
select is(pg_temp.stock(5301), (select pieces + 12 from before_receipt),
    'a Manager receives half a packet: 12 pieces');
select is((select jsonb_build_array(remaining, piece_qty, first_pieces, unit_cost_minor)
        from public.product_lots where product_id = 5301 order by id desc limit 1),
    '[0, 12, 12, 14400]'::jsonb, 'they are a lot at the order''s rate');
select ok(not (public.pull_projection(null)::text ~ 'cost_basis|unit_cost_minor|cost_minor|14400'),
    'a Manager''s book still carries no cost');
select pg_temp.as_role('owner');
select is(pg_temp.order_lines(), '[["2.5", "0.5", 0], ["1.125", "1.125", 0]]'::jsonb,
    'the order names what is received');
select throws_ok($$select public.receive_purchase_order('part-receive-stale', pg_temp.receipt_terms(
        '[{"quantity": 1, "rate_minor": 0}, {"quantity": 0, "rate_minor": 0}]', '["2.5", 0]'))$$,
    'ALM03', 'stale_review', 'a form opened before the receipt is stale');
select public.receive_purchase_order('part-receive-rest', pg_temp.receipt_terms(
    '[{"quantity": 5, "rate_minor": 0}, {"quantity": 0, "rate_minor": 0}]', '[2, 0]'));
select ok(pg_temp.stock(5301) = (select pieces + 60 from before_receipt)
        and pg_temp.order_lines() = '[["2.5", "2.5", 0], ["1.125", "1.125", 0]]'::jsonb,
    'more than is left receives what is left');
select is((select jsonb_agg(quantity order by position, seq) from public.purchase_receipts
        where po_id = (select max(id) from public.purchase_orders)), '[0.5, 2, 1.125]'::jsonb,
    'each receipt keeps its quantity');
select public.save_purchase_order('part-po-juice', pg_temp.order_terms(
    '[{"item": "Synthetic Part Juice", "product_id": 5302, "ordered": 2, "rate_minor": 5000}]'));
select throws_ok($$select public.receive_purchase_order('part-receive-split', pg_temp.receipt_terms(
        '[{"quantity": "0.5", "rate_minor": 0}]', '[2]'))$$,
    'ALM05', 'invalid_terms: Synthetic Part Juice has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces.',
    'a receipt that would split a piece is refused');
select throws_ok($$select public.receive_purchase_order('part-receive-fourth', pg_temp.receipt_terms(
        '[{"quantity": "0.2005", "rate_minor": 0}]', '[2]'))$$,
    'ALM05', 'invalid_terms: Invalid receipt', 'so is one with a fourth decimal');

-- The Godown list has no pack size.
select public.save_godown('part-godown', '{"item": "Synthetic Part Ice", "cases": " 2.250 ", "note": ""}');
select public.save_godown('part-godown-2', '{"item": "Synthetic Part Cold", "cases": ".5", "note": ""}');
select throws_ok($$select public.save_godown('part-godown-fourth',
        '{"item": "Synthetic Part Ice", "cases": "1.0005", "note": ""}')$$,
    'ALM05', 'invalid_terms: Enter quantity (cases)', 'a fourth decimal is refused');
select ok(public.pull_projection(null) #> '{rows,owner,book,godown}'
        @> '[{"item": "Synthetic Part Ice", "cases": "2.25"}, {"item": "Synthetic Part Cold", "cases": "0.5"}]',
    'cases are kept as typed');
select alm_private.rename_godown_row('Synthetic Part Cold', 'Synthetic Part Ice');
select is((select cases from public.godown_rows where key = 'synthetic part ice'), 2.75,
    'two rows made one add up exactly');

-- A GST invoice does not touch stock: cases as typed, pieces whole.
select public.allocate_gst_bill_number('gst-8053');
select throws_ok($$select public.save_gst_bill('part-gst-piece', pg_temp.gst_terms('Piece', '"0.5"', 501))$$,
    'ALM05', 'invalid_terms: A quantity of pieces must be a whole number', 'half a piece is refused');
select throws_ok($$select public.save_gst_bill('part-gst-down', pg_temp.gst_terms('Case', '"2.5"', 2502))$$,
    'ALM05', 'invalid_terms: bill line amount', 'an amount is rounded half up');
select throws_ok($$select public.save_gst_bill('part-gst-float', pg_temp.gst_terms('Case', '2.5', 2503))$$,
    'ALM05', 'invalid_terms: bill line', 'a JSON number with decimals is refused');
select public.save_gst_bill('part-gst', pg_temp.gst_terms('Case', '"2.5"', 2503));
select is((select body #> '{lines,0,quantity}' from public.gst_bills where id = 'gst-8053'),
    '"2.5"'::jsonb, 'two cases and a half are saved as typed');
select throws_ok($$select public.import_gst_bill('part-gst-import', jsonb_set(jsonb_set(
        pg_temp.gst_terms('Piece', '"0.5"', 501), '{bill,id}', '8054'), '{bill,number}', '8054'))$$,
    'ALM05', 'invalid_terms: A quantity of pieces must be a whole number',
    'an imported invoice keeps the rule too');

-- The tables hold the rule themselves.
select throws_ok($$update public.sale_lines set quantity = 0.51 where product_id = 5301$$,
    '23514', null, 'a sale line cannot split a piece');
select throws_ok($$insert into public.crate_components values
        ((select id from saved_crate), 9, 5302, 0.5, false)$$,
    'ALM05', null, 'nor can a crate''s component');
select throws_ok($$update public.purchase_lines set ordered = 1.1255
        where item = 'Synthetic Part Unlisted'$$, '23514', null, 'an order keeps three decimals');
select throws_ok($$update public.purchase_lines set ordered = 2.3 where item = 'Synthetic Part Juice'$$,
    'ALM05', null, 'and whole pieces of its product');
select throws_ok($$update public.purchase_receipts set quantity = 0.3 where quantity = 0.5$$,
    '23514', null, 'a receipt cannot split a piece');
select throws_ok($$update public.godown_rows set cases = 1.0005 where key = 'synthetic part ice'$$,
    '23514', null, 'the Godown list keeps three decimals');

-- An old backup: the mapping that takes part quantities, and the earlier one.
create temp table part_backup as select $backup${"meta":{"schema":3,"name":"Synthetic"},
    "products":[{"id":"p","item":"Cola","packetQty":24},{"id":"q","item":"Juice","packetQty":5}],
    "purchaseOrders":[{"id":"o","no":1,"items":[
        {"item":"Cola","pid":"p","ordered":2.5,"received":0.30000000000000004,"receipts":[{"qty":0.125}]},
        {"item":"Unlisted","ordered":1.125}]}],
    "sales":[{"id":"s1","no":1,"items":[{"item":"Cola","pid":"p","unit":"Packet","packetQty":24,"qty":0.5}]},
        {"id":"s2","no":2,"items":[{"item":"Juice","unit":"Packet","qty":0.5},{"item":"Juice","unit":"Piece","qty":1.5}]},
        {"id":"s3","no":3,"items":[{"isCrate":true,"name":"Mix","qty":0.5,"components":[
            {"item":"Cola","pid":"p","unit":"Packet","qty":0.25},{"item":"Cola","pid":"p","unit":"Piece","qty":5}]}]},
        {"id":"s4","no":4,"items":[{"item":"Cola","pid":"p","unit":"Packet","qty":0.0625}]}],
    "godown":[{"id":"g","item":"Ice","qty":2.25}]}$backup$::text as raw;
select is((select jsonb_object_agg(q ->> 'legacy_id', q ->> 'reason') from part_backup,
        jsonb_array_elements(alm_private.legacy_exact_plan(raw, true) -> 'quarantine') q),
    '{"o": "received 0.3 of Cola would split a piece: 24 in a packet",
        "s2": "qty 0.5 of Juice would split a piece: 5 in a packet; qty 1.5 of Juice is a part of a piece",
        "s3": "qty 0.5 x 5 of Cola would split a piece: 24 in a packet",
        "s4": "qty 0.0625 is not a quantity with up to three decimals"}'::jsonb,
    'a record is set aside for a quantity that would split a piece, with why');
select is((select jsonb_object_agg(r ->> 'legacy_id', coalesce(r #> '{body,items,0,qty}', r #> '{body,qty}'))
        from part_backup, jsonb_array_elements(alm_private.legacy_exact_plan(raw, true) -> 'records') r
        where r ->> 'kind' in ('sale', 'godown')), '{"s1": "0.5", "g": "2.25"}'::jsonb,
    'the others are mapped as they are');
select is((select jsonb_object_agg(q ->> 'legacy_id', q ->> 'reason') from part_backup,
        jsonb_array_elements(alm_private.legacy_exact_plan(raw) -> 'quarantine') q
        where q ->> 'legacy_id' in ('s1', 'g')),
    '{"s1": "qty 0.5 is not a whole quantity", "g": "qty 2.25 is not a whole quantity"}'::jsonb,
    'the earlier mapping still sets every part quantity aside');
select lives_ok($$select public.import_legacy('part-legacy-3', alm_private.legacy_exact_plan(raw, true))
    from part_backup$$, 'a plan of the new mapping is imported');
select lives_ok($$select public.import_legacy('part-legacy-2', alm_private.legacy_exact_plan(raw))
    from part_backup$$, 'and so is one of the mapping the earlier app sends');

select * from finish();
rollback;
