-- DEC-039 (20261224000000): Pack Size, Unit and MRP saved with the product (an older save leaves
-- them alone; the piece price is the MRP); New Bill lines sold by Piece or at a typed rate, for
-- the Owner and a Manager; a posted line keeps what it was sold with; stock, cost, loading,
-- edit, cancel and restore stay exact in pieces; a Manager pulls no cost. Mirrors alm-core
-- `tests/dec039_loose_pieces.rs` and the conformance case `loose_pieces_and_typed_rates`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(35);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'loose-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.product(p_new boolean, p_extra jsonb) returns jsonb language sql as $$
    select jsonb_build_object('id', 89301, 'new', p_new, 'item', 'Synthetic Six Pack',
        'brand', '', 'buy_minor', 3000, 'sell_minor', 6000, 'reorder', null, 'reviewed', null)
        || p_extra
$$;
create function pg_temp.terms(p_id bigint) returns text language sql as $$
    select format('%s %s %s', pack, piece_minor, case_minor) from public.checkout_terms
        where product_id = p_id
$$;
create function pg_temp.label() returns text language sql as $$
    select format('%s|%s|%s', pack_label, uom, coalesce(mrp_minor::text, 'null'))
        from public.products where id = 89301
$$;
create function pg_temp.sale(p_draft text, p_lines jsonb, p_paid bigint default 10)
returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft, 'lines', p_lines, 'loading_minor', 149,
        'customer_id', 'loose-c', 'customer', 'Synthetic loose customer', 'date', '2026-01-01',
        'paid_minor', p_paid)
$$;
create function pg_temp.line(p_qty integer, p_price bigint, p_extra jsonb default '{}')
returns jsonb language sql as $$
    select jsonb_build_object('product_id', 89301, 'quantity', p_qty, 'unit_price_minor', p_price)
        || p_extra
$$;
create function pg_temp.effects() returns jsonb language sql as $$
    select jsonb_build_array((select count(*) from public.sales),
        (select count(*) from public.sale_requests),
        (select piece_qty from public.products where id = 89301),
        alm_private.customer_balance('loose-c'))
$$;
create function pg_temp.book_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(
        alm_private.sale_line_terms(alm_private.owner_book()) -> 'sales') e
        where e ->> 'draft' = p_draft
$$;

select pg_temp.as_role('owner');
insert into public.customers (id, name) values ('loose-c', 'Synthetic loose customer');

-- Products: Pack Size, Unit and MRP; the piece price is the MRP.
select is(public.save_product('loose-new', pg_temp.product(true, '{"pack":6,
        "label":{"pack_size":" 500 ml ","uom":"Bottle","mrp_minor":1250}}')),
    '{"done": true}'::jsonb, 'a product saves with Pack Size, Unit and MRP');
select is(pg_temp.label(), '500 ml|Bottle|1250', 'they are stored, trimmed');
select is(pg_temp.terms(89301), '6 1250 6000', 'the piece price is the MRP');
select is(public.save_product('loose-older', pg_temp.product(false, '{"brand":"Synthetic Co"}')),
    '{"done": true}'::jsonb, 'a save without a label, as older devices send');
select ok(pg_temp.label() = '500 ml|Bottle|1250'
        and (select brand from public.products where id = 89301) = 'Synthetic Co',
    'leaves Pack Size, Unit and MRP alone');
select throws_ok($$select public.save_product('loose-neg', pg_temp.product(false,
        '{"label":{"pack_size":"","uom":"","mrp_minor":-1}}'))$$,
    'ALM05', 'invalid_terms: MRP must be an amount in rupees (0 or more), or blank.',
    'a negative MRP is refused');
select throws_ok($$select public.save_product('loose-frac', pg_temp.product(false,
        '{"label":{"pack_size":"","uom":"","mrp_minor":12.5}}'))$$,
    'ALM05', 'invalid_terms: MRP must be an amount in rupees (0 or more), or blank.',
    'MRP is exact paise');
select throws_ok($$select public.save_product('loose-shape', pg_temp.product(false,
        '{"label":{"pack_size":1,"uom":"","mrp_minor":null}}'))$$,
    'ALM05', null, 'the label fields are text');
select is(public.save_product('loose-blank', pg_temp.product(false,
        '{"label":{"pack_size":"500 ml","uom":"Bottle","mrp_minor":null}}')),
    '{"done": true}'::jsonb, 'a blank MRP is saved as not set');
select is(pg_temp.label() || ' ' || pg_temp.terms(89301), '500 ml|Bottle|null 6 0 6000',
    'with no MRP the piece price is zero');
select pg_temp.as_role('manager');
select throws_ok($$select public.save_product('loose-mgr', pg_temp.product(false,
        '{"label":{"pack_size":"","uom":"","mrp_minor":1}}'))$$,
    'ALM06', null, 'a Manager cannot save a product');
select pg_temp.as_role('owner');

-- Five packets of six at ₹30 a packet.
insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor, piece_qty, pack_size)
    values (89301, '2026-01-01', 5, 3000, 30, 6);
update public.products set piece_qty = 30 where id = 89301;
create temp table before_all as select pg_temp.effects() as state;

-- A Piece line with no MRP needs a typed rate; nothing posts.
select throws_ok($$select public.post_sale('loose-nomrp', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, 0, '{"piece":true}'))))$$,
    'ALM05', 'invalid_terms: Enter a rate for the Piece line: this item has no MRP to sell a piece at.',
    'an untouched Piece line without an MRP is refused');
select is(public.save_product('loose-mrp', pg_temp.product(false,
        '{"label":{"pack_size":"500 ml","uom":"Bottle","mrp_minor":1250}}')),
    '{"done": true}'::jsonb, 'the MRP is set again');
select throws_ok($$select public.post_sale('loose-stale', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, 1000, '{"piece":true}'))))$$,
    'ALM03', null, 'an untouched Piece rate that is not the MRP is stale');
select throws_ok($$select public.post_sale('loose-neg', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, -1, '{"piece":true,"typed":true}'))))$$,
    'ALM05', 'invalid_terms: line', 'a typed rate is never negative');
select throws_ok($$select public.post_sale('loose-big', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, 4611686018427387904, '{"piece":true,"typed":true}'))))$$,
    'ALM05', 'invalid_terms: line', 'a typed rate that overflows the line is refused');
select throws_ok($$select public.post_sale('loose-shape', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, 1250, '{"piece":"yes"}'))))$$,
    'ALM05', 'invalid_terms: line', 'the unit is a boolean');
select is(pg_temp.effects(), (select state from before_all), 'refusals leave no effect');

-- A Manager sells 4 loose pieces at the MRP: exact in stock, cost and loading.
select pg_temp.as_role('manager');
select is(public.post_sale('loose-1', pg_temp.sale('tap:loose-1',
        jsonb_build_array(pg_temp.line(4, 1250, '{"piece":true}')))),
    '{"draft_id": "tap:loose-1", "invoice": 1, "quantity": 0, "total_minor": 5099}'::jsonb,
    '4 pieces at ₹12.50 and 4/6 of a packet of loading at ₹1.49 (₹0.99)');
select ok((select piece_qty = 26 and stock = 4 from public.products where id = 89301),
    'stock is 26 pieces, 4 + 2pc');
select ok((select l.quantity = 4 and l.piece_qty = 4 and l.pack_size = 6 and l.piece_unit
        and l.cost_minor = 2000 and l.amount_minor = 5000 and l.pack_label = '500 ml'
        and l.uom = 'Bottle' and l.mrp_minor = 1250
        from public.sale_lines l join public.sales s on s.id = l.sale_id
        where s.draft_id = 'tap:loose-1'),
    'the line counts pieces, costs 4/6 of ₹30 and keeps the pack, unit and MRP');
select ok((select p::text not like '%"cost"%' and p::text not like '%allocations%'
        and p::text not like '%3000%' and p::text like '%1250%'
        and p #> '{rows,manager,book,sales,0,lines,0}' = '[89301, 4, true]'::jsonb
        and p #> '{rows,manager,book,sales,0,line_packs}' = '[6]'::jsonb
        and p #> '{rows,catalog,0,mrp}' = '1250'::jsonb
        from public.pull_projection(null) p),
    'a Manager pulls the piece line, its pack and the MRP, with no cost');

-- A typed rate posts as typed, for each role; a typed zero is a free line (`+li.rate || 0`).
select is(public.post_sale('loose-2', pg_temp.sale('tap:loose-2',
        jsonb_build_array(pg_temp.line(1, 5500, '{"typed":true}')))) ->> 'total_minor',
    '5649', 'a Manager''s typed Packet rate posts as typed');
select pg_temp.as_role('owner');
select is(public.post_sale('loose-3', pg_temp.sale('tap:loose-3',
        jsonb_build_array(pg_temp.line(2, 1000, '{"piece":true,"typed":true}'),
            pg_temp.line(1, 0, '{"piece":true,"typed":true}')))) ->> 'total_minor',
    '2075', 'the Owner''s typed Piece rates post as typed: ₹20 and a free piece, loading 3/6 × ₹1.49');
select is(public.post_sale('loose-4', pg_temp.sale('tap:loose-4',
        jsonb_build_array(pg_temp.line(1, 6000)))) ->> 'total_minor', '6149',
    'an untouched Packet line still posts at the sell rate');

-- The owner book carries units, packs and snapshots; later product changes do not alter them.
select is(public.save_product('loose-later', pg_temp.product(false,
        '{"label":{"pack_size":"1 L","uom":"Jar","mrp_minor":2000}}')),
    '{"done": true}'::jsonb, 'the product changes later');
select is(pg_temp.book_sale('tap:loose-1') -> 'items',
    '[[89301, "Synthetic Six Pack", "500 ml", "Bottle", 1250]]'::jsonb,
    'a posted line keeps the pack, unit and MRP it was sold with');
select ok(pg_temp.book_sale('tap:loose-3') -> 'lines' = '[[89301, 2, true], [89301, 1, true]]'::jsonb
        and pg_temp.book_sale('tap:loose-3') -> 'line_packs' = '[6, 6]'::jsonb
        and pg_temp.book_sale('tap:loose-4') -> 'lines' = '[[89301, 1]]'::jsonb
        and pg_temp.book_sale('tap:loose-4') -> 'line_packs' = 'null'::jsonb,
    'piece lines are marked and their packs frozen; a Packet bill has neither');

-- Edit keeps the unit; cancel and restore move exact pieces.
select is(public.edit_sale('loose-edit', '{"draft_id": "tap:loose-1",
        "lines": [{"quantity": 5, "rate_minor": 1100}]}') ->> 'total_minor', '5624',
    'editing a piece line to 5 pieces at ₹11: loading 5/6 × ₹1.49 = ₹1.24');
select ok((select l.piece_qty = 5 and l.quantity = 5 and l.piece_unit from public.sale_lines l
        join public.sales s on s.id = l.sale_id where s.draft_id = 'tap:loose-1'),
    'the edited line still counts pieces');
select is((select piece_qty from public.products where id = 89301), 30 - 5 - 6 - 3 - 6::bigint,
    'stock after the edit is exact in pieces');
select is(public.set_sale_cancelled('loose-cancel', '{"draft_id": "tap:loose-1", "cancel": true}'),
    '{"done": true}'::jsonb, 'the edited piece bill is cancelled');
select is((select piece_qty from public.products where id = 89301), 15::bigint,
    'cancelling returns its 5 pieces');
select is(public.set_sale_cancelled('loose-restore', '{"draft_id": "tap:loose-1", "cancel": false}'),
    '{"done": true}'::jsonb, 'and it is restored');
select ok((select piece_qty = 10 from public.products where id = 89301)
        and (select cost_minor from public.sales where draft_id = 'tap:loose-1') = 2500,
    'cancel and restore leave exact pieces and the frozen cost of 5 pieces (₹25)');

select * from finish();
rollback;
