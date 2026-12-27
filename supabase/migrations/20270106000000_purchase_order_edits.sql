-- A purchase order's edits count (E3): raised by every change to the order, each of which bumps
-- the order's revision once a command (an edit, a receipt, a close, a supplier rename), and named
-- in both roles' books once above 0. save_purchase_order with a `po` saves the PO form over that
-- order, refused as a new order is; an order no longer Pending, or changed since the form opened
-- (`edits`), is a stale review and nothing is saved.
alter table public.purchase_orders add column edits bigint not null default 0
    constraint purchase_orders_edits_check check (edits >= 0);

create function alm_private.purchase_order_edits()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if new.rev is distinct from old.rev then
        new.edits := old.edits + 1;
    end if;
    return new;
end;
$$;

create trigger purchase_order_edits before update on public.purchase_orders
    for each row execute function alm_private.purchase_order_edits();

alter function alm_private.save_purchase_order_api(text, jsonb) rename to save_purchase_order_new;

create function alm_private.save_purchase_order_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
set search_path = ''
as $$
declare
    v_done jsonb;
    v_po public.purchase_orders;
    v_name text := btrim(coalesce(p_terms #>> '{supplier,name}', ''));
    v_supplier bigint;
    v_line jsonb;
    v_position integer := 0;
    v_rev bigint;
begin
    if not p_terms ? 'po' then
        return alm_private.save_purchase_order_new(p_request_id, p_terms);
    end if;
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'save_purchase_order', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if v_name = '' then
        perform alm_private.invalid('Enter supplier');
    end if;
    if not exists (select 1 from jsonb_array_elements(coalesce(p_terms -> 'lines', '[]')) l
            where btrim(coalesce(l ->> 'item', '')) <> '') then
        perform alm_private.invalid('Add at least one item with an order quantity');
    end if;
    if alm_private.text_date(p_terms -> 'date') is null then
        perform alm_private.invalid('Pick the order date');
    end if;
    select * into v_po from public.purchase_orders where id = (p_terms ->> 'po')::bigint for update;
    if not found then
        raise exception 'not_found: purchase order' using errcode = 'ALM07';
    end if;
    if v_po.cancelled or v_po.edits is distinct from (p_terms ->> 'edits')::bigint
            or exists (select 1 from public.purchase_lines
                where po_id = v_po.id and (received > 0 or closed > 0)) then
        raise exception 'stale_review: purchase order' using errcode = 'ALM03';
    end if;
    perform pg_advisory_xact_lock(hashtextextended('suppliers', 0));
    v_rev := alm_private.bump();
    select id into v_supplier from public.suppliers where lower(name) = lower(v_name);
    if not found then
        select coalesce(max(id) + 1, 0) into v_supplier from public.suppliers;
        insert into public.suppliers (id, name, rev) values (v_supplier, v_name, v_rev);
    end if;
    update public.purchase_orders set supplier_id = v_supplier, supplier_name = v_name,
            order_date = alm_private.text_date(p_terms -> 'date'),
            note = coalesce(p_terms ->> 'note', ''), rev = v_rev
        where id = v_po.id;
    delete from public.purchase_lines where po_id = v_po.id;
    for v_line in select * from jsonb_array_elements(p_terms -> 'lines') loop
        continue when btrim(coalesce(v_line ->> 'item', '')) = '';
        if coalesce((v_line ->> 'ordered')::integer, 0) <= 0 or (v_line ->> 'rate_minor')::bigint < 0 then
            perform alm_private.invalid('line');
        end if;
        insert into public.purchase_lines (po_id, position, item, product_id, ordered, rate_minor)
            values (v_po.id, v_position, v_line ->> 'item',
                coalesce((v_line ->> 'product_id')::bigint,
                    (select id from public.products where item = v_line ->> 'item')),
                (v_line ->> 'ordered')::integer, (v_line ->> 'rate_minor')::bigint);
        v_position := v_position + 1;
    end loop;
    return alm_private.record(p_request_id, 'save_purchase_order', p_terms, '{"done": true}');
end;
$$;

alter function alm_private.owner_book() rename to owner_book_before_order_edits;

create function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as materialized (select alm_private.owner_book_before_order_edits() as value)
    select case when jsonb_typeof(b.value #> '{purchasing,orders}') = 'array'
        then jsonb_set(b.value, '{purchasing,orders}', coalesce((select jsonb_agg(
                case when o.edits > 0 then t.e || jsonb_build_object('edits', o.edits) else t.e end
                order by t.n)
            from jsonb_array_elements(b.value #> '{purchasing,orders}') with ordinality t(e, n)
            left join public.purchase_orders o on o.id = (t.e ->> 'id')::bigint), '[]'::jsonb))
        else b.value end
    from book b;
$$;

revoke all on function alm_private.purchase_order_edits() from public, anon, authenticated;
revoke all on function alm_private.save_purchase_order_new(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.save_purchase_order_api(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.owner_book_before_order_edits()
    from public, anon, authenticated;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
