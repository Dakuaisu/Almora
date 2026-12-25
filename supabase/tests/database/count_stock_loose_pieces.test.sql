begin;
create extension if not exists pgtap with schema extensions;
select plan(37);

select set_config('request.jwt.claims', '{"sub":"count-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, stock) values
    (89001, 'Synthetic count six-pack', 100, 5), (89002, 'Synthetic single', 100, 3);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values
    (89001, 5, 60), (89002, 3, 40);
insert into public.checkout_terms (product_id, pack, piece_minor, case_minor)
    values (89001, 6, 20, 100);
update public.products set piece_qty = 27 where id = 89001;
update public.product_lots set piece_qty = 27 where product_id = 89001;

create function pg_temp.terms() returns jsonb language sql as $$
    select '{"product_id":89001,"date":"2026-01-01","counted":4,"on_hand":4,"on_hand_piece_qty":27,"pack_size":6}'::jsonb
$$;
create function pg_temp.probe(p_role text, p_terms jsonb) returns text language plpgsql as $$
begin
    begin
        perform set_config('request.jwt.claims', jsonb_build_object('sub', 'probe-' || p_role,
            'app_metadata', jsonb_build_object('role', p_role))::text, true);
        perform public.count_stock('count-probe', p_terms);
        raise exception 'rollback probe' using errcode = 'ALM99';
    exception when others then
        return case when sqlstate = 'ALM99' then 'ok' else sqlstate end;
    end;
end;
$$;
create function pg_temp.snapshot() returns jsonb language sql as $$
    select jsonb_build_array(
        (select to_jsonb(p) from public.products p where id = 89001),
        (select jsonb_agg(to_jsonb(l) order by id) from public.product_lots l where product_id = 89001),
        (select jsonb_agg(to_jsonb(c) order by id) from public.stock_counts c where product_id = 89001),
        (select jsonb_agg(to_jsonb(a) order by id) from public.activity a where subject = 'Synthetic count six-pack'),
        (select to_jsonb(s) from public.authority_state s),
        (select jsonb_agg(to_jsonb(r) order by request_id) from public.command_requests r))
$$;

create temp table before_refusals as select pg_temp.snapshot() as state;
select is(pg_temp.probe('owner', pg_temp.terms() || '{"counted":5}'), 'ALM05', 'owner must enter loose pieces for a changed packet count');
select is(pg_temp.probe('manager', pg_temp.terms() || '{"counted":5,"loose_piece_qty":null}'), 'ALM05', 'manager must enter loose pieces when wire sends null');
select throws_ok($$select public.count_stock('count-message', pg_temp.terms() || '{"counted":5}')$$,
    'ALM05', 'invalid_terms: Enter loose pieces (0 if none).', 'missing loose pieces exposes the exact app message');
select is(pg_temp.probe('owner', pg_temp.terms() || '{"counted":5,"on_hand_piece_qty":26}'), 'ALM03', 'stale exact pieces take precedence over missing loose');
select is(pg_temp.probe('manager', pg_temp.terms() || '{"counted":5,"pack_size":5}'), 'ALM03', 'stale pack takes precedence over missing loose');
select is(pg_temp.probe('owner', pg_temp.terms() - 'on_hand_piece_qty'), 'ok', 'matching pack-only snapshot is accepted');
select is(pg_temp.probe('manager', pg_temp.terms() || '{"pack_size":null}'), 'ok', 'matching pieces-only snapshot is accepted');
select is(pg_temp.probe('owner', pg_temp.terms() || '{"counted_piece_qty":26,"loose_piece_qty":0}'), 'ALM05', 'exact and loose counts cannot both be supplied');
select is(pg_temp.probe('manager', pg_temp.terms() || '{"counted_piece_qty":26,"loose_piece_qty":null}'), 'ok', 'null loose does not conflict with an exact count');
select is(pg_temp.probe('owner', pg_temp.terms()), 'ok', 'absent loose preserves an unchanged packet count');
select is(pg_temp.probe('manager', pg_temp.terms() || '{"loose_piece_qty":7}'), 'ok', 'manager may enter more than a pack of loose pieces');
select is(pg_temp.probe('owner', (pg_temp.terms() - 'pack_size') || '{"counted_piece_qty":26}'), 'ok', 'the existing exact-piece review key remains supported');
select is(pg_temp.probe('manager', (pg_temp.terms() - array['on_hand_piece_qty','pack_size']) || '{"on_hand":3}'), 'ALM03', 'legacy whole packet mismatch is stale');
select is(pg_temp.probe('owner', pg_temp.terms() || '{"counted_piece_qty":27,"loose_piece_qty":0,"on_hand_piece_qty":26}'), 'ALM03', 'stale review precedes conflicting count representations');
select is(pg_temp.probe('manager', pg_temp.terms() - array['on_hand_piece_qty','pack_size']), 'ok', 'legacy whole-packet review remains accepted');
select throws_ok($$select public.count_stock('count-loose-text', pg_temp.terms() || '{"loose_piece_qty":"bad"}')$$,
    'ALM05', 'invalid_terms: Loose pieces must be a whole number.', 'invalid loose text has its own message');
select is_empty($$select role, terms from (values
    ('manager', pg_temp.terms() || '{"counted":1.5,"loose_piece_qty":0}'::jsonb),
    ('owner', pg_temp.terms() || '{"loose_piece_qty":-1}'::jsonb),
    ('manager', pg_temp.terms() || '{"loose_piece_qty":1.5}'::jsonb),
    ('owner', pg_temp.terms() || '{"loose_piece_qty":"bad"}'::jsonb),
    ('owner', pg_temp.terms() || '{"fridge":-1}'::jsonb),
    ('manager', pg_temp.terms() || '{"fridge":2147483648}'::jsonb),
    ('owner', pg_temp.terms() || '{"counted":9999999999999999999,"loose_piece_qty":0}'::jsonb),
    ('manager', pg_temp.terms() || '{"counted":715827882,"loose_piece_qty":4}'::jsonb),
    ('owner', pg_temp.terms() || '{"loose_piece_qty":999999999999999999999999999999}'::jsonb),
    ('manager', pg_temp.terms() || '{"counted_piece_qty":9223372036854775808}'::jsonb)
) x(role, terms) where pg_temp.probe(role, terms) <> 'ALM05'$$, 'invalid and overflowing quantities are ALM05 for both roles');
select is(pg_temp.probe('guest', pg_temp.terms()), 'ALM06', 'non-members are denied');
select ok(not has_function_privilege('authenticated', 'alm_private.count_stock_api(text,jsonb)', 'execute'), 'authenticated callers cannot execute the private implementation directly');
select is(pg_temp.snapshot(), (select state from before_refusals), 'refusals and rolled-back probes have no effects');

select public.count_stock('count-blank', pg_temp.terms() || '{"loose_piece_qty":null,"fridge":2}');
select ok((select piece_qty = 27 and stock = 4 and fridge = 2 from public.products where id = 89001), 'null loose preserves exact stock and updates fridge');
select is((select jsonb_agg(to_jsonb(l) order by id) from public.product_lots l where product_id = 89001),
    (select state -> 1 from before_refusals), 'blank loose preserves lots');
select ok((select movement from public.authority_state) = ((select state -> 4 ->> 'movement' from before_refusals)::bigint)
    and not exists (select 1 from public.stock_counts where product_id = 89001)
    and not exists (select 1 from public.activity where subject = 'Synthetic count six-pack'), 'blank loose makes no movement, count or activity');

select set_config('request.jwt.claims', '{"sub":"count-manager","app_metadata":{"role":"manager"}}', true);
select public.count_stock('count-exact-noop', pg_temp.terms() || '{"loose_piece_qty":3}');
select ok((select piece_qty = 27 from public.products where id = 89001)
    and not exists (select 1 from public.stock_counts where product_id = 89001), '4 full plus 3 loose is an exact no-op');
select public.count_stock('count-manager-explicit', pg_temp.terms() || '{"loose_piece_qty":0,"reason":"damage"}');
select is((select piece_qty from public.products where id = 89001), 24::bigint, 'explicit zero removes the loose stock');
select is((select piece_qty from public.product_lots where product_id = 89001), 24::bigint, 'decrease consumes exact FIFO pieces');
select is((select movement from public.authority_state),
    (select (state -> 4 ->> 'movement')::bigint + 1 from before_refusals), 'an exact movement increments the epoch once');
select ok((select from_piece_qty = 27 and to_piece_qty = 24 and pack_size = 6 and reason = 'damage'
    from public.stock_counts where product_id = 89001), 'count ledger freezes exact quantities, pack and reason');
select is((select detail from public.activity where subject = 'Synthetic count six-pack'),
    '4 + 3pc → 4 (Damage / leakage)', 'activity describes the actual piece adjustment');
create temp table after_count as select pg_temp.snapshot() as state;
select is(public.count_stock('count-manager-explicit', pg_temp.terms() || '{"loose_piece_qty":0,"reason":"damage"}'),
    '{"done":true}'::jsonb, 'identical replay succeeds despite the now-stale snapshot');
select is(pg_temp.snapshot(), (select state from after_count), 'replay does not duplicate side effects');
select throws_ok($$select public.count_stock('count-manager-explicit', pg_temp.terms() || '{"loose_piece_qty":1}')$$,
    'ALM01', null, 'a conflicting reuse is rejected before stale validation');
select is(pg_temp.snapshot(), (select state from after_count), 'conflict leaves no effects');

select set_config('request.jwt.claims', '{"sub":"count-owner","app_metadata":{"role":"owner"}}', true);
select public.count_stock('count-over-pack', pg_temp.terms() || '{"on_hand_piece_qty":24,"counted":4,"loose_piece_qty":8}');
select ok((select piece_qty = 32 and stock = 5 from public.products where id = 89001)
    and (select sum(piece_qty) = 32 from public.product_lots where product_id = 89001), 'loose pieces may exceed a pack and the increase creates exact stock');
select public.count_stock('count-reset-one', pg_temp.terms() || '{"on_hand_piece_qty":32,"loose_piece_qty":3}');
select public.count_stock('count-full-five', pg_temp.terms() || '{"counted":5,"loose_piece_qty":0}');
select is((select piece_qty from public.products where id = 89001), 30::bigint, '5 full and explicit zero yields 30');
select public.count_stock('count-reset-two', pg_temp.terms() || '{"on_hand_piece_qty":30,"loose_piece_qty":3}');
select public.count_stock('count-carry', pg_temp.terms() || '{"counted":3,"loose_piece_qty":8}');
select ok((select piece_qty = 26 and stock = 4 from public.products where id = 89001)
    and (select detail from public.activity where subject = 'Synthetic count six-pack' order by id desc limit 1) = '4 + 3pc → 4 + 2pc', '3 full plus 8 loose shows 4 + 2pc');
select public.count_stock('count-single', '{"product_id":89002,"date":"2026-01-01","counted":7,"on_hand_piece_qty":3,"pack_size":1}');
select is((select piece_qty from public.products where id = 89002), 7::bigint, 'a one-piece pack keeps the single count field');

select * from finish();
rollback;
