//! SQL of the risk layer: the shop's risk policy under its revision, one assessment per payment attempt, velocity counts, the merchant review queue and the buyer facts a checkout snapshot reads. Columns checked at compile time.
use crate::types::risk::{AssessmentRow, Health, PolicyRow};
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::{Result, conflict};

/// The shop's stored risk policy.
pub async fn policy<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Option<PolicyRow>> {
    Ok(sqlx::query_as!(
        PolicyRow,
        "SELECT data,revision FROM payment_risk_policies WHERE tenant=$1",
        tenant
    )
    .fetch_optional(db)
    .await?)
}

/// Saves the policy when `revision` is the stored one (0 for a shop without a policy); returns the new revision.
pub async fn save_policy(
    tx: &mut PgConnection,
    tenant: &str,
    revision: i64,
    data: &Value,
    actor: Option<&str>,
) -> Result<i64> {
    let saved = if revision == 0 {
        sqlx::query_scalar!(
            "INSERT INTO payment_risk_policies(tenant,data,updated_by) VALUES($1,$2,$3) ON CONFLICT (tenant) DO NOTHING RETURNING revision",
            tenant,
            data,
            actor
        )
        .fetch_optional(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar!(
            "UPDATE payment_risk_policies SET data=$3,revision=revision+1,updated_by=$4,updated_at=now() WHERE tenant=$1 AND revision=$2 RETURNING revision",
            tenant,
            revision,
            data,
            actor
        )
        .fetch_optional(&mut *tx)
        .await?
    };
    saved.ok_or(conflict("Risk policy changed; reload it before saving"))
}

/// A new assessment of a checkout, before any decision.
pub struct NewAssessment<'a> {
    pub id: &'a str,
    pub attempt_id: &'a str,
    pub order_id: &'a str,
    pub signals: &'a Value,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub currency_scale: i16,
    pub agent_key: Option<&'a str>,
    pub customer_key: Option<&'a str>,
}

/// Records the pending assessment of an attempt inside the checkout transaction.
pub async fn insert(tx: &mut PgConnection, tenant: &str, a: &NewAssessment<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO payment_risk_assessments(tenant,id,attempt_id,order_id,signals,amount_minor,currency,currency_scale,agent_key,customer_key) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        tenant,
        a.id,
        a.attempt_id,
        a.order_id,
        a.signals,
        a.amount_minor,
        a.currency,
        a.currency_scale,
        a.agent_key,
        a.customer_key
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The assessment of an attempt, row-locked for the caller's transaction.
pub async fn lock_of_attempt(
    tx: &mut PgConnection,
    tenant: &str,
    attempt: &str,
) -> Result<Option<AssessmentRow>> {
    Ok(sqlx::query_as!(
        AssessmentRow,
        r#"SELECT r.id,r.attempt_id,r.order_id,NULL::text AS order_number,r.status,r.decision,r.review,r.action,r.score,r.reasons,r.signals,r.sources,r.guarantee,r.outcome,r.claim,r.amount_minor,r.currency,r.currency_scale,r.agent_key,r.instrument_key,r.customer_key,r.held_operation,r.revision,r.decided_by,to_jsonb(r.created_at)#>>'{}' AS "created_at!",to_jsonb(r.decided_at)#>>'{}' AS decided_at,'' AS "payment_state!",'' AS "provider!"
           FROM payment_risk_assessments r WHERE r.tenant=$1 AND r.attempt_id=$2 FOR UPDATE"#,
        tenant,
        attempt
    )
    .fetch_optional(tx)
    .await?)
}

/// One assessment of the shop with its payment state and order number.
pub async fn get(
    a: &veyndo_core::State,
    tenant: &str,
    id: &str,
) -> Result<Option<AssessmentRow>> {
    let mut tx = a.db.begin_read_snapshot().await?;
    let mut row = sqlx::query_as!(
        AssessmentRow,
        r#"SELECT r.id,r.attempt_id,r.order_id,NULL::text AS order_number,r.status,r.decision,r.review,r.action,r.score,r.reasons,r.signals,r.sources,r.guarantee,r.outcome,r.claim,r.amount_minor,r.currency,r.currency_scale,r.agent_key,r.instrument_key,r.customer_key,r.held_operation,r.revision,r.decided_by,to_jsonb(r.created_at)#>>'{}' AS "created_at!",to_jsonb(r.decided_at)#>>'{}' AS decided_at,p.state AS payment_state,p.provider
           FROM payment_risk_assessments r JOIN payment_attempts p ON p.tenant=r.tenant AND p.id=r.attempt_id
           WHERE r.tenant=$1 AND r.id=$2"#,
        tenant,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(r) = &mut row {
        let numbers = veyndo_orders::store::payment_ledger::order_numbers(
            &mut *tx,
            tenant,
            std::slice::from_ref(&r.order_id),
        )
        .await?;
        if let Some(num) = numbers.get(&r.order_id) {
            r.order_number = num.clone();
        }
    }
    Ok(row)
}

/// The assessment of an attempt, without a lock.
pub async fn of_attempt<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    attempt: &str,
) -> Result<Option<AssessmentRow>> {
    Ok(sqlx::query_as!(
        AssessmentRow,
        r#"SELECT r.id,r.attempt_id,r.order_id,NULL::text AS order_number,r.status,r.decision,r.review,r.action,r.score,r.reasons,r.signals,r.sources,r.guarantee,r.outcome,r.claim,r.amount_minor,r.currency,r.currency_scale,r.agent_key,r.instrument_key,r.customer_key,r.held_operation,r.revision,r.decided_by,to_jsonb(r.created_at)#>>'{}' AS "created_at!",to_jsonb(r.decided_at)#>>'{}' AS decided_at,'' AS "payment_state!",'' AS "provider!"
           FROM payment_risk_assessments r WHERE r.tenant=$1 AND r.attempt_id=$2"#,
        tenant,
        attempt
    )
    .fetch_optional(db)
    .await?)
}

/// The shop's assessments: open reviews first, then the newest; at most 200.
pub async fn list(
    a: &veyndo_core::State,
    tenant: &str,
    filter: Option<&str>,
) -> Result<Vec<AssessmentRow>> {
    let mut tx = a.db.begin_read_snapshot().await?;
    let mut rows = sqlx::query_as!(
        AssessmentRow,
        r#"SELECT r.id,r.attempt_id,r.order_id,NULL::text AS order_number,r.status,r.decision,r.review,r.action,r.score,r.reasons,r.signals,r.sources,r.guarantee,r.outcome,r.claim,r.amount_minor,r.currency,r.currency_scale,r.agent_key,r.instrument_key,r.customer_key,r.held_operation,r.revision,r.decided_by,to_jsonb(r.created_at)#>>'{}' AS "created_at!",to_jsonb(r.decided_at)#>>'{}' AS decided_at,p.state AS payment_state,p.provider
           FROM payment_risk_assessments r JOIN payment_attempts p ON p.tenant=r.tenant AND p.id=r.attempt_id
           WHERE r.tenant=$1 AND ($2::text IS NULL OR ($2='open' AND r.review='open') OR r.decision=$2 OR r.outcome=$2)
           ORDER BY (r.review='open') DESC NULLS LAST, r.created_at DESC LIMIT 200"#,
        tenant,
        filter
    )
    .fetch_all(&mut *tx)
    .await?;
    let order_ids: Vec<String> = rows.iter().map(|r| r.order_id.clone()).collect();
    let numbers =
        veyndo_orders::store::payment_ledger::order_numbers(&mut *tx, tenant, &order_ids).await?;
    for r in &mut rows {
        if let Some(num) = numbers.get(&r.order_id) {
            r.order_number = num.clone();
        }
    }
    Ok(rows)
}

/// A decision and everything that explains it.
pub struct Decided<'a> {
    pub status: &'a str,
    pub decision: &'a str,
    pub review: Option<&'a str>,
    pub action: &'a str,
    pub score: i16,
    pub reasons: &'a Value,
    pub sources: &'a Value,
    pub guarantee: Option<&'a Value>,
    pub held_operation: Option<&'a str>,
    pub decided_by: Option<&'a str>,
}

/// Stores a decision (automatic or the merchant's review) on the locked assessment.
pub async fn decide(tx: &mut PgConnection, tenant: &str, id: &str, d: &Decided<'_>) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_risk_assessments SET status=$3,decision=$4,review=$5,action=$6,score=$7,reasons=$8,sources=$9,guarantee=$10,held_operation=$11,decided_by=$12,decided_at=now(),updated_at=now(),revision=revision+1 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        d.status,
        d.decision,
        d.review,
        d.action,
        d.score,
        d.reasons,
        d.sources,
        d.guarantee,
        d.held_operation,
        d.decided_by
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Stores the signals snapshot with the velocity counts the decision used.
pub async fn record_signals(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    signals: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_risk_assessments SET signals=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        signals
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Remembers the capture or authorization the gate held back until a decision.
pub async fn hold_operation(tx: &mut PgConnection, tenant: &str, id: &str, op: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_risk_assessments SET held_operation=$3,updated_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        op
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Stores the payment provider's receipt signals (replacing its earlier ones) and the instrument fingerprint.
pub async fn observe(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    sources: &Value,
    instrument: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_risk_assessments SET sources=$3,instrument_key=coalesce($4,instrument_key),updated_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        sources,
        instrument
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Records what a dispute taught about the assessment, and a guarantee claim when one was filed.
pub async fn feedback(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    outcome: &str,
    claim: Option<&Value>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_risk_assessments SET outcome=$3,claim=coalesce($4,claim),updated_at=now(),revision=revision+1 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        outcome,
        claim
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Earlier assessments of the shop with the same agent, instrument and customer key inside the window, and every earlier chargeback of the same customer or instrument.
pub async fn velocity(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    keys: (Option<&str>, Option<&str>, Option<&str>),
    hours: i32,
) -> Result<(i64, i64, i64, i64)> {
    let r = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE $3::text IS NOT NULL AND agent_key=$3 AND created_at>now()-make_interval(hours=>$6)) AS "agent!",count(*) FILTER (WHERE $4::text IS NOT NULL AND instrument_key=$4 AND created_at>now()-make_interval(hours=>$6)) AS "instrument!",count(*) FILTER (WHERE $5::text IS NOT NULL AND customer_key=$5 AND created_at>now()-make_interval(hours=>$6)) AS "customer!",count(*) FILTER (WHERE outcome IN ('chargeback','chargeback_lost') AND (customer_key=$5 OR instrument_key=$4)) AS "chargebacks!"
           FROM payment_risk_assessments WHERE tenant=$1 AND id<>$2 AND (agent_key=$3 OR instrument_key=$4 OR customer_key=$5)"#,
        tenant,
        id,
        keys.0,
        keys.1,
        keys.2,
        hours
    )
    .fetch_one(tx)
    .await?;
    Ok((r.agent, r.instrument, r.customer, r.chargebacks))
}

/// When a customer account of the shop was created; `None` for an unknown customer.
pub async fn account_age_days(
    tx: &mut PgConnection,
    tenant: &str,
    customer: &str,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT floor(extract(epoch FROM now()-created_at)/86400)::bigint AS "days!" FROM customers WHERE tenant=$1 AND id=$2"#,
        tenant,
        customer
    )
    .fetch_optional(tx)
    .await?)
}

/// The installed version and manifest of an active app of the shop.
pub struct InstalledApp {
    pub version: String,
    pub manifest: Value,
}

/// The installed, active app of the shop.
pub async fn installed_app<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    app: &str,
) -> Result<Option<InstalledApp>> {
    Ok(sqlx::query_as!(
        InstalledApp,
        "SELECT version,manifest FROM app_packages WHERE tenant=$1 AND id=$2 AND active",
        tenant,
        app
    )
    .fetch_optional(db)
    .await?)
}

/// The fleet-wide risk health across all shops (operator scope); one statement snapshot.
pub async fn health<'e>(db: impl Executor<'e, Database = Postgres>) -> Result<Health> {
    Ok(sqlx::query_as!(
        Health,
        r#"SELECT
 (SELECT count(*) FROM payment_risk_assessments WHERE decided_at>now()-interval '24 hours' AND decision='approve') AS "approved_24h!",
 (SELECT count(*) FROM payment_risk_assessments WHERE decided_at>now()-interval '24 hours' AND decision='review') AS "reviewed_24h!",
 (SELECT count(*) FROM payment_risk_assessments WHERE decided_at>now()-interval '24 hours' AND decision='decline') AS "declined_24h!",
 (SELECT count(*) FROM payment_risk_assessments WHERE review='open') AS "open_reviews!",
 (SELECT extract(epoch FROM now()-min(decided_at))::float8 FROM payment_risk_assessments WHERE review='open') AS oldest_open_review_seconds,
 (SELECT count(*) FROM payment_risk_assessments WHERE status='pending' AND held_operation IS NOT NULL) AS "held_pending!",
 (SELECT extract(epoch FROM now()-min(updated_at))::float8 FROM payment_risk_assessments WHERE status='pending' AND held_operation IS NOT NULL) AS oldest_held_pending_seconds,
 (SELECT count(*) FROM payment_risk_assessments WHERE decided_at>now()-interval '24 hours' AND sources @> '[{"failed":true}]'::jsonb) AS "failed_sources_24h!",
 (SELECT count(*) FROM payment_jobs WHERE operation IN ('risk_assess','risk_feedback','risk_claim') AND state IN ('queued','running')) AS "jobs_queued!",
 (SELECT count(*) FROM payment_jobs WHERE operation IN ('risk_assess','risk_feedback','risk_claim') AND state='uncertain') AS "jobs_uncertain!",
 (SELECT count(*) FROM payment_jobs WHERE operation IN ('risk_assess','risk_feedback','risk_claim') AND state='failed') AS "jobs_failed!""#
    )
    .fetch_one(db)
    .await?)
}
