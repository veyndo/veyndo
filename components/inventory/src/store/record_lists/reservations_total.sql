-- How many booked windows the filter of reservations.sql matches on all pages.
SELECT count(*) AS "total!"
FROM capacity_allocations a
WHERE a.tenant=$1
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=a.tenant AND k.idempotency_key IN ('checkout:order:'||a.order_id, a.order_id)
    ORDER BY k.idempotency_key=a.order_id LIMIT 1),'')=ANY($2))
  AND ($3::text[] IS NULL OR a.state=ANY($3))
  AND ($4::text[] IS NULL OR a.order_id=ANY($4))
  AND ($5::text IS NULL OR strpos(lower(a.id||' '||coalesce(a.order_id,'')||' '||a.resource_key),lower($5))>0)
  AND ($6::bigint IS NULL OR a.ends_at<$6)
