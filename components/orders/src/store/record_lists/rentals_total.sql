-- How many rentals the filter of rentals.sql matches on all pages.
SELECT count(*) AS "total!" FROM (
   SELECT CASE WHEN $8::text[] IS NOT NULL THEN (SELECT k.risk FROM order_rental_risk($1,r.state,r.allocation_id,CASE WHEN w.id IS NULL THEN r.resource_key ELSE w.resource_key END,
    CASE WHEN w.id IS NULL THEN 1 ELSE w.quantity END,CASE WHEN r.starts_at IS NULL THEN w.starts_at ELSE r.starts_at END,
    CASE WHEN r.ends_at IS NULL THEN w.ends_at ELSE r.ends_at END,extract(epoch FROM economic_now())::bigint) k) END AS risk
   FROM order_rentals r
   LEFT JOIN capacity_allocations w ON $8::text[] IS NOT NULL AND w.tenant=$1 AND w.id=r.allocation_id
   LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=r.order_id AND m.rank<=1
   WHERE r.tenant=$1
     AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
     AND ($3::text[] IS NULL OR r.state=ANY($3))
     AND ($4::text[] IS NULL OR r.order_id=ANY($4))
     AND ($5::text IS NULL OR r.order_id=ANY($9::text[]) OR strpos(lower(r.id||' '||r.order_id||' '||
       coalesce((SELECT a.resource_key FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id),r.resource_key)),lower($5))>0)
     AND ($6::bigint IS NULL OR coalesce(r.ends_at,(SELECT a.ends_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id))>=$6)
     AND ($7::bigint IS NULL OR coalesce(r.ends_at,(SELECT a.ends_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id))<$7)
   OFFSET 0) f WHERE $8::text[] IS NULL OR f.risk=ANY($8)
