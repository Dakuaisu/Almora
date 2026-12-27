-- A bill's "Note (optional)" (HTML L3834-3840, `s.note`): stored with the bill from post_sale
-- and sell_crate (`note`, sent only when set), changed by the whole-bill edit when its terms
-- name it (blank clears it; terms without the key leave it), and in both roles' books only on
-- a bill that has one, so every other row is as before.
-- The bodies are patched at seams found exactly once, as earlier migrations do.

alter table public.sales add column note text not null default '';

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.post_piece_sale_body(text,jsonb,jsonb)'::regprocedure);
    v_seam text := $seam$        sale_date, paid_minor, loading_minor, rev, epoch, crate_rows, crate_packs, payment_mode)
    values (v_invoice, v_draft, v_total, p_terms ->> 'customer_id', p_terms ->> 'customer',
        alm_private.text_date(p_terms -> 'date'), v_paid, v_loading, v_rev, alm_private.move(), v_rows, v_packs,
        v_mode)$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'bill note: post_piece_sale_body does not match';
    end if;
    execute replace(v_source, v_seam, $new$        sale_date, paid_minor, loading_minor, rev, epoch, crate_rows, crate_packs, payment_mode,
        note)
    values (v_invoice, v_draft, v_total, p_terms ->> 'customer_id', p_terms ->> 'customer',
        alm_private.text_date(p_terms -> 'date'), v_paid, v_loading, v_rev, alm_private.move(), v_rows, v_packs,
        v_mode, coalesce(p_terms ->> 'note', ''))$new$);
end;
$migration$;

do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef('alm_private.edit_bill_body(text,jsonb)'::regprocedure);
    v_seam text := $seam$    update public.sales set customer_id = p_terms ->> 'customer_id',
            customer_name = p_terms ->> 'customer', sale_date = v_date, paid_minor = v_paid,$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'bill note: edit_bill_body does not match';
    end if;
    execute replace(v_source, v_seam, v_seam || $new$
            note = case when p_terms ? 'note' then coalesce(p_terms ->> 'note', '') else note end,$new$);
end;
$migration$;

alter function alm_private.owner_book() rename to owner_book_before_bill_note;

create function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as materialized (select alm_private.owner_book_before_bill_note() as value)
    select jsonb_set(b.value, '{sales}', coalesce((select jsonb_agg(case when s.note = '' then e
            else e || jsonb_build_object('note', s.note) end order by t.ord)
        from jsonb_array_elements(b.value -> 'sales') with ordinality t(e, ord)
        join public.sales s on s.draft_id = e ->> 'draft'), '[]'::jsonb))
    from book b;
$$;

revoke all on function alm_private.owner_book_before_bill_note() from public, anon, authenticated;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
