//! Operator control of the outbox: per-shop event counters, the backlog of every subscriber lane, the quarantined events and the explicit release (replay) of one that was neither delivered nor retired.
use crate::{Result, State};

/// Pending, quarantined, retrying and consumed event counts of one shop.
pub async fn counters(a: &State, tenant: &str) -> Result<[i64; 4]> {
    let r=sqlx::query!(r#"SELECT (SELECT count(*) FROM outbox WHERE tenant=$1 AND delivered_at IS NULL AND dead_letter_at IS NULL) AS "pending!",(SELECT count(*) FROM outbox WHERE tenant=$1 AND dead_letter_at IS NOT NULL) AS "quarantined!",(SELECT count(*) FROM outbox WHERE tenant=$1 AND delivered_at IS NULL AND attempts>0 AND dead_letter_at IS NULL) AS "retrying!",(SELECT count(*) FROM projections WHERE tenant=$1) AS "consumed!""#, tenant).fetch_one(&a.db).await?;
    Ok([r.pending, r.quarantined, r.retrying, r.consumed])
}

/// Releases a quarantined event and its quarantined subscriber lanes; false when nothing in this shop was quarantined.
pub async fn release(a: &State, tenant: &str, id: i64) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    let changed=sqlx::query!("UPDATE outbox_subscriber_failures c SET attempts=0,available_at=now(),dead_letter_at=NULL WHERE c.tenant=$1 AND c.event_id=$2 AND c.dead_letter_at IS NOT NULL AND EXISTS(SELECT 1 FROM outbox e WHERE e.id=$2 AND e.tenant=c.tenant AND e.delivered_at IS NULL AND e.payload_retired_at IS NULL)", tenant, id).execute(&mut *tx).await?.rows_affected();
    let released=sqlx::query!("UPDATE outbox SET attempts=0,available_at=now(),dispatch_not_before=now(),dispatch_requires_retry=false,dead_letter_at=NULL,error_code=NULL WHERE tenant=$1 AND id=$2 AND delivered_at IS NULL AND payload_retired_at IS NULL AND (dispatch_requires_retry OR $3)", tenant, id, changed>0).execute(&mut *tx).await?.rows_affected();
    if released == 0 {
        return Ok(false);
    }
    tx.commit().await?;
    sqlx::query!("SELECT pg_notify('veyndo_work_ready','outbox')")
        .execute(&a.db)
        .await?;
    Ok(true)
}

/// The backlog of one subscriber lane across all shops.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lane {
    pub subscriber: String,
    /// Undelivered events this lane has not acknowledged, counted up to `BACKLOG_CAP`.
    pub pending: i64,
    /// Age of the oldest event this lane has not acknowledged.
    pub oldest_pending_seconds: Option<f64>,
    /// Failed events waiting for their backoff to retry.
    pub retrying: i64,
    /// Events quarantined after their last attempt; only an explicit replay retries them.
    pub quarantined: i64,
}

/// Counting stops here so a huge backlog cannot make the read itself slow.
pub const BACKLOG_CAP: i64 = 100_000;

/// The backlog per subscriber lane and the events held for an explicit dispatch retry, all shops.
pub async fn backlog(a: &State) -> Result<(Vec<Lane>, i64)> {
    let lanes = sqlx::query_as!(
        Lane,
        r#"SELECT s.subscriber AS "subscriber!",
 (SELECT count(*) FROM (SELECT 1 FROM outbox o WHERE o.delivered_at IS NULL AND o.payload_retired_at IS NULL AND (o.subscriber_mask & s.bit)=0 LIMIT $1) x) AS "pending!",
 (SELECT extract(epoch FROM now()-o.created_at)::float8 FROM outbox o WHERE o.delivered_at IS NULL AND o.payload_retired_at IS NULL AND (o.subscriber_mask & s.bit)=0 ORDER BY o.id LIMIT 1) AS oldest_pending_seconds,
 (SELECT count(*) FROM outbox_subscriber_failures f WHERE f.subscriber=s.subscriber AND f.dead_letter_at IS NULL) AS "retrying!",
 (SELECT count(*) FROM outbox_subscriber_failures f WHERE f.subscriber=s.subscriber AND f.dead_letter_at IS NOT NULL) AS "quarantined!"
FROM (VALUES ('cognition',1::smallint,1),('apps',2::smallint,2),('flows',4::smallint,3),('audit',8::smallint,4)) s(subscriber,bit,position) ORDER BY s.position"#,
        BACKLOG_CAP
    )
    .fetch_all(&a.db)
    .await?;
    let held = sqlx::query_scalar!(
        r#"SELECT count(*) AS "held!" FROM (SELECT 1 FROM outbox WHERE delivered_at IS NULL AND payload_retired_at IS NULL AND dispatch_requires_retry LIMIT $1) x"#,
        BACKLOG_CAP
    )
    .fetch_one(&a.db)
    .await?;
    Ok((lanes, held))
}

/// One quarantined event: a subscriber lane gave up after its last attempt, or the dispatch holds
/// it for an explicit retry (`subscriber` is then `None`). Never the payload.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quarantined {
    pub tenant: String,
    pub event_id: i64,
    pub kind: String,
    pub subscriber: Option<String>,
    pub attempts: i32,
    pub created_at: String,
    pub quarantined_at: Option<String>,
    pub error_code: Option<String>,
}

/// The newest quarantined events, of one shop or of all shops, at most `limit`.
pub async fn quarantined(a: &State, tenant: Option<&str>, limit: i64) -> Result<Vec<Quarantined>> {
    Ok(sqlx::query_as!(
        Quarantined,
        r#"SELECT tenant AS "tenant!",event_id AS "event_id!",kind AS "kind!",subscriber,attempts AS "attempts!",created_at AS "created_at!",quarantined_at,error_code FROM (
 SELECT f.tenant,f.event_id,o.kind,f.subscriber,f.attempts,o.created_at::text AS created_at,f.dead_letter_at::text AS quarantined_at,o.error_code,f.dead_letter_at AS at FROM outbox_subscriber_failures f JOIN outbox o ON o.tenant=f.tenant AND o.id=f.event_id
  WHERE f.dead_letter_at IS NOT NULL AND o.delivered_at IS NULL AND o.payload_retired_at IS NULL AND ($1::text IS NULL OR f.tenant=$1)
 UNION ALL
 SELECT o.tenant,o.id,o.kind,NULL,o.attempts,o.created_at::text,o.dead_letter_at::text,o.error_code,o.dead_letter_at FROM outbox o
  WHERE o.delivered_at IS NULL AND o.payload_retired_at IS NULL AND o.dispatch_requires_retry AND ($1::text IS NULL OR o.tenant=$1)
) q ORDER BY at DESC NULLS LAST,event_id DESC LIMIT $2"#,
        tenant,
        limit.clamp(1, 200)
    )
    .fetch_all(&a.db)
    .await?)
}
