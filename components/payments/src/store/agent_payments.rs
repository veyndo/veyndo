//! SQL of agent payments: policy rows, the per-agent daily total under an agent lock, single-use credential and mandate evidence, merchant approvals and the recent-payments view. Columns checked at compile time.
use crate::types::agent_payments::{AgentPaymentRow, ApprovalRow, NewAgentPayment, PolicyRow};
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::Result;

/// Every policy row of a shop.
pub async fn policies<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Vec<PolicyRow>> {
    Ok(sqlx::query_as!(
        PolicyRow,
        "SELECT agent,allowed,max_order_minor,max_day_minor,mandate_required,approval_threshold_minor,blocked_categories,revision FROM agent_payment_policies WHERE tenant=$1 ORDER BY agent LIMIT 500",
        tenant
    )
    .fetch_all(db)
    .await?)
}

/// Saves one policy row at its expected revision (0 creates); none on a stale write.
pub async fn save_policy(
    tx: &mut PgConnection,
    tenant: &str,
    p: &PolicyRow,
    actor: &str,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO agent_payment_policies(tenant,agent,allowed,max_order_minor,max_day_minor,mandate_required,approval_threshold_minor,blocked_categories,updated_by) SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9 WHERE $10::bigint=0 OR EXISTS(SELECT 1 FROM agent_payment_policies WHERE tenant=$1 AND agent=$2) ON CONFLICT (tenant,agent) DO UPDATE SET allowed=EXCLUDED.allowed,max_order_minor=EXCLUDED.max_order_minor,max_day_minor=EXCLUDED.max_day_minor,mandate_required=EXCLUDED.mandate_required,approval_threshold_minor=EXCLUDED.approval_threshold_minor,blocked_categories=EXCLUDED.blocked_categories,updated_by=EXCLUDED.updated_by,revision=agent_payment_policies.revision+1,updated_at=now() WHERE agent_payment_policies.revision=$10::bigint RETURNING revision",
        tenant,
        p.agent,
        p.allowed,
        p.max_order_minor,
        p.max_day_minor,
        p.mandate_required,
        p.approval_threshold_minor,
        p.blocked_categories,
        actor,
        p.revision
    )
    .fetch_optional(tx)
    .await?)
}

/// Removes one agent row at its current revision; the shop default stays.
pub async fn delete_policy(
    tx: &mut PgConnection,
    tenant: &str,
    agent: &str,
    revision: i64,
) -> Result<bool> {
    Ok(sqlx::query!(
        "DELETE FROM agent_payment_policies WHERE tenant=$1 AND agent=$2 AND revision=$3",
        tenant,
        agent,
        revision
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// Serialises the purchases of one agent in one shop, then returns what it spent today in the currency.
pub async fn lock_spent_today(
    tx: &mut PgConnection,
    tenant: &str,
    agent: &str,
    currency: &str,
) -> Result<i64> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('agent-payments:' || $1 || ':' || $2, 0))",
        tenant,
        agent
    )
    .execute(&mut *tx)
    .await?;
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE(sum(amount_minor),0)::bigint AS "spent!" FROM agent_payments WHERE tenant=$1 AND agent=$2 AND currency=$3 AND state<>'refused' AND created_at>=date_trunc('day', now())"#,
        tenant,
        agent,
        currency
    )
    .fetch_one(tx)
    .await?)
}

/// Records one agent purchase; `None` when its credential digest or checkout mandate was already used.
pub async fn insert(
    tx: &mut PgConnection,
    tenant: &str,
    p: &NewAgentPayment<'_>,
) -> Result<Option<String>> {
    let (kind, scheme, digest, constraints) = match &p.credential {
        Some((k, s, d, c)) => (Some(*k), Some(*s), Some(*d), Some(c.clone())),
        None => (None, None, None, None),
    };
    let state = if p.credential.is_some() {
        "bound"
    } else {
        "placed"
    };
    Ok(sqlx::query_scalar!(
        "INSERT INTO agent_payments(tenant,id,cart_id,order_id,attempt_id,agent,identity,protocol,amount_minor,currency,credential_kind,credential_scheme,token_digest,constraints,mandate_id,mandates,approval_id,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18) ON CONFLICT DO NOTHING RETURNING id",
        tenant,
        p.id,
        p.cart_id,
        p.order_id,
        p.attempt_id,
        p.agent,
        p.identity,
        p.protocol,
        p.amount_minor,
        p.currency,
        kind,
        scheme,
        digest,
        constraints,
        p.mandate_id,
        p.mandates,
        p.approval_id,
        state
    )
    .fetch_optional(tx)
    .await?)
}

/// The shop already accepted this checkout mandate.
pub async fn mandate_used(tx: &mut PgConnection, tenant: &str, mandate: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM agent_payments WHERE tenant=$1 AND mandate_id=$2) AS "used!""#,
        tenant,
        mandate
    )
    .fetch_one(tx)
    .await?)
}

/// Records the provider's verdict on the credential of an attempt.
pub async fn settle_credential(
    tx: &mut PgConnection,
    tenant: &str,
    attempt: &str,
    state: &str,
    refusal: Option<&str>,
    provider_ref: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE agent_payments SET state=$3,refusal=$4,provider_ref=COALESCE($5,provider_ref),updated_at=now() WHERE tenant=$1 AND attempt_id=$2 AND state='bound'",
        tenant,
        attempt,
        state,
        refusal,
        provider_ref
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The most recent agent purchases of a shop with their attempt's state.
pub async fn recent<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    limit: i64,
) -> Result<Vec<AgentPaymentRow>> {
    Ok(sqlx::query_as!(
        AgentPaymentRow,
        "SELECT g.id,g.order_id,g.attempt_id,g.agent,g.identity,g.protocol,g.amount_minor,g.currency,g.credential_kind,g.credential_scheme,g.token_digest,g.constraints,g.mandates,g.approval_id,g.state,g.refusal,g.provider_ref,a.state AS \"payment_state?\",extract(epoch FROM g.created_at)::bigint AS \"created_at!\" FROM agent_payments g LEFT JOIN payment_attempts a ON a.tenant=g.tenant AND a.id=g.attempt_id WHERE g.tenant=$1 ORDER BY g.created_at DESC LIMIT $2",
        tenant,
        limit
    )
    .fetch_all(db)
    .await?)
}

/// The open (pending or approved) approval of exactly this cart revision, agent and amount, locked.
pub async fn open_approval(
    tx: &mut PgConnection,
    tenant: &str,
    cart: (&str, i64),
    agent: &str,
    amount: i64,
) -> Result<Option<(String, String)>> {
    let row = sqlx::query!(
        "SELECT id,state FROM agent_payment_approvals WHERE tenant=$1 AND cart_id=$2 AND cart_revision=$3 AND agent=$4 AND amount_minor=$5 AND state IN ('pending','approved') FOR UPDATE",
        tenant,
        cart.0,
        cart.1,
        agent,
        amount
    )
    .fetch_optional(tx)
    .await?;
    Ok(row.map(|r| (r.id, r.state)))
}

/// Requests a merchant approval; an identical open request is reused.
pub async fn request_approval(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    cart: (&str, i64),
    purchase: (&str, i64, &str),
    reason: &str,
) -> Result<String> {
    let (agent, amount, currency) = purchase;
    sqlx::query!(
        "INSERT INTO agent_payment_approvals(tenant,id,cart_id,cart_revision,agent,amount_minor,currency,reason) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING",
        tenant,
        id,
        cart.0,
        cart.1,
        agent,
        amount,
        currency,
        reason
    )
    .execute(&mut *tx)
    .await?;
    Ok(open_approval(tx, tenant, cart, agent, amount)
        .await?
        .map_or_else(|| id.to_string(), |(id, _)| id))
}

/// Consumes an approved approval for the purchase it was granted for.
pub async fn use_approval(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE agent_payment_approvals SET state='used' WHERE tenant=$1 AND id=$2 AND state='approved'",
        tenant,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Approves or denies a pending approval; false when it is no longer pending.
pub async fn decide_approval(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    approve: bool,
    actor: &str,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE agent_payment_approvals SET state=CASE WHEN $3 THEN 'approved' ELSE 'denied' END,decided_by=$4,decided_at=now() WHERE tenant=$1 AND id=$2 AND state='pending'",
        tenant,
        id,
        approve,
        actor
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// The most recent approvals of a shop.
pub async fn approvals<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Vec<ApprovalRow>> {
    Ok(sqlx::query_as!(
        ApprovalRow,
        r#"SELECT id,cart_id,cart_revision,agent,amount_minor,currency,reason,state,extract(epoch FROM requested_at)::bigint AS "requested_at!",decided_by,extract(epoch FROM decided_at)::bigint AS decided_at FROM agent_payment_approvals WHERE tenant=$1 ORDER BY requested_at DESC LIMIT 100"#,
        tenant
    )
    .fetch_all(db)
    .await?)
}

/// Binds the credential evidence to the attempt's provider context; the token stays only until the provider confirmed its outcome.
pub async fn bind_attempt(
    tx: &mut PgConnection,
    tenant: &str,
    attempt: &str,
    presented: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_attempts SET provider_context=jsonb_set(provider_context,'{delegatedCredential}',$3) WHERE tenant=$1 AND id=$2",
        tenant,
        attempt,
        presented
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Removes the credential token from the attempt once its outcome is confirmed; the digest stays as evidence.
pub async fn erase_token(tx: &mut PgConnection, tenant: &str, attempt: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_attempts SET provider_context=provider_context #- '{delegatedCredential,token}' WHERE tenant=$1 AND id=$2",
        tenant,
        attempt
    )
    .execute(tx)
    .await?;
    Ok(())
}
