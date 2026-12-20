//! Saved category fact-query matching against confirmed public knowledge claims owned by intelligence.
use veyndo_core::{Result, State};

/// Product IDs matching any of the parallel category fact-query specs against confirmed public claims.
pub async fn matching_products(
    a: &State,
    tenant: &str,
    node_types: &[String],
    min_confidences: &[String],
    locales: &[String],
    patterns: &[String],
) -> Result<Vec<String>> {
    if node_types.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT r.source_id AS "source_id!"
           FROM unnest($2::text[], $3::text[], $4::text[], $5::text[])
                AS q(node_type, min_confidence, locale, pattern)
           JOIN knowledge_relations r
             ON r.tenant = $1
            AND r.kind = 'CLAIMS'
            AND r.state = 'confirmed'
            AND r.target_kind = q.node_type
            AND r.confidence >= q.min_confidence::numeric
            AND lower(r.data->>'text') LIKE q.pattern
            AND r.data->>'locale' = q.locale
            AND r.valid_from <= now()
            AND (r.valid_until IS NULL OR r.valid_until > now())
           JOIN knowledge_documents d
             ON d.tenant = r.tenant
            AND d.id = r.data->>'sourceId'
            AND d.visibility = 'public'
            AND NOT d.archived
            AND d.content_hash = r.data->>'contentHash'
            AND d.revision = (r.data->>'sourceRevision')::bigint
            AND (d.product_id IS NULL OR d.product_id = r.source_id)"#,
        tenant,
        node_types,
        min_confidences,
        locales,
        patterns
    )
    .fetch_all(&a.db.replica_reads())
    .await?)
}
