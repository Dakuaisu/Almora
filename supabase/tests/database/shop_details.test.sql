-- The shop's details (20270114000000). Mirrors alm-core `ShopDetails::save` and the conformance
-- case `save_shop_details`. Each request ID is sent once, but 'shop-save' in the checks of a
-- repeated request.
begin;
set local client_min_messages = warning;
create extension if not exists pgtap with schema extensions;
select plan(53);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'shop-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.terms(p_version bigint, p_more jsonb default '{}') returns jsonb
language sql as $$
    select jsonb_build_object('version', p_version, 'name', ' Synthetic Drinks ',
        'tagline', 'Chilled', 'owner', 'Synthetic Proprietor', 'mobile', '9000000002',
        'address', E'Shop 7\nSynthetic Chowk', 'gstin', U&'\00A009ZZZZZ9999Z1Z9 \2003',
        'fssai', E'\t12345678901234\n', 'show_fssai', false, 'show_gstin', true,
        'loading_minor', 150, 'reorder_level', 12) || p_more
$$;
create function pg_temp.save(p_tag text, p_version bigint, p_more jsonb default '{}')
    returns jsonb language sql as $$
    select public.save_shop_details('shop-' || p_tag, pg_temp.terms(p_version, p_more))
$$;
create function pg_temp.held() returns jsonb language sql as $$
    select jsonb_build_array(shop_version, shop_details, bill_loading_minor, reorder_default,
        revision) from public.authority_state where id = 1
$$;
create function pg_temp.pulled(p_role text) returns jsonb language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return public.pull_projection(null) -> 'rows';
end;
$$;
create function pg_temp.checkpoint(p_role text, p_format integer) returns bigint
language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return (public.pull_changes(null, p_role, null, p_format)::jsonb ->> 'checkpoint')::bigint;
end;
$$;
-- The answer to a device that holds p_checkpoint, asked today.
create function pg_temp.changes(p_role text, p_checkpoint bigint, p_format integer) returns jsonb
language plpgsql as $$
begin
    perform pg_temp.as_role(p_role);
    return public.pull_changes(p_checkpoint, p_role,
        (extract(epoch from now()) * 1000)::bigint, p_format)::jsonb;
end;
$$;

-- A shop that never saved its details; the older commands moved its form to version 4.
update public.authority_state set shop_version = 4, shop_details = null, bill_loading_minor = 100,
    reorder_default = 5 where id = 1;
select is(pg_temp.pulled('owner') -> 'shop', '{"saved": false, "version": 4, "loading": 100}'::jsonb,
    'an Owner is told that no details are saved, with the charge the shop has');
select is(pg_temp.pulled('manager') -> 'shop', '{"saved": false}'::jsonb, 'a Manager no more than that');
create temp table synced as select r as role, f as format, pg_temp.checkpoint(r, f) as checkpoint
    from unnest(array['owner', 'manager']) r, unnest(array[1, 2]) f;
create temp table before_all as select pg_temp.held() as held,
    (select count(*) from public.activity) as logged;

-- The Owner's alone.
select is((select manager from alm_private.permissions where function_name = 'save_shop_details'),
    false, 'the matrix keeps it from a Manager');
select pg_temp.as_role('manager');
select throws_ok($$select pg_temp.save('manager', 4)$$, 'ALM06', 'denied', 'a Manager saves none');
select set_config('request.jwt.claims', '', true);
select throws_ok($$select pg_temp.save('nobody', 4)$$, 'ALM06', null,
    'nor does a caller without a role');
select pg_temp.as_role('owner');

-- What the form could not have sent.
select throws_ok(format('select pg_temp.save(%L, 4, %L)', 'bad-' || n, m), 'ALM05', null, 'refused: ' || m)
    from unnest(array['{"name": null}', '{"owner": 7}', '{"address": ["Shop 7"]}', '{"gstin": null}',
        '{"show_gstin": "on"}', '{"show_fssai": null}', '{"loading_minor": -1}',
        '{"loading_minor": 1.5}', '{"loading_minor": "150"}', '{"loading_minor": 9223372036854775808}',
        '{"reorder_level": -1}', '{"reorder_level": 2147483648}', '{"reorder_level": 0.5}',
        '{"reorder_level": null}', '{"version": null}', '{"version": "4"}']) with ordinality b(m, n);
select throws_ok($$select public.save_shop_details('shop-bad-short', pg_temp.terms(4) - 'tagline')$$,
    'ALM05', 'invalid_terms: shop details, tagline', 'a field left out is refused by its name');
select throws_ok($$select pg_temp.save('old', 3)$$, 'ALM03', null, 'an outdated form is refused');
select throws_ok($$select pg_temp.save('new', 5)$$, 'ALM03', null, 'so is a version not reached yet');
select is(pg_temp.held(), (select held from before_all), 'and nothing changed');

-- Saved in one press.
select is(pg_temp.save('save', 4), '{"done": true}'::jsonb, 'the Owner saves the details');
select is((select shop_details from public.authority_state where id = 1),
    jsonb_build_object('name', ' Synthetic Drinks ', 'tagline', 'Chilled',
        'owner', 'Synthetic Proprietor', 'mobile', '9000000002',
        'address', E'Shop 7\nSynthetic Chowk', 'gstin', '09ZZZZZ9999Z1Z9',
        'fssai', '12345678901234', 'show_fssai', false, 'show_gstin', true),
    'as typed, with GSTIN and FSSAI trimmed');
select is((select array[shop_version, bill_loading_minor, reorder_default] from public.authority_state
    where id = 1), array[5, 150, 12]::bigint[], 'with the loading charge and the reorder level');
select is(alm_private.revision(), (select (held ->> 4)::bigint + 1 from before_all),
    'every device pulls again');
select is((select count(*) from public.activity), (select logged + 1 from before_all),
    'one entry in the activity log');
select is((select jsonb_build_array(kind, subject, amount_minor, detail) from public.activity
    order by id desc limit 1), '["shop-details", "Shop details saved", null, ""]'::jsonb,
    'which names none of what was typed');

-- What each role pulls, whole and as changes in both formats.
select is(pg_temp.pulled('owner') -> 'shop',
    (select shop_details || '{"saved": true, "version": 5, "loading": 150}'::jsonb
        from public.authority_state where id = 1), 'an Owner pulls all of it');
select is(pg_temp.pulled('manager') -> 'shop',
    (select (shop_details - 'owner') || '{"saved": true}'::jsonb
        from public.authority_state where id = 1), 'a Manager what is printed');
select is(pg_temp.pulled('manager') #> '{manager,loading}', '150'::jsonb,
    'and the loading charge beside its book');
select is(pg_temp.pulled('manager') #> '{manager,book,settings,reorder_default}', '12'::jsonb,
    'with the reorder level in it');
select is(a.answer ->> 'full', 'false', a.role || ', format ' || a.format || ': changes only')
    from (select s.role, s.format, pg_temp.changes(s.role, s.checkpoint, s.format) as answer
        from synced s) a order by a.role, a.format;
select is(pg_temp.changes(s.role, s.checkpoint, s.format)
            #> array['delta', case s.format when 1 then 'rows' else 'rest' end, 'shop'],
        pg_temp.pulled(s.role) -> 'shop', s.role || ', format ' || s.format || ': with the details')
    from synced s order by s.role, s.format;
select pg_temp.as_role('owner');

-- The answer to a save may be lost, and the same form pressed again.
select is(pg_temp.save('save', 4), '{"done": true}'::jsonb, 'the same request returns its first outcome');
select throws_ok($$select pg_temp.save('save', 4, '{"name": "Other"}')$$, 'ALM01', null,
    'its ID is not used for other details');
select throws_ok($$select pg_temp.save('again', 4)$$, 'ALM03', null,
    'a new request from that form is outdated');
select is((select array[shop_version, revision] from public.authority_state where id = 1),
    array[5, (select (held ->> 4)::bigint + 1 from before_all)], 'none of them changes anything');

-- The commands of an earlier app save one figure of the form.
select public.set_loading_default('shop-loading', '{"rate_minor": 200}');
select throws_ok($$select pg_temp.save('before-loading', 5)$$, 'ALM03', null,
    'a form opened before the loading charge changed is outdated');
select public.set_reorder_default('shop-reorder', '{"level": 7}');
select throws_ok($$select pg_temp.save('before-reorder', 6)$$, 'ALM03', null,
    'so is one opened before the reorder level did');
select is((select array[shop_version, bill_loading_minor, reorder_default] from public.authority_state
    where id = 1), array[7, 200, 7]::bigint[], 'and both figures stay');
select is(pg_temp.save('blank', 7, '{"name": "", "tagline": "", "owner": "", "mobile": "", "address": "",
    "gstin": "  ", "fssai": "", "loading_minor": 0, "reorder_level": 0}'), '{"done": true}'::jsonb,
    'every field may be blank');

select ok(has_function_privilege('authenticated', 'public.save_shop_details(text, jsonb)', 'execute')
    and not has_function_privilege('anon', 'public.save_shop_details(text, jsonb)', 'execute'),
    'a signed-in device may call it, anon may not');
select is((select count(*) from unnest(array['anon', 'authenticated']) r,
        unnest(array['save_shop_details_api(text, jsonb)', 'shop_rows(text)',
            'pull_projection_before_shop_details(bigint)', 'pull_projection_api(bigint)',
            'set_reorder_default_api(text, jsonb)', 'set_loading_default_api(text, jsonb)']) f
    where has_function_privilege(r, 'alm_private.' || f, 'execute')), 0::bigint,
    'and nobody calls what is behind it');

select * from finish();
rollback;
