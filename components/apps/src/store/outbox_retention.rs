//! Outbox retention guard queries for app-owned delivery, schedule and webhook tables.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Event IDs among `candidates` that still have unsettled app deliveries and must keep their payload.
pub async fn unsettled_payloads(conn: &mut PgConnection, candidates: &[i64]) -> Result<Vec<i64>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_scalar!(
        "SELECT DISTINCT event_id FROM app_deliveries WHERE event_id = ANY($1) AND state NOT IN ('delivered', 'failed', 'cancelled')",
        candidates
    )
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

/// Event IDs among `candidates` still referenced by app deliveries, schedules or webhook receipts.
pub async fn referenced_metadata(conn: &mut PgConnection, candidates: &[i64]) -> Result<Vec<i64>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_scalar!(
        r#"SELECT event_id AS "event_id!" FROM (
            SELECT event_id FROM app_deliveries WHERE event_id = ANY($1)
            UNION SELECT event_id FROM app_schedule_runs WHERE event_id = ANY($1)
            UNION SELECT event_id FROM app_webhook_receipts WHERE event_id = ANY($1)
        ) refs"#,
        candidates
    )
    .fetch_all(conn)
    .await?;
    Ok(rows)
}
