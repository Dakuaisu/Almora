-- The stock rows of a pull go by the packets they show, then by the shop's order of products, as
-- before 20270113000000. By the exact pieces two rows could change places while neither of them
-- changed, which changes since a checkpoint cannot tell: the device then had to take everything
-- again. Its screens order the rows by the exact stock themselves.
do $$
declare
    v_source text := pg_get_functiondef('alm_private.pull_projection_body(bigint)'::regprocedure);
    v_seam constant text := 'order by piece_qty::numeric / pack_size, ord)';
begin
    if (length(v_source) - length(replace(v_source, v_seam, ''))) / length(v_seam) <> 1 then
        raise exception 'stock row order: pull_projection_body does not match';
    end if;
    execute replace(v_source, v_seam, 'order by stock, ord)');
end;
$$;
