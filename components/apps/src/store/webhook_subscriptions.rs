//! Webhook subscriptions without an app (`webhook_subscriptions`) and their hand-off rows (`webhook_deliveries`): CRUD under revision CAS, the `apps` outbox-lane projection, lease-fenced claims for the hand-off worker and the delivery log. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// A stored subscription; the secret itself lives only in the connector service.
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub events: Value,
    pub created_by: String,
    pub secret_fingerprint: String,
    pub active: bool,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// The shop's subscriptions, newest first (at most 100).
pub async fn list(conn: &mut PgConnection, tenant: &str) -> Result<Vec<Subscription>> {
    Ok(sqlx::query_as!(
        Subscription,
        r#"SELECT id,name,url,events,created_by,secret_fingerprint,active,revision,created_at::text AS "created_at!",updated_at::text AS "updated_at!" FROM webhook_subscriptions WHERE tenant=$1 ORDER BY created_at DESC,id LIMIT 100"#,
        tenant
    )
    .fetch_all(conn)
    .await?)
}

pub async fn get(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<Subscription>> {
    Ok(sqlx::query_as!(
        Subscription,
        r#"SELECT id,name,url,events,created_by,secret_fingerprint,active,revision,created_at::text AS "created_at!",updated_at::text AS "updated_at!" FROM webhook_subscriptions WHERE tenant=$1 AND id=$2"#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Locks one subscription for the rest of the transaction.
pub async fn lock(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "SELECT revision FROM webhook_subscriptions WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn count(conn: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM webhook_subscriptions WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(conn)
    .await?)
}

/// A subscription to store.
pub struct New<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub name: &'a str,
    pub url: &'a str,
    pub events: &'a Value,
    pub created_by: &'a str,
    pub fingerprint: &'a str,
}

pub async fn insert(conn: &mut PgConnection, s: New<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO webhook_subscriptions(tenant,id,name,url,events,created_by,secret_fingerprint) VALUES($1,$2,$3,$4,$5,$6,$7)",
        s.tenant,
        s.id,
        s.name,
        s.url,
        s.events,
        s.created_by,
        s.fingerprint
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The editable fields of a subscription.
pub struct Change<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub events: &'a Value,
    pub active: bool,
    pub fingerprint: Option<&'a str>,
    /// Who answers for the subscription from now on; nobody new when missing.
    pub creator: Option<&'a str>,
}

/// Replaces the subscription at the expected revision; the new revision, or none when stale.
pub async fn update(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    revision: i64,
    c: Change<'_>,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "UPDATE webhook_subscriptions SET name=$4,url=$5,events=$6,active=$7,secret_fingerprint=coalesce($8,secret_fingerprint),created_by=coalesce($9,created_by),revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 AND revision=$3 RETURNING revision",
        tenant,
        id,
        revision,
        c.name,
        c.url,
        c.events,
        c.active,
        c.fingerprint,
        c.creator
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn delete(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    revision: i64,
) -> Result<bool> {
    Ok(sqlx::query!(
        "DELETE FROM webhook_subscriptions WHERE tenant=$1 AND id=$2 AND revision=$3",
        tenant,
        id,
        revision
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// The `apps` lane: queues one hand-off per active subscription whose kinds match the event exactly or by `family.*`.
pub async fn project(conn: &mut PgConnection, tenant: &str, event: i64, kind: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO webhook_deliveries(tenant,subscription_id,event_id,kind) SELECT s.tenant,s.id,$2,$3 FROM webhook_subscriptions s WHERE s.tenant=$1 AND s.active AND (s.events ? $3 OR s.events ? (split_part($3,'.',1)||'.*')) ON CONFLICT DO NOTHING",
        tenant,
        event,
        kind
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// A leased hand-off with what the worker needs to recheck and send it.
pub struct Claim {
    pub tenant: String,
    pub subscription_id: String,
    pub event_id: i64,
    pub kind: String,
    pub attempts: i32,
    pub created_by: String,
    pub revision: i64,
    pub active: bool,
}

/// Leases the next due hand-off of an active live shop for 30 seconds (system scope): at most two running leases per shop, oldest first.
pub async fn claim(conn: &mut PgConnection, lease: uuid::Uuid) -> Result<Option<Claim>> {
    let live = veyndo_core::store::tenants::active_live_ids(&mut *conn).await?;
    if live.is_empty() {
        return Ok(None);
    }
    Ok(sqlx::query_as!(
        Claim,
        r#"WITH candidate AS (SELECT d.tenant,d.subscription_id,d.event_id FROM webhook_deliveries d WHERE d.tenant=ANY($2) AND d.available_at<=now() AND (d.state='queued' OR d.state='running' AND d.lease_until<now()) AND (SELECT count(*) FROM webhook_deliveries busy WHERE busy.tenant=d.tenant AND busy.state='running' AND busy.lease_until>now())<2 AND NOT public.veyndo_awaits_secret(d.tenant,ARRAY['webhook'],d.subscription_id) ORDER BY d.available_at,d.event_id LIMIT 1 FOR UPDATE OF d SKIP LOCKED)
        UPDATE webhook_deliveries d SET state='running',attempts=d.attempts+1,lease_token=$1,lease_until=now()+interval '30 seconds' FROM candidate c,webhook_subscriptions s WHERE d.tenant=c.tenant AND d.subscription_id=c.subscription_id AND d.event_id=c.event_id AND s.tenant=d.tenant AND s.id=d.subscription_id
        RETURNING d.tenant,d.subscription_id,d.event_id,d.kind,d.attempts,s.created_by,s.revision,s.active"#,
        lease,
        &live
    )
    .fetch_optional(conn)
    .await?)
}

/// Records the outcome of a leased hand-off; false when the lease was lost.
pub async fn finish(
    conn: &mut PgConnection,
    c: &Claim,
    lease: uuid::Uuid,
    state: &str,
    error: Option<&str>,
    delay_seconds: i32,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE webhook_deliveries SET state=$5,error=$6,available_at=now()+$7::int4*interval '1 second',lease_token=NULL,lease_until=NULL,handed_off_at=CASE WHEN $5='handed_off' THEN now() ELSE handed_off_at END WHERE tenant=$1 AND subscription_id=$2 AND event_id=$3 AND lease_token=$4 AND state='running'",
        c.tenant,
        c.subscription_id,
        c.event_id,
        lease,
        state,
        error,
        delay_seconds
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// One row of the delivery log.
pub struct Logged {
    pub event_id: i64,
    pub kind: String,
    pub state: String,
    pub attempts: i32,
    pub error: Option<String>,
    pub created_at: String,
    pub handed_off_at: Option<String>,
}

/// The newest hand-offs of a subscription before `before` (at most `limit`).
pub async fn log(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Logged>> {
    Ok(sqlx::query_as!(
        Logged,
        r#"SELECT event_id,kind,state,attempts,error,created_at::text AS "created_at!",handed_off_at::text AS handed_off_at FROM webhook_deliveries WHERE tenant=$1 AND subscription_id=$2 AND ($3::int8 IS NULL OR event_id<$3) ORDER BY event_id DESC LIMIT $4"#,
        tenant,
        id,
        before,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// The state of one hand-off.
pub async fn state(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    event: i64,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT state FROM webhook_deliveries WHERE tenant=$1 AND subscription_id=$2 AND event_id=$3 FOR UPDATE",
        tenant,
        id,
        event
    )
    .fetch_optional(conn)
    .await?)
}

/// Queues a hand-off that never reached the connector (failed or skipped) again from its first attempt.
pub async fn requeue(conn: &mut PgConnection, tenant: &str, id: &str, event: i64) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE webhook_deliveries SET state='queued',attempts=0,error=NULL,available_at=now() WHERE tenant=$1 AND subscription_id=$2 AND event_id=$3 AND state IN ('failed','skipped')",
        tenant,
        id,
        event
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}
