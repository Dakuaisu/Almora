-- A bill's note (20270103000000): stored from post_sale and sell_crate when sent, changed by a
-- whole-bill edit that names it (blank clears it) and left by one that does not, and in the
-- book only on a bill that has one. Mirrors alm-core's draft note and the conformance case
-- `bill_note`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(11);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'note-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.bill(p_draft text) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 1, 'quantity', 1,
            'unit_price_minor', 125)),
        'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2025-04-30',
        'paid_minor', 0)
$$;
create function pg_temp.edit(p_terms jsonb) returns jsonb language sql as $$
    select jsonb_build_object('draft_id', 'tap:note-1', 'revision',
        (select edits from public.sales where draft_id = 'tap:note-1'),
        'customer_id', 'c1', 'customer', 'Synthetic Customer', 'date', '2025-04-30',
        'paid_minor', 0, 'lines', '[{"product_id": 1, "quantity": 1, "unit_price_minor": 125,
            "keep": 0}]'::jsonb) || p_terms
$$;
create function pg_temp.note(p_draft text) returns text language sql as $$
    select note from public.sales where draft_id = p_draft
$$;
create function pg_temp.book_note(p_draft text) returns jsonb language sql as $$
    select e -> 'note' from jsonb_array_elements(alm_private.owner_book() -> 'sales') e
        where e ->> 'draft' = p_draft
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, sell_minor, stock) values (1, 'Synthetic Lime', 125, 20);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 20, 80);
insert into public.customers (id, name) values ('c1', 'Synthetic Customer');
insert into public.crate_templates (id, name, price_minor) values (1, 'Synthetic Crate', 300);
insert into public.crate_components (crate_id, position, product_id, quantity, piece)
    values (1, 0, 1, 2, false);

select is(public.post_sale('note-1', pg_temp.bill('tap:note-1')
        || '{"note": "delivered by Ravi"}'::jsonb) ->> 'total_minor', '125', 'a bill with a note posts');
select is(pg_temp.note('tap:note-1'), 'delivered by Ravi', 'and keeps it');
select is(pg_temp.book_note('tap:note-1'), '"delivered by Ravi"'::jsonb, 'the book carries it');
select is(public.post_sale('note-2', pg_temp.bill('tap:note-2')) ->> 'total_minor', '125',
    'a bill from before notes');
select ok(pg_temp.note('tap:note-2') = '' and pg_temp.book_note('tap:note-2') is null,
    'has none, and its book row no key');
select is(public.sell_crate('note-crate', jsonb_build_object('draft_id', 'tap:note-3',
        'template', 1, 'quantity', 1, 'customer_id', 'c1', 'customer', 'Synthetic Customer',
        'date', '2025-04-30', 'paid_minor', 0, 'rate_minor', 300,
        'components', '[{"product_id": 1, "quantity": 2, "piece": false}]'::jsonb,
        'note', 'gate 2')) ->> 'total_minor', '300', 'a crate bill with a note posts');
select is(pg_temp.note('tap:note-3'), 'gate 2', 'and keeps it');
select lives_ok($$select public.edit_sale('note-edit-old', pg_temp.edit('{}'))$$,
    'an edit from before notes');
select is(pg_temp.note('tap:note-1'), 'delivered by Ravi', 'leaves the note');
select lives_ok($$select public.edit_sale('note-edit', pg_temp.edit('{"note": ""}'))$$,
    'an edit with a blank note');
select is(pg_temp.note('tap:note-1'), '', 'clears it');

select * from finish();
rollback;
