-- One page of rentals, newest first, with the resource and window each was agreed for and the model and currency of its order.
-- One that was not handed over yet comes with what its order says about its state and its withdrawals.
SELECT r.id, r.order_id, coalesce(w.resource_key,r.resource_key) AS "resource_key!", r.allocation_id, r.state, r.deposit_minor, r.deposit_captured_minor, r.revision,
       extract(epoch FROM r.created_at)::bigint AS "created_at!", coalesce(r.starts_at,w.starts_at) AS "starts_at?",
       coalesce(r.ends_at,w.ends_at) AS "due_at?",
       o.model_lock_id AS "model_lock?", o.currency AS "currency?",
       CASE WHEN r.state='reserved' THEN (SELECT jsonb_build_object('state',s.data->'state','returns',s.data->'returns')
         FROM orders s WHERE s.tenant=r.tenant AND s.id=r.order_id) END AS "order?"
FROM order_rentals r
LEFT JOIN capacity_allocations w ON w.tenant=r.tenant AND w.id=r.allocation_id
LEFT JOIN LATERAL (
  SELECT k.model_lock_id, q.currency FROM kernel_agreements k JOIN kernel_quotes q ON q.tenant=k.tenant AND q.id=k.quote_id
  WHERE k.tenant=r.tenant AND k.idempotency_key IN ('checkout:order:'||r.order_id, r.order_id)
  ORDER BY k.idempotency_key=r.order_id LIMIT 1) o ON true
WHERE r.tenant=$1
  AND ($2::text[] IS NULL OR coalesce(split_part(o.model_lock_id,'@',1),'')=ANY($2))
  AND ($3::text[] IS NULL OR r.state=ANY($3))
  AND ($4::text IS NULL OR r.order_id=$4)
  AND ($5::text IS NULL OR strpos(lower(r.id||' '||r.order_id||' '||coalesce(w.resource_key,r.resource_key)),lower($5))>0)
  AND ($6::bigint IS NULL OR coalesce(r.ends_at,w.ends_at)<$6)
  AND ($7::text IS NULL OR (r.created_at,r.id)<(SELECT c.created_at,c.id FROM order_rentals c WHERE c.tenant=$1 AND c.id=$7))
ORDER BY r.created_at DESC, r.id DESC LIMIT $8
