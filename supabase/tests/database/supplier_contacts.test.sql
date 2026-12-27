-- Supplier contacts (20261228000000): Add with Mobile and Note / Area, Edit with its rename of
-- purchase orders, Delete keeping orders and (while quoted) the price column, listing a deleted
-- supplier again by Add or by a purchase order, the refusals, and the owner book and pull rows.
-- A rename puts the supplier's quotes last (20270106020000).
-- Owner only. Mirrors alm-core `save_supplier_contact` / `delete_supplier` and the conformance
-- case `supplier_contacts`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(34);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'supplier-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.effects() returns jsonb language sql as $$
    select jsonb_build_array(
        (select jsonb_agg(to_jsonb(s) - 'rev' order by id) from public.suppliers s),
        (select jsonb_agg(jsonb_build_array(id, supplier_name) order by id)
            from public.purchase_orders),
        (select count(*) from public.command_requests))
$$;
create function pg_temp.book_supplier(p_id bigint) returns jsonb language sql as $$
    select e from jsonb_array_elements(alm_private.owner_book() #> '{purchasing,suppliers}') e
        where (e ->> 0)::bigint = p_id
$$;
create function pg_temp.row_supplier(p_id bigint) returns jsonb language sql as $$
    select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,suppliers}') e
        where (e ->> 'id')::bigint = p_id
$$;
create function pg_temp.columns() returns jsonb language sql as $$
    select alm_private.owner_book() #> '{purchasing,price_suppliers}'
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic Orange', 125, 6);

select is(public.add_supplier('sup-old', '{"name": "Old Traders"}'), '{"created": 0}'::jsonb,
    'an Add from before contacts still adds');
select is(pg_temp.book_supplier(0), '[0, "Old Traders"]'::jsonb,
    'a supplier without a contact is written as before');
select is(pg_temp.row_supplier(0), '{"id": 0, "name": "Old Traders"}'::jsonb,
    'and its row is as before');
select is(public.add_supplier('sup-add', '{"name": " Depot ", "mobile": " 98765 43210 ", "note": "Sadar"}'),
    '{"created": 1}'::jsonb, 'an Add with a mobile and note');
select is(public.add_supplier('sup-add', '{"name": " Depot ", "mobile": " 98765 43210 ", "note": "Sadar"}'),
    '{"created": 1}'::jsonb, 'a retry replays');
select is(pg_temp.book_supplier(1), '[1, "Depot", "98765 43210", "Sadar"]'::jsonb,
    'the book carries the trimmed mobile and note');
select is(pg_temp.row_supplier(1),
    '{"id": 1, "name": "Depot", "mobile": "98765 43210", "note": "Sadar"}'::jsonb,
    'and so does the Owner''s row');

create temp table before_refusals as select pg_temp.effects() as state;
select throws_ok($$select public.add_supplier('sup-blank', '{"name": "  "}')$$,
    'ALM05', 'invalid_terms: Enter name', 'a blank name is refused');
select throws_ok($$select public.add_supplier('sup-taken', '{"name": "DEPOT"}')$$,
    'ALM05', 'invalid_terms: Enter a new supplier name.', 'a listed name is refused, ignoring case');
select throws_ok($$select public.add_supplier('sup-e1', '{"id": 1, "name": "old traders", "mobile": "", "note": ""}')$$,
    'ALM05', 'invalid_terms: Enter a new supplier name.', 'an edit to another supplier''s name is refused');
select throws_ok($$select public.add_supplier('sup-e2', '{"id": 1, "name": " ", "mobile": "", "note": ""}')$$,
    'ALM05', 'invalid_terms: Enter name', 'an edit to a blank name is refused');
select throws_ok($$select public.add_supplier('sup-e3', '{"id": 9, "name": "Nobody", "mobile": "", "note": ""}')$$,
    'ALM07', 'not_found: supplier', 'an edit of an unknown supplier is refused');
select pg_temp.as_role('manager');
select throws_ok($$select public.add_supplier('sup-m', '{"id": 1, "delete": true}')$$,
    'ALM06', 'denied', 'a Manager may not delete a supplier');
select throws_ok($$select public.add_supplier('sup-m2', '{"name": "Manager Traders"}')$$,
    'ALM06', 'denied', 'nor add one');
select pg_temp.as_role('owner');
select is(pg_temp.effects(), (select state from before_refusals), 'refusals change nothing');

-- An order and a quote under the name; Edit renames the order, the quote follows the ID.
select is(public.save_purchase_order('sup-po', '{"supplier": {"id": null, "name": "Depot"}, "date": "2025-05-03", "note": "",
        "lines": [{"item": "Synthetic Orange", "product_id": 1, "ordered": 4, "rate_minor": 2900}]}') ->> 'created',
    '0', 'an order for Depot');
select lives_ok($$select public.set_supplier_prices('sup-q', '{"product_id": 1, "rates": [{"supplier_id": 1, "rate_minor": 2800}]}')$$,
    'a quote from Depot');
select is(public.add_supplier('sup-edit', '{"id": 1, "name": "Depot & Sons", "mobile": "", "note": "Old Market"}'),
    '{"done": true}'::jsonb, 'Edit renames');
select is((select supplier_name from public.purchase_orders where id = 0), 'Depot & Sons',
    'the order carries the new name');
select is((alm_private.owner_book() #> '{purchasing,quotes}') -> 0 -> 1 -> 0,
    '["Depot & Sons", 2800]'::jsonb, 'the quote is under the new name');
select is(pg_temp.book_supplier(1), '[1, "Depot & Sons", "", "Old Market"]'::jsonb,
    'the book has the new name and contact');

-- Delete keeps the row, the order and, while quoted, the column.
select is(public.add_supplier('sup-del', '{"id": 1, "delete": true}'), '{"done": true}'::jsonb,
    'Delete');
select is(pg_temp.book_supplier(1), '[1, "Depot & Sons", "", "", true]'::jsonb,
    'the book marks it deleted, without its contact');
select is(pg_temp.row_supplier(1), '{"id": 1, "name": "Depot & Sons", "deleted": true}'::jsonb,
    'so does the Owner''s row');
select ok(pg_temp.columns() @> '[1]', 'quoted: it stays a price column');
select throws_ok($$select public.add_supplier('sup-del2', '{"id": 1, "delete": true}')$$,
    'ALM07', 'not_found: supplier', 'a deleted supplier cannot be deleted again');

-- Adding the name lists the same supplier again; unquoted, a deleted supplier loses its column,
-- and a purchase order naming it lists it again.
select is(public.add_supplier('sup-again', '{"name": "depot & sons", "mobile": "9", "note": ""}'),
    '{"created": 1}'::jsonb, 'Add lists the deleted supplier again under its ID');
select lives_ok($$select public.add_supplier('sup-del-old', '{"id": 0, "delete": true}')$$,
    'an unquoted supplier is deleted');
select ok(not pg_temp.columns() @> '[0]', 'and is no price column');
select lives_ok($$select public.save_purchase_order('sup-po2', '{"supplier": {"id": null, "name": "Old Traders"}, "date": "2025-05-04", "note": "",
        "lines": [{"item": "Synthetic Orange", "product_id": 1, "ordered": 1, "rate_minor": 2900}]}')$$,
    'an order naming the deleted supplier');
select is((select deleted from public.suppliers where id = 0), false, 'lists it again');

-- Two suppliers at one price: the first of them is the best (bestSupplier), so the order counts.
create function pg_temp.quotes(p_product bigint) returns jsonb language sql as $$
    select e -> 1 from jsonb_array_elements(alm_private.owner_book() #> '{purchasing,quotes}') e
        where (e ->> 0)::bigint = p_product
$$;
insert into public.products (id, item, sell_minor, stock) values (2, 'Synthetic Tie', 125, 0);
select public.add_supplier('sup-tie-a', '{"name": "Tie A"}');
select public.add_supplier('sup-tie-b', '{"name": "Tie B"}');
select public.set_supplier_prices('sup-tie-q', '{"product_id": 2, "rates": [{"supplier_id": 2, "rate_minor": 2700}, {"supplier_id": 3, "rate_minor": 2700}]}');
select is(pg_temp.quotes(2), '[["Tie A", 2700], ["Tie B", 2700]]'::jsonb,
    'two suppliers at one price, in the order they were quoted');
select public.add_supplier('sup-tie-same', '{"id": 2, "name": "Tie A", "mobile": "9", "note": ""}');
select is(pg_temp.quotes(2), '[["Tie A", 2700], ["Tie B", 2700]]'::jsonb,
    'an edit that keeps the name keeps the order');
select public.add_supplier('sup-tie-rename', '{"id": 2, "name": "Tie C", "mobile": "9", "note": ""}');
select is(pg_temp.quotes(2), '[["Tie B", 2700], ["Tie C", 2700]]'::jsonb,
    'a rename puts the supplier last, so the other is the best on the tie');

select * from finish();
rollback;
