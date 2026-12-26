-- As-sold packs (20261231000000): a first Pcs/Packet declaration converts the pieces bills hold
-- and records each converted line's pack as sold; the book reports it, and a kept line's pieces
-- scale what it holds. Mirrors alm-core `tests/as_sold_packs.rs` and the differential
-- `first_pack_after_sales`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(10);

select set_config('request.jwt.claims', '{"sub":"sold-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, mrp_minor, stock, piece_qty)
    values (4201, 'Synthetic loose lime', 5000, 1000, 10, 10);
insert into public.product_lots (product_id, remaining, unit_cost_minor, piece_qty, pack_size)
    values (4201, 10, 3000, 10, 1);
insert into public.customers (id, name) values ('c42', 'Synthetic Pack Buyer');

create function pg_temp.bill(p_draft text, p_quantity integer, p_price bigint, p_piece boolean)
returns jsonb language sql as $$
    select jsonb_build_object('draft_id', p_draft,
        'lines', jsonb_build_array(jsonb_build_object('product_id', 4201,
            'quantity', p_quantity, 'unit_price_minor', p_price, 'piece', p_piece)),
        'customer_id', 'c42', 'customer', 'Synthetic Pack Buyer', 'date', '2026-02-01',
        'paid_minor', 0, 'loading_minor', 200)
$$;
create function pg_temp.lines() returns jsonb language sql as $$
    select jsonb_agg(jsonb_build_array(s.draft_id, l.piece_qty, l.pack_size, l.sold_pack)
        order by s.draft_id)
    from public.sale_lines l join public.sales s on s.id = l.sale_id where l.product_id = 4201
$$;
create function pg_temp.line_packs(p_draft text) returns jsonb language sql as $$
    select e -> 'line_packs' from jsonb_array_elements(
        alm_private.sale_line_terms(alm_private.owner_book()) -> 'sales') e
    where e ->> 'draft' = p_draft
$$;

select ok(not has_function_privilege('authenticated',
        'alm_private.kept_pieces(bigint,bigint,bigint)', 'execute'),
    'the API roles cannot call kept_pieces');
select is(array[alm_private.kept_pieces(12, 2, 2), alm_private.kept_pieces(12, 2, 3),
        alm_private.kept_pieces(7, 2, 3), alm_private.kept_pieces(0, 2, 3)],
    array[12, 18, 3, 3]::bigint[],
    'a kept line scales what it holds, else counts its quantity');

-- 2 pieces at ₹10 with ₹2 loading a packet (a piece is a packet): ₹24.00; 3 packets at ₹50.
select is(public.post_sale('sold-1', pg_temp.bill('tap:sold-1', 2, 1000, true)) ->> 'total_minor',
    '2400', 'a Piece line before any declaration');
select is(public.post_sale('sold-2', pg_temp.bill('tap:sold-2', 3, 5000, false)) ->> 'total_minor',
    '15600', 'a Packet line before any declaration');
select is(pg_temp.line_packs('tap:sold-1'), '[1]'::jsonb, 'the Piece bill froze its pack');
select is(pg_temp.line_packs('tap:sold-2'), 'null'::jsonb, 'a Packet bill reports none');

insert into public.checkout_terms (product_id, pack, piece_minor, case_minor) values (4201, 6, 1000, 5000);
select is(pg_temp.lines(), '[["tap:sold-1", 12, 6, 1], ["tap:sold-2", 18, 6, 1]]'::jsonb,
    'the declaration converts the pieces and records the pack each line was sold with');
select is(pg_temp.line_packs('tap:sold-1'), '[1]'::jsonb,
    'the book reports the Piece line''s pack as sold');
select is(pg_temp.line_packs('tap:sold-2'), '[1]'::jsonb,
    'and the converted Packet line''s');

-- A Piece line converted before 20261231000000 has no sold_pack: its pack is worked out.
update public.sale_lines set sold_pack = null where product_id = 4201;
select is(pg_temp.line_packs('tap:sold-1'), '[1]'::jsonb,
    'pack_size * quantity / piece_qty for a Piece line converted earlier');

select * from finish();
rollback;
