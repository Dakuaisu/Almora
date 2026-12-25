-- Mirrors phase2-local alm-core replays against post_sale:
--   confirmation::tests::successful_sale_and_lost_response_replay_have_one_effect
--   confirmation::tests::reused_request_with_different_review_conflicts
--   confirmation::tests::changed_draft_or_terms_rejects_stale_review
begin;
create extension if not exists pgtap with schema extensions;
select plan(18);
-- The functions require the Owner role claim (20261124000000_authority_commands.sql).
select set_config('request.jwt.claims', '{"app_metadata": {"role": "owner"}}', true);

insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic product', 125, 5);
-- Since 20261125000000_core_parity.sql a sale needs its FIFO lots and a directory customer.
insert into public.product_lots (product_id, remaining) values (1, 5);
insert into public.customers (id, name) values ('c1', 'Synthetic Customer');

-- Lost response: the first post commits once.
select is(
    public.post_sale('1', '{"draft_id": "1", "lines": [{"product_id": 1, "quantity": 2, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}'),
    '{"draft_id": "1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'first post returns invoice 1 for 2 units totalling 250');
select is((select stock from public.products where id = 1), 3, 'stock falls from 5 to 3');
select is((select sum(total_minor) from public.sales)::bigint, 250::bigint, 'ledger is 250');

-- The price changes, then the client retries the lost response with the original terms.
update public.products set sell_minor = 400 where id = 1;
select is(
    public.post_sale('1', '{"lines": [{"unit_price_minor": 125, "quantity": 2, "product_id": 1}], "draft_id": "1", "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}'),
    '{"draft_id": "1", "invoice": 1, "quantity": 2, "total_minor": 250}'::jsonb,
    'retry with identical terms (any key order) returns the original receipt');
select is((select stock from public.products where id = 1), 3, 'retry does not move stock');
select is((select count(*) from public.sale_requests), 1::bigint, 'one request is recorded');
select is((select count(*) from public.sales), 1::bigint, 'one sale is recorded');

-- The same draft under a new request ID is already posted.
select throws_ok(
    $$ select public.post_sale('2', '{"draft_id": "1", "lines": [{"product_id": 1, "quantity": 2, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') $$,
    'ALM02', 'draft_already_posted', 'a new request for a posted draft is rejected');

-- Conflicting request: request 1 reused for a different draft.
update public.products set sell_minor = 125 where id = 1;
select throws_ok(
    $$ select public.post_sale('1', '{"draft_id": "2", "lines": [{"product_id": 1, "quantity": 1, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') $$,
    'ALM01', 'request_conflict', 'reusing a request ID with different terms is rejected');
select throws_ok(
    $$ select public.post_sale('1', '{"draft_id": "1", "lines": [{"product_id": 1, "quantity": 3, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') $$,
    'ALM01', 'request_conflict', 'reusing a request ID with a changed quantity is rejected');
select is((select stock from public.products where id = 1), 3, 'rejected requests do not move stock');

-- Stale terms leave everything unchanged; DEC-041: more than the stock on hand posts.
select throws_ok(
    $$ select public.post_sale('3', '{"draft_id": "3", "lines": [{"product_id": 1, "quantity": 1, "unit_price_minor": 200}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') $$,
    'ALM03', 'stale_review', 'a price other than the current sell price is stale');
select is(
    (public.post_sale('4', '{"draft_id": "4", "lines": [{"product_id": 1, "quantity": 4, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') ->> 'invoice')::bigint,
    2::bigint, 'more than the stock on hand posts');
select is((select stock from public.products where id = 1), -1, 'and takes stock below zero');
select is((select count(*) from public.sale_requests), 2::bigint, 'the stale post records no request');

-- A further sale takes the next invoice number.
select is(
    (public.post_sale('5', '{"draft_id": "5", "lines": [{"product_id": 1, "quantity": 1, "unit_price_minor": 125}], "customer_id": "c1", "customer": "Synthetic Customer", "date": "2025-04-30"}') ->> 'invoice')::bigint,
    3::bigint, 'the next sale is invoice 3');

-- Deny-by-default: client roles cannot call the function or read the tables.
select is(has_function_privilege('anon', 'public.post_sale(text, jsonb)', 'execute'), false,
    'anon cannot post sales');
select is(has_table_privilege('authenticated', 'public.sales', 'select'), false,
    'authenticated cannot read sales');

select * from finish();
rollback;
