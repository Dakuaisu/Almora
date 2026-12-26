-- Cash Book notes (20261230000000): Goods Purchase and Misc Expense notes saved trimmed with a
-- day, left alone by a save from before them, changed by an edit, in the Owner book and both
-- roles' rows only when set, refused when not text. Mirrors alm-core `save_with_notes` and the
-- conformance case `cash_day_notes`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(11);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'cash-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.day(p_id text, p_notes jsonb default null) returns jsonb language sql as $$
    select jsonb_build_object('id', p_id::bigint, 'date', '2025-04-29', 'amounts', jsonb_build_object(
        'cash', 2000, 'paytm', 0, 'phonepe', 0, 'goods', 500, 'misc', 50, 'salary', 0, 'debt', 0))
        || case when p_notes is null then '{}'::jsonb else jsonb_build_object('notes', p_notes) end
$$;
create function pg_temp.notes() returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(goods_note, misc_note) order by id) from public.cash_days
$$;

select pg_temp.as_role('owner');
select lives_ok($$select public.save_cash_day('cash-old', pg_temp.day(null))$$,
    'a close from before notes');
select is(pg_temp.notes(), '[["", ""]]'::jsonb, 'has none');
select is((select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,cash_days}') e),
    (select e from jsonb_array_elements(public.pull_projection(null) #> '{rows,cash_days}') e) - 'goods_note' - 'misc_note',
    'and its row carries no note keys');
select throws_ok($$select public.save_cash_day('cash-bad', pg_temp.day(null, '{"goods": 1, "misc": ""}'))$$,
    'ALM05', 'invalid_terms: notes', 'a note that is not text is refused');
select lives_ok($$select public.save_cash_day('cash-new', pg_temp.day(null, '{"goods": " Water Sure ", "misc": "Polythene"}'))$$,
    'a close with notes');
select is(pg_temp.notes(), '[["", ""], ["Water Sure", "Polythene"]]'::jsonb, 'trimmed');
create temp table second as select max(id) as id from public.cash_days;
select lives_ok(format($$select public.save_cash_day('cash-edit-old', pg_temp.day(%L))$$,
    (select id from second)), 'an edit from before notes');
select is(pg_temp.notes() -> 1, '["Water Sure", "Polythene"]'::jsonb, 'keeps them');
select lives_ok(format($$select public.save_cash_day('cash-edit', pg_temp.day(%L, '{"goods": "", "misc": "Tea"}'))$$,
    (select id from second)), 'an edit with notes');
select is((select e - 'id' - 'date' - 'cash' - 'paytm' - 'phonepe' - 'goods' - 'misc' - 'salary' - 'debt'
        from jsonb_array_elements(alm_private.owner_book() -> 'cash_days') e
        where (e ->> 'id')::bigint = (select id from second)),
    '{"misc_note": "Tea"}'::jsonb, 'the book carries the note that is set');
select is((select e ->> 'misc_note'
        from jsonb_array_elements(public.pull_projection(null) #> '{rows,cash_days}') e
        where (e ->> 'id')::bigint = (select id from second)), 'Tea', 'so do the Owner''s rows');

select * from finish();
rollback;
