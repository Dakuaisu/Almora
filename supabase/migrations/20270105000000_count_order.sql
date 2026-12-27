-- The Adjust Log's order within a day (182, L8266): the Owner's book names each count's place
-- in the save order across products, `stock_counts.id`. An identity shared by every product, it
-- orders the counts already saved too. A Manager's book has no counts.
do $migration$
declare
    v_source text := pg_catalog.pg_get_functiondef(
        'alm_private.owner_book_before_supplier_contacts()'::regprocedure);
    v_seam text := $seam$'pieces', jsonb_build_array(c.from_piece_qty, c.to_piece_qty, c.pack_size))$seam$;
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'count order: owner_book_before_supplier_contacts does not match';
    end if;
    execute replace(v_source, v_seam, $new$'pieces', jsonb_build_array(c.from_piece_qty, c.to_piece_qty, c.pack_size),
                'seq', c.id)$new$);
end;
$migration$;
