-- One page of access rights, newest first, with the model of the order each belongs to. An active right whose time is over is
-- expired; each comes with what its order says about its state, its payment and its withdrawals.
SELECT e.id, e.order_id, e.subject_id, e.holder_id, e.shown_state AS "state!", e.valid_from, e.valid_until, e.max_uses,
       e.used_count, e.revision, extract(epoch FROM e.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?",
       CASE WHEN e.state<>'revoked' THEN (SELECT jsonb_build_object('state',s.data->'state','payment',s.data->'payment','money',s.data->'money','returns',s.data->'returns')
         FROM orders s WHERE s.tenant=e.tenant AND s.id=e.order_id) END AS "order?"
FROM (SELECT *, CASE WHEN state='active' AND valid_until<=extract(epoch FROM now())::bigint THEN 'expired' ELSE state END AS shown_state
      FROM order_entitlements WHERE tenant=$1) e
LEFT JOIN LATERAL (
  SELECT k.model_lock_id FROM kernel_agreements k
  WHERE k.tenant=e.tenant AND k.idempotency_key IN ('checkout:order:'||e.order_id, e.order_id)
  ORDER BY k.idempotency_key=e.order_id LIMIT 1) o ON true
WHERE ($2::text[] IS NULL OR coalesce(split_part(o.model_lock_id,'@',1),'')=ANY($2))
  AND ($3::text[] IS NULL OR e.shown_state=ANY($3))
  AND ($4::text IS NULL OR e.order_id=$4)
  AND ($5::text IS NULL OR strpos(lower(e.id||' '||e.order_id||' '||e.subject_id||' '||e.holder_id),lower($5))>0)
  AND ($6::text IS NULL OR (e.created_at,e.id)<(SELECT c.created_at,c.id FROM order_entitlements c WHERE c.tenant=$1 AND c.id=$6))
ORDER BY e.created_at DESC, e.id DESC LIMIT $7
