-- Cash Book notes: "Goods Purchase — note" and "Misc Expense — note" (the HTML's goodsDesc and
-- miscDesc, editExpense L8545-8566, L8694-8696), stored with the day and shown beside its
-- amounts (L8466-8470). The same rules as the core's `ManualCashBook::save_with_notes`:
--   * `save_cash_day` terms may carry `notes` {goods, misc}; each is trimmed. A save without
--     them, as every earlier device sends, leaves a day's notes as they are.
--   * Both roles that close a day send them (DEC-034: a Manager closes today; no cost is in a
--     note).
-- The book's and both roles' cash-day rows gain `goods_note` and `misc_note` only when set, so
-- every other row and its row hash is unchanged.

alter table public.cash_days
    add column goods_note text not null default '',
    add column misc_note text not null default '';

alter function alm_private.save_cash_day_api(text, jsonb) rename to save_cash_day_before_notes;

create function alm_private.save_cash_day_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_before bigint := alm_private.revision();
    v_out jsonb;
    v_id bigint;
begin
    if p_terms ? 'notes' and (jsonb_typeof(p_terms -> 'notes') <> 'object'
            or jsonb_typeof(p_terms #> '{notes,goods}') is distinct from 'string'
            or jsonb_typeof(p_terms #> '{notes,misc}') is distinct from 'string') then
        perform alm_private.invalid('notes');
    end if;
    v_out := alm_private.save_cash_day_before_notes(p_request_id, p_terms);
    if alm_private.revision() > v_before and p_terms ? 'notes'
            and not coalesce((p_terms ->> 'delete')::boolean, false) then
        v_id := coalesce((p_terms ->> 'id')::bigint,
            (select next_cash - 1 from public.authority_state where id = 1));
        update public.cash_days set goods_note = btrim(p_terms #>> '{notes,goods}'),
                misc_note = btrim(p_terms #>> '{notes,misc}')
            where id = v_id;
    end if;
    return v_out;
end;
$$;

-- A cash-day row as JSON (`{"id": …}`) with its notes, each only when set.
create function alm_private.cash_day_notes(p_rows jsonb)
returns jsonb
language sql
stable
set search_path = ''
as $$
    select coalesce((select jsonb_agg(t.e
            || case when d.goods_note <> '' then jsonb_build_object('goods_note', d.goods_note)
                else '{}'::jsonb end
            || case when d.misc_note <> '' then jsonb_build_object('misc_note', d.misc_note)
                else '{}'::jsonb end
            order by t.n)
        from jsonb_array_elements(p_rows) with ordinality t(e, n)
        left join public.cash_days d on d.id = (t.e ->> 'id')::bigint), '[]'::jsonb);
$$;

alter function alm_private.owner_book() rename to owner_book_before_cash_notes;

create function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as (select alm_private.owner_book_before_cash_notes() as value)
    select case when jsonb_typeof(b.value -> 'cash_days') = 'array'
        then jsonb_set(b.value, '{cash_days}', alm_private.cash_day_notes(b.value -> 'cash_days'))
        else b.value end
    from book b;
$$;

alter function alm_private.pull_projection_api(bigint) rename to pull_projection_before_cash_notes;

create function alm_private.pull_projection_api(p_checkpoint bigint)
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    v_out jsonb := alm_private.pull_projection_before_cash_notes(p_checkpoint);
begin
    if jsonb_typeof(v_out #> '{rows,cash_days}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,cash_days}',
            alm_private.cash_day_notes(v_out #> '{rows,cash_days}'));
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.save_cash_day_before_notes(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.save_cash_day_api(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.cash_day_notes(jsonb) from public, anon, authenticated;
revoke all on function alm_private.owner_book_before_cash_notes() from public, anon, authenticated;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
revoke all on function alm_private.pull_projection_before_cash_notes(bigint)
    from public, anon, authenticated;
revoke all on function alm_private.pull_projection_api(bigint) from public, anon, authenticated;
