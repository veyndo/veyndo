//! Outbox retention guard queries for intelligence-owned knowledge and observation tables.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Event IDs among `candidates` still referenced by knowledge receipts or co-occurrence evidence.
pub async fn referenced_metadata(conn: &mut PgConnection, candidates: &[i64]) -> Result<Vec<i64>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_scalar!(
        r#"SELECT event_id AS "event_id!" FROM (
            SELECT event_id FROM knowledge_receipts WHERE event_id = ANY($1)
            UNION SELECT last_event AS event_id FROM observed_pairs WHERE last_event = ANY($1)
            UNION SELECT event_id FROM pair_evidence WHERE event_id = ANY($1)
        ) refs"#,
        candidates
    )
    .fetch_all(conn)
    .await?;
    Ok(rows)
}
