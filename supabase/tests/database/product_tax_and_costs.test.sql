-- Product tax and costs (20261229000000): GST %, Cess % and HSN (null = automatic), Avg Cost
-- (blank or 0 keeps none) and Opening Stock Cost (the opening lots still on hand; blank leaves
-- them), Owner only, refused when not amounts, and left alone by a save from before them.
-- Mirrors alm-core `set_product_costs` and the conformance case `product_tax_and_costs`.
begin;
create extension if not exists pgtap with schema extensions;
select plan(16);

create function pg_temp.as_role(p_role text) returns void language sql as $$
    select set_config('request.jwt.claims', jsonb_build_object('sub', 'tax-' || p_role,
        'app_metadata', jsonb_build_object('role', p_role))::text, true)::void
$$;
create function pg_temp.edit(p_extra jsonb) returns jsonb language sql as $$
    select jsonb_build_object('id', 1, 'new', false, 'item', 'Synthetic Lime', 'brand', '',
        'buy_minor', 3000, 'sell_minor', 5000, 'reorder', 6,
        'reviewed', jsonb_build_object('buy_minor', 3000, 'sell_minor', 5000)) || p_extra
$$;
create function pg_temp.product() returns jsonb language sql as $$
    select jsonb_build_array(gst_rate, cess, hsn, purchase_avg_minor) from public.products
        where id = 1
$$;
create function pg_temp.opening() returns jsonb language sql as $$
    select jsonb_agg(unit_cost_minor order by id) from public.product_lots
        where product_id = 1 and received_on is null and piece_qty > 0
$$;

select pg_temp.as_role('owner');
insert into public.products (id, item, buy_minor, sell_minor, stock, purchase_item, purchase_buy_minor)
    values (1, 'Synthetic Lime', 3000, 5000, 5, 'Synthetic Lime', 3000);
insert into public.product_lots (product_id, remaining, unit_cost_minor) values (1, 5, 3000);
create temp table before_all as select pg_temp.product() as product, pg_temp.opening() as opening;

select lives_ok($$select public.save_product('tax-old', pg_temp.edit('{}'))$$,
    'a save from before tax and costs');
select is(pg_temp.product(), (select product from before_all), 'leaves them as they were');

select throws_ok($$select public.save_product('tax-bad', pg_temp.edit('{"tax": {"gst_rate": "12%", "cess": null, "hsn": null}}'))$$,
    'ALM05', 'invalid_terms: GST % and Cess % must be percentages (0 or more), or blank.',
    'a GST % that is not a number is refused');
select throws_ok($$select public.save_product('tax-neg', pg_temp.edit('{"costs": {"avg_minor": -1, "opening_minor": null}}'))$$,
    'ALM05', 'invalid_terms: Costs must be amounts in rupees (0 or more), or blank.',
    'a negative cost is refused');
select pg_temp.as_role('manager');
select throws_ok($$select public.save_product('tax-m', pg_temp.edit('{"tax": {"gst_rate": 500, "cess": null, "hsn": null}}'))$$,
    'ALM06', 'denied', 'a Manager may not save a product');
select pg_temp.as_role('owner');
select is(pg_temp.product(), (select product from before_all), 'refusals change nothing');

select lives_ok($$select public.save_product('tax-1', pg_temp.edit('{"tax": {"gst_rate": 1250, "cess": 100, "hsn": " 2202 99 "},
        "costs": {"avg_minor": 4321, "opening_minor": 2222}}'))$$, 'tax and costs');
select is(pg_temp.product(), '[1250, 100, "2202 99", 4321]'::jsonb,
    'the overrides, the trimmed HSN and the average');
select is(pg_temp.opening(), '[2222]'::jsonb, 'the opening stock on hand takes its cost');
select ok((select purchase_cost_seq is not null from public.products where id = 1),
    'the average is listed in the book''s costs');
select is((alm_private.owner_book() #> '{purchasing,costs}') -> 0, '[1, 4321]'::jsonb,
    'the owner book carries it');
select is(public.save_product('tax-1', pg_temp.edit('{"tax": {"gst_rate": 1250, "cess": 100, "hsn": " 2202 99 "},
        "costs": {"avg_minor": 4321, "opening_minor": 2222}}')),
    (select outcome from public.command_requests where request_id = 'tax-1'), 'a retry replays');

select lives_ok($$select public.save_product('tax-2', pg_temp.edit('{"tax": {"gst_rate": null, "cess": null, "hsn": ""},
        "costs": {"avg_minor": 0, "opening_minor": null}}'))$$, 'blank: automatic, no average');
select is(pg_temp.product(), '[null, null, null, null]'::jsonb, 'blank is automatic and clears the average');
select is(pg_temp.opening(), '[2222]'::jsonb, 'a blank opening cost leaves it');
select ok((select purchase_cost_seq is null from public.products where id = 1),
    'a cleared average leaves the book''s costs');

select * from finish();
rollback;
