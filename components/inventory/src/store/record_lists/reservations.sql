-- One page of booked windows, newest first, with the model of the order each belongs to.
SELECT a.id, a.resource_key, a.order_id, a.starts_at, a.ends_at, a.quantity, a.state,
       extract(epoch FROM a.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?"
FROM capacity_allocations a
LEFT JOIN LATERAL (
  SELECT k.model_lock_id FROM kernel_agreements k
  WHERE k.tenant=a.tenant AND k.idempotency_key IN ('checkout:order:'||a.order_id, a.order_id)
  ORDER BY k.idempotency_key=a.order_id LIMIT 1) o ON true
WHERE a.tenant=$1
  AND ($2::text[] IS NULL OR coalesce(split_part(o.model_lock_id,'@',1),'')=ANY($2))
  AND ($3::text[] IS NULL OR a.state=ANY($3))
  AND ($4::text[] IS NULL OR a.order_id=ANY($4))
  AND ($5::text IS NULL OR strpos(lower(a.id||' '||coalesce(a.order_id,'')||' '||a.resource_key),lower($5))>0)
  AND ($6::bigint IS NULL OR a.ends_at<$6)
  AND ($7::text IS NULL OR (a.created_at,a.id)<(SELECT c.created_at,c.id FROM capacity_allocations c WHERE c.tenant=$1 AND c.id=$7))
ORDER BY a.created_at DESC, a.id DESC LIMIT $8
