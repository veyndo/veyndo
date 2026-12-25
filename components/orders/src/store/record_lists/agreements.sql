-- One page of agreements, newest first, with the obligations that can be settled now. An agreement of an order names it.
SELECT a.agreement_id, a.model_id, a.model_version, a.open_obligations, a.status, a.revision,
       extract(epoch FROM a.created_at)::bigint AS "created_at!",
       CASE WHEN k.idempotency_key LIKE 'checkout:order:%' THEN substr(k.idempotency_key,16) END AS "order_id?",
       coalesce(k.ready,'{}') AS "ready!: Vec<String>", (-1000000*extract(epoch FROM a.created_at))::bigint AS "place!"
FROM business_model_agreements a
LEFT JOIN LATERAL (
  SELECT g.idempotency_key, ARRAY(SELECT b.node_key FROM kernel_obligations b
    WHERE b.tenant=g.tenant AND b.agreement_id=g.id AND b.state='ready' ORDER BY b.node_key) AS ready
  FROM kernel_agreements g
  WHERE g.tenant=a.tenant AND (g.idempotency_key=a.agreement_id
    OR (starts_with(a.agreement_id,'agr_') AND g.idempotency_key='checkout:order:'||substr(a.agreement_id,5)))
  ORDER BY g.idempotency_key=a.agreement_id LIMIT 1) k ON true
WHERE a.tenant=$1
  AND ($2::text[] IS NULL OR a.model_id=ANY($2))
  AND ($3::text[] IS NULL OR a.status=ANY($3))
  AND ($4::text[] IS NULL OR a.agreement_id=ANY($4) OR (starts_with(a.agreement_id,'agr_') AND substr(a.agreement_id,5)=ANY($4)))
  AND ($5::text IS NULL OR a.agreement_id=ANY($9::text[]) OR (starts_with(a.agreement_id,'agr_') AND substr(a.agreement_id,5)=ANY($9))
    OR strpos(lower(a.agreement_id||' '||a.model_id),lower($5))>0)
  AND ($6::bigint IS NULL OR (a.created_at,a.agreement_id)<(to_timestamp(-$6::bigint/1000000.0),$7::text))
ORDER BY a.created_at DESC, a.agreement_id DESC LIMIT $8
