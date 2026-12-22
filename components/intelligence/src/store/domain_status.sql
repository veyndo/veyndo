-- The active sources of a shop per knowledge domain: how many, how much of them can be searched by
-- meaning, what still waits for the indexing worker and when one last changed. A domain without
-- sources has its row too. $1 shop, $2 domains, $3 embedding model.
SELECT k.domain AS "domain!",
 count(DISTINCT d.id) AS "documents!",
 count(c.position) AS "chunks!",
 count(c.position) FILTER (WHERE c.embedding_model=$3 AND q.object_id IS NULL) AS "indexed!",
 count(c.position) FILTER (WHERE j.object_id IS NOT NULL OR q.object_id IS NOT NULL) AS "pending!",
 to_jsonb(max(coalesce(d.updated_at,d.created_at))) AS "updated_at?"
 FROM unnest($2::text[]) WITH ORDINALITY k(domain,n)
 LEFT JOIN knowledge_documents d ON d.tenant=$1 AND d.domain=k.domain AND NOT d.archived
 LEFT JOIN knowledge_chunks c ON c.tenant=d.tenant AND c.document_id=d.id
 LEFT JOIN embedding_jobs j ON j.tenant=c.tenant AND j.kind='document' AND j.object_id=c.document_id||':'||c.position
 LEFT JOIN vector_index_queue q ON q.tenant=c.tenant AND q.kind='document' AND q.object_id=c.document_id||':'||c.position
 GROUP BY k.domain,k.n ORDER BY k.n
