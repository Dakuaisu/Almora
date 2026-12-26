-- Customers and payments (20270102000000): save_customer's `was`, `gstin` and `opening_minor`
-- (the Owner's), a rename carried to the customer's bills and payments, delete_customer with
-- the HTML's balance refusal, registered customers only for bills, edits, payments and
-- openings, a known ID under another name as a stale review, a payment's note and a bill's
-- creation key in the book, and both roles' customer rows. Mirrors alm-core
-- `BillingDirectory::save_customer`/`delete_customer` and the conformance cases
-- `edit_customer` and `delete_customer`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(54);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'customers-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.customer(p_id text) returns public.customers language sql as $$
    select * from public.customers where id = p_id
$$;
create function pg_temp.save(p_terms jsonb) returns jsonb language sql as $$
    select jsonb_build_object('id', 'c1', 'name', 'Synthetic Customer', 'mobile', '90000 00001',
        'addr1', '12 Synthetic Lane', 'addr2', 'Kanpur') || p_terms
$$;
create function pg_temp.bill(p_draft text, p_name text) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 1, 'quantity', 2,
            'unit_price_minor', 125)),
        'customer_id', 'c1', 'customer', p_name, 'date', '2025-04-30', 'paid_minor', 0)
$$;
create function pg_temp.edit(p_name text) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', 'tap:cp-2', 'revision',
        (select edits from public.sales where draft_id = 'tap:cp-2'),
        'customer_id', 'c1', 'customer', p_name, 'date', '2025-04-30', 'paid_minor', 0,
        'loading_minor', 0, 'lines', '[{"product_id": 1, "quantity": 2, "unit_price_minor": 125,
            "keep": 0}]'::jsonb)
$$;
create function pg_temp.rows(p_list text) returns jsonb language sql as $$
    select public.pull_projection(null) #> array['rows', p_list]
$$;
create function pg_temp.listed(p_list text, p_id text) returns boolean language sql as $$
    select exists (select 1 from jsonb_array_elements(pg_temp.rows(p_list)) e
        where e ->> 'id' = p_id)
$$;
create function pg_temp.book_key(p_draft text) returns bigint language sql as $$
    select (e ->> 'creation_key')::bigint
        from jsonb_array_elements(alm_private.owner_book() -> 'sales') e where e ->> 'draft' = p_draft
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic Lime', 125, 20);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 20, 80);
insert into public.customers (id, name, mobile, addr1, addr2) values
    ('c1', 'Synthetic Customer', '90000 00001', '12 Synthetic Lane', 'Kanpur'),
    ('c2', 'Synthetic Market', '', '', '');

select has_column('public', 'customers', 'gstin', 'a customer carries a GSTIN');
select has_column('public', 'receipts', 'note', 'a payment carries its note');

-- A bill and two payments, one with a note.
select is(public.post_sale('cp-1', pg_temp.bill('tap:cp-1', 'Synthetic Customer')
        || '{"paid_minor": 100}') ->> 'total_minor', '250', 'a bill for the customer posts');
select is(pg_temp.book_key('tap:cp-1'),
    (select (extract(epoch from posted_at) * 1000)::bigint from public.sales
        where draft_id = 'tap:cp-1'),
    'its creation key in the book is its posting time in milliseconds');
select is(public.record_receipt('cp-pay', '{"customer_id": "c1", "date": "2025-05-01",
        "amount_minor": 50, "online": false, "note": "  UPI ref 42 "}'),
    '{"done": true}'::jsonb, 'a payment with a note');
select is(public.record_receipt('cp-pay-old', '{"customer_id": "c1", "date": "2025-05-01",
        "amount_minor": 25, "online": true}'),
    '{"done": true}'::jsonb, 'a payment from before notes');
select is((select jsonb_agg(note order by id) from public.receipts), '["UPI ref 42", ""]'::jsonb,
    'the note is stored trimmed; the other has none');
select is((select jsonb_agg(e -> 'note' order by t.ord)
        from jsonb_array_elements(alm_private.owner_book() -> 'receipts') with ordinality t(e, ord)),
    '["UPI ref 42", null]'::jsonb, 'the book carries the note that is set');

-- An edit from before renaming changes the mobile and address only.
select is(public.save_customer('cp-old', pg_temp.save('{"name": "Renamed Elsewhere",
        "mobile": "90000 00002"}')), '{"done": true}'::jsonb, 'an edit from before renaming');
select is((pg_temp.customer('c1')).name || '/' || (pg_temp.customer('c1')).mobile,
    'Synthetic Customer/90000 00002', 'keeps the name');

-- A rename.
select throws_ok($$select public.save_customer('cp-stale', pg_temp.save('{"name": "Synthetic Buyer",
        "was": "Someone Else"}'))$$,
    'ALM03', 'stale_review', 'a stored name that is neither the opened nor the new one is stale');
select throws_ok($$select public.save_customer('cp-blank', pg_temp.save('{"name": " ",
        "was": "Synthetic Customer"}'))$$,
    'ALM05', 'invalid_terms: Enter name', 'a blank name is refused');
select throws_ok($$select public.save_customer('cp-twin', pg_temp.save('{"name": " synthetic market ",
        "was": "Synthetic Customer"}'))$$,
    'ALM05', 'invalid_terms: A customer called “Synthetic Market” already exists — add a surname or area to tell them apart',
    'so is another customer''s name');
select is((select count(*) from public.command_requests
        where request_id in ('cp-stale', 'cp-blank', 'cp-twin')), 0::bigint,
    'nothing is saved by a refusal');
select is(public.save_customer('cp-rename', pg_temp.save('{"name": " Synthetic Corner ",
        "was": "Synthetic Customer", "gstin": " 27AAAPL1234C1ZV "}')),
    '{"done": true}'::jsonb, 'a rename with a GSTIN');
select ok((pg_temp.customer('c1')).name = 'Synthetic Corner'
        and (pg_temp.customer('c1')).gstin = '27AAAPL1234C1ZV',
    'both saved, trimmed');
select ok((select customer_name = 'Synthetic Corner' and edits = 0
            and rev = (pg_temp.customer('c1')).rev
        from public.sales where draft_id = 'tap:cp-1'),
    'the bill takes the new name and is sent again, its edit count unchanged');
select ok((select bool_and(selected_name = 'Synthetic Corner' and rev = (pg_temp.customer('c1')).rev)
        from public.receipts where customer_id = 'c1'),
    'so do the payments');
select is(public.save_customer('cp-same', pg_temp.save('{"name": "Synthetic Corner",
        "was": "Synthetic Customer"}')), '{"done": true}'::jsonb,
    'the form saved again after the rename is not stale');

-- The rows: the Owner's carry the GSTIN; a Manager's none.
select is((select e ->> 'gstin' from jsonb_array_elements(pg_temp.rows('customers')) e
        where e ->> 'id' = 'c1'), '27AAAPL1234C1ZV', 'the Owner pulls the GSTIN');
select ok(not exists (select 1 from jsonb_array_elements(pg_temp.rows('customers')) e
        where e ->> 'id' = 'c2' and e ? 'gstin'),
    'a customer without one carries no key');

-- A Manager.
select pg_temp.as_role('manager');
select ok(not (public.pull_projection(null)::text ~ '27AAAPL1234C1ZV'),
    'a Manager''s pull carries no GSTIN');
select throws_ok($$select public.save_customer('cp-mgr-rename', pg_temp.save('{"name": "Synthetic Two",
        "was": "Synthetic Corner"}'))$$, 'ALM06', 'denied', 'a Manager may not rename');
select throws_ok($$select public.save_customer('cp-mgr-gstin', pg_temp.save('{"name": "Synthetic Corner",
        "gstin": ""}'))$$, 'ALM06', 'denied', 'nor change a GSTIN');
select throws_ok($$select public.save_customer('cp-mgr-opening', pg_temp.save('{"name": "Synthetic Corner",
        "opening_minor": 0}'))$$, 'ALM06', 'denied', 'nor an opening balance');
select throws_ok($$select public.delete_customer('cp-mgr-delete', '{"id": "c2"}')$$,
    'ALM06', 'denied', 'nor delete a customer');
select is(public.save_customer('cp-mgr', pg_temp.save('{"name": "Synthetic Corner",
        "mobile": "90000 00009"}')), '{"done": true}'::jsonb, 'but changes a mobile');
select pg_temp.as_role('owner');

-- The opening balance from the form keeps a date already stored; a new one has none.
select is(public.save_opening('cp-open', '{"customer_id": "c1", "amount_minor": 1000,
        "date": "2025-04-01"}'), '{"done": true}'::jsonb,
    'an opening with a date, as a request queued before the form had it');
select is(public.save_customer('cp-opening', pg_temp.save('{"name": "Synthetic Corner",
        "opening_minor": -5050}')), '{"done": true}'::jsonb, 'the form changes the opening');
select ok((pg_temp.customer('c1')).opening_minor = -5050
        and (pg_temp.customer('c1')).opening_date = '2025-04-01'
        and (pg_temp.customer('c1')).has_opening,
    'keeping the date stored');
select is(public.save_customer('cp-new', '{"id": null, "name": "Synthetic Depot", "mobile": "",
        "addr1": "", "addr2": "", "gstin": "09ABCDE1234F1Z5", "opening_minor": 2500}'),
    '{"created": 1}'::jsonb, 'a new customer with a GSTIN and an opening');
select ok((pg_temp.customer('cust-1')).gstin = '09ABCDE1234F1Z5'
        and (pg_temp.customer('cust-1')).opening_date is null
        and alm_private.customer_balance('cust-1') = 2500,
    'saved with both, the opening undated');

-- Bills and edits name a customer by ID and current name.
select throws_ok($$select public.post_sale('cp-stale-bill',
        pg_temp.bill('tap:cp-2', 'Synthetic Customer'))$$,
    'ALM03', 'stale_review', 'a bill under the customer''s old name is stale');
select is(public.post_sale('cp-2', pg_temp.bill('tap:cp-2', 'Synthetic Corner')) ->> 'total_minor',
    '250', 'under the new name it posts');
create temp table posted as select pg_temp.book_key('tap:cp-2') as key;
select throws_ok($$select public.edit_sale('cp-stale-edit', pg_temp.edit('Synthetic Customer'))$$,
    'ALM03', 'stale_review', 'an edit under the old name is stale');
select is(public.edit_sale('cp-edit', pg_temp.edit('Synthetic Corner')) ->> 'total_minor', '250',
    'an edit under the new name saves');
select is(pg_temp.book_key('tap:cp-2'), (select key from posted),
    'and the bill keeps its creation key');

-- Delete: refused while the whole-rupee balance is not zero.
select throws_ok($$select public.delete_customer('cp-del-advance', '{"id": "c1"}')$$,
    'ALM05', 'invalid_terms: Synthetic Corner has an advance of ₹47 — settle it first (Receive Payment or a bill), then delete',
    'a customer with an advance is not deleted');
select is(public.save_customer('cp-owes', pg_temp.save('{"name": "Synthetic Corner",
        "opening_minor": 1000}')), '{"done": true}'::jsonb, 'another opening');
select throws_ok($$select public.delete_customer('cp-del-owes', '{"id": "c1"}')$$,
    'ALM05', 'invalid_terms: Synthetic Corner still owes ₹13 — settle it first (Receive Payment or a bill), then delete',
    'nor one who owes');
select is(public.record_receipt('cp-settle', '{"customer_id": "c1", "date": "2025-05-02",
        "amount_minor": 1300, "online": false}'),
    '{"done": true}'::jsonb, 'a payment leaves 25 paise');
select is(public.delete_customer('cp-del', '{"id": "c1"}'), '{"done": true}'::jsonb,
    'less than half a rupee is settled: the customer is deleted');
select ok(not (pg_temp.customer('c1')).registered
        and (pg_temp.customer('c1')).mobile || (pg_temp.customer('c1')).addr1
            || (pg_temp.customer('c1')).addr2 || (pg_temp.customer('c1')).gstin = ''
        and (pg_temp.customer('c1')).name = 'Synthetic Corner',
    'no longer registered, with no contact or GSTIN; the name stays');
select is((select subject from public.activity where kind = 'cust-delete'), 'Synthetic Corner',
    'the activity log names the customer');
select is(public.delete_customer('cp-del', '{"id": "c1"}'), '{"done": true}'::jsonb,
    'an identical retry replays');
select throws_ok($$select public.delete_customer('cp-del-again', '{"id": "c1"}')$$,
    'ALM07', 'not_found: customer', 'a deleted customer is not found again');

-- The deleted customer's bills stay; nothing new takes the customer.
select throws_ok($$select public.post_sale('cp-3', pg_temp.bill('tap:cp-3', 'Synthetic Corner'))$$,
    'ALM05', 'invalid_terms: customer, date or amount paid', 'a bill for them is refused');
select throws_ok($$select public.edit_sale('cp-edit-gone', pg_temp.edit('Synthetic Corner'))$$,
    'ALM05', 'invalid_terms: customer, date or amount paid', 'as is an edit naming them');
select throws_ok($$select public.record_receipt('cp-pay-gone', '{"customer_id": "c1",
        "date": "2025-05-02", "amount_minor": 100, "online": false}')$$,
    'ALM07', 'not_found: customer', 'a payment');
select throws_ok($$select public.save_opening('cp-open-gone', '{"customer_id": "c1",
        "amount_minor": 100, "date": null}')$$,
    'ALM07', 'not_found: customer', 'and an opening');
select ok(not pg_temp.listed('customers', 'c1') and pg_temp.listed('customers', 'c2'),
    'the Owner''s customer rows leave them out');
select is((select (e ->> 'balance')::bigint from jsonb_array_elements(pg_temp.rows('sales')) e
        where e ->> 'draft_id' = 'tap:cp-2'), 250::bigint,
    'their bill''s Sales balance is the bill''s own');
select pg_temp.as_role('manager');
select ok(not pg_temp.listed('customer_names', 'c1') and pg_temp.listed('customer_names', 'c2')
        and not pg_temp.listed('customers', 'c1'),
    'a Manager''s customer names and rows leave them out');
select pg_temp.as_role('owner');
select is(public.save_customer('cp-again', '{"id": null, "name": "Synthetic Corner", "mobile": "",
        "addr1": "", "addr2": ""}'), '{"created": 2}'::jsonb,
    'the name can be added again as a new customer');

select * from finish();
rollback;
