-- How many access rights the filter of entitlements.sql matches on all pages.
SELECT count(*) AS "total!"
FROM order_entitlements e
WHERE e.tenant=$1
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=e.tenant AND k.idempotency_key IN ('checkout:order:'||e.order_id, e.order_id)
    ORDER BY k.idempotency_key=e.order_id LIMIT 1),'')=ANY($2))
  AND ($3::text[] IS NULL OR (CASE WHEN e.state='active' AND e.valid_until<=extract(epoch FROM economic_now())::bigint
    THEN 'expired' ELSE e.state END)=ANY($3))
  AND ($4::text IS NULL OR e.order_id=$4)
  AND ($5::text IS NULL OR strpos(lower(e.id||' '||e.order_id||' '||e.subject_id||' '||e.holder_id),lower($5))>0)
