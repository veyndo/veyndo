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

/// Removes a person, found by `pattern`, from the flow jobs of a shop. A job that waits, runs or never confirmed its
/// step ends without another one: its worker finds it taken away and writes nothing more. Every job keeps its flow, its
/// order and its outcome, not the cart it was started with. The trigger `forget_steps` clears what its steps recorded.
pub async fn forget(conn: &mut PgConnection, tenant: &str, pattern: &str) -> Result<()> {
    sqlx::query!(
        r#"UPDATE flow_jobs j SET
            definition=jsonb_build_object('flow',definition->'flow','event',definition->'event','orderId',definition->'orderId'),
            execution='{}',result=NULL,cursor=NULL,lease_until=NULL,
            error=CASE WHEN state='queued' THEN 'The customer was erased before this step'
              WHEN state IN ('running','uncertain') THEN 'The customer was erased during this step; it may have taken effect'
              WHEN error ~* $2 THEN 'The reason named an erased customer' ELSE error END,
            state=CASE WHEN state IN ('queued','running','uncertain') THEN 'cancelled' ELSE state END
          WHERE tenant=$1 AND to_jsonb(j)::text ~* $2"#,
        tenant,
        pattern
    )
    .execute(conn)
    .await?;
    Ok(())
}
