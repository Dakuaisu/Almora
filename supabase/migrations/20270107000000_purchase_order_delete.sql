-- Deleting a purchase order (E5, 116, L6342-6356), the Owner's alone. The order stays, flagged,
-- so ids and numbers are kept (DEC-042), and every list, count and total skips it. Its goods
-- leave stock as if never received: each receipt's lot gives up what it holds; the pieces live
-- bills took from it become those lines' short pieces at the cost they were sold at, the line
-- frozen as a restore freezes one it moves, so every bill keeps its cost and profit; the pieces
-- a lower count took go to the count's shortage; then the other lots cover the shortages. The
-- lot stays, empty and without a cost (no shortage is priced at its rate: the HTML's order takes
-- its lots with it), for the cancelled bills that point at it. Average cost, buy price and
-- supplier prices stay. A receipt whose product was deleted since has no stock to give back. A
-- receipt whose product's lot names no source (D1), or another edits count, is refused. The
-- activity log gets 'po-delete'. Lots go in line and receipt order, a lot's bills in posting
-- order, as the core takes them.
alter table public.purchase_orders add column deleted boolean not null default false;

insert into alm_private.permissions (function_name, manager) values ('delete_purchase_order', false);

-- A deleted order takes no receipt, close or edit.
create function alm_private.purchase_order_open()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    if exists (select 1 from public.purchase_orders where id = new.po_id and deleted) then
        raise exception 'not_found: purchase order' using errcode = 'ALM07';
    end if;
    return new;
end;
$$;

create trigger purchase_order_open before insert or update on public.purchase_lines
    for each row execute function alm_private.purchase_order_open();
create trigger purchase_order_open before insert on public.purchase_receipts
    for each row execute function alm_private.purchase_order_open();

create function alm_private.delete_purchase_order_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_po public.purchase_orders;
    v_lot record;
    v_held record;
    v_live bigint;
    v_counted bigint;
    v_product bigint;
    v_rev bigint;
    v_moved boolean := false;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'delete_purchase_order', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    select * into v_po from public.purchase_orders
        where id = (p_terms ->> 'po')::bigint and not deleted for update;
    if not found then
        raise exception 'not_found: purchase order' using errcode = 'ALM07';
    end if;
    if v_po.edits is distinct from (p_terms ->> 'edits')::bigint then
        raise exception 'stale_review: purchase order' using errcode = 'ALM03';
    end if;
    -- A receipt from before its stock was recorded counts for its line's product.
    if exists (select 1 from (select r.position, r.inventory_recorded,
                    case when r.inventory_recorded then r.inventory_product else l.product_id end
                        as product,
                    row_number() over (partition by r.position order by r.seq) - 1 as nth
                from public.purchase_receipts r join public.purchase_lines l
                    on l.po_id = r.po_id and l.position = r.position
                where r.po_id = v_po.id) r
            where (exists (select 1 from public.products p where p.id = r.product)
                    or (r.product is null and not r.inventory_recorded))
                and not exists (select 1 from public.product_lots l where l.source = 'receipt'
                    and l.po_id = v_po.id and l.po_line = r.position and l.po_receipt = r.nth)) then
        perform alm_private.invalid('This order''s goods can''t be traced in stock, so it can''t be deleted.');
    end if;
    v_rev := alm_private.bump();
    for v_lot in select * from public.product_lots
        where source = 'receipt' and po_id = v_po.id order by po_line, po_receipt for update
    loop
        v_moved := true;
        select coalesce(sum(a.piece_qty), 0) into v_live from public.sale_line_lots a
            join public.sales s on s.id = a.sale_id where a.lot_id = v_lot.id and not s.cancelled;
        v_counted := v_lot.first_pieces - v_lot.piece_qty - v_live;
        if v_counted is null or v_counted < 0 then
            raise exception 'invalid_state: purchase order lot' using errcode = 'ALM08';
        end if;
        for v_held in select a.sale_id, a.position, a.piece_qty, l.pack_size
            from public.sale_line_lots a join public.sales s on s.id = a.sale_id
            join public.sale_lines l on l.sale_id = a.sale_id and l.position = a.position
            where a.lot_id = v_lot.id and not s.cancelled order by s.invoice_no, a.position
        loop
            delete from public.sale_line_lots where sale_id = v_held.sale_id
                and position = v_held.position and lot_id = v_lot.id;
            update public.sale_lines set frozen = true, frozen_unit = case when cost_minor is null
                    then null else div(2 * cost_minor::numeric + piece_qty, 2 * piece_qty)::bigint end
                where sale_id = v_held.sale_id and position = v_held.position and not frozen;
            perform alm_private.add_short(v_held.sale_id, v_held.position, v_lot.product_id,
                v_held.piece_qty, v_held.pack_size, coalesce(v_lot.unit_cost_minor, 0));
        end loop;
        update public.products set piece_qty = piece_qty - v_lot.first_pieces,
                count_short_qty = count_short_qty + v_counted, rev = v_rev
            where id = v_lot.product_id;
        update public.product_lots set piece_qty = 0, unit_cost_minor = null where id = v_lot.id;
    end loop;
    for v_product in select distinct product_id from public.product_lots
        where source = 'receipt' and po_id = v_po.id order by 1
    loop
        perform alm_private.settle_shorts(v_product);
    end loop;
    if v_moved then
        perform alm_private.move();
    end if;
    update public.purchase_orders set deleted = true, rev = v_rev where id = v_po.id;
    return alm_private.record(p_request_id, 'delete_purchase_order', p_terms, '{"done": true}');
end;
$$;

create function public.delete_purchase_order(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$ begin perform alm_private.require_permission('delete_purchase_order'); perform alm_private.manager_limits('delete_purchase_order', p_request_id, p_terms); return alm_private.delete_purchase_order_api(p_request_id, p_terms); end; $$;

-- A deleted order's lines no longer stop their product from being deleted.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.delete_product_api(text,jsonb)'::regprocedure);
    v_seam text := $seam$or exists (select 1 from public.purchase_lines where product_id = v_id and ordered > received + closed)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'purchase order delete: delete_product_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$or exists (select 1 from public.purchase_lines l
            join public.purchase_orders o on o.id = l.po_id
            where l.product_id = v_id and l.ordered > l.received + l.closed and not o.deleted)$new$);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.on_command()'::regprocedure);
    v_seam text := $seam$    when 'save_crate' then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'purchase order delete: on_command does not match';
    end if;
    execute replace(v_source, v_seam, $new$    when 'delete_purchase_order' then
        perform alm_private.log('po-delete',
            alm_private.po_number((v_terms ->> 'po')::bigint) || ' '
                || (select supplier_name from public.purchase_orders
                    where id = (v_terms ->> 'po')::bigint),
            null, '');
$new$ || v_seam);
end;
$migration$;

-- Both roles' books name a deleted order, and its edits count, as the core writes them.
create or replace function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as materialized (select alm_private.owner_book_before_order_edits() as value)
    select case when jsonb_typeof(b.value #> '{purchasing,orders}') = 'array'
        then jsonb_set(b.value, '{purchasing,orders}', coalesce((select jsonb_agg(
                t.e || case when o.edits > 0 then jsonb_build_object('edits', o.edits)
                        else '{}'::jsonb end
                    || case when o.deleted then '{"deleted": true}'::jsonb else '{}'::jsonb end
                order by t.n)
            from jsonb_array_elements(b.value #> '{purchasing,orders}') with ordinality t(e, n)
            left join public.purchase_orders o on o.id = (t.e ->> 'id')::bigint), '[]'::jsonb))
        else b.value end
    from book b;
$$;

-- The Owner's order rows leave a deleted order out.
alter function alm_private.pull_projection_api(bigint) rename to pull_projection_before_order_delete;

create function alm_private.pull_projection_api(p_checkpoint bigint)
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    v_out jsonb := alm_private.pull_projection_before_order_delete(p_checkpoint);
begin
    if jsonb_typeof(v_out #> '{rows,owner,purchase_orders}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,owner,purchase_orders}', coalesce((select jsonb_agg(e
                order by t.ord)
            from jsonb_array_elements(v_out #> '{rows,owner,purchase_orders}') with ordinality t(e, ord)
            join public.purchase_orders o on o.id = (e ->> 'id')::bigint and not o.deleted),
            '[]'::jsonb));
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.purchase_order_open() from public, anon, authenticated;
revoke all on function alm_private.delete_purchase_order_api(text, jsonb) from public, anon, authenticated;
revoke all on function public.delete_purchase_order(text, jsonb) from public, anon;
grant execute on function public.delete_purchase_order(text, jsonb) to authenticated, service_role;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
revoke all on function alm_private.pull_projection_before_order_delete(bigint)
    from public, anon, authenticated;
revoke all on function alm_private.pull_projection_api(bigint) from public, anon, authenticated;
