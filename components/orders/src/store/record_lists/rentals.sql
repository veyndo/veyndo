-- One page of rentals with the resource and window each was agreed for, the model and currency of its order and why it
-- needs attention. `$11` reads the newest ones in their order; any other list finds its matches first and orders them,
-- so it takes as long for a model with few old rentals as for one with many new ones. The attention is worked out last,
-- for the rentals every other filter left: behind OFFSET 0 the planner does not guess how many of them need it. A rental
-- without its own term has the one of its window; one that was not handed over yet comes with what its order says about its
-- state and its withdrawals, and with whether its part of the order was withdrawn.
WITH matching AS MATERIALIZED (
  (SELECT r.id, (-1000000*extract(epoch FROM r.created_at))::bigint AS place
   FROM order_rentals r
   WHERE $11::boolean AND r.tenant=$1 AND ($3::text[] IS NULL OR r.state=ANY($3))
     AND ($12::bigint IS NULL OR (r.created_at,r.id)<(to_timestamp(-$12::bigint/1000000.0),$13::text))
   ORDER BY r.created_at DESC, r.id DESC LIMIT $14)
  UNION ALL
  (SELECT f.id, f.place FROM (
   SELECT r.id, CASE $9::text
      WHEN 'start' THEN coalesce($10::bigint*coalesce(r.starts_at,(SELECT a.starts_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id)),9223372036854775807)
      WHEN 'end' THEN coalesce($10::bigint*coalesce(r.ends_at,(SELECT a.ends_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id)),9223372036854775807)
      ELSE ($10::bigint*1000000*extract(epoch FROM r.created_at))::bigint END AS place,
    CASE WHEN $8::text[] IS NOT NULL THEN (SELECT k.risk FROM order_rental_risk($1,r.state,r.allocation_id,CASE WHEN w.id IS NULL THEN r.resource_key ELSE w.resource_key END,
    CASE WHEN w.id IS NULL THEN 1 ELSE w.quantity END,CASE WHEN r.starts_at IS NULL THEN w.starts_at ELSE r.starts_at END,
    CASE WHEN r.ends_at IS NULL THEN w.ends_at ELSE r.ends_at END,extract(epoch FROM economic_now())::bigint) k) END AS risk
   FROM order_rentals r
   LEFT JOIN capacity_allocations w ON $8::text[] IS NOT NULL AND w.tenant=$1 AND w.id=r.allocation_id
   LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=r.order_id AND m.rank<=1
   WHERE NOT $11::boolean AND r.tenant=$1
     AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
     AND ($3::text[] IS NULL OR r.state=ANY($3))
     AND ($4::text[] IS NULL OR r.order_id=ANY($4))
     AND ($5::text IS NULL OR r.order_id=ANY($15::text[]) OR strpos(lower(r.id||' '||r.order_id||' '||
       coalesce((SELECT a.resource_key FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id),r.resource_key)),lower($5))>0)
     AND ($6::bigint IS NULL OR coalesce(r.ends_at,(SELECT a.ends_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id))>=$6)
     AND ($7::bigint IS NULL OR coalesce(r.ends_at,(SELECT a.ends_at FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=r.allocation_id))<$7)
   OFFSET 0) f WHERE $8::text[] IS NULL OR f.risk=ANY($8))
), listed AS (
  SELECT id, place FROM matching
  WHERE $12::bigint IS NULL OR place>$12 OR (place=$12 AND id<$13::text)
  ORDER BY place, id DESC LIMIT $14
)
SELECT r.id, r.order_id, coalesce(w.resource_key,r.resource_key) AS "resource_key!", r.allocation_id, r.state,
       r.deposit_minor, r.deposit_captured_minor, r.revision,
       extract(epoch FROM r.created_at)::bigint AS "created_at!", coalesce(r.starts_at,w.starts_at) AS "starts_at?",
       coalesce(r.ends_at,w.ends_at) AS "due_at?", o.model_lock_id AS "model_lock?", o.currency AS "currency?",
       k.risk AS "risk?", k.needed_at AS "needed_at?", l.place AS "place!",
       CASE WHEN r.state='reserved' THEN (SELECT jsonb_build_object('state',s.data->'state','returns',s.data->'returns')
         FROM orders s WHERE s.tenant=$1 AND s.id=r.order_id) END AS "order?",
       r.state='reserved' AND EXISTS (SELECT 1 FROM kernel_attestations c
         JOIN kernel_attestations p ON p.tenant=$1 AND p.agreement_id=c.agreement_id AND p.obligation_id=c.obligation_id
          AND p.attestation_type='part.withdrawn'
         WHERE c.tenant=$1 AND c.idempotency_key='order:'||r.order_id||':line:'||r.id) AS "withdrawn!"
FROM listed l
JOIN order_rentals r ON r.tenant=$1 AND r.id=l.id
LEFT JOIN capacity_allocations w ON w.tenant=$1 AND w.id=r.allocation_id
LEFT JOIN LATERAL (
  SELECT a.model_lock_id, q.currency FROM kernel_agreement_names m
  JOIN kernel_agreements a ON a.tenant=$1 AND a.id=m.agreement_id
  JOIN kernel_quotes q ON q.tenant=$1 AND q.id=a.quote_id
  WHERE m.tenant=$1 AND m.name=r.order_id AND m.rank<=1) o ON true
LEFT JOIN LATERAL order_rental_risk($1,r.state,r.allocation_id,CASE WHEN w.id IS NULL THEN r.resource_key ELSE w.resource_key END,
    CASE WHEN w.id IS NULL THEN 1 ELSE w.quantity END,CASE WHEN r.starts_at IS NULL THEN w.starts_at ELSE r.starts_at END,
    CASE WHEN r.ends_at IS NULL THEN w.ends_at ELSE r.ends_at END,extract(epoch FROM economic_now())::bigint) k ON true
ORDER BY l.place, l.id DESC
