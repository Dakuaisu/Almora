-- Walk-in cash sales (20261223000000): "Local - Neighbor" with no customer ID posts paid in full
-- for items only, by the Owner or a Manager, with no customer ledger or balance; replays and
-- conflicts as any sale; is cancelled and restored; a listed customer of that name stays a
-- named credit bill. Mirrors alm-core `owner_billing::walk_in_tests` and the conformance case
-- `walk_in_sale_lifecycle`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(22);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'walkin-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.walk_in(p_draft text, p_quantity integer, p_paid bigint,
    p_customer text default 'Local - Neighbor') returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 1, 'quantity', p_quantity,
            'unit_price_minor', 125)),
        'customer', p_customer, 'date', '2025-04-30', 'paid_minor', p_paid)
$$;
create function pg_temp.effects() returns jsonb language sql as $$
    select jsonb_build_array((select count(*) from public.sales),
        (select count(*) from public.sale_requests), (select count(*) from public.command_requests),
        (select stock from public.products where id = 1),
        (select piece_qty from public.products where id = 1),
        alm_private.customer_balance('c1'))
$$;
create function pg_temp.sale(p_draft text) returns public.sales language sql as $$
    select * from public.sales where draft_id = p_draft
$$;
create function pg_temp.book_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(alm_private.owner_book() -> 'sales') e
        where e ->> 'draft' = p_draft
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic product', 125, 6);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 6, 80);
insert into public.customers (id, name) values ('c1', 'Synthetic Customer');
create temp table before_all as select pg_temp.effects() as state;

-- Refused: part paid, overpaid, another typed name, crate rows. Nothing changes.
select pg_temp.as_role('manager');
select throws_ok($$select public.post_sale('walkin-part', pg_temp.walk_in('tap:walkin-1', 2, 125))$$,
    'ALM05', 'invalid_terms: Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.',
    'a part-paid walk-in is refused for a Manager');
select throws_ok($$select public.post_sale('walkin-zero', pg_temp.walk_in('tap:walkin-1', 2, 0))$$,
    'ALM05', 'invalid_terms: Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.',
    'an unpaid walk-in is refused');
select pg_temp.as_role('owner');
select throws_ok($$select public.post_sale('walkin-over', pg_temp.walk_in('tap:walkin-1', 2, 251))$$,
    'ALM05', 'invalid_terms: Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.',
    'an overpaid walk-in is refused for the Owner');
select throws_ok($$select public.post_sale('walkin-case', pg_temp.walk_in('tap:walkin-1', 2, 250, 'local - neighbor'))$$,
    'ALM05', 'invalid_terms: customer, date or amount paid', 'the label is exact');
select throws_ok($$select public.post_sale('walkin-typed', pg_temp.walk_in('tap:walkin-1', 2, 250, 'Synthetic Passer-by'))$$,
    'ALM05', 'invalid_terms: customer, date or amount paid', 'any other typed name stays refused');
select throws_ok($$select public.post_sale('walkin-crate', pg_temp.walk_in('tap:walkin-1', 1, 625)
        || '{"crates":[{"name":"Synthetic case","rate_minor":500,"quantity":1,"components":[{"product_id":1,"quantity":1,"piece":false}]}]}'::jsonb)$$,
    'ALM05', 'invalid_terms: A Local - Neighbor bill holds items only: bill crates to a listed customer.',
    'a walk-in bill holds no crate rows');
select is(pg_temp.effects(), (select state from before_all), 'refusals leave no effect');

-- A Manager posts it paid in full: a cash sale with no customer and no balance.
select pg_temp.as_role('manager');
select is(public.post_sale('walkin-1', pg_temp.walk_in('tap:walkin-1', 2, 250)),
    '{"draft_id": "tap:walkin-1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'a Manager posts the walk-in paid in full');
select ok((select customer_id is null and customer_name = 'Local - Neighbor' and total_minor = 250
        and paid_minor = 250 and not cancelled from pg_temp.sale('tap:walkin-1')),
    'the sale has no customer and is paid in full');
select is(public.post_sale('walkin-1', pg_temp.walk_in('tap:walkin-1', 2, 250)),
    '{"draft_id": "tap:walkin-1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'an identical retry returns the original receipt');
select throws_ok($$select public.post_sale('walkin-1', pg_temp.walk_in('tap:walkin-1', 3, 375))$$,
    'ALM01', null, 'the same request with other terms conflicts');
select is(alm_private.customer_balance('c1'), 0::bigint, 'no customer balance moved');

select pg_temp.as_role('owner');
select is(pg_temp.book_sale('tap:walkin-1') -> 'payment', '{"kind": "walk_in", "amount": 250}'::jsonb,
    'the owner book reports a walk-in payment');
select ok(pg_temp.book_sale('tap:walkin-1') -> 'customer' = '{"kind": "typed", "name": "Local - Neighbor"}'::jsonb
        and pg_temp.book_sale('tap:walkin-1') -> 'customer_balance' = 'null'::jsonb
        and (alm_private.owner_book() -> 'settings' ->> 'received_ledger')::bigint = 250,
    'a typed customer with no balance; the cash counts in the received ledger');

select pg_temp.as_role('manager');
select ok((select p -> 'rows' ? 'manager' and not p -> 'rows' ? 'owner' and p::text like '%Local - Neighbor%'
        and p::text not like '%cost%' and p::text not like '%"80"%' and p::text not like '%: 80,%'
        from public.pull_projection(null) p),
    'a Manager pulls the walk-in sale with no Owner section or costs');

-- Cancelled by the Manager, restored by the Owner: stock and cash move, no balance does.
select is(public.set_sale_cancelled('walkin-cancel', '{"draft_id": "tap:walkin-1", "cancel": true}'),
    '{"done": true}'::jsonb, 'a Manager cancels the walk-in');
select ok((select cancelled from pg_temp.sale('tap:walkin-1'))
        and (select stock from public.products where id = 1) = 6
        and alm_private.customer_balance('c1') = 0,
    'cancelling returns the stock and moves no balance');
select pg_temp.as_role('owner');
select is(public.set_sale_cancelled('walkin-restore', '{"draft_id": "tap:walkin-1", "cancel": false}'),
    '{"done": true}'::jsonb, 'the Owner restores the walk-in');
select ok(not (select cancelled from pg_temp.sale('tap:walkin-1'))
        and (select stock from public.products where id = 1) = 4
        and (alm_private.owner_book() -> 'settings' ->> 'received_ledger')::bigint = 250,
    'restoring takes the stock again and counts the cash again');

select throws_ok($$select public.edit_sale('walkin-edit', '{"draft_id": "tap:walkin-1", "lines": [{"quantity": 3, "rate_minor": 125}]}')$$,
    'ALM05', 'invalid_terms: customer', 'a walk-in bill is not edited (its amount paid would change)');

-- A listed customer named "Local - Neighbor" has an ID: a named credit bill on its ledger.
insert into public.customers (id, name) values ('namesake', 'Local - Neighbor');
select is(public.post_sale('walkin-namesake', pg_temp.walk_in('tap:walkin-2', 1, 0)
        || '{"customer_id": "namesake"}'::jsonb) ->> 'total_minor', '125',
    'a listed namesake posts an unpaid bill');
select is(alm_private.customer_balance('namesake'), 125::bigint, 'and owes it on its ledger');

select * from finish();
rollback;
