//! The transactional outbox consumer: each subscriber lane acknowledges an event and commits its effects in one transaction; lanes lock their batch without waiting for each other, in event order.
use crate::{Result, State, bad};
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use std::{future::Future, pin::Pin};
use tracing::Instrument;
pub mod pending;
pub mod retention;

pub type Projection<'a> = Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>;

/// What the subscribers outside this crate do with one event; the server wires the components in.
pub trait Projector: Sync {
    fn project<'a>(
        &'a self,
        tx: &'a mut Transaction<'static, Postgres>,
        subscriber: &'a str,
        tenant: &'a str,
        event: i64,
        kind: &'a str,
        data: &'a Value,
    ) -> Projection<'a>;
}

pub const SUBSCRIBERS: [&str; 4] = ["cognition", "apps", "flows", "audit"];
/// Each lane owns its schedule; exact event acknowledgement and effects commit atomically.
pub async fn consume(a: &State, subscriber: &str, projector: &dyn Projector) -> Result<bool> {
    if !SUBSCRIBERS.contains(&subscriber) {
        return Err(bad("Unknown outbox subscriber"));
    }
    let bit = 1_i16 << SUBSCRIBERS.iter().position(|s| *s == subscriber).unwrap();
    // Closed server constants let PostgreSQL use the matching partial index even
    // with a generic prepared plan. No caller text enters either SQL statement.
    let scheduling =
        include_str!("outbox/next_tenant.sql").replace("SUBSCRIBER_BIT", &bit.to_string());
    let mut tx = a.db.begin().await?;
    // dynamic SQL: the subscriber bit is inlined as a server constant so PostgreSQL picks the per-subscriber partial index under a generic plan.
    let next = sqlx::query(sqlx::AssertSqlSafe(scheduling.as_str()))
        .bind(subscriber)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(next) = next else {
        tx.commit().await?;
        return Ok(false);
    };
    let t: String = next.get("tenant");
    let selection = format!(
        "SELECT e.* FROM outbox e LEFT JOIN outbox_subscriber_failures f ON f.tenant=e.tenant AND f.event_id=e.id AND f.subscriber=$2 WHERE e.tenant=$1 AND (e.subscriber_mask & {bit}::smallint)=0 AND NOT e.dispatch_requires_retry AND e.dispatch_not_before<=now() AND e.delivered_at IS NULL AND e.payload_retired_at IS NULL AND f.dead_letter_at IS NULL AND coalesce(f.available_at,'-infinity'::timestamptz)<=now() ORDER BY e.id LIMIT 50"
    );
    // dynamic SQL: same inlined subscriber bit (partial index); `e.*` hands the projector the full event row.
    let rows = sqlx::query(sqlx::AssertSqlSafe(selection.as_str()))
        .bind(&t)
        .bind(subscriber)
        .fetch_all(&mut *tx)
        .await?;
    sqlx::query!("UPDATE outbox_checkpoints SET served_order=nextval('public.outbox_dispatch_sequence') WHERE tenant=$1 AND subscriber=$2", &t, subscriber).execute(&mut *tx).await?;
    let worked = !rows.is_empty();
    // The four lanes acknowledge on the same event rows. Lock this batch without waiting and keep
    // only its in-order prefix: a lane never queues behind another lane's open batch (holding a
    // pooled connection), and never skips ahead of an event it could not lock, so each lane still
    // projects in event order. The rest stays for the next pass (`worked` keeps polling fast).
    let ids: Vec<i64> = rows.iter().map(|r| r.get::<i64, _>("id")).collect();
    let free: std::collections::HashSet<i64> = sqlx::query_scalar!(
        "SELECT id FROM outbox WHERE tenant=$1 AND id=ANY($2) FOR NO KEY UPDATE SKIP LOCKED",
        &t,
        &ids
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let rows: Vec<_> = rows
        .into_iter()
        .take_while(|r| free.contains(&r.get::<i64, _>("id")))
        .collect();
    for r in rows {
        let id = r.get::<i64, _>("id");
        let kind = r.get::<String, _>("kind");
        let data = r.get::<Value, _>("data");
        sqlx::query!("SAVEPOINT project_event")
            .execute(&mut *tx)
            .await?;
        let result:Result<()> = async {
            match subscriber {
                "audit"=>{sqlx::query!("INSERT INTO projections(event_id,tenant,kind,data) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING", id, &t, &kind, &data).execute(&mut *tx).await?;},
                _=>projector.project(&mut tx,subscriber,&t,id,&kind,&data).await?,
            }
            sqlx::query!("UPDATE outbox SET subscriber_mask=subscriber_mask|$3::smallint,attempts=CASE WHEN (subscriber_mask|$3::smallint)=15 THEN 0 ELSE attempts END,delivered_at=CASE WHEN (subscriber_mask|$3::smallint)=15 THEN now() ELSE delivered_at END,dead_letter_at=CASE WHEN (subscriber_mask|$3::smallint)=15 THEN NULL ELSE dead_letter_at END,error_code=CASE WHEN (subscriber_mask|$3::smallint)=15 THEN NULL ELSE error_code END WHERE tenant=$1 AND id=$2", &t, id, bit).execute(&mut *tx).await?;
            sqlx::query!("UPDATE outbox_checkpoints SET last_event_id=greatest(last_event_id,$3) WHERE tenant=$1 AND subscriber=$2", &t, subscriber, id).execute(&mut *tx).await?;
            sqlx::query!("DELETE FROM outbox_subscriber_failures WHERE tenant=$1 AND event_id=$2 AND subscriber=$3", &t, id, subscriber).execute(&mut *tx).await?;
            Ok(())
        }.instrument(tracing::info_span!("outbox_event",trace_id=%r.get::<String,_>("trace_id"),event_id=id,subscriber=subscriber)).await;
        if let Err(error) = result {
            sqlx::query!("ROLLBACK TO SAVEPOINT project_event")
                .execute(&mut *tx)
                .await?;
            sqlx::query!("INSERT INTO outbox_subscriber_failures(tenant,event_id,subscriber,available_at) VALUES($1,$2,$3,now()+interval '2 seconds') ON CONFLICT(tenant,event_id,subscriber) DO UPDATE SET attempts=outbox_subscriber_failures.attempts+1,available_at=now()+least(300,power(2,least(outbox_subscriber_failures.attempts+1,8))::int)*interval '1 second',dead_letter_at=CASE WHEN outbox_subscriber_failures.attempts+1>=8 THEN now() ELSE NULL END", &t, id, subscriber).execute(&mut *tx).await?;
            // Preserve another subscriber's quarantine until explicit retry or complete acknowledgement.
            sqlx::query!("UPDATE outbox e SET attempts=greatest(e.attempts,f.attempts),available_at=f.available_at,dead_letter_at=coalesce(e.dead_letter_at,f.dead_letter_at),error_code='projection_failed' FROM outbox_subscriber_failures f WHERE e.id=$1 AND e.tenant=$2 AND f.tenant=e.tenant AND f.event_id=e.id AND f.subscriber=$3", id, &t, subscriber).execute(&mut *tx).await?;
            eprintln!(
                "outbox_projection_failed tenant={t} event_id={id} subscriber={subscriber} kind={kind} status={}",
                error.0.as_u16()
            );
            sqlx::query!("RELEASE SAVEPOINT project_event")
                .execute(&mut *tx)
                .await?;
            continue;
        }
        sqlx::query!("RELEASE SAVEPOINT project_event")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(worked)
}

/// Records an event on any executor: in the caller's transaction, or on the pool when the change already committed.
/// Components publish through the typed `veyndo_core::events::emit*` functions, which call this.
/// An event that changes public storefront reads also queues a notice in the same statement; PostgreSQL
/// delivers it to every replica's listener only when the transaction commits.
pub async fn publish_on<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
    kind: &str,
    data: &serde_json::Value,
) -> Result<()> {
    if crate::public_reads::change(kind).is_some() {
        sqlx::query!(
            r#"WITH e AS (INSERT INTO outbox(tenant,kind,data) VALUES($1,$2,$3) RETURNING tenant,kind,data->>'productId' AS product)
               SELECT 1 AS "noticed!" FROM e, pg_notify($4::text, json_strip_nulls(json_build_object('tenant',e.tenant,'kind',e.kind,'productId',e.product))::text)"#,
            tenant,
            kind,
            data,
            crate::public_reads::NOTICE_CHANNEL
        )
        .fetch_one(db)
        .await?;
        return Ok(());
    }
    sqlx::query!(
        "INSERT INTO outbox(tenant,kind,data) VALUES($1,$2,$3)",
        tenant,
        kind,
        data
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Records an event and returns its outbox ID, for callers that hand the ID back as a receipt.
pub async fn publish_id_on<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
    kind: &str,
    data: &serde_json::Value,
) -> Result<i64> {
    if crate::public_reads::change(kind).is_some() {
        return Ok(sqlx::query_scalar!(
            r#"WITH e AS (INSERT INTO outbox(tenant,kind,data) VALUES($1,$2,$3) RETURNING id,tenant,kind,data->>'productId' AS product)
               SELECT e.id AS "id!" FROM e, pg_notify($4::text, json_strip_nulls(json_build_object('tenant',e.tenant,'kind',e.kind,'productId',e.product))::text)"#,
            tenant,
            kind,
            data,
            crate::public_reads::NOTICE_CHANNEL
        )
        .fetch_one(db)
        .await?);
    }
    Ok(sqlx::query_scalar!(
        "INSERT INTO outbox(tenant,kind,data) VALUES($1,$2,$3) RETURNING id",
        tenant,
        kind,
        data
    )
    .fetch_one(db)
    .await?)
}

/// Tells every replica to renew one cache tag of a shop's public reads (an operator purge).
pub async fn notice_purge<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
    tag: &str,
) -> Result<()> {
    sqlx::query!(
        r#"SELECT 1 AS "noticed!" FROM pg_notify($1::text, json_build_object('tenant',$2::text,'kind',$3::text,'tags',json_build_array($4::text))::text)"#,
        crate::public_reads::NOTICE_CHANNEL,
        tenant,
        crate::public_reads::PURGE,
        tag
    )
    .fetch_one(db)
    .await?;
    Ok(())
}

/// Tells every replica that a committed change without its own event (for example a merchant
/// category or import write) may alter the shop's public reads. Sent after the change committed.
pub async fn notice_public<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
    kind: &str,
) -> Result<()> {
    sqlx::query!(
        r#"SELECT 1 AS "noticed!" FROM pg_notify($1::text, json_build_object('tenant',$2::text,'kind',$3::text)::text)"#,
        crate::public_reads::NOTICE_CHANNEL,
        tenant,
        kind
    )
    .fetch_one(db)
    .await?;
    Ok(())
}
