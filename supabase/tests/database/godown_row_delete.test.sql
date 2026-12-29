-- Taking a row off the manual Godown list (20270111000000). Mirrors alm-core
-- `delete_manual_godown` and the conformance case `delete_godown`.
begin;
set local client_min_messages = warning;
create extension if not exists pgtap with schema extensions;
select plan(26);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'godown-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.godown(p_tag text, p_item text, p_cases text, p_note text)
    returns jsonb language sql as $$
    select public.save_godown('godown-' || p_tag,
        jsonb_build_object('item', p_item, 'cases', p_cases, 'note', p_note))
$$;
create function pg_temp.gone(p_tag text, p_item text) returns jsonb language sql as $$
    select public.delete_godown('godown-' || p_tag, jsonb_build_object('item', p_item))
$$;
create function pg_temp.held() returns jsonb language sql as $$
    select jsonb_object_agg(key, jsonb_build_array(item, cases, note)) from public.godown_rows
        where key like 'synthetic gone%'
$$;
create function pg_temp.checkpoint(p_role text) returns bigint language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return (public.pull_changes(null, p_role, null, 2)::jsonb ->> 'checkpoint')::bigint;
end;
$$;
-- How many rows of the list a device of this role drops when it asks for the changes.
create function pg_temp.dropped(p_role text, p_checkpoint bigint) returns integer
language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return jsonb_array_length(public.pull_changes(p_checkpoint, p_role, null, 2)::jsonb
        #> array['delta', 'lists', p_role || '.book.godown', 'gone']);
end;
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, buy_minor, sell_minor, stock, purchase_item, purchase_buy_minor)
    values (98911, 'Synthetic Gone Soda', 3000, 5000, 20, 'Synthetic Gone Soda', 3000);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (98911, 20, 3000);
select pg_temp.godown('soda', 'Synthetic Gone Soda', '7', 'back rack');
select pg_temp.godown('ice', 'Synthetic Gone Ice', '2', '');
create temp table before_all as select pg_temp.held() as held, alm_private.revision() as rev,
    (select count(*) from public.activity) as logged,
    (select to_jsonb(p) from public.products p where id = 98911) as product,
    (select jsonb_agg(to_jsonb(l)) from public.product_lots l where product_id = 98911) as lots;
create temp table synced as select r as role, pg_temp.checkpoint(r) as checkpoint
    from unnest(array['owner', 'manager']) r;

-- The Owner's alone.
select is((select manager from alm_private.permissions where function_name = 'delete_godown'),
    false, 'the matrix keeps it from a Manager');
select pg_temp.as_role('manager');
select throws_ok($$select pg_temp.gone('m', 'Synthetic Gone Soda')$$, 'ALM06', 'denied',
    'a Manager removes no row');
select set_config('request.jwt.claims', '', true);
select throws_ok($$select pg_temp.gone('none', 'Synthetic Gone Soda')$$, 'ALM06', null,
    'nor does a caller without a role');
select pg_temp.as_role('owner');
select is(pg_temp.held(), (select held from before_all), 'and the list stays');

-- One row goes, by its name in any letters.
select is(pg_temp.gone('1', ' synthetic GONE soda '), '{"done": true}'::jsonb,
    'the Owner removes a row');
select is(pg_temp.held(), '{"synthetic gone ice": ["Synthetic Gone Ice", 2, null]}'::jsonb,
    'that row alone');
select is(alm_private.revision(), (select rev + 1 from before_all), 'every device pulls again');
select is((select key from public.projection_removals where kind = 'godown'
        and rev = alm_private.revision()), 'synthetic gone soda', 'the row is told as gone');
select is((select to_jsonb(p) from public.products p where id = 98911),
    (select product from before_all), 'the product of that name keeps its stock');
select is((select jsonb_agg(to_jsonb(l)) from public.product_lots l where product_id = 98911),
    (select lots from before_all), 'and its lots');
select is((select count(*) from public.activity), (select logged from before_all),
    'the activity log gets nothing');
select is(pg_temp.dropped('owner', (select checkpoint from synced where role = 'owner')), 1,
    'an Owner''s device drops the row');
select is(pg_temp.dropped('manager', (select checkpoint from synced where role = 'manager')), 1,
    'a Manager''s too');
select pg_temp.as_role('owner');

-- Pressed again, or after an answer that was lost.
select is(pg_temp.gone('1', ' synthetic GONE soda '), '{"done": true}'::jsonb,
    'the same request returns its first outcome');
select throws_ok($$select pg_temp.gone('2', 'Synthetic Gone Soda')$$, 'ALM05',
    'invalid_terms: This item is not in the godown list any more.',
    'a second one says that the row is gone');
select throws_ok($$select pg_temp.gone('1', 'Synthetic Gone Ice')$$, 'ALM01', null,
    'a request ID is not used for another row');
select throws_ok($$select pg_temp.gone('blank', '  ')$$, 'ALM05', null, 'a blank name has no row');
select is(alm_private.revision(), (select rev + 1 from before_all), 'none of them changes anything');
select is(pg_temp.held() ? 'synthetic gone ice', true, 'the other row is still there');

-- The name saved again is a new row, which an old request does not remove.
select pg_temp.godown('again', 'Synthetic Gone Soda', '4', '');
select pg_temp.gone('1', ' synthetic GONE soda ');
select is(pg_temp.held() -> 'synthetic gone soda', '["Synthetic Gone Soda", 4, null]'::jsonb,
    'a row added again starts afresh and stays');
select ok((alm_private.owner_book() -> 'godown') @> '[{"item": "Synthetic Gone Soda", "cases": 4}]',
    'the book carries it');
select pg_temp.gone('3', 'Synthetic Gone Soda');
select is(pg_temp.held() ? 'synthetic gone soda', false, 'and a new request removes it');
select ok(not (alm_private.owner_book() -> 'godown') @> '[{"item": "Synthetic Gone Soda"}]',
    'from the book as well');

select ok(has_function_privilege('authenticated', 'public.delete_godown(text, jsonb)', 'execute'),
    'a signed-in device may call it');
select ok(not has_function_privilege('anon', 'public.delete_godown(text, jsonb)', 'execute'),
    'anon may not');
select is((select count(*) from unnest(array['anon', 'authenticated']) r
    where has_function_privilege(r, 'alm_private.delete_godown_api(text, jsonb)', 'execute')),
    0::bigint, 'and nobody calls its body');

select * from finish();
rollback;
