-- Payment on a bill (20261225000000, DEC-040): a bill's Payment Mode (cash, online or credit)
-- is stored and reported in the owner book, the Owner's Sales rows and the Manager's book; terms
-- without it are cash; a listed customer may pay above the bill ("Full + Old", an advance), and
-- such a bill is cancelled, restored and edited below what was paid; a walk-in pays in full,
-- in cash or online, never on credit. Mirrors alm-core `tests/dec040_payment_on_a_bill.rs` and
-- the conformance case `payment_on_a_bill`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(38);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'paymode-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.bill(p_draft text, p_quantity integer, p_paid bigint,
    p_mode text default null) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 1, 'quantity', p_quantity,
            'unit_price_minor', 125)),
        'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2025-04-30',
        'paid_minor', p_paid)
        || case when p_mode is null then '{}'::jsonb
            else jsonb_build_object('payment_mode', p_mode) end
$$;
create function pg_temp.walk_in(p_draft text, p_paid bigint, p_mode text) returns jsonb
    language sql as $$
    select (pg_temp.bill(p_draft, 2, p_paid, p_mode) - 'customer_id')
        || '{"customer": "Local - Neighbor"}'::jsonb
$$;
create function pg_temp.sale(p_draft text) returns public.sales language sql as $$
    select * from public.sales where draft_id = p_draft
$$;
create function pg_temp.book_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(alm_private.owner_book() -> 'sales') e
        where e ->> 'draft' = p_draft
$$;
create function pg_temp.pulled_sale(p_draft text) returns jsonb language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,sales}') e
        where e ->> 'draft_id' = p_draft
$$;
create function pg_temp.effects() returns jsonb language sql as $$
    select jsonb_build_array((select count(*) from public.sales),
        (select count(*) from public.sale_requests), (select count(*) from public.command_requests),
        (select stock from public.products where id = 1), alm_private.customer_balance('c1'))
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic product', 125, 40);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 40, 80);
insert into public.customers (id, name) values ('c1', 'Synthetic Customer');
insert into public.crate_templates (id, name, price_minor) values (7, 'Synthetic crate', 300);
insert into public.crate_components (crate_id, position, product_id, quantity, piece)
    values (7, 0, 1, 1, false);

select has_column('public', 'sales', 'payment_mode', 'a sale carries its Payment Mode');

-- Online, part paid: stored and reported online; a retry replays, another mode conflicts.
select is(public.post_sale('pay-online', pg_temp.bill('tap:pay-1', 2, 100, 'online')),
    '{"draft_id": "tap:pay-1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'the Owner posts a bill part paid online');
select is((pg_temp.sale('tap:pay-1')).payment_mode, 'online', 'it is stored online');
select ok(pg_temp.book_sale('tap:pay-1') -> 'online' = 'true'::jsonb
        and pg_temp.book_sale('tap:pay-1') -> 'payment' = '{"kind": "named", "amount": 100}'::jsonb,
    'the owner book reports it online');
select ok(pg_temp.pulled_sale('tap:pay-1') -> 'online' = 'true'::jsonb
        and not pg_temp.pulled_sale('tap:pay-1') ? 'credit',
    'the Owner pulls the Sales row online');
select is(public.post_sale('pay-online', pg_temp.bill('tap:pay-1', 2, 100, 'online')),
    '{"draft_id": "tap:pay-1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'an identical retry returns the original receipt');
select throws_ok($$select public.post_sale('pay-online', pg_temp.bill('tap:pay-1', 2, 100, 'credit'))$$,
    'ALM01', null, 'the same request in another mode conflicts');

-- Terms without a mode (every request from before it) are cash, with the rows they had.
select is(public.post_sale('pay-cash', pg_temp.bill('tap:pay-2', 1, 25)) ->> 'total_minor', '125',
    'terms without a Payment Mode post');
select ok((pg_temp.sale('tap:pay-2')).payment_mode = 'cash'
        and pg_temp.book_sale('tap:pay-2') -> 'online' = 'false'::jsonb
        and pg_temp.book_sale('tap:pay-2') -> 'payment' = '{"kind": "named", "amount": 25}'::jsonb
        and pg_temp.pulled_sale('tap:pay-2') -> 'online' = 'false'::jsonb
        and not pg_temp.pulled_sale('tap:pay-2') ? 'credit',
    'they are cash, reported as before');
select throws_ok($$select public.post_sale('pay-upi', pg_temp.bill('tap:pay-9', 1, 0, 'upi'))$$,
    'ALM05', 'invalid_terms: payment mode', 'an unknown Payment Mode is refused');

-- A Manager posts a Credit bill: a label, reported in its own book without costs.
select pg_temp.as_role('manager');
select is(public.post_sale('pay-credit', pg_temp.bill('tap:pay-3', 1, 50, 'credit')) ->> 'total_minor',
    '125', 'a Manager posts a Credit bill');
select ok((pg_temp.sale('tap:pay-3')).payment_mode = 'credit'
        and pg_temp.book_sale('tap:pay-3') -> 'payment' = '{"kind": "named", "amount": 50, "credit": true}'::jsonb
        and pg_temp.book_sale('tap:pay-3') -> 'online' = 'false'::jsonb,
    'the book names it credit, not online');
select ok((select p -> 'rows' ? 'manager' and not p -> 'rows' ? 'owner'
            and exists (select 1 from jsonb_array_elements(p #> '{rows,manager,book,sales}') e
                where e ->> 'draft' = 'tap:pay-3' and e -> 'payment' -> 'credit' = 'true'::jsonb
                    and not e ? 'cost' and not e ? 'allocations')
            and exists (select 1 from jsonb_array_elements(p #> '{rows,manager,book,sales}') e
                where e ->> 'draft' = 'tap:pay-1' and e -> 'online' = 'true'::jsonb)
        from public.pull_projection(null) p),
    'the Manager pulls both modes in its book, with no Owner section or cost');
select is(alm_private.customer_balance('c1'), 325::bigint, 'the customer owes 150 + 100 + 75');

-- "Full + Old": this bill and the old balance; cancelled by the Manager, restored by the Owner.
select pg_temp.as_role('owner');
select is(public.post_sale('pay-full-old', pg_temp.bill('tap:pay-4', 1, 450)) ->> 'total_minor',
    '125', 'a payment of the bill and the old balance posts');
select is(alm_private.customer_balance('c1'), 0::bigint, 'the old balance is cleared');
select ok(pg_temp.book_sale('tap:pay-4') ->> 'due' = '-325'
        and pg_temp.book_sale('tap:pay-4') ->> 'received' = '450'
        and pg_temp.book_sale('tap:pay-4') ->> 'customer_balance' = '0',
    'the bill is due -325 and leaves no balance');
select pg_temp.as_role('manager');
select is(public.set_sale_cancelled('pay-full-old-cancel', '{"draft_id": "tap:pay-4", "cancel": true}'),
    '{"done": true}'::jsonb, 'a Manager cancels it');
select is(alm_private.customer_balance('c1'), 325::bigint, 'the old balance is owed again');
select pg_temp.as_role('owner');
select is(public.set_sale_cancelled('pay-full-old-restore', '{"draft_id": "tap:pay-4", "cancel": false}'),
    '{"done": true}'::jsonb, 'the Owner restores it');
select is(alm_private.customer_balance('c1'), 0::bigint, 'and the old balance is cleared again');

-- Above the bill with nothing owed: an advance, edited below what was paid, cancelled, restored.
select is(public.post_sale('pay-advance', pg_temp.bill('tap:pay-5', 1, 175, 'online')) ->> 'total_minor',
    '125', 'a payment above the bill posts online');
select is(alm_private.customer_balance('c1'), -50::bigint, 'the extra is an advance');
select is(public.edit_sale('pay-edit', '{"draft_id": "tap:pay-5", "lines": [{"quantity": 1, "rate_minor": 100}]}') ->> 'total_minor',
    '100', 'an edit below the amount paid is accepted');
select ok(alm_private.customer_balance('c1') = -75 and (pg_temp.sale('tap:pay-5')).payment_mode = 'online'
        and (pg_temp.sale('tap:pay-5')).paid_minor = 175,
    'the advance grows; the bill keeps its mode and amount paid');
select is(public.set_sale_cancelled('pay-advance-cancel', '{"draft_id": "tap:pay-5", "cancel": true}'),
    '{"done": true}'::jsonb, 'the advance bill is cancelled');
select is(alm_private.customer_balance('c1'), 0::bigint, 'its advance leaves with it');
select is(public.set_sale_cancelled('pay-advance-restore', '{"draft_id": "tap:pay-5", "cancel": false}'),
    '{"done": true}'::jsonb, 'and restored');
select is(alm_private.customer_balance('c1'), -75::bigint, 'with its advance');

-- A walk-in pays in full in cash or online: never on credit, part paid or above the bill.
create temp table before_walk_ins as select pg_temp.effects() as state;
select pg_temp.as_role('manager');
select throws_ok($$select public.post_sale('pay-walk-credit', pg_temp.walk_in('tap:pay-6', 250, 'credit'))$$,
    'ALM05', 'invalid_terms: A Local - Neighbor bill is paid in cash or online: choose Cash or Online.',
    'a walk-in on credit is refused');
select throws_ok($$select public.post_sale('pay-walk-part', pg_temp.walk_in('tap:pay-6', 249, 'online'))$$,
    'ALM05', 'invalid_terms: Local - Neighbor is a walk-in bill: enter the full bill amount as paid.',
    'a walk-in part paid online is refused');
select throws_ok($$select public.post_sale('pay-walk-over', pg_temp.walk_in('tap:pay-6', 251, 'online'))$$,
    'ALM05', 'invalid_terms: Local - Neighbor is a walk-in bill: enter the full bill amount as paid.',
    'a walk-in paid above the bill is refused');
select is(pg_temp.effects(), (select state from before_walk_ins), 'the refusals leave no effect');
select is(public.post_sale('pay-walk', pg_temp.walk_in('tap:pay-6', 250, 'online')) ->> 'total_minor',
    '250', 'a Manager posts a walk-in paid in full online');
select ok((pg_temp.sale('tap:pay-6')).payment_mode = 'online' and (pg_temp.sale('tap:pay-6')).customer_id is null
        and pg_temp.book_sale('tap:pay-6') -> 'payment' = '{"kind": "walk_in", "amount": 250}'::jsonb
        and pg_temp.book_sale('tap:pay-6') -> 'online' = 'true'::jsonb
        and alm_private.customer_balance('c1') = -75,
    'stored online, with no customer and no balance moved');

-- A crate bill paid above it online.
select pg_temp.as_role('owner');
select is(public.sell_crate('pay-crate', '{"draft_id": "tap:pay-7", "template": 7, "quantity": 1,
        "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30",
        "paid_minor": 400, "rate_minor": 300, "payment_mode": "online",
        "components": [{"product_id": 1, "quantity": 1, "piece": false}]}') ->> 'total_minor',
    '300', 'a crate bill paid above it posts online');
select ok((pg_temp.sale('tap:pay-7')).payment_mode = 'online' and alm_private.customer_balance('c1') = -175,
    'it is stored online and its extra joins the advance');
select is((alm_private.owner_book() -> 'settings' ->> 'received_ledger')::bigint,
    100 + 25 + 50 + 450 + 175 + 250 + 400::bigint, 'every amount paid counts in the received ledger');

select * from finish();
rollback;
