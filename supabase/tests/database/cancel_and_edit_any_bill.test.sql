-- Cancel, restore and edit any bill (20261226000000): any bill is cancelled, paid or not and
-- whatever stock moved since, with an optional Reason stored, logged and named in the book and
-- the Sales rows; a restore takes back the same pieces, the rest oldest lot first and then short
-- (20261227000000), and keeps the bill's cost (Owner only); terms with the bill's
-- `revision` edit the whole bill; an older copy is stale. Mirrors alm-core
-- `tests/any_bill.rs` and the conformance cases `cancel_any_bill` and `edit_whole_bill`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(44);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'anybill-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.bill(p_draft text, p_quantity integer, p_paid bigint) returns jsonb
    language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 1, 'quantity', p_quantity,
            'unit_price_minor', 125)),
        'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2025-04-30',
        'paid_minor', p_paid)
$$;
create function pg_temp.sale(p_draft text) returns public.sales language sql as $$
    select * from public.sales where draft_id = p_draft
$$;
create function pg_temp.book_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,owner,book,sales}') e
        where e ->> 'draft' = p_draft
$$;
create function pg_temp.pulled_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,sales}') e
        where e ->> 'draft_id' = p_draft
$$;
create function pg_temp.lots() returns jsonb language sql as $$
    select jsonb_agg(piece_qty order by id) from public.product_lots where product_id = 1
$$;
create function pg_temp.held(p_draft text) returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(a.position, a.lot_id, a.piece_qty) order by a.position, a.lot_id)
        from public.sale_line_lots a join public.sales s on s.id = a.sale_id where s.draft_id = p_draft
$$;
create function pg_temp.effects() returns jsonb language sql as $$
    select jsonb_build_array((select jsonb_agg(to_jsonb(s) - 'posted_at' order by s.id)
            from public.sales s),
        (select jsonb_agg(to_jsonb(l) order by l.sale_id, l.position) from public.sale_lines l),
        (select jsonb_agg(to_jsonb(a) order by a.sale_id, a.position, a.lot_id)
            from public.sale_line_lots a),
        (select jsonb_agg(jsonb_build_array(id, piece_qty) order by id) from public.product_lots),
        (select jsonb_agg(jsonb_build_array(id, piece_qty) order by id) from public.products),
        (select count(*) from public.command_requests))
$$;
create function pg_temp.edit(p_revision bigint, p_lines jsonb, p_customer text default 'c2',
    p_name text default 'Synthetic Market') returns jsonb language sql as $$
    select jsonb_build_object('draft_id', 'tap:any-2', 'revision', p_revision,
        'customer_id', p_customer, 'customer', p_name, 'date', '2025-05-02',
        'paid_minor', 300, 'payment_mode', 'online', 'loading_minor', 10, 'lines', p_lines)
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic product', 125, 10);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 10, 80);
insert into public.products (id, item, sell_minor, stock) values (2, 'Synthetic second', 200, 10);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (2, 10, 120);
insert into public.customers (id, name) values ('c1', 'Synthetic Customer'),
    ('c2', 'Synthetic Market');

select has_column('public', 'sales', 'cancel_reason', 'a sale carries the Reason it was cancelled with');

-- An unpaid bill (On Credit), after a later sale of its product, a receipt and a count.
select is(public.post_sale('any-1', pg_temp.bill('tap:any-1', 3, 0)) ->> 'total_minor', '375',
    'an unpaid bill posts');
select is(public.post_sale('any-2', pg_temp.bill('tap:any-2', 2, 100)) ->> 'total_minor', '250',
    'a later sale of the same product posts');
insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor)
    values (1, '2025-05-01', 5, 100);
update public.products set stock = stock + 5 where id = 1;
select is(public.count_stock('any-count', jsonb_build_object('product_id', 2, 'counted', 9,
        'fridge', null, 'date', '2025-05-01', 'reason', 'count', 'note', null, 'on_hand', 10,
        'loose_piece_qty', 0, 'on_hand_piece_qty', 10, 'pack_size', 1)),
    '{"done": true}'::jsonb, 'a stock count is saved');
select pg_temp.as_role('manager');
select is(public.set_sale_cancelled('any-cancel', '{"draft_id": "tap:any-1", "cancel": true,
        "reason": "  order returned \t"}'),
    '{"done": true}'::jsonb, 'a Manager cancels the old unpaid bill');
select pg_temp.as_role('owner');
select ok((pg_temp.sale('tap:any-1')).cancelled
        and (pg_temp.sale('tap:any-1')).cancel_reason = 'order returned',
    'the bill is cancelled with its Reason, trimmed');
select is(pg_temp.lots(), '[8, 5]'::jsonb, 'its pieces are back in the lot they came from');
select is(alm_private.customer_balance('c1'), 150::bigint, 'the balance drops the bill');
select is(pg_temp.book_sale('tap:any-1') ->> 'cancel_reason', 'order returned',
    'the owner book names the Reason');
select ok(not (pg_temp.book_sale('tap:any-2') ? 'cancel_reason')
        and not (pg_temp.pulled_sale('tap:any-2') ? 'cancel_reason'),
    'a bill without a Reason names none');
select is(pg_temp.pulled_sale('tap:any-1') ->> 'cancel_reason', 'order returned',
    'the Owner pulls the Sales row with its Reason');
select is((select detail from public.activity where kind = 'bill-cancel' order by at_ms desc limit 1),
    'order returned', 'the activity log names the Reason');
select pg_temp.as_role('manager');
select is(alm_private.manager_book(alm_private.sale_cancel_reasons(alm_private.owner_book()),
        alm_private.shop_today()) #>> '{sales,0,cancel_reason}', 'order returned',
    'the Manager book carries the Reason');
select pg_temp.as_role('owner');
select is(public.set_sale_cancelled('any-cancel', '{"draft_id": "tap:any-1", "cancel": true,
        "reason": "  order returned \t"}'),
    '{"done": true}'::jsonb, 'an identical retry replays');
select throws_ok($$select public.set_sale_cancelled('any-cancel', '{"draft_id": "tap:any-1",
        "cancel": true, "reason": "another"}')$$,
    'ALM01', null, 'the request with another Reason conflicts');
select is(public.set_sale_cancelled('any-cancel-2', '{"draft_id": "tap:any-1", "cancel": true,
        "reason": "another"}'), '{"done": true}'::jsonb, 'cancelling a cancelled bill is a no-op');
select is((pg_temp.sale('tap:any-1')).cancel_reason, 'order returned', 'and keeps its Reason');
select throws_ok($$select public.set_sale_cancelled('any-bad', '{"draft_id": "tap:any-1",
        "cancel": true, "reason": 7}')$$, 'ALM05', null, 'a Reason that is not text is refused');

-- Restore: the Owner only; from its own lot, the rest oldest lot first, then short.
select pg_temp.as_role('manager');
select throws_ok($$select public.set_sale_cancelled('any-m-restore', '{"draft_id": "tap:any-1",
        "cancel": false}')$$, 'ALM06', null, 'a Manager does not restore');
select pg_temp.as_role('owner');
select is(public.post_sale('any-3', pg_temp.bill('tap:any-3', 7, 0)) ->> 'total_minor', '875',
    'a later sale empties the first lot');
select is(pg_temp.lots(), '[1, 5]'::jsonb, 'the first lot holds one piece');
select is(public.set_sale_cancelled('any-restore', '{"draft_id": "tap:any-1", "cancel": false}'),
    '{"done": true}'::jsonb, 'the Owner restores it');
select is(pg_temp.lots(), '[0, 3]'::jsonb, 'one piece back from its lot, two from the next');
select is(pg_temp.held('tap:any-1'),
    jsonb_build_array(jsonb_build_array(0, (select min(id) from public.product_lots where product_id = 1), 1),
        jsonb_build_array(0, (select max(id) from public.product_lots where product_id = 1), 2)),
    'the bill names the lots it now holds');
select ok((pg_temp.sale('tap:any-1')).cost_minor = 240
        and (select frozen and frozen_unit = 80 from public.sale_lines l
            where l.sale_id = (pg_temp.sale('tap:any-1')).id),
    'the bill keeps its cost; its line is frozen at its cost per piece');
select ok((pg_temp.sale('tap:any-1')).cancel_reason is null
        and not (pg_temp.book_sale('tap:any-1') ? 'cancel_reason'),
    'a restore removes the Reason');
select is(public.set_sale_cancelled('any-cancel-3', '{"draft_id": "tap:any-1", "cancel": true}'),
    '{"done": true}'::jsonb, 'it is cancelled again');
select is(public.post_sale('any-4', pg_temp.bill('tap:any-4', 5, 0)) ->> 'total_minor', '625',
    'the rest is sold');
create temporary table before_short as select pg_temp.effects() as value;
select is(public.set_sale_cancelled('any-short', '{"draft_id": "tap:any-1", "cancel": false}'),
    '{"done": true}'::jsonb, 'a restore beyond the stock is not refused (DEC-041)');
select ok((select piece_qty = -2 from public.products where id = 1)
        and pg_temp.lots() = '[0, 0]'::jsonb and (pg_temp.sale('tap:any-1')).cost_minor = 240,
    'it takes what is left and the rest short, and keeps its cost');
select is(public.set_sale_cancelled('any-short-again', '{"draft_id": "tap:any-1", "cancel": true}'),
    '{"done": true}'::jsonb, 'and is cancelled again');
select is(jsonb_build_array(pg_temp.effects() -> 3, pg_temp.effects() -> 4),
    (select jsonb_build_array(value -> 3, value -> 4) from before_short),
    'its cancel gives every piece back where it came from');

-- The whole-bill edit of the older bill 2 (revision 0).
select is(public.edit_sale('any-edit', pg_temp.edit(0, '[
        {"product_id": 1, "quantity": 1, "unit_price_minor": 130, "keep": 0},
        {"product_id": 2, "quantity": 2, "unit_price_minor": 200}]')),
    '{"draft_id": "tap:any-2", "invoice": 2, "quantity": 3, "total_minor": 560}'::jsonb,
    'an edit with another customer, date, mode, payment, loading and lines saves');
select ok((pg_temp.sale('tap:any-2')).customer_id = 'c2'
        and (pg_temp.sale('tap:any-2')).sale_date = '2025-05-02'
        and (pg_temp.sale('tap:any-2')).payment_mode = 'online'
        and (pg_temp.sale('tap:any-2')).paid_minor = 300
        and (pg_temp.sale('tap:any-2')).loading_minor = 10
        and (pg_temp.sale('tap:any-2')).invoice_no = 2
        and (pg_temp.sale('tap:any-2')).edits = 1,
    'the bill keeps its number and takes the new terms');
select ok(alm_private.customer_balance('c1') = 875 + 625 and alm_private.customer_balance('c2') = 260,
    'its balance moves to the new customer');
select ok((pg_temp.sale('tap:any-2')).cost_minor = 80 + 240
        and (select stock from public.products where id = 2) = 7,
    'the kept line keeps its unit cost; the new line costs FIFO');
select throws_ok($$select public.edit_sale('any-stale', pg_temp.edit(0, '[
        {"product_id": 1, "quantity": 1, "unit_price_minor": 130, "keep": 0}]'))$$,
    'ALM03', null, 'an edit from an older copy is stale');
select throws_ok($$select public.edit_sale('any-price', pg_temp.edit(1, '[
        {"product_id": 2, "quantity": 1, "unit_price_minor": 199}]'))$$,
    'ALM03', null, 'a new line at a price no longer current is stale');
select throws_ok($$select public.edit_sale('any-kept', pg_temp.edit(1, '[
        {"product_id": 2, "quantity": 1, "unit_price_minor": 200, "keep": 0}]'))$$,
    'ALM05', null, 'a kept line keeps its product');
select throws_ok($$select public.edit_sale('any-walk-in', pg_temp.edit(1, '[
        {"product_id": 2, "quantity": 1, "unit_price_minor": 200}]', null, 'Local - Neighbor'))$$,
    'ALM05', null, 'an edit cannot make the bill a walk-in');
create function pg_temp.edited_stock(p_terms jsonb) returns bigint language plpgsql as $$
declare
    v_stock bigint;
begin
    begin
        perform public.edit_sale('any-much', p_terms);
        select piece_qty into v_stock from public.products where id = 2;
        raise exception 'rolled back' using errcode = 'ALM99';
    exception when sqlstate 'ALM99' then
        return v_stock;
    end;
end;
$$;
select is(pg_temp.edited_stock(pg_temp.edit(1, '[
        {"product_id": 2, "quantity": 99, "unit_price_minor": 200}]')),
    (select piece_qty from public.products where id = 2) + 2 - 99,
    'an edit beyond the stock saves and takes stock below zero (DEC-041)');
select is(public.edit_sale('any-old-edit', '{"draft_id": "tap:any-2",
        "lines": [{"quantity": 1, "rate_minor": 140}, {"quantity": 2, "rate_minor": 200}]}')
        ->> 'total_minor', '570', 'the line-only edit queued before this still applies');
select throws_ok($$select public.edit_sale('any-cancelled', jsonb_build_object('draft_id',
        'tap:any-1', 'revision', 3, 'customer_id', 'c1', 'customer', 'Synthetic Customer',
        'date', '2025-05-02', 'paid_minor', 0, 'lines', '[{"product_id": 1, "quantity": 1,
        "unit_price_minor": 125, "keep": 0}]'::jsonb))$$,
    'ALM08', null, 'a cancelled bill is not edited');
select ok(not has_function_privilege('authenticated', 'alm_private.edit_bill_body(text,jsonb)', 'execute')
        and not has_function_privilege('authenticated', 'alm_private.sale_cancel_reasons(jsonb)', 'execute'),
    'the new functions are not callable by the API roles');

select * from finish();
rollback;
