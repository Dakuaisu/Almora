-- The book built once a pull (review 5). Each owner_book() layer reads the one below through
-- `with book as (...)`; Postgres inlines a WITH query referenced once, so every `b.value` called
-- the layer below again and the layers multiplied (144 builds a pull). Materialized, each layer
-- calls the one below once. These three layers come from applied migrations and are patched at
-- seams found exactly once; 20270102000000 and 20270103000000 write theirs so. The pieces layer
-- reads its `products` twice as well, so it is materialized too.
do $migration$
declare
    v_layer record;
    v_source text;
begin
    for v_layer in select * from (values
        ('owner_book_before_supplier_contacts',
            $seam$with book as (select alm_private.owner_book_before_pieces() as value), products as ($seam$,
            $new$with book as materialized (select alm_private.owner_book_before_pieces() as value), products as materialized ($new$),
        ('owner_book_before_cash_notes',
            $seam$with book as (select alm_private.owner_book_before_supplier_contacts() as value)$seam$,
            $new$with book as materialized (select alm_private.owner_book_before_supplier_contacts() as value)$new$),
        ('owner_book_before_customers',
            $seam$with book as (select alm_private.owner_book_before_cash_notes() as value)$seam$,
            $new$with book as materialized (select alm_private.owner_book_before_cash_notes() as value)$new$)
    ) as t(name, seam, replacement) loop
        v_source := pg_catalog.pg_get_functiondef(
            format('alm_private.%I()', v_layer.name)::regprocedure);
        if (length(v_source) - length(replace(v_source, v_layer.seam, ''))) / length(v_layer.seam) <> 1 then
            raise exception 'book built once: % does not match', v_layer.name;
        end if;
        execute replace(v_source, v_layer.seam, v_layer.replacement);
    end loop;
end;
$migration$;
