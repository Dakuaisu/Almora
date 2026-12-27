-- Where a lot came from and the pieces first put in it (DEC-042, HTML `lotsMapAll` and
-- `showLots`, L1180-1395): the opening stock; a purchase order's receipt, by the order, its line
-- and that line's receipt (each counted from 0); or a stock count that found more. A count's new
-- lot costs what a shortage would that day (`short_unit`). Lots from before this are given what
-- can be read back (`backfill_lot_sources`), and every lot then has a cost. The book names the
-- pieces and the source after a lot's other figures, only when either is known.

alter table public.product_lots
    add column first_pieces bigint check (first_pieces >= 0),
    add column source text check (source in ('opening', 'receipt', 'count')),
    add column po_id bigint,
    add column po_line integer,
    add column po_receipt integer,
    add constraint product_lots_receipt_source check ((source = 'receipt')
        = (po_id is not null and po_line is not null and po_receipt is not null));

-- A product's dated lots that have a cost, in id order, are its purchase receipts in seq order;
-- its undated lots are its opening stock and its dated lots without a cost its counts. Where the
-- numbers do not match, that product's lots keep no source. Then (DEC-042) a count's lot costs
-- the shortage's cost and an opening lot without one the average cost, else the buy price.
create function alm_private.backfill_lot_sources()
returns void
language plpgsql
set search_path = ''
as $$
declare
    v_product record;
begin
    for v_product in select p.id, p.purchase_avg_minor, p.buy_minor,
            alm_private.short_unit(p.id) as short_unit
        from public.products p order by p.id loop
        if (select count(*) from public.product_lots where product_id = v_product.id
                and source is null and received_on is not null and unit_cost_minor is not null)
            = (select count(*) from public.purchase_receipts
                where inventory_recorded and inventory_product = v_product.id) then
            update public.product_lots l set source = 'receipt', po_id = r.po_id,
                    po_line = r.position, po_receipt = r.receipt,
                    first_pieces = r.quantity::bigint * r.pack_size
                from (select lot.id, receipt.po_id, receipt.position, receipt.receipt,
                        receipt.quantity, receipt.pack_size
                    from (select id, row_number() over (order by id) as n
                            from public.product_lots where product_id = v_product.id
                                and source is null and received_on is not null
                                and unit_cost_minor is not null) lot
                    join (select po_id, position, receipt, quantity, pack_size,
                                row_number() over (order by seq) as n
                            from (select r.*, row_number() over (partition by r.po_id, r.position
                                        order by r.seq) - 1 as receipt
                                    from public.purchase_receipts r) every_receipt
                            where inventory_recorded and inventory_product = v_product.id) receipt
                        on receipt.n = lot.n) r
                where l.id = r.id;
            update public.product_lots set source = 'opening'
                where product_id = v_product.id and source is null and received_on is null;
            update public.product_lots set source = 'count'
                where product_id = v_product.id and source is null and received_on is not null
                    and unit_cost_minor is null;
        end if;
        update public.product_lots set unit_cost_minor = v_product.short_unit
            where product_id = v_product.id and received_on is not null and unit_cost_minor is null;
        update public.product_lots set unit_cost_minor = coalesce(
                nullif(v_product.purchase_avg_minor, 0), nullif(v_product.buy_minor, 0), 0)
            where product_id = v_product.id and received_on is null and unit_cost_minor is null;
    end loop;
end;
$$;

select alm_private.backfill_lot_sources();

-- A new lot keeps the pieces first put in it, and an undated one is opening stock. Triggers of
-- one kind fire in name order: lot_piece_sync has filled piece_qty before this one runs.
create function alm_private.lot_source()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    new.first_pieces := coalesce(new.first_pieces, new.piece_qty);
    if new.received_on is null and new.source is null then
        new.source := 'opening';
    end if;
    return new;
end;
$$;

create trigger lot_source before insert on public.product_lots
    for each row execute function alm_private.lot_source();

-- A receipt's lot names its order, line and the line's receipt (the receipt row is added after
-- the body, so the line's receipts so far count it).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.receive_purchase_order_body(text,jsonb)'::regprocedure);
    v_head text := $seam$            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor)
                values (v_product, v_day, v_quantity,$seam$;
    v_tail text := $seam$                    (select coalesce(purchase_avg_minor, purchase_buy_minor) from public.products where id = v_product), 0));
            perform alm_private.settle_shorts(v_product);$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_head, ''))) / length(v_head) <> 1
        or (length(v_source) - length(replace(v_source, v_tail, ''))) / length(v_tail) <> 1 then
        raise exception 'lot sources: receive_purchase_order_body does not match';
    end if;
    execute replace(replace(v_source, v_head, $new$            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor,
                    source, po_id, po_line, po_receipt)
                values (v_product, v_day, v_quantity,$new$), v_tail, $new$                    (select coalesce(purchase_avg_minor, purchase_buy_minor) from public.products where id = v_product), 0),
                'receipt', v_po, v_line.position, (select count(*) from public.purchase_receipts r
                    where r.po_id = v_po and r.position = v_line.position));
            perform alm_private.settle_shorts(v_product);$new$);
end;
$migration$;

-- A count that finds more is a lot at the shortage's cost that day.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.count_stock_api(text,jsonb)'::regprocedure);
    v_seam text := $seam$            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor, piece_qty, pack_size)
            values (v_product.id, v_date, 0, null, v_counted - v_product.piece_qty, v_product.pack_size);$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'lot sources: count_stock_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$            insert into public.product_lots (product_id, received_on, remaining, unit_cost_minor, piece_qty, pack_size,
                source)
            values (v_product.id, v_date, 0, alm_private.short_unit(v_product.id),
                v_counted - v_product.piece_qty, v_product.pack_size, 'count');$new$);
end;
$migration$;

-- A first Pcs/Packet declaration converts the pieces first put in with the lot's others.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.checkout_pack_sync()'::regprocedure);
    v_seam text := $seam$        update public.product_lots set piece_qty = piece_qty * new.pack, pack_size = new.pack
            where product_id = new.product_id;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'lot sources: checkout_pack_sync does not match';
    end if;
    execute replace(v_source, v_seam, $new$        update public.product_lots set piece_qty = piece_qty * new.pack, pack_size = new.pack,
                first_pieces = first_pieces * new.pack
            where product_id = new.product_id;$new$);
end;
$migration$;

-- The book's lot rows: the pieces first put in and the source, after the lot's other figures,
-- when either is known (`"opening"`, `"count"` or `[order, line, receipt]`).
create function alm_private.lot_origin(p_first bigint, p_source text, p_po bigint,
    p_line integer, p_receipt integer)
returns jsonb
language sql
immutable
set search_path = ''
as $$
    select case when p_first is null and p_source is null then '[]'::jsonb
        else jsonb_build_array(p_first, case when p_source = 'receipt'
            then jsonb_build_array(p_po, p_line, p_receipt) else to_jsonb(p_source) end) end
$$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.owner_book_before_supplier_contacts()'::regprocedure);
    v_seam text := $seam$                l.unit_cost_minor, l.piece_qty, l.pack_size) order by l.id)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'lot sources: owner_book_before_supplier_contacts does not match';
    end if;
    execute replace(v_source, v_seam, $new$                l.unit_cost_minor, l.piece_qty, l.pack_size)
                || alm_private.lot_origin(l.first_pieces, l.source, l.po_id, l.po_line,
                    l.po_receipt) order by l.id)$new$);
end;
$migration$;

revoke all on function alm_private.backfill_lot_sources() from public, anon, authenticated;
revoke all on function alm_private.lot_source() from public, anon, authenticated;
revoke all on function alm_private.lot_origin(bigint, text, bigint, integer, integer)
    from public, anon, authenticated;
