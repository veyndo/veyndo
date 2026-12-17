//! Outbox retention guard queries for marketing-owned flow job tables.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Event IDs among `candidates` that still have unsettled flow jobs and must keep their payload.
pub async fn unsettled_payloads(conn: &mut PgConnection, candidates: &[i64]) -> Result<Vec<i64>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_scalar!(
        "SELECT DISTINCT event_id FROM flow_jobs WHERE event_id = ANY($1) AND state NOT IN ('completed', 'failed', 'cancelled')",
        candidates
    )
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

/// Event IDs among `candidates` still referenced by flow jobs.
pub async fn referenced_metadata(conn: &mut PgConnection, candidates: &[i64]) -> Result<Vec<i64>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_scalar!(
        "SELECT DISTINCT event_id FROM flow_jobs WHERE event_id = ANY($1)",
        candidates
    )
    .fetch_all(conn)
    .await?;
    Ok(rows)
}
