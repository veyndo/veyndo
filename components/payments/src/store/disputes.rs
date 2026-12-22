//! The dispute records of the payment ledger: provider reports upserted under their global provider identity, held funds per attempt, the merchant's evidence drafts and the dispute overview. Columns checked at compile time.
use crate::domain::attempt::Attempt;
use crate::domain::disputes::{Reported, held, terminal, timestamp};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict, uid};

/// One stored dispute with the order it belongs to.
pub struct Dispute {
    pub id: String,
    pub attempt_id: String,
    pub order_id: String,
    pub order_number: Option<String>,
    pub provider: String,
    pub environment: String,
    pub provider_dispute_id: String,
    pub status: String,
    pub reason: String,
    pub amount_minor: i64,
    pub currency: String,
    pub currency_scale: i16,
    pub capture_id: Option<String>,
    pub withdrawn_minor: i64,
    pub reinstated_minor: i64,
    pub fees: Value,
    pub evidence_due_by: Option<String>,
    pub network_reason_code: Option<String>,
    pub evidence: Value,
    pub evidence_revision: i64,
    pub evidence_submitted_at: Option<String>,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub updated_at: String,
}

impl Dispute {
    /// The amount the bank currently holds back for this dispute.
    pub fn held(&self) -> i64 {
        held(self.withdrawn_minor, self.reinstated_minor)
    }
}

/// The outcome of storing a provider report.
pub struct Stored {
    pub id: String,
    pub previous: Option<String>,
    /// The totals after the report. An older report never lowers them.
    pub withdrawn_minor: i64,
    pub reinstated_minor: i64,
}

/// Stores one validated report of the attempt's provider; a dispute ID owned by another attempt is refused.
pub async fn upsert(
    tx: &mut PgConnection,
    p: &Attempt,
    account: &str,
    r: &Reported,
    reason: &str,
) -> Result<Stored> {
    let existing = sqlx::query!(
        "SELECT tenant,id,attempt_id,status FROM payment_disputes WHERE provider=$1 AND environment=$2 AND account_ref=$3 AND provider_dispute_id=$4 FOR UPDATE",
        p.provider,
        p.environment,
        account,
        r.id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let instant = |v: &str| timestamp(v).map(|t| t.to_rfc3339());
    let due = r.evidence_due_by.as_deref().map(instant).transpose()?;
    let submitted = r
        .evidence_submitted_at
        .as_deref()
        .map(instant)
        .transpose()?;
    let fees = serde_json::json!(r.fees);
    let closed = terminal(&r.status);
    if let Some(row) = existing {
        if row.tenant != p.tenant || row.attempt_id != p.id {
            return Err(conflict("Dispute belongs to another payment"));
        }
        crate::domain::disputes::transition(&row.status, &r.status)?;
        let totals = sqlx::query!(
            "UPDATE payment_disputes SET status=$3,reason=$4,amount_minor=$5,capture_id=coalesce($6,capture_id),withdrawn_minor=GREATEST(withdrawn_minor,$7),reinstated_minor=GREATEST(reinstated_minor,$8),fees=$9,evidence_due_by=coalesce($10::text::timestamptz,evidence_due_by),network_reason_code=coalesce($11,network_reason_code),evidence_submitted_at=coalesce(evidence_submitted_at,$12::text::timestamptz),closed_at=CASE WHEN $13 THEN coalesce(closed_at,now()) END,updated_at=now() WHERE tenant=$1 AND id=$2 RETURNING withdrawn_minor,reinstated_minor",
            p.tenant,
            row.id,
            r.status,
            reason,
            r.amount_minor,
            r.capture_id,
            r.funds_withdrawn_minor,
            r.funds_reinstated_minor,
            fees,
            due,
            r.network_reason_code,
            submitted,
            closed
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| bad("Dispute report conflicts with the stored amounts"))?;
        return Ok(Stored {
            id: row.id,
            previous: Some(row.status),
            withdrawn_minor: totals.withdrawn_minor,
            reinstated_minor: totals.reinstated_minor,
        });
    }
    let id = uid();
    let opened = instant(&r.created_at)?;
    sqlx::query!(
        "INSERT INTO payment_disputes(tenant,id,attempt_id,provider,environment,account_ref,provider_dispute_id,status,reason,amount_minor,currency,currency_scale,capture_id,withdrawn_minor,reinstated_minor,fees,evidence_due_by,network_reason_code,evidence_submitted_at,opened_at,closed_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17::text::timestamptz,$18,$19::text::timestamptz,$20::text::timestamptz,CASE WHEN $21 THEN now() END)",
        p.tenant,
        id,
        p.id,
        p.provider,
        p.environment,
        account,
        r.id,
        r.status,
        reason,
        r.amount_minor,
        r.currency,
        p.currency_scale,
        r.capture_id,
        r.funds_withdrawn_minor,
        r.funds_reinstated_minor,
        fees,
        due,
        r.network_reason_code,
        submitted,
        opened,
        closed
    )
    .execute(&mut *tx)
    .await?;
    Ok(Stored {
        id,
        previous: None,
        withdrawn_minor: r.funds_withdrawn_minor,
        reinstated_minor: r.funds_reinstated_minor,
    })
}

/// The money all disputes of the attempt currently hold back.
pub async fn held_minor(tx: &mut PgConnection, tenant: &str, attempt: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT coalesce(sum(withdrawn_minor-reinstated_minor),0)::bigint AS "held!" FROM payment_disputes WHERE tenant=$1 AND attempt_id=$2"#,
        tenant,
        attempt
    )
    .fetch_one(tx)
    .await?)
}

/// The disputes of the shop, open first by deadline, then the latest closed ones (at most 200).
pub async fn list(
    a: &veyndo_core::State,
    tenant: &str,
    attempt: Option<&str>,
) -> Result<Vec<Dispute>> {
    let mut tx = a.db.begin_read_snapshot().await?;
    let mut rows = sqlx::query_as!(
        Dispute,
        r#"SELECT d.id,d.attempt_id,p.order_id,NULL::text AS order_number,d.provider,d.environment,d.provider_dispute_id,d.status,d.reason,d.amount_minor,d.currency,d.currency_scale,d.capture_id,d.withdrawn_minor,d.reinstated_minor,d.fees,to_jsonb(d.evidence_due_by)#>>'{}' AS evidence_due_by,d.network_reason_code,d.evidence,d.evidence_revision,to_jsonb(d.evidence_submitted_at)#>>'{}' AS evidence_submitted_at,to_jsonb(d.opened_at)#>>'{}' AS "opened_at!",to_jsonb(d.closed_at)#>>'{}' AS closed_at,to_jsonb(d.updated_at)#>>'{}' AS "updated_at!"
           FROM payment_disputes d JOIN payment_attempts p ON p.tenant=d.tenant AND p.id=d.attempt_id
           WHERE d.tenant=$1 AND ($2::text IS NULL OR d.attempt_id=$2)
           ORDER BY (d.closed_at IS NULL) DESC, d.evidence_due_by ASC NULLS LAST, d.updated_at DESC LIMIT 200"#,
        tenant,
        attempt
    )
    .fetch_all(&mut *tx)
    .await?;
    let order_ids: Vec<String> = rows.iter().map(|d| d.order_id.clone()).collect();
    let numbers =
        veyndo_orders::store::payment_ledger::order_numbers(&mut *tx, tenant, &order_ids).await?;
    for row in &mut rows {
        if let Some(num) = numbers.get(&row.order_id) {
            row.order_number = num.clone();
        }
    }
    Ok(rows)
}

/// One dispute of the shop.
pub async fn get(a: &veyndo_core::State, tenant: &str, id: &str) -> Result<Option<Dispute>> {
    let mut tx = a.db.begin_read_snapshot().await?;
    let mut row = sqlx::query_as!(
        Dispute,
        r#"SELECT d.id,d.attempt_id,p.order_id,NULL::text AS order_number,d.provider,d.environment,d.provider_dispute_id,d.status,d.reason,d.amount_minor,d.currency,d.currency_scale,d.capture_id,d.withdrawn_minor,d.reinstated_minor,d.fees,to_jsonb(d.evidence_due_by)#>>'{}' AS evidence_due_by,d.network_reason_code,d.evidence,d.evidence_revision,to_jsonb(d.evidence_submitted_at)#>>'{}' AS evidence_submitted_at,to_jsonb(d.opened_at)#>>'{}' AS "opened_at!",to_jsonb(d.closed_at)#>>'{}' AS closed_at,to_jsonb(d.updated_at)#>>'{}' AS "updated_at!"
           FROM payment_disputes d JOIN payment_attempts p ON p.tenant=d.tenant AND p.id=d.attempt_id
           WHERE d.tenant=$1 AND d.id=$2"#,
        tenant,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(d) = &mut row {
        let numbers = veyndo_orders::store::payment_ledger::order_numbers(
            &mut *tx,
            tenant,
            std::slice::from_ref(&d.order_id),
        )
        .await?;
        if let Some(num) = numbers.get(&d.order_id) {
            d.order_number = num.clone();
        }
    }
    Ok(row)
}

/// Saves the merchant's evidence draft when the stored revision is still the expected one.
pub async fn save_evidence(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    revision: i64,
    evidence: &Value,
) -> Result<i64> {
    sqlx::query_scalar!(
        "UPDATE payment_disputes SET evidence=$4,evidence_revision=evidence_revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 AND evidence_revision=$3 AND closed_at IS NULL RETURNING evidence_revision",
        tenant,
        id,
        revision,
        evidence
    )
    .fetch_optional(tx)
    .await?
    .ok_or(conflict("Dispute changed or closed; reload the evidence"))
}
