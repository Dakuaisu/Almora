-- Walk-in cash sales: the HTML's "🚶 Local - Neighbor (Cash)" (New Bill L3480-3492), as the core's
-- walk-in rule has it (`is_walk_in`, `ProposedPayment::WalkInCash`). A bill typed exactly
-- "Local - Neighbor" with no customer ID posts for items only, paid in full, with no customer
-- ledger or balance; the owner book reports it as a walk-in payment; it can be cancelled and
-- restored like a paid named bill but not edited. Any other typed name, and a part-paid
-- walk-in, stay refused.
-- Each function body is patched at one seam, found exactly once, as earlier migrations do.

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.post_piece_sale_body(text,jsonb,jsonb)'::regprocedure);
    v_seam text := $seam$    if not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and name = p_terms ->> 'customer') or alm_private.text_date(p_terms -> 'date') is null
        or v_paid < 0 or v_paid > v_total then
        raise exception 'invalid_terms: customer, date or amount paid' using errcode = 'ALM05';
    end if;$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'walk-in sales: post_piece_sale_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if p_terms ->> 'customer_id' is null and p_terms ->> 'customer' = 'Local - Neighbor' then
        if jsonb_array_length(v_crates) > 0 or p_command_terms is not null then
            perform alm_private.invalid('A Local - Neighbor bill holds items only: bill crates to a listed customer.');
        end if;
        if alm_private.text_date(p_terms -> 'date') is null then
            perform alm_private.invalid('date');
        end if;
        if v_paid <> v_total then
            perform alm_private.invalid('Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.');
        end if;
    elsif not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and name = p_terms ->> 'customer') or alm_private.text_date(p_terms -> 'date') is null
        or v_paid < 0 or v_paid > v_total then
        raise exception 'invalid_terms: customer, date or amount paid' using errcode = 'ALM05';
    end if;$new$);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.owner_book_before_pieces()'::regprocedure);
    v_payment text := $seam$'payment', jsonb_build_object('kind', 'named', 'amount', s.paid_minor),$seam$;
    v_balance text := $seam$'customer_balance', s.balance_after,$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_payment, ''))) / length(v_payment) <> 1
        or (length(v_source) - length(replace(v_source, v_balance, ''))) / length(v_balance) <> 1 then
        raise exception 'walk-in sales: owner_book_before_pieces does not match';
    end if;
    v_source := replace(v_source, v_payment, $new$'payment', jsonb_build_object('kind',
                    case when s.customer_id is null then 'walk_in' else 'named' end,
                    'amount', s.paid_minor),$new$);
    execute replace(v_source, v_balance, $new$'customer_balance',
                    case when s.customer_id is not null then s.balance_after end,$new$);
end;
$migration$;

-- A walk-in bill is not edited: its amount paid stays as entered, which would leave a due on
-- a sale with no customer (the core edits named bills only).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_sale_api(text,jsonb)'::regprocedure);
    v_seam text := $seam$    if exists (select 1 from public.sales where draft_id = p_terms ->> 'draft_id'
            and crate_row is not null) then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'walk-in sales: edit_sale_api does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if exists (select 1 from public.sales where draft_id = p_terms ->> 'draft_id'
            and customer_id is null) then
        perform alm_private.invalid('customer');
    end if;
$new$ || v_seam);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.set_sale_cancelled_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$    if v_sale.customer_id is null or v_sale.paid_minor <= 0
        or v_sale.total_minor < v_sale.paid_minor then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'walk-in sales: set_sale_cancelled_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$    if (v_sale.customer_id is null and not (v_sale.customer_name = 'Local - Neighbor'
            and v_sale.paid_minor = v_sale.total_minor and jsonb_array_length(coalesce(v_sale.crate_rows, '[]'::jsonb)) = 0))
        or v_sale.paid_minor <= 0 or v_sale.total_minor < v_sale.paid_minor then$new$);
end;
$migration$;
