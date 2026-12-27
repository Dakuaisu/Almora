-- Selling more than the recorded stock (20261227000000, DEC-041): a sale, an edit and a restore
-- are never refused for stock; pieces beyond the lots are short, costed as fifoCostOf, and stock
-- goes below zero; receipts and a count that raises stock cover the shortage first (a count's own,
-- then the oldest line's), and a covered piece returns to that lot on a cancel; a count may set
-- stock below zero. Mirrors alm-core `tests/selling_more_than_stock.rs` and the conformance case
-- `selling_more_than_stock`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(37);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'short-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.bill(p_draft text, p_product bigint, p_quantity integer, p_price bigint,
    p_piece boolean default false) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', p_product,
            'quantity', p_quantity, 'unit_price_minor', p_price, 'piece', p_piece)),
        'customer_id', 'c41', 'customer', 'Synthetic Short Buyer', 'date', '2026-02-01',
        'paid_minor', 0)
$$;
create function pg_temp.sale(p_draft text) returns public.sales language sql as $$
    select * from public.sales where draft_id = p_draft
$$;
create function pg_temp.product(p_id bigint) returns public.products language sql as $$
    select * from public.products where id = p_id
$$;
create function pg_temp.short(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(sh.position, sh.piece_qty, sh.pack_size, sh.unit_cost_minor,
            sh.seq) order by sh.position)
        from public.sale_line_shorts sh join public.sales s on s.id = sh.sale_id
        where s.draft_id = p_draft
$$;
create function pg_temp.held(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(a.position, a.lot_id, a.piece_qty) order by a.position, a.lot_id)
        from public.sale_line_lots a join public.sales s on s.id = a.sale_id where s.draft_id = p_draft
$$;
create function pg_temp.lots(p_product bigint) returns jsonb language sql as $$
    select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = p_product
$$;
create function pg_temp.lot(p_product bigint, p_nth integer) returns bigint language sql as $$
    select id from public.product_lots where product_id = p_product order by id offset p_nth - 1 limit 1
$$;
create function pg_temp.book(p_path text[]) returns jsonb language sql as $$
    select public.pull_projection(null) #> p_path
$$;
create function pg_temp.book_entry(p_list text, p_key text, p_value text) returns jsonb
    language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> array['rows', 'owner',
        'book', p_list]) e where e ->> p_key = p_value
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock, purchase_item) values
    (4101, 'Synthetic Short Soda', 12000, 0, 'Synthetic Short Soda'),
    (4102, 'Synthetic Short Six', 12000, 0, null),
    (4103, 'Synthetic Short Lime', 100, 2, null);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (4102, 6, 2000, 12000);
update public.products set piece_qty = 3, buy_minor = 9000, mrp_minor = 2000 where id = 4102;
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (4102, 0, 6000, 3, 6);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (4103, 2, 50);
insert into public.customers (id, name) values ('c41', 'Synthetic Short Buyer');

select has_table('public', 'sale_line_shorts', 'a line''s short pieces are kept with it');
select ok(not has_table_privilege('authenticated', 'public.sale_line_shorts', 'select')
        and not has_table_privilege('anon', 'public.sale_line_shorts', 'select'),
    'the API roles cannot read short entries');
select hasnt_function('alm_private', 'require_stock', array['bigint', 'bigint'],
    'the stock rule is gone');
select ok(not has_function_privilege('authenticated', 'alm_private.settle_shorts(bigint)', 'execute')
        and not has_function_privilege('authenticated',
            'alm_private.add_short(bigint,integer,bigint,bigint,integer,bigint)', 'execute')
        and not has_function_privilege('authenticated', 'alm_private.shortage_rows(jsonb)', 'execute')
        and not has_function_privilege('authenticated', 'alm_private.short_unit(bigint)', 'execute'),
    'the new functions are not callable by the API roles');

-- No stock at all: no buy price and no lot, so the short pieces cost 0.
select is(public.post_sale('short-1', pg_temp.bill('tap:short-1', 4101, 2, 12000)) ->> 'total_minor',
    '24000', 'a sale with no stock at all posts');
select ok((pg_temp.product(4101)).piece_qty = -2 and (pg_temp.product(4101)).stock = -2,
    'stock goes below zero');
select is(pg_temp.short('tap:short-1'), '[[0, 2, 1, 0, 0]]'::jsonb,
    'its pieces are short, the first entry, at 0 a packet');
select is((pg_temp.sale('tap:short-1')).cost_minor, 0::bigint, 'the bill''s cost is known: 0');
select is((pg_temp.book('{rows,owner,stock_value}'))::text::bigint, 3100::bigint,
    'stock value counts only pieces left in lots');

-- Pieces of a pack: three from the lot and two short at the buy price.
select is(public.post_sale('short-2', pg_temp.bill('tap:short-2', 4102, 5, 2000, true))
        ->> 'total_minor', '10000', 'five pieces from a lot of three post');
select ok((pg_temp.product(4102)).piece_qty = -2 and (pg_temp.sale('tap:short-2')).cost_minor = 6000
        and pg_temp.short('tap:short-2') = '[[0, 2, 6, 9000, 1]]'::jsonb,
    'two pieces short at the buy price: 3 at the lot''s ₹60 a pack and 2 at ₹90');

-- A crate: two from the lot, one short at the newest lot's rate (no buy price).
select is(public.post_sale('short-3', jsonb_build_object('draft_id', 'tap:short-3', 'lines', '[]'::jsonb,
        'customer_id', 'c41', 'customer', 'Synthetic Short Buyer', 'date', '2026-02-01',
        'paid_minor', 0, 'crates', jsonb_build_array(jsonb_build_object('name', 'Short crate',
            'rate_minor', 5000, 'quantity', 3, 'components',
            '[{"product_id": 4103, "quantity": 1, "piece": false}]'::jsonb)))) ->> 'total_minor',
    '15000', 'a crate beyond the stock posts');
select ok((pg_temp.product(4103)).piece_qty = -1 and (pg_temp.sale('tap:short-3')).cost_minor = 150,
    'its components take the lot and the rest short at the lot''s rate');

-- A Manager posts beyond the stock as the Owner does.
select pg_temp.as_role('manager');
select is(public.post_sale('short-4', pg_temp.bill('tap:short-4', 4101, 1, 12000)) ->> 'total_minor',
    '12000', 'a Manager posts beyond the stock');
select pg_temp.as_role('owner');
select is((pg_temp.product(4101)).piece_qty, -3::bigint, 'the Manager''s bill takes stock further below zero');

-- Goods received cover the shortage first, oldest line first; the rest stays in the new lot.
select public.save_purchase_order('short-po', '{"supplier": {"id": null, "name": "Synthetic Short Depot"},
    "date": "2026-02-02", "note": "", "lines": [{"item": "Synthetic Short Soda", "product_id": 4101,
    "ordered": 5, "rate_minor": 3000}]}');
create function pg_temp.receive(p_request text, p_quantity integer, p_remaining integer, p_date text)
    returns jsonb language sql as $$
    select public.receive_purchase_order(p_request, jsonb_build_object('po',
        (select max(id) from public.purchase_orders), 'date', p_date,
        'lines', jsonb_build_array(jsonb_build_object('quantity', p_quantity, 'rate_minor', 3000)),
        'remaining', jsonb_build_array(p_remaining)))
$$;
select pg_temp.receive('short-receive-1', 1, 5, '2026-02-03');
select ok((pg_temp.product(4101)).piece_qty = -2 and pg_temp.lots(4101) = '[0]'::jsonb,
    'a receipt smaller than the shortage covers part of it');
select ok(pg_temp.short('tap:short-1') = '[[0, 1, 1, 0, 0]]'::jsonb
        and pg_temp.held('tap:short-1') = jsonb_build_array(jsonb_build_array(0, pg_temp.lot(4101, 1), 1)),
    'the oldest line''s covered piece is its piece of the new lot');
select pg_temp.receive('short-receive-2', 2, 4, '2026-02-04');
select ok((pg_temp.product(4101)).piece_qty = 0 and pg_temp.lots(4101) = '[0, 0]'::jsonb
        and pg_temp.short('tap:short-1') is null and pg_temp.short('tap:short-4') is null,
    'a receipt the size of the shortage covers all of it');
select pg_temp.receive('short-receive-3', 2, 2, '2026-02-05');
select ok((pg_temp.product(4101)).piece_qty = 2 and pg_temp.lots(4101) = '[0, 0, 2]'::jsonb,
    'a receipt beyond the shortage leaves the rest in its lot');
select is((pg_temp.book('{rows,owner,stock_value}'))::text::bigint, 6000::bigint,
    'stock value counts the receipt''s pieces left');

-- Cancel and restore before the shortage is covered, then after.
select public.set_sale_cancelled('short-cancel-2', '{"draft_id": "tap:short-2", "cancel": true}');
select ok((pg_temp.product(4102)).piece_qty = 3 and pg_temp.lots(4102) = '[3]'::jsonb
        and pg_temp.short('tap:short-2') = '[[0, 2, 6, 9000, 1]]'::jsonb,
    'a cancel gives lot pieces to their lot and short pieces to the shortage, and keeps the entry');
select public.set_sale_cancelled('short-restore-2', '{"draft_id": "tap:short-2", "cancel": false}');
select ok((pg_temp.product(4102)).piece_qty = -2 and (pg_temp.sale('tap:short-2')).cost_minor = 6000
        and pg_temp.short('tap:short-2') = '[[0, 2, 6, 9000, 4]]'::jsonb,
    'a restore takes them again, the rest short as the newest entry, and keeps its cost');
select public.set_sale_cancelled('short-cancel-1', '{"draft_id": "tap:short-1", "cancel": true}');
select ok((pg_temp.product(4101)).piece_qty = 4 and pg_temp.lots(4101) = '[1, 1, 2]'::jsonb,
    'a cancel after receipts covered its pieces returns them to those lots');
select public.set_sale_cancelled('short-restore-1', '{"draft_id": "tap:short-1", "cancel": false}');
select ok((pg_temp.product(4101)).piece_qty = 2 and pg_temp.lots(4101) = '[0, 0, 2]'::jsonb,
    'its restore takes them from the same lots');

-- An edit beyond the stock saves; editing down gives the short pieces back first.
select public.edit_sale('short-edit-up', '{"draft_id": "tap:short-4",
    "lines": [{"quantity": 6, "rate_minor": 12000}]}');
select ok((pg_temp.product(4101)).piece_qty = -3 and pg_temp.lots(4101) = '[0, 0, 0]'::jsonb
        and pg_temp.short('tap:short-4') = '[[0, 3, 1, 3000, 5]]'::jsonb,
    'an edit beyond the stock takes the lot and the rest short at the new buy price');
select public.edit_sale('short-edit-down', '{"draft_id": "tap:short-4",
    "lines": [{"quantity": 1, "rate_minor": 12000}]}');
select ok((pg_temp.product(4101)).piece_qty = 2 and pg_temp.lots(4101) = '[0, 0, 2]'::jsonb
        and pg_temp.short('tap:short-4') is null,
    'editing down gives the short pieces back first, then the newest lot');

-- Counts from below zero: down below it, then up above it; the stale check is exact.
select pg_temp.as_role('manager');
select is(public.count_stock('short-count-down', '{"product_id": 4102, "counted": -2,
        "loose_piece_qty": 4, "on_hand_piece_qty": -2, "pack_size": 6, "date": "2026-02-06",
        "reason": "count"}'), '{"done": true}'::jsonb, 'a count may set stock further below zero');
select ok((pg_temp.product(4102)).piece_qty = -8 and (pg_temp.product(4102)).count_short_qty = 6
        and (pg_temp.product(4102)).stock = -2,
    'what the lots lack is the count''s own shortage; packets round down');
select is((select detail from public.activity where kind = 'adjust'
        and subject = 'Synthetic Short Six' order by id desc limit 1),
    '-1 + 4pc → -2 + 4pc (Count correction)', 'the activity log rounds packets down below zero');
select pg_temp.as_role('owner');
select ok(pg_temp.book_entry('products', 'id', '4102') ->> 'count_short' = '6'
        and pg_temp.book_entry('sales', 'draft', 'tap:short-2') #>> '{shorts,0,2}' = '2'
        and pg_temp.book('{rows,owner,book,settings,next_short}') = '6'::jsonb
        and pg_temp.book_entry('sales', 'draft', 'tap:short-3') #>> '{shorts,0,2}' = '1'
        and not pg_temp.book_entry('sales', 'draft', 'tap:short-1') ? 'shorts',
    'the Owner''s book names the count''s shortage, open short entries and the next order');
select is((select (e ->> 'on_hand')::bigint from jsonb_array_elements(pg_temp.book('{rows,stock}')) e
        where (e ->> 'product')::bigint = 4102), -2::bigint, 'the Stock rows show it below zero');
select pg_temp.as_role('manager');
select ok(not exists (select 1 from jsonb_array_elements(pg_temp.book('{rows,manager,book,sales}')) e
            where e ? 'shorts')
        and (select (e ->> 'piece_qty')::bigint from jsonb_array_elements(
            pg_temp.book('{rows,manager,book,products}')) e where (e ->> 'id')::bigint = 4102) = -8,
    'a Manager''s book holds stock below zero but no short entry, which carries a cost');
select throws_ok($$select public.count_stock('short-count-stale', '{"product_id": 4102,
        "counted": 1, "loose_piece_qty": 0, "on_hand_piece_qty": -7, "pack_size": 6,
        "date": "2026-02-07", "reason": "count"}')$$, 'ALM03', null,
    'the stale check compares the exact pieces below zero too');
select is(public.count_stock('short-count-up', '{"product_id": 4102, "counted": 1,
        "loose_piece_qty": 0, "on_hand_piece_qty": -8, "pack_size": 6, "date": "2026-02-07",
        "reason": "count"}'), '{"done": true}'::jsonb, 'a count up from below zero saves');
select ok((pg_temp.product(4102)).piece_qty = 6 and (pg_temp.product(4102)).count_short_qty = 0
        and pg_temp.short('tap:short-2') is null and pg_temp.lots(4102) = '[0, 6]'::jsonb
        and pg_temp.held('tap:short-2') = jsonb_build_array(
            jsonb_build_array(0, pg_temp.lot(4102, 1), 3), jsonb_build_array(0, pg_temp.lot(4102, 2), 2)),
    'it covers the count''s own shortage first, then the bill''s, and keeps the rest');
select pg_temp.as_role('owner');
select public.set_sale_cancelled('short-cancel-again', '{"draft_id": "tap:short-2", "cancel": true}');
select ok((pg_temp.product(4102)).piece_qty = 11 and pg_temp.lots(4102) = '[3, 8]'::jsonb,
    'a cancel after the count covered its pieces returns them to the count''s lot');
select is((pg_temp.book('{rows,owner,stock_value}'))::text::bigint, 21000::bigint,
    'the count''s lot is at the buy price, ₹90 a pack, and counts in the stock value: ₹30 + ₹60 + ₹120');

select * from finish();
rollback;
