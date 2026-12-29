-- A product's rename and its Godown row, an automatic Opening Stock Cost and an unnamed crate
-- (20270110000000). Mirrors alm-core `rename_manual_godown`, `set_product_costs` and
-- `crate_name`, and the conformance cases of the same names.
begin;
create extension if not exists pgtap with schema extensions;
select plan(28);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'rename-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.save(p_tag text, p_id bigint, p_item text, p_extra jsonb default '{}')
    returns jsonb language sql as $$
    select public.save_product('rename-' || p_tag, jsonb_build_object('id', p_id, 'new', false,
        'item', p_item, 'brand', '', 'buy_minor', 3000, 'sell_minor', 5000, 'reorder', 6,
        'reviewed', '{"buy_minor": 3000, "sell_minor": 5000}'::jsonb) || p_extra)
$$;
create function pg_temp.godown(p_tag text, p_item text, p_cases text, p_note text)
    returns jsonb language sql as $$
    select public.save_godown('rename-' || p_tag,
        jsonb_build_object('item', p_item, 'cases', p_cases, 'note', p_note))
$$;
create function pg_temp.held() returns jsonb language sql as $$
    select jsonb_object_agg(key, jsonb_build_array(item, cases, note)) from public.godown_rows
        where key like 'synthetic rename%'
$$;
create function pg_temp.opening() returns jsonb language sql as $$
    select jsonb_agg(unit_cost_minor order by id) from public.product_lots
        where product_id = 98901 and received_on is null and piece_qty > 0
$$;
create function pg_temp.costs(p_average bigint, p_opening bigint) returns jsonb language sql as $$
    select jsonb_build_object('costs',
        jsonb_build_object('avg_minor', p_average, 'opening_minor', p_opening))
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, buy_minor, sell_minor, stock, purchase_item, purchase_buy_minor)
    values (98901, 'Synthetic Rename Soda', 3000, 5000, 20, 'Synthetic Rename Soda', 3000),
        (98902, 'Synthetic Rename Twin', 3000, 5000, 0, 'Synthetic Rename Twin', 3000);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (98901, 20, 3000);
insert into public.customers (id, name) values ('rename-buyer', 'Synthetic Rename Buyer');

-- The Godown row follows the product's name.
select pg_temp.godown('g1', 'Synthetic Rename Soda', '7', 'back rack');
select is(pg_temp.save('1', 98901, ' Synthetic Rename Water '), '{"done": true}'::jsonb,
    'the Owner renames a product');
select is(pg_temp.held(), '{"synthetic rename water": ["Synthetic Rename Water", 7, "back rack"]}'::jsonb,
    'its Godown row takes the new name, with its cases and note');
select is((select rev from public.godown_rows where key = 'synthetic rename water'),
    alm_private.revision(), 'and goes out with the next pull');
select is((select key from public.projection_removals where kind = 'godown'
        and rev = alm_private.revision()), 'synthetic rename soda', 'the old one is told as gone');
select is(pg_temp.save('1', 98901, ' Synthetic Rename Water '), '{"done": true}'::jsonb,
    'a retry replays');
select is(pg_temp.held() #>> '{synthetic rename water,1}', '7', 'and renames nothing twice');

select pg_temp.save('2', 98901, 'SYNTHETIC Rename Water');
select is(pg_temp.held(), '{"synthetic rename water": ["SYNTHETIC Rename Water", 7, "back rack"]}'::jsonb,
    'the same name in other letters is the same row');
select is((select count(*) from public.projection_removals where kind = 'godown'
        and rev = alm_private.revision()), 0::bigint, 'and nothing is gone');

-- A row of the new name exists already: one row, the cases added and both notes kept.
select pg_temp.godown('g2', 'synthetic rename juice', '5', 'front');
select pg_temp.save('3', 98901, 'Synthetic Rename Juice');
select is(pg_temp.held(), '{"synthetic rename juice": ["Synthetic Rename Juice", 12, "front, back rack"]}'::jsonb,
    'two rows of one name are one');
select pg_temp.godown('g3', 'Synthetic Rename Cola', '1', 'front, back rack');
select pg_temp.save('4', 98901, 'Synthetic Rename Cola');
select is(pg_temp.held(), '{"synthetic rename cola": ["Synthetic Rename Cola", 13, "front, back rack"]}'::jsonb,
    'the same note is kept once');
select pg_temp.godown('g4', 'Synthetic Rename Cola', '999999999', '');
select pg_temp.godown('g5', 'Synthetic Rename Lime', '2', '');
select pg_temp.save('5', 98901, 'Synthetic Rename Lime');
select is(pg_temp.held(), '{"synthetic rename lime": ["Synthetic Rename Lime", 999999999, "front, back rack"]}'::jsonb,
    'at most what a row can hold');

-- Rows that are not this product's.
select pg_temp.godown('g6', 'SYNTHETIC RENAME TWIN', '3', '');
select pg_temp.save('6', 98902, 'Synthetic Rename Other');
select is(pg_temp.held() -> 'synthetic rename twin', '["SYNTHETIC RENAME TWIN", 3, null]'::jsonb,
    'a row spelled in other letters than the old name stays');
update public.products set item = 'Synthetic Rename Lime' where id = 98902;
select pg_temp.save('7', 98901, 'Synthetic Rename Water');
select ok(pg_temp.held() ? 'synthetic rename lime' and not pg_temp.held() ? 'synthetic rename water',
    'a row stays with another product of the old name');
create temp table before_all as select pg_temp.held() as held;
select pg_temp.as_role('manager');
select throws_ok($$select pg_temp.save('m', 98901, 'Synthetic Rename Managers')$$, 'ALM06', 'denied',
    'a Manager renames no product');
select pg_temp.as_role('owner');
select is(pg_temp.held(), (select held from before_all), 'and no Godown row');

-- Opening Stock Cost: 0 is automatic, null leaves it, and a posted bill keeps its cost.
select pg_temp.save('8', 98901, 'Synthetic Rename Water', pg_temp.costs(4000, 3500));
select is(pg_temp.opening(), '[3500]'::jsonb, 'a cost typed');
select public.post_sale('rename-bill', jsonb_build_object('draft_id', 'tap:rename-1',
    'lines', '[{"product_id": 98901, "quantity": 2, "unit_price_minor": 5000}]'::jsonb,
    'customer_id', 'rename-buyer', 'customer', 'Synthetic Rename Buyer', 'date', '2026-01-03'));
select pg_temp.save('9', 98901, 'Synthetic Rename Water', pg_temp.costs(4000, 0));
select is(pg_temp.opening(), '[4000]'::jsonb, '0 is the average cost');
select pg_temp.save('10', 98901, 'Synthetic Rename Water', pg_temp.costs(4500, null));
select is(pg_temp.opening(), '[4000]'::jsonb, 'null leaves it');
select pg_temp.save('11', 98901, 'Synthetic Rename Water', pg_temp.costs(0, 0));
select is(pg_temp.opening(), '[3000]'::jsonb, 'without an average it is the buy price');
select is((select cost_minor from public.sales where draft_id = 'tap:rename-1'), 7000::bigint,
    'the bill keeps the cost it was sold at');

-- A crate without a name.
select pg_temp.as_role('manager');
create temp table unnamed as select (public.save_crate('rename-crate', jsonb_build_object(
    'id', null, 'name', '  ', 'price_minor', 100,
    'components', '[{"product_id": 98901, "quantity": 1, "piece": false}]'::jsonb))
    ->> 'created')::bigint as id;
select is((select name from public.crate_templates where id = (select id from unnamed)), 'Crate',
    'a crate saved without a name is called Crate');
select is((select subject from public.activity where kind = 'crate-save' order by id desc limit 1),
    'Crate', 'in the log too');
select public.save_crate('rename-crate-edit', jsonb_build_object('id', (select id from unnamed),
    'name', '', 'price_minor', 200,
    'components', '[{"product_id": 98901, "quantity": 1, "piece": false}]'::jsonb));
select is((select jsonb_build_array(name, price_minor) from public.crate_templates
    where id = (select id from unnamed)), '["Crate", 200]'::jsonb, 'an edit does the same');
select public.save_crate('rename-crate-named', jsonb_build_object('id', (select id from unnamed),
    'name', ' Synthetic Crate ', 'price_minor', 200,
    'components', '[{"product_id": 98901, "quantity": 1, "piece": false}]'::jsonb));
select is((select name from public.crate_templates where id = (select id from unnamed)),
    'Synthetic Crate', 'a typed name is kept, trimmed');
select throws_ok($$select public.save_crate('rename-crate-empty',
        '{"id": null, "name": "", "price_minor": 100, "components": []}')$$, 'ALM05', null,
    'a crate without items is still refused');

select is((select count(*) from pg_catalog.pg_proc p cross join unnest(array['anon', 'authenticated']) r
    where p.pronamespace = 'alm_private'::regnamespace
        and p.proname in ('rename_godown_row', 'crate_name', 'save_product_api', 'save_crate_body', 'on_command')
        and has_function_privilege(r, p.oid, 'execute')), 0::bigint,
    'nothing new is callable');
select is((select count(*) from pg_catalog.pg_proc p
    where p.pronamespace = 'alm_private'::regnamespace
        and p.proname in ('rename_godown_row', 'crate_name', 'save_product_api', 'save_crate_body', 'on_command')),
    5::bigint, 'each is there once');
select pg_temp.as_role('owner');
select ok((alm_private.owner_book() -> 'godown') @> '[{"item": "Synthetic Rename Lime", "cases": 999999999}]',
    'the book carries the renamed row');

select * from finish();
rollback;
