-- Customers and payments (HTML L5858-5968, L7086-7437; DEC-042).
-- 1. A customer's GSTIN, in the Owner's pull only, and a payment's note (`p.note`).
-- 2. save_customer takes `was` (the name the form opened with), `gstin` and `opening_minor`,
--    each sent only when changed in the form, and only by the Owner (manager_limits). Without
--    `was` a request changes the mobile and address alone, as before, so one queued earlier
--    never renames a customer back. With it, a stored name that is neither `was` nor `name` is
--    a stale review; a rename goes to the customer's bills and payments, which are sent again
--    with their edit counts unchanged (`syncCustomerName`, L776). A new opening has no date; a
--    date already stored is kept.
-- 3. delete_customer (the Owner's) is refused in the HTML's words while the whole-rupee balance
--    is not zero (L7269-7286); the customer is then no longer registered and its mobile,
--    address and GSTIN are cleared. Its bills stay and read as someone not on file's do.
-- 4. Posting, crate sales, editing, payments and openings take registered customers only, and a
--    customer's own ID under another name is a stale review (renamed since the device pulled).
-- 5. The books: a bill's creation key is its posting time in milliseconds (`sales.posted_at`,
--    now the moment it is saved; an edit keeps it), and a payment carries its note. Both
--    roles' customer rows and a Manager's customer names list registered customers; the Sales
--    balance of a bill whose customer is not on file is the bill's own.
-- Function bodies are patched at seams found exactly once, as earlier migrations do.

alter table public.customers add column gstin text not null default '';
alter table public.receipts add column note text not null default '';
-- A bill's posting time is the moment it is saved, as a payment's created_ms is, not the start
-- of its transaction: two commands in one transaction keep their order.
alter table public.sales alter column posted_at set default clock_timestamp();

create or replace function alm_private.save_customer_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_id text := nullif(p_terms ->> 'id', '');
    v_name text := btrim(coalesce(p_terms ->> 'name', ''));
    v_mobile text := btrim(coalesce(p_terms ->> 'mobile', ''));
    v_addr1 text := btrim(coalesce(p_terms ->> 'addr1', ''));
    v_addr2 text := btrim(coalesce(p_terms ->> 'addr2', ''));
    v_gstin text := btrim(p_terms ->> 'gstin');
    v_opening bigint := (p_terms ->> 'opening_minor')::bigint;
    v_rename boolean := p_terms ? 'was';
    v_stored text;
    v_twin text;
    v_n bigint;
    v_rev bigint;
begin
    v_done := alm_private.replay(p_request_id, 'save_customer', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if v_id is not null then
        select name into v_stored from public.customers where id = v_id and registered for update;
        if not found then
            raise exception 'not_found: customer' using errcode = 'ALM07';
        end if;
        if v_rename then
            if v_stored <> btrim(coalesce(p_terms ->> 'was', '')) and v_stored <> v_name then
                raise exception 'stale_review' using errcode = 'ALM03';
            end if;
            if v_name = '' then
                raise exception 'invalid_terms: Enter name' using errcode = 'ALM05';
            end if;
            select name into v_twin from public.customers
                where registered and id <> v_id and lower(btrim(name)) = lower(v_name)
                order by name, id limit 1;
            if found then
                raise exception 'invalid_terms: A customer called “%” already exists — add a surname or area to tell them apart',
                    v_twin using errcode = 'ALM05';
            end if;
        end if;
        v_rev := alm_private.bump();
        update public.customers set mobile = v_mobile, addr1 = v_addr1, addr2 = v_addr2,
                gstin = coalesce(v_gstin, gstin),
                name = case when v_rename then v_name else name end,
                opening_minor = coalesce(v_opening, opening_minor),
                has_opening = has_opening or v_opening is not null,
                has_balance = has_balance or v_opening is not null,
                rev = v_rev
            where id = v_id;
        if v_rename and v_stored <> v_name then
            update public.sales set customer_name = v_name, rev = v_rev where customer_id = v_id;
            update public.receipts set selected_name = v_name, rev = v_rev
                where customer_id = v_id;
        end if;
        return alm_private.record(p_request_id, 'save_customer', p_terms, '{"done": true}');
    end if;
    if v_name = '' then
        raise exception 'invalid_terms: Enter name' using errcode = 'ALM05';
    end if;
    select name into v_twin from public.customers
        where registered and lower(btrim(name)) = lower(v_name) order by name, id limit 1;
    if found then
        raise exception 'invalid_terms: A customer called “%” already exists — add a surname or area to tell them apart',
            v_twin using errcode = 'ALM05';
    end if;
    update public.authority_state set next_customer = next_customer + 1 where id = 1
        returning next_customer - 1 into v_n;
    v_rev := alm_private.bump();
    insert into public.customers (id, name, mobile, addr1, addr2, gstin, rev, registered,
            opening_minor, has_opening, has_balance)
        values ('cust-' || v_n, v_name, v_mobile, v_addr1, v_addr2, coalesce(v_gstin, ''), v_rev,
            true, coalesce(v_opening, 0), v_opening is not null, v_opening is not null);
    return alm_private.record(p_request_id, 'save_customer', p_terms,
        jsonb_build_object('created', v_n));
end;
$$;

-- A Manager adds customers and changes a mobile or address; a rename, GSTIN and opening
-- balance are the Owner's.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.manager_limits(text,text,jsonb)'::regprocedure);
    v_seam text := $seam$    when 'receive_purchase_order' then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'customers and payments: manager_limits does not match';
    end if;
    execute replace(v_source, v_seam, $new$    when 'save_customer' then
        if p_terms ?| array['was', 'gstin', 'opening_minor'] then
            raise exception 'denied' using errcode = 'ALM06';
        end if;
$new$ || v_seam);
end;
$migration$;

insert into alm_private.permissions (function_name, manager) values ('delete_customer', false);

create function alm_private.delete_customer_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_id text := p_terms ->> 'id';
    v_name text;
    v_rupees bigint;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'delete_customer', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    select name into v_name from public.customers where id = v_id and registered for update;
    if not found then
        raise exception 'not_found: customer' using errcode = 'ALM07';
    end if;
    -- `custBalance` (L1158) in whole rupees, Math.round's halves up.
    v_rupees := floor((alm_private.customer_balance(v_id) + 50)::numeric / 100)::bigint;
    if v_rupees > 0 then
        raise exception 'invalid_terms: % still owes ₹% — settle it first (Receive Payment or a bill), then delete',
            v_name, alm_private.fmt_n(v_rupees) using errcode = 'ALM05';
    elsif v_rupees < 0 then
        raise exception 'invalid_terms: % has an advance of ₹% — settle it first (Receive Payment or a bill), then delete',
            v_name, alm_private.fmt_n(-v_rupees) using errcode = 'ALM05';
    end if;
    update public.customers set registered = false, mobile = '', addr1 = '', addr2 = '',
            gstin = '', rev = alm_private.bump()
        where id = v_id;
    perform alm_private.log('cust-delete', v_name, null, '');
    return alm_private.record(p_request_id, 'delete_customer', p_terms, '{"done": true}');
end;
$$;

create function public.delete_customer(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$ begin perform alm_private.require_permission('delete_customer'); perform alm_private.manager_limits('delete_customer', p_request_id, p_terms); return alm_private.delete_customer_api(p_request_id, p_terms); end; $$;

-- Posting and crate sales: a registered customer, by ID and name; its ID under another name is
-- a stale review.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.post_piece_sale_body(text,jsonb,jsonb)'::regprocedure);
    v_seam text := $seam$    elsif not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and name = p_terms ->> 'customer') or alm_private.text_date(p_terms -> 'date') is null
        or v_paid < 0 then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'customers and payments: post_piece_sale_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$    elsif exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and registered and name is distinct from p_terms ->> 'customer') then
        raise exception 'stale_review' using errcode = 'ALM03';
    elsif not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and registered and name = p_terms ->> 'customer')
        or alm_private.text_date(p_terms -> 'date') is null or v_paid < 0 then$new$);
end;
$migration$;

-- The whole-bill edit, likewise.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_bill_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
            and name = p_terms ->> 'customer') or v_date is null then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'customers and payments: edit_bill_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
            and registered and name is distinct from p_terms ->> 'customer') then
        raise exception 'stale_review' using errcode = 'ALM03';
    end if;
    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
            and registered and name = p_terms ->> 'customer') or v_date is null then$new$);
end;
$migration$;

-- A payment is for a registered customer and stores its note.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.record_receipt_body(text,jsonb)'::regprocedure);
    v_customer text := $seam$    if not exists (select 1 from public.customers where id = v_customer) then$seam$;
    v_insert text := $seam$        after_invoice, created_ms, selected_name)
        select v_customer, v_date, v_amount, (p_terms ->> 'online')::boolean, v_rev,
            (select next_no - 1 from public.invoice_counters where series = 'sale'),
            (extract(epoch from clock_timestamp()) * 1000)::bigint, c.name$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_customer, ''))) / length(v_customer) <> 1
        or (length(v_source) - length(replace(v_source, v_insert, ''))) / length(v_insert) <> 1 then
        raise exception 'customers and payments: record_receipt_body does not match';
    end if;
    v_source := replace(v_source, v_customer, $new$    if not exists (select 1 from public.customers where id = v_customer and registered) then$new$);
    execute replace(v_source, v_insert, $new$        after_invoice, created_ms, selected_name, note)
        select v_customer, v_date, v_amount, (p_terms ->> 'online')::boolean, v_rev,
            (select next_no - 1 from public.invoice_counters where series = 'sale'),
            (extract(epoch from clock_timestamp()) * 1000)::bigint, c.name,
            coalesce(btrim(p_terms ->> 'note'), '')$new$);
end;
$migration$;

-- An opening is for a registered customer (requests queued before the Customers form had it).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.save_opening_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id') then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'customers and payments: save_opening_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
            and registered) then$new$);
end;
$migration$;

-- The book: each bill's posting time as its creation key, each payment's note when it has one.
alter function alm_private.owner_book() rename to owner_book_before_customers;

create function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as materialized (select alm_private.owner_book_before_customers() as value)
    select jsonb_set(jsonb_set(b.value, '{sales}', coalesce((select jsonb_agg(
                e || jsonb_build_object('creation_key',
                    (extract(epoch from s.posted_at) * 1000)::bigint) order by t.ord)
            from jsonb_array_elements(b.value -> 'sales') with ordinality t(e, ord)
            join public.sales s on s.draft_id = e ->> 'draft'), '[]'::jsonb)),
        '{receipts}', coalesce((select jsonb_agg(case when r.note = '' then e
                else e || jsonb_build_object('note', r.note) end order by t.ord)
            from jsonb_array_elements(b.value -> 'receipts') with ordinality t(e, ord)
            join (select note, row_number() over (order by id) as ord from public.receipts) r
                on r.ord = t.ord), '[]'::jsonb))
    from book b;
$$;

alter function alm_private.pull_projection_api(bigint) rename to pull_projection_before_customers;

create function alm_private.pull_projection_api(p_checkpoint bigint)
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    v_out jsonb := alm_private.pull_projection_before_customers(p_checkpoint);
    v_owner boolean := v_out ->> 'role' = 'owner';
begin
    if jsonb_typeof(v_out #> '{rows,customers}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,customers}', coalesce((select jsonb_agg(
                case when v_owner and c.gstin <> '' then e || jsonb_build_object('gstin', c.gstin)
                    else e end order by t.ord)
            from jsonb_array_elements(v_out #> '{rows,customers}') with ordinality t(e, ord)
            join public.customers c on c.id = e ->> 'id' and c.registered), '[]'::jsonb));
    end if;
    if jsonb_typeof(v_out #> '{rows,customer_names}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,customer_names}', coalesce((select jsonb_agg(e
                order by t.ord)
            from jsonb_array_elements(v_out #> '{rows,customer_names}') with ordinality t(e, ord)
            join public.customers c on c.id = e ->> 'id' and c.registered), '[]'::jsonb));
    end if;
    if jsonb_typeof(v_out #> '{rows,sales}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,sales}', coalesce((select jsonb_agg(
                case when c.id is not null and not c.registered and not s.cancelled
                    then e || jsonb_build_object('balance', s.total_minor - s.paid_minor)
                    else e end order by t.ord)
            from jsonb_array_elements(v_out #> '{rows,sales}') with ordinality t(e, ord)
            join public.sales s on s.draft_id = e ->> 'draft_id'
            left join public.customers c on c.id = s.customer_id), '[]'::jsonb));
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.delete_customer_api(text, jsonb) from public, anon, authenticated;
revoke all on function public.delete_customer(text, jsonb) from public, anon;
grant execute on function public.delete_customer(text, jsonb) to authenticated, service_role;
revoke all on function alm_private.owner_book_before_customers() from public, anon, authenticated;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
revoke all on function alm_private.pull_projection_before_customers(bigint)
    from public, anon, authenticated;
revoke all on function alm_private.pull_projection_api(bigint) from public, anon, authenticated;
