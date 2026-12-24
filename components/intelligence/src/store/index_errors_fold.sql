-- Each delta is deleted in the statement that adds it, so concurrent folds never count one twice.
WITH d AS (
 DELETE FROM knowledge_index_error_deltas
 WHERE id IN (SELECT id FROM knowledge_index_error_deltas ORDER BY id LIMIT 10000 FOR UPDATE SKIP LOCKED)
 RETURNING tenant,code,jobs
), s AS (SELECT tenant,code,sum(jobs)::bigint AS jobs FROM d GROUP BY tenant,code HAVING sum(jobs)<>0)
INSERT INTO knowledge_index_status AS k(tenant,errors)
SELECT tenant,jsonb_object_agg(code,jobs) FROM s GROUP BY tenant
ON CONFLICT(tenant) DO UPDATE SET errors=(
 SELECT coalesce(jsonb_object_agg(t.code,t.jobs) FILTER (WHERE t.jobs<>0),'{}'::jsonb)
 FROM (
  SELECT c.code,sum(c.jobs) AS jobs FROM (
   SELECT e.key AS code,e.value::text::bigint AS jobs FROM jsonb_each(k.errors) e
   UNION ALL SELECT s.code,s.jobs FROM s WHERE s.tenant=k.tenant
  ) c GROUP BY c.code
 ) t
)
