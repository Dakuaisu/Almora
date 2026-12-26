-- Suppliers as the HTML keeps them (VIEWS.suppliers L10362-10431, editSupplier L10433-10512):
-- a Mobile and a Note / Area, Edit, Rename and Delete. Owner only, as every supplier is
-- (DEC-034). The same rules as the core's `save_supplier_contact` and `delete_supplier`:
--   * Add (`add_supplier` with no `id`) refuses a blank name ("Enter name") and a name already
--     listed, ignoring case ("Enter a new supplier name."); a deleted supplier of that name is
--     listed again with the new mobile and note, under its own ID.
--   * Edit (`add_supplier` with `id`) changes the name, mobile and note. A new name renames the
--     purchase orders that carry the old one (renameSupplierRefs L757-774); quotes follow the
--     supplier's ID. Another supplier's name is refused.
--   * Delete (`add_supplier` with `id` and `delete`) keeps the row, so orders and quotes keep
--     their supplier: it is no longer listed, its mobile and note are cleared, and it stays a
--     price column only while it has quotes (L10454-10461). A purchase order naming it lists
--     it again (L6729).
-- The owner book writes a supplier `[id, name]` as before, or `[id, name, mobile, note]` with
-- `true` after a deleted one; the Owner's supplier rows gain `mobile` and `note` when either is
-- set and `deleted` when deleted. Every other row, and its row hash, is unchanged.

alter table public.suppliers
    add column mobile text not null default '',
    add column note text not null default '',
    add column deleted boolean not null default false;

alter function alm_private.add_supplier_api(text, jsonb) rename to add_supplier_before_contacts;

create function alm_private.add_supplier_api(p_request_id text, p_terms jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
    v_done jsonb;
    v_name text := btrim(coalesce(p_terms ->> 'name', ''));
    v_mobile text := btrim(coalesce(p_terms ->> 'mobile', ''));
    v_note text := btrim(coalesce(p_terms ->> 'note', ''));
    v_supplier public.suppliers%rowtype;
    v_before bigint := alm_private.revision();
    v_rev bigint;
    v_out jsonb;
begin
    perform alm_private.require_owner();
    v_done := alm_private.replay(p_request_id, 'add_supplier', p_terms);
    if v_done is not null then
        return v_done;
    end if;
    if p_terms ? 'id' and coalesce((p_terms ->> 'delete')::boolean, false) then
        perform pg_advisory_xact_lock(hashtextextended('suppliers', 0));
        select * into v_supplier from public.suppliers
            where id = (p_terms ->> 'id')::bigint and not deleted;
        if not found then
            raise exception 'not_found: supplier' using errcode = 'ALM07';
        end if;
        v_rev := alm_private.bump();
        update public.suppliers set deleted = true, mobile = '', note = '',
                price_column = exists (select 1 from public.supplier_prices q
                    where q.supplier_id = v_supplier.id),
                rev = v_rev
            where id = v_supplier.id;
        return alm_private.record(p_request_id, 'add_supplier', p_terms, '{"done": true}');
    end if;
    if v_name = '' then
        perform alm_private.invalid('Enter name');
    end if;
    perform pg_advisory_xact_lock(hashtextextended('suppliers', 0));
    if p_terms ? 'id' then
        select * into v_supplier from public.suppliers
            where id = (p_terms ->> 'id')::bigint and not deleted;
        if not found then
            raise exception 'not_found: supplier' using errcode = 'ALM07';
        end if;
        if exists (select 1 from public.suppliers
                where id <> v_supplier.id and lower(name) = lower(v_name)) then
            perform alm_private.invalid('Enter a new supplier name.');
        end if;
        v_rev := alm_private.bump();
        if v_supplier.name <> v_name then
            update public.purchase_orders set supplier_name = v_name, rev = v_rev
                where supplier_name = v_supplier.name;
        end if;
        update public.suppliers set name = v_name, mobile = v_mobile, note = v_note, rev = v_rev
            where id = v_supplier.id;
        return alm_private.record(p_request_id, 'add_supplier', p_terms, '{"done": true}');
    end if;
    select * into v_supplier from public.suppliers where lower(name) = lower(v_name);
    if found and v_supplier.deleted then
        v_rev := alm_private.bump();
        update public.suppliers set deleted = false, mobile = v_mobile, note = v_note,
                price_column = true, rev = v_rev
            where id = v_supplier.id;
        return alm_private.record(p_request_id, 'add_supplier', p_terms,
            jsonb_build_object('created', v_supplier.id));
    end if;
    v_out := alm_private.add_supplier_before_contacts(p_request_id, p_terms);
    if alm_private.revision() > v_before then
        update public.suppliers set mobile = v_mobile, note = v_note
            where id = (v_out ->> 'created')::bigint;
    end if;
    return v_out;
end;
$$;

-- A purchase order naming a deleted supplier lists it again, as the HTML adds one (L6729).
create function alm_private.purchase_order_supplier_listed()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
    update public.suppliers set deleted = false, rev = new.rev
        where id = new.supplier_id and deleted;
    return new;
end;
$$;

create trigger purchase_order_supplier_listed
    after insert or update of supplier_id on public.purchase_orders
    for each row execute function alm_private.purchase_order_supplier_listed();

alter function alm_private.owner_book() rename to owner_book_before_supplier_contacts;

create function alm_private.owner_book()
returns jsonb language sql stable set search_path = '' as $$
    with book as (select alm_private.owner_book_before_supplier_contacts() as value)
    select case when jsonb_typeof(b.value #> '{purchasing,suppliers}') = 'array'
        then jsonb_set(b.value, '{purchasing,suppliers}', coalesce((select jsonb_agg(
                case when s.id is null or (s.mobile = '' and s.note = '' and not s.deleted)
                    then e
                    else e || jsonb_build_array(s.mobile, s.note)
                        || case when s.deleted then '[true]'::jsonb else '[]'::jsonb end
                end order by t.n)
            from jsonb_array_elements(b.value #> '{purchasing,suppliers}') with ordinality t(e, n)
            left join public.suppliers s on s.id = (t.e ->> 0)::bigint), '[]'::jsonb))
        else b.value end
    from book b;
$$;

alter function alm_private.pull_projection_api(bigint)
    rename to pull_projection_before_supplier_contacts;

create function alm_private.pull_projection_api(p_checkpoint bigint)
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    v_out jsonb := alm_private.pull_projection_before_supplier_contacts(p_checkpoint);
begin
    if v_out ->> 'role' = 'owner' and jsonb_typeof(v_out #> '{rows,suppliers}') = 'array' then
        v_out := jsonb_set(v_out, '{rows,suppliers}', coalesce((select jsonb_agg(t.e
                || case when s.mobile <> '' or s.note <> ''
                    then jsonb_build_object('mobile', s.mobile, 'note', s.note)
                    else '{}'::jsonb end
                || case when s.deleted then '{"deleted": true}'::jsonb else '{}'::jsonb end
                order by t.n)
            from jsonb_array_elements(v_out #> '{rows,suppliers}') with ordinality t(e, n)
            left join public.suppliers s on s.id = (t.e ->> 'id')::bigint), '[]'::jsonb));
    end if;
    return v_out;
end;
$$;

revoke all on function alm_private.add_supplier_before_contacts(text, jsonb)
    from public, anon, authenticated;
revoke all on function alm_private.add_supplier_api(text, jsonb) from public, anon, authenticated;
revoke all on function alm_private.purchase_order_supplier_listed()
    from public, anon, authenticated;
revoke all on function alm_private.owner_book_before_supplier_contacts()
    from public, anon, authenticated;
revoke all on function alm_private.owner_book() from public, anon, authenticated;
revoke all on function alm_private.pull_projection_before_supplier_contacts(bigint)
    from public, anon, authenticated;
revoke all on function alm_private.pull_projection_api(bigint) from public, anon, authenticated;
