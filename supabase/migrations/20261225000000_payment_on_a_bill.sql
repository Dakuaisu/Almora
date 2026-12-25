-- Payment on a bill (DEC-040): every bill carries the HTML's Payment Mode (`paymentMode`, Cash,
-- Online or Credit; New Bill L3421, L3524-3533), so online money is not counted as cash. Credit
-- is a label: what is paid on a Credit bill counts as cash (HTML L3160, L3346-3348, L8588).
-- Bills recorded before this are cash. A listed customer may pay above the bill ("Full + Old",
-- L3887): the extra clears the old balance or becomes an advance. A walk-in ("Local - Neighbor")
-- still pays exactly in full, now in cash or online, never on Credit.
-- The device names the mode in the terms as `payment_mode` ('online' or 'credit') only when it
-- is not cash, so requests queued before this replay with the terms they were stored with.
-- Each function body is patched at seams found exactly once, as earlier migrations do.

alter table public.sales add column payment_mode text not null default 'cash'
    constraint sales_payment_mode_check check (payment_mode in ('cash', 'online', 'credit'));

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.post_piece_sale_body(text,jsonb,jsonb)'::regprocedure);
    v_declare text := $seam$    v_piece boolean;
begin$seam$;
    v_rule text := $seam$        if v_paid <> v_total then
            perform alm_private.invalid('Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.');
        end if;
    elsif not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and name = p_terms ->> 'customer') or alm_private.text_date(p_terms -> 'date') is null
        or v_paid < 0 or v_paid > v_total then$seam$;
    v_walk_in text := $seam$    if p_terms ->> 'customer_id' is null and p_terms ->> 'customer' = 'Local - Neighbor' then$seam$;
    v_insert text := $seam$        sale_date, paid_minor, loading_minor, rev, epoch, crate_rows, crate_packs)
    values (v_invoice, v_draft, v_total, p_terms ->> 'customer_id', p_terms ->> 'customer',
        alm_private.text_date(p_terms -> 'date'), v_paid, v_loading, v_rev, alm_private.move(), v_rows, v_packs)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_declare, ''))) / length(v_declare) <> 1
        or (length(v_source) - length(replace(v_source, v_rule, ''))) / length(v_rule) <> 1
        or (length(v_source) - length(replace(v_source, v_walk_in, ''))) / length(v_walk_in) <> 1
        or (length(v_source) - length(replace(v_source, v_insert, ''))) / length(v_insert) <> 1 then
        raise exception 'payment on a bill: post_piece_sale_body does not match';
    end if;
    v_source := replace(v_source, v_declare, $new$    v_piece boolean;
    v_mode text := coalesce(p_terms ->> 'payment_mode', 'cash');
begin$new$);
    v_source := replace(v_source, v_walk_in, $new$    if v_mode not in ('cash', 'online', 'credit') then
        perform alm_private.invalid('payment mode');
    end if;
$new$ || v_walk_in);
    v_source := replace(v_source, v_rule, $new$        if v_mode = 'credit' then
            perform alm_private.invalid('A Local - Neighbor bill is paid in cash or online: choose Cash or Online.');
        end if;
        if v_paid <> v_total then
            perform alm_private.invalid('Local - Neighbor is a walk-in bill: enter the full bill amount as paid.');
        end if;
    elsif not exists (select 1 from public.customers where id = p_terms ->> 'customer_id'
        and name = p_terms ->> 'customer') or alm_private.text_date(p_terms -> 'date') is null
        or v_paid < 0 then$new$);
    execute replace(v_source, v_insert, $new$        sale_date, paid_minor, loading_minor, rev, epoch, crate_rows, crate_packs, payment_mode)
    values (v_invoice, v_draft, v_total, p_terms ->> 'customer_id', p_terms ->> 'customer',
        alm_private.text_date(p_terms -> 'date'), v_paid, v_loading, v_rev, alm_private.move(), v_rows, v_packs,
        v_mode)$new$);
end;
$migration$;

-- Cancel and restore: a listed customer's bill paid above its total is cancelled and restored
-- like any paid named bill (its extra leaves and returns with it).
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.set_sale_cancelled_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$        or v_sale.paid_minor <= 0 or v_sale.total_minor < v_sale.paid_minor then$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'payment on a bill: set_sale_cancelled_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$        or v_sale.paid_minor <= 0 then$new$);
end;
$migration$;

-- Edit: a total below the amount paid leaves the extra as the customer's advance (a walk-in is
-- refused before any of these, by `edit_sale_api`).
do $migration$
declare
    v_body text;
    v_source text;
    v_seam text;
begin
    foreach v_body in array array['edit_sale_body', 'edit_crate_sale_body',
        'edit_mixed_sale_packets_body'] loop
        v_source := pg_catalog.pg_get_functiondef(
            ('alm_private.' || v_body || '(text,jsonb)')::regprocedure);
        v_seam := $seam$    if v_total < v_sale.paid_minor then
        raise exception 'invalid_terms: below paid' using errcode = 'ALM05';
    end if;
$seam$;
        if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
            raise exception 'payment on a bill: % does not match', v_body;
        end if;
        execute replace(v_source, v_seam, '');
    end loop;
    v_source := pg_catalog.pg_get_functiondef(
        'alm_private.edit_mixed_sale_body(text,jsonb)'::regprocedure);
    v_seam := $seam$    if total < s.paid_minor then raise exception 'invalid_terms: below paid' using errcode = 'ALM05'; end if;
$seam$;
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'payment on a bill: edit_mixed_sale_body does not match';
    end if;
    execute replace(v_source, v_seam, '');
end;
$migration$;

-- The owner book (and the Manager's book made from it): `online` is the bill's own; a Credit
-- bill's payment says `"credit": true`. Every other bill's row is as before.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.owner_book_before_pieces()'::regprocedure);
    v_payment text := $seam$                    'amount', s.paid_minor),
                'online', false,$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_payment, ''))) / length(v_payment) <> 1 then
        raise exception 'payment on a bill: owner_book_before_pieces does not match';
    end if;
    execute replace(v_source, v_payment, $new$                    'amount', s.paid_minor) || case when s.payment_mode = 'credit'
                    then '{"credit": true}'::jsonb else '{}'::jsonb end,
                'online', s.payment_mode = 'online',$new$);
end;
$migration$;

-- The Owner's Sales rows: `online`, and `credit` on a Credit bill only.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.pull_projection_body(bigint)'::regprocedure);
    v_online text := $seam$'total', total_minor, 'paid', paid_minor, 'online', false,$seam$;
    v_end text := $seam$                            alm_private.customer_balance(customer_id)) end)
                    order by id desc)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_online, ''))) / length(v_online) <> 1
        or (length(v_source) - length(replace(v_source, v_end, ''))) / length(v_end) <> 1 then
        raise exception 'payment on a bill: pull_projection_body does not match';
    end if;
    v_source := replace(v_source, v_online,
        $new$'total', total_minor, 'paid', paid_minor, 'online', payment_mode = 'online',$new$);
    execute replace(v_source, v_end, $new$                            alm_private.customer_balance(customer_id)) end)
                    || case when payment_mode = 'credit' then '{"credit": true}'::jsonb
                        else '{}'::jsonb end
                    order by id desc)$new$);
end;
$migration$;
