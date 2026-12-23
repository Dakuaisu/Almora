begin;
create extension if not exists pgtap with schema extensions;
select plan(25);

select set_config('request.jwt.claims', '{"sub":"pack-owner","app_metadata":{"role":"owner"}}', true);
insert into public.customers (id, name) values ('pack-customer', 'Synthetic pack customer');

create function pg_temp.product(p_id bigint, p_new boolean, p_extra jsonb) returns jsonb language sql as $$
    select jsonb_build_object('id', p_id, 'new', p_new, 'item', 'Synthetic pack ' || p_id,
        'brand', '', 'buy_minor', 3000, 'sell_minor', 6000, 'reorder', null, 'reviewed', null) || p_extra
$$;
create function pg_temp.receive(p_request text, p_id bigint, p_packets integer) returns jsonb language plpgsql as $$
declare
    v_po bigint;
begin
    v_po := (public.save_purchase_order(p_request || '-po', jsonb_build_object(
        'supplier', jsonb_build_object('id', null, 'name', 'Synthetic pack supplier'),
        'date', '2026-01-01', 'note', '', 'lines', jsonb_build_array(jsonb_build_object(
            'item', 'Synthetic pack ' || p_id, 'product_id', p_id, 'ordered', p_packets,
            'rate_minor', 3000)))) ->> 'created')::bigint;
    return public.receive_purchase_order(p_request, jsonb_build_object('po', v_po,
        'date', '2026-01-01', 'today', '2026-01-01',
        'lines', jsonb_build_array(jsonb_build_object('quantity', p_packets, 'rate_minor', 3000)),
        'remaining', jsonb_build_array(p_packets)));
end;
$$;
create function pg_temp.probe(p_role text, p_terms jsonb) returns text language plpgsql as $$
begin
    begin
        perform set_config('request.jwt.claims', jsonb_build_object('sub', 'pack-' || p_role,
            'app_metadata', jsonb_build_object('role', p_role))::text, true);
        perform public.save_product('pack-probe', p_terms);
        raise exception 'rollback probe' using errcode = 'ALM99';
    exception when others then
        return case when sqlstate = 'ALM99' then 'ok' else sqlstate end;
    end;
end;
$$;
create function pg_temp.state(p_id bigint) returns jsonb language sql as $$
    select jsonb_build_array(
        (select to_jsonb(p) from public.products p where id = p_id),
        (select to_jsonb(t) from public.checkout_terms t where product_id = p_id),
        (select jsonb_agg(to_jsonb(l) order by id) from public.product_lots l where product_id = p_id),
        (select to_jsonb(s) from public.authority_state s),
        (select count(*) from public.command_requests))
$$;
create function pg_temp.terms(p_id bigint) returns text language sql as $$
    select format('%s %s %s', pack, piece_minor, case_minor) from public.checkout_terms where product_id = p_id
$$;

-- A new product with Pcs/Packet 6: received in packets, sold in pieces. DEC-039: the piece price
-- is the MRP, zero while none is set (no longer the sell rate divided by the pack).
select is(public.save_product('pack-new', pg_temp.product(89201, true, '{"pack":6}')),
    '{"done": true}'::jsonb, 'a new product saves its Pcs/Packet');
select is(pg_temp.terms(89201), '6 0 6000', 'checkout terms carry the pack, the case price and the piece price');
select ok((select pack_size = 6 and checkout_pack_declared and piece_qty = 0 from public.products where id = 89201)
    and (select bool_and(pack_size = 6) from public.product_lots where product_id = 89201),
    'the product and its opening lot take pack 6 with no stock');
select is(public.save_product('pack-new', pg_temp.product(89201, true, '{"pack":6}')),
    '{"done": true}'::jsonb, 'an identical retry returns the recorded outcome');
select is(pg_temp.receive('pack-receive', 89201, 5), '{"done": true}'::jsonb, 'five packets are received');
select ok((select piece_qty = 30 and stock = 5 from public.products where id = 89201),
    'five packets of six are 30 pieces');
select public.save_crate('pack-crate', '{"id":null,"name":"Synthetic loose four","price_minor":4000,"components":[{"product_id":89201,"quantity":4,"piece":true}]}');
select public.sell_crate('pack-sale', jsonb_build_object('draft_id', '9101',
    'template', (select id from public.crate_templates where name = 'Synthetic loose four'),
    'quantity', 1, 'customer_id', 'pack-customer', 'customer', 'Synthetic pack customer',
    'date', '2026-01-01', 'paid_minor', 0, 'rate_minor', 4000,
    'components', '[{"product_id":89201,"quantity":4,"piece":true}]'::jsonb));
select ok((select piece_qty = 26 and stock = 4 from public.products where id = 89201),
    'a crate of four loose pieces leaves 26 pieces, 4 + 2pc');

-- DEC-035: a declared pack does not change while pieces are on hand.
create temp table before_refusal as select pg_temp.state(89201) as state;
select throws_ok($$select public.save_product('pack-refused', pg_temp.product(89201, false, '{"pack":12}'))$$,
    'ALM05', 'invalid_terms: Pcs/Packet can only change when this product has no stock on hand (stock keeps the pack size it came in).',
    'a declared pack is refused while pieces are on hand');
select is(pg_temp.probe('owner', pg_temp.product(89201, false, '{"pack":1}')), 'ALM05',
    'going back to one piece is refused too');
select is(pg_temp.probe('manager', pg_temp.product(89201, false, '{"pack":6}')), 'ALM06',
    'a Manager cannot save products');
select is(pg_temp.state(89201), (select state from before_refusal), 'refusals and probes leave no effects');

-- Saves that keep the pack: the same pack, no pack, a null pack.
select public.save_product('pack-same', pg_temp.product(89201, false, '{"pack":6,"brand":"Synthetic Co"}'));
select ok((select brand = 'Synthetic Co' and pack_size = 6 and piece_qty = 26 from public.products where id = 89201)
    and pg_temp.terms(89201) = '6 0 6000', 'the same pack saves the other fields and keeps the terms');
select public.save_product('pack-absent', pg_temp.product(89201, false, '{"sell_minor":6600}'));
select public.save_product('pack-null', pg_temp.product(89201, false, '{"sell_minor":6600,"pack":null}'));
select ok((select sell_minor = 6600 and pack_size = 6 and piece_qty = 26 from public.products where id = 89201)
    and pg_temp.terms(89201) = '6 0 6000', 'a save without a pack, or with null, leaves the pack as it is');

-- At zero stock the pack changes; past lots and the sale keep pack 6, new receipts use 12.
select public.count_stock('pack-zero', '{"product_id":89201,"date":"2026-01-01","counted":0,"loose_piece_qty":0,"on_hand_piece_qty":26,"pack_size":6}');
select is(public.save_product('pack-twelve', pg_temp.product(89201, false, '{"sell_minor":6600,"pack":12}')),
    '{"done": true}'::jsonb, 'the pack changes at zero stock');
select is(pg_temp.terms(89201), '12 0 6600', 'the terms follow the new pack and the sell rate');
select ok((select pack_size = 12 and piece_qty = 0 from public.products where id = 89201),
    'the product shows pack 12 with no stock');
select ok((select bool_and(pack_size = 6) from public.sale_lines where product_id = 89201)
    and (select bool_and(pack_size = 6) from public.product_lots where product_id = 89201),
    'the sale and the lots received before keep pack 6');
select pg_temp.receive('pack-receive-twelve', 89201, 2);
select ok((select piece_qty = 24 and stock = 2 from public.products where id = 89201)
    and exists (select 1 from public.product_lots where product_id = 89201 and pack_size = 12 and piece_qty = 24),
    'two packets of twelve received after the change are 24 pieces');
select ok((select bool_and(pack_size = 6) from public.purchase_receipts r join public.purchase_orders o on o.id = r.po_id
        where r.inventory_product = 89201 and r.receipt_date = '2026-01-01' and r.quantity = 5),
    'the first receipt keeps pack 6');

-- A product first saved with one piece declares its pack later, with stock on hand.
select public.save_product('pack-single', pg_temp.product(89202, true, '{"pack":1}'));
select ok((select pack_size = 1 and not checkout_pack_declared from public.products where id = 89202)
    and pg_temp.terms(89202) is null, 'one piece per packet declares nothing');
select pg_temp.receive('pack-single-receive', 89202, 5);
select is(public.save_product('pack-first', pg_temp.product(89202, false, '{"pack":6}')),
    '{"done": true}'::jsonb, 'a first declaration is accepted with stock on hand');
select ok((select piece_qty = 30 and stock = 5 and pack_size = 6 and checkout_pack_declared
        from public.products where id = 89202), 'the five packets on hand become 30 pieces');
select ok((select sum(piece_qty) = 30 and bool_and(pack_size = 6) from public.product_lots where product_id = 89202)
    and (select bool_and(pack_size = 6) from public.purchase_receipts where inventory_product = 89202),
    'the lots and the receipt are converted with it');

-- Pcs/Packet must be a positive whole number.
select throws_ok($$select public.save_product('pack-text', pg_temp.product(89202, false, '{"pack":"6"}'))$$,
    'ALM05', 'invalid_terms: Pcs/Packet must be a whole number.', 'a pack sent as text is refused with its message');
select is_empty($$select value from (values ('0'::jsonb), ('-6'), ('2.5'), ('6.0'), ('true'),
    ('2147483648'), ('[6]')) t(value)
    where pg_temp.probe('owner', pg_temp.product(89202, false, jsonb_build_object('pack', value))) <> 'ALM05'$$,
    'zero, negative, fractional, boolean, oversized and list packs are refused');

select * from finish();
rollback;
