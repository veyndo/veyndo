-- How many rentals the filter of rentals.sql matches on all pages.
SELECT count(*) AS "total!"
FROM order_rentals r
LEFT JOIN capacity_allocations w ON w.tenant=r.tenant AND w.id=r.allocation_id
WHERE r.tenant=$1
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=r.tenant AND k.idempotency_key IN ('checkout:order:'||r.order_id, r.order_id)
    ORDER BY k.idempotency_key=r.order_id LIMIT 1),'')=ANY($2))
  AND ($3::text[] IS NULL OR r.state=ANY($3))
  AND ($4::text[] IS NULL OR r.order_id=ANY($4))
  AND ($5::text IS NULL OR strpos(lower(r.id||' '||r.order_id||' '||coalesce(w.resource_key,r.resource_key)),lower($5))>0)
  AND ($6::bigint IS NULL OR coalesce(r.ends_at,w.ends_at)<$6)
