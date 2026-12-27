-- The book is built once a pull (20270103010000): with each owner_book() layer reading the one
-- below through a materialized WITH, a full pull and the device's pull_changes, as the Owner and
-- as a Manager, call the innermost layer once. Inlined, the layers multiplied to 144 calls.
begin;
create extension if not exists pgtap with schema extensions;
select plan(4);

create temp sequence book_calls;
alter function alm_private.owner_book_before_pieces() rename to owner_book_counted;
create function alm_private.owner_book_before_pieces() returns jsonb language plpgsql stable
    set search_path = '' as $$
begin
    perform nextval('pg_temp.book_calls');
    return alm_private.owner_book_counted();
end;
$$;
create function pg_temp.builds(p_role text, p_pull text) returns bigint language plpgsql as $$
begin
    perform set_config('request.jwt.claims', jsonb_build_object('sub', 'book-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true);
    perform setval('pg_temp.book_calls', 1, false);
    execute format('select public.%I(null::bigint)', p_pull);
    return nextval('pg_temp.book_calls') - 1;
end;
$$;

select is(pg_temp.builds('owner', 'pull_projection'), 1::bigint,
    'an Owner''s full pull builds the book once');
select is(pg_temp.builds('manager', 'pull_projection'), 1::bigint, 'and a Manager''s');
select is(pg_temp.builds('owner', 'pull_changes'), 1::bigint,
    'pull_changes builds it once for the Owner');
select is(pg_temp.builds('manager', 'pull_changes'), 1::bigint, 'and for a Manager');

select * from finish();
rollback;
