//! The operator view of an app (latest calls, deliveries, storage use) and the replay of outbox events into its delivery queue.
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::merge;
use veyndo_core::{Result, State};
use veyndo_identity::store::shop_reads::actor_names;

/// The latest 50 calls of an app as metadata objects. A caller who is a member of the shop is named.
pub async fn calls(a: &State, t: &str, app: &str) -> Result<Vec<Value>> {
    let rows = sqlx::query!(
        r#"SELECT actor,jsonb_build_object('id',id,'action',action,'actor',actor,'status',status,'durationMs',duration_ms,'at',created_at) AS "call!" FROM app_action_log WHERE tenant=$1 AND app=$2 ORDER BY id DESC LIMIT 50"#,
        t,
        app
    )
    .fetch_all(&a.db)
    .await?;
    let mut actors: Vec<String> = rows.iter().map(|r| r.actor.clone()).collect();
    actors.sort_unstable();
    actors.dedup();
    let names = actor_names(a, t, &actors).await?;
    rows.into_iter()
        .map(|mut r| {
            merge(&mut r.call, json!({"actorName": names.get(&r.actor)}))?;
            Ok(r.call)
        })
        .collect()
}

/// The latest 50 event deliveries of an app as metadata objects. Every delivery references its outbox
/// event (foreign key), so the event kinds come from the outbox owner for exactly these deliveries.
pub async fn deliveries(a: &State, t: &str, app: &str) -> Result<Vec<Value>> {
    let rows = sqlx::query!(
        r#"SELECT event_id,state,attempts,error,jsonb_build_object('lastAttemptAt',last_attempt_at) AS "at!" FROM app_deliveries WHERE tenant=$1 AND app=$2 ORDER BY event_id DESC LIMIT 50"#,
        t,
        app
    )
    .fetch_all(&a.db)
    .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.event_id).collect();
    let kinds: std::collections::HashMap<i64, String> =
        veyndo_core::store::outbox_reads::kinds(&a.db, t, &ids)
            .await?
            .into_iter()
            .map(|k| (k.id, k.kind))
            .collect();
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let kind = kinds.get(&r.event_id)?;
            Some(json!({"eventId":r.event_id,"kind":kind,"state":r.state,"attempts":r.attempts,"error":r.error,"lastAttemptAt":r.at.get("lastAttemptAt")}))
        })
        .collect())
}

/// The storage use of an app with its limits, when it stored anything.
pub async fn usage(a: &State, t: &str, app: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT jsonb_build_object('rows',rows,'bytes',bytes,'rowLimit',100000,'byteLimit',67108864) AS "usage!" FROM app_storage_usage WHERE tenant=$1 AND app=$2"#,
        t,
        app
    )
    .fetch_optional(&a.db)
    .await?)
}

pub use veyndo_core::store::outbox_reads::{Event as OutboxEvent, after as events_after};

/// Queues one event for an app again; a pending or running delivery is left alone. Returns the rows queued.
pub async fn requeue(conn: &mut PgConnection, t: &str, app: &str, event: i64) -> Result<u64> {
    Ok(sqlx::query!(
        "INSERT INTO app_deliveries(tenant,app,event_id) VALUES($1,$2,$3) ON CONFLICT(tenant,app,event_id) DO UPDATE SET state='queued',attempts=0,error=NULL,available_at=now(),lease_until=NULL,lease_token=NULL WHERE app_deliveries.state IN ('failed','delivered')",
        t,
        app,
        event
    )
    .execute(conn)
    .await?
    .rows_affected())
}

/// One recorded change of an app record, without its fields.
pub struct RecordChange {
    pub entity: String,
    pub record: String,
    pub revision: i64,
    pub source: String,
    pub at: String,
}
/// The latest 50 record changes of an app: model, record, revision and source only.
pub async fn writes(a: &State, t: &str, app: &str) -> Result<Vec<RecordChange>> {
    Ok(sqlx::query_as!(
        RecordChange,
        r#"SELECT entity,record_id AS record,revision,source,created_at::text AS "at!" FROM app_record_versions WHERE tenant=$1 AND app=$2 ORDER BY created_at DESC, revision DESC LIMIT 50"#,
        t,
        app
    )
    .fetch_all(&a.db)
    .await?)
}
/// One recorded call, without its payload.
pub struct ActionCall {
    pub id: i64,
    pub action: String,
    pub status: i32,
    pub at: String,
}
/// The latest 50 calls of the named actions, such as the ones that reach an external service.
pub async fn calls_of(
    a: &State,
    t: &str,
    app: &str,
    actions: &[String],
) -> Result<Vec<ActionCall>> {
    Ok(sqlx::query_as!(
        ActionCall,
        r#"SELECT id,action,status,created_at::text AS "at!" FROM app_action_log WHERE tenant=$1 AND app=$2 AND action=ANY($3) ORDER BY id DESC LIMIT 50"#,
        t,
        app,
        actions
    )
    .fetch_all(&a.db)
    .await?)
}
