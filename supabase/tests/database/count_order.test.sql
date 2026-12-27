-- The Adjust Log's order (20270105000000): each count in the Owner's book names its
-- stock_counts.id as `seq`, so the numbers rise in the order the counts were saved, across
-- products; a Manager's book has no counts.
begin;
create extension if not exists pgtap with schema extensions;
select plan(4);

select set_config('request.jwt.claims', '{"sub":"order-owner","app_metadata":{"role":"owner"}}', true);
insert into public.products (id, item, sell_minor, buy_minor, stock)
    values (98811, 'Synthetic Order Lime', 100, 60, 0), (98812, 'Synthetic Order Soda', 100, 60, 0);
update public.products set stock = 5 where id in (98811, 98812);
insert into public.product_lots (product_id, remaining, unit_cost_minor)
    values (98811, 5, 55), (98812, 5, 55);
select public.count_stock('order-lime', '{"product_id":98811,"counted_piece_qty":4,"on_hand_piece_qty":5,"date":"2026-01-01","reason":"count"}');
select public.count_stock('order-soda', '{"product_id":98812,"counted_piece_qty":3,"on_hand_piece_qty":5,"date":"2026-01-01","reason":"count"}');
select public.count_stock('order-lime-again', '{"product_id":98811,"counted_piece_qty":6,"on_hand_piece_qty":4,"date":"2026-01-01","reason":"count"}');

create function pg_temp.seqs(p_product bigint) returns jsonb language sql as $$
    select jsonb_agg(c -> 'seq' order by n)
        from jsonb_array_elements(alm_private.owner_book() -> 'products') e,
            jsonb_array_elements(e -> 'counts') with ordinality t(c, n)
        where (e ->> 'id')::bigint = p_product
$$;
select is(pg_temp.seqs(98811), (select jsonb_agg(id order by id) from public.stock_counts
        where product_id = 98811), 'each count names its stock_counts id');
select is(pg_temp.seqs(98812), (select jsonb_agg(id order by id) from public.stock_counts
        where product_id = 98812), 'the other product''s count too');
select ok((pg_temp.seqs(98811) ->> 0)::bigint < (pg_temp.seqs(98812) ->> 0)::bigint
        and (pg_temp.seqs(98812) ->> 0)::bigint < (pg_temp.seqs(98811) ->> 1)::bigint,
    'the numbers rise in the order the counts were saved, across products');

select set_config('request.jwt.claims', '{"sub":"order-manager","app_metadata":{"role":"manager"}}', true);
select ok(not exists (select 1 from jsonb_array_elements(
        public.pull_projection(null) #> '{rows,manager,book,products}') e where e ? 'counts'),
    'a Manager''s book has no counts');

select * from finish();
rollback;
