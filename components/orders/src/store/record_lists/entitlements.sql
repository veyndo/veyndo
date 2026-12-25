-- One page of access rights with the model of the order each belongs to. An active right whose time is over is expired;
-- each comes with what its order says about its state, its payment and its withdrawals.
-- `$8` reads the newest ones in their order; any other list finds its matches first and orders them.
WITH matching AS MATERIALIZED (
  (SELECT e.id, (-1000000*extract(epoch FROM e.created_at))::bigint AS place
   FROM order_entitlements e
   WHERE $8::boolean AND e.tenant=$1
     AND ($3::text[] IS NULL OR (CASE WHEN e.state='active' AND e.valid_until<=extract(epoch FROM economic_now())::bigint
       THEN 'expired' ELSE e.state END)=ANY($3))
     AND ($9::bigint IS NULL OR (e.created_at,e.id)<(to_timestamp(-$9::bigint/1000000.0),$10::text))
   ORDER BY e.created_at DESC, e.id DESC LIMIT $11)
  UNION ALL
  (SELECT e.id, CASE $6::text
      WHEN 'start' THEN coalesce($7::bigint*e.valid_from,9223372036854775807)
      WHEN 'end' THEN coalesce($7::bigint*e.valid_until,9223372036854775807)
      ELSE ($7::bigint*1000000*extract(epoch FROM e.created_at))::bigint END
   FROM order_entitlements e
   LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=e.order_id AND m.rank<=1
   WHERE NOT $8::boolean AND e.tenant=$1
     AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
     AND ($3::text[] IS NULL OR (CASE WHEN e.state='active' AND e.valid_until<=extract(epoch FROM economic_now())::bigint
       THEN 'expired' ELSE e.state END)=ANY($3))
     AND ($4::text[] IS NULL OR e.order_id=ANY($4))
     AND ($5::text IS NULL OR e.order_id=ANY($12::text[]) OR strpos(lower(e.id||' '||e.order_id||' '||e.subject_id||' '||e.holder_id),lower($5))>0))
), listed AS (
  SELECT id, place FROM matching
  WHERE $9::bigint IS NULL OR place>$9 OR (place=$9 AND id<$10::text)
  ORDER BY place, id DESC LIMIT $11
)
SELECT e.id, e.order_id, e.subject_id, e.holder_id,
       CASE WHEN e.state='active' AND e.valid_until<=extract(epoch FROM economic_now())::bigint THEN 'expired' ELSE e.state END AS "state!",
       e.valid_from, e.valid_until, e.max_uses, e.used_count, e.revision,
       extract(epoch FROM e.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?", l.place AS "place!",
       CASE WHEN e.state<>'revoked' THEN (SELECT jsonb_build_object('state',s.data->'state','payment',s.data->'payment','money',s.data->'money','returns',s.data->'returns')
         FROM orders s WHERE s.tenant=$1 AND s.id=e.order_id) END AS "order?"
FROM listed l
JOIN order_entitlements e ON e.tenant=$1 AND e.id=l.id
LEFT JOIN LATERAL (
  SELECT a.model_lock_id FROM kernel_agreement_names m JOIN kernel_agreements a ON a.tenant=$1 AND a.id=m.agreement_id
  WHERE m.tenant=$1 AND m.name=e.order_id AND m.rank<=1) o ON true
ORDER BY l.place, l.id DESC
