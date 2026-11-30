-- One ready tenant per batch, in turns: the shop whose last claim is oldest goes first, so one
-- shop's bulk import cannot starve the others. Distinct shops come from a loose index scan of the
-- queue's primary key; expired claims are retried, live claims never stolen.
WITH RECURSIVE shops(tenant) AS (
 (SELECT tenant FROM embedding_jobs ORDER BY tenant LIMIT 1)
 UNION ALL
 SELECT (SELECT j.tenant FROM embedding_jobs j WHERE j.tenant>s.tenant ORDER BY j.tenant LIMIT 1) FROM shops s WHERE s.tenant IS NOT NULL
), candidate AS (
 SELECT s.tenant FROM shops s
 JOIN tenants t ON t.id=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=s.tenant),s.tenant)
 JOIN embedding_generations g ON g.tenant=t.id
 LEFT JOIN embedding_turns u ON u.tenant=s.tenant
 WHERE s.tenant IS NOT NULL AND t.status='active' AND g.model=$2 AND g.model_revision=$3
   AND EXISTS(SELECT 1 FROM embedding_jobs r WHERE r.tenant=s.tenant AND r.attempts<8 AND r.available_at<=now() AND (r.lease_until IS NULL OR r.lease_until<now()))
 ORDER BY u.claimed_at NULLS FIRST, s.tenant LIMIT 1
), turn AS (
 INSERT INTO embedding_turns(tenant,claimed_at) SELECT tenant,clock_timestamp() FROM candidate
 ON CONFLICT(tenant) DO UPDATE SET claimed_at=EXCLUDED.claimed_at
), picked AS (
 SELECT j.tenant,j.kind,j.object_id FROM embedding_jobs j JOIN candidate c ON c.tenant=j.tenant
 WHERE j.attempts<8 AND j.available_at<=now() AND (j.lease_until IS NULL OR j.lease_until<now())
 ORDER BY j.available_at,j.kind,j.object_id LIMIT 32 FOR UPDATE OF j SKIP LOCKED
)
UPDATE embedding_jobs j SET attempts=attempts+CASE WHEN j.lease IS NULL THEN 0 ELSE 1 END,lease=$1,lease_until=now()+interval '90 seconds'
FROM picked p WHERE j.tenant=p.tenant AND j.kind=p.kind AND j.object_id=p.object_id RETURNING j.tenant,j.kind,j.object_id,j.revision,j.lease AS "lease!";
