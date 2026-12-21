//! Durable idempotent payment commands, customer context binding and serial refund admission.
use crate::domain::settlements;
use crate::store::attempts;
use crate::store::jobs::enqueue_tx;
use crate::store::{capture_admission, disputes, refund_allocation};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::{tenant, token};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash};
use veyndo_kernel::verified_kernel;

/// The JSON fields `enqueue` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EnqueueInput {
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
}

pub async fn enqueue(
    a: &State,
    h: &RequestContext,
    id: &str,
    op: &str,
    key: &str,
    v: &Value,
) -> Result<Value> {
    let input: EnqueueInput = view(v);
    let t = tenant(h)?;
    let mut tx = a.db.begin().await?;
    let p = attempts::lock(&mut *tx, &t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Payment not found".into()))?;
    if p.provider != "paypal"
        && ["capture", "authorize", "void", "refund"].contains(&op)
        && !p.ctx().can(op)
    {
        return Err(bad("Payment operation is not supported by this method"));
    }
    // Existing operation retries return the original job, even after its terminal state.
    let job = hash(&format!("{t}:{key}"));
    let exists = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM payment_jobs WHERE tenant=$1 AND id=$2) AS "exists!""#,
        t,
        job
    )
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        if ["capture", "authorize"].contains(&op) {
            // A capture or authorization waits while a risk review holds the payment.
            crate::service::risk::admit_capture(&mut tx, &p).await?;
        }
        if op == "capture" {
            capture_admission::validate(&mut tx, &p, v).await?;
        } else if op == "refund" {
            let amount = input
                .amount_minor
                .filter(|v| *v > 0)
                .ok_or(bad("Positive amountMinor required"))?;
            admit_refund(&mut tx, &p, amount, v).await?;
        } else if crate::service::terminal::OPERATIONS.contains(&op) {
            if !p.ctx().can("terminal") || !["pending", "ready"].contains(&p.state.as_str()) {
                return Err(conflict("Payment is not waiting for a card terminal"));
            }
        } else if crate::service::disputes::OPERATIONS.contains(&op) {
            if !p.ctx().can("disputes") {
                return Err(bad("Method does not declare disputes"));
            }
        } else if op == "void" && settlements::multi(&p) && !settlements::closed(&p) {
            // Voiding the uncaptured remainder never releases already sold inventory.
        } else if !["pending", "ready", "approved", "authorized"].contains(&p.state.as_str())
            && op != "reconcile"
        {
            return Err(conflict("Payment is terminal"));
        }
    }
    let job = enqueue_tx(&mut tx, &t, id, op, key, v).await?;
    tx.commit().await?;
    Ok(json!({"jobId":job,"queued":true}))
}
/// Money already spoken for: queued, running or uncertain refunds and what disputes hold back.
pub async fn refund_reserved(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    id: &str,
) -> Result<i64> {
    let reserved: i64 = sqlx::query_scalar!(r#"SELECT coalesce(sum((request->>'amountMinor')::bigint),0)::bigint AS "reserved!" FROM payment_jobs WHERE tenant=$1 AND attempt_id=$2 AND operation='refund' AND state IN ('queued','running','uncertain')"#, t, id).fetch_one(&mut **tx).await?;
    // Money a dispute holds back is no longer the merchant's to refund.
    Ok(reserved.saturating_add(disputes::held_minor(tx, t, id).await?))
}

/// Serial refund admission on the locked attempt: a captured state and the proved rule that refunds never exceed the captured money.
pub async fn admit_refund(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &crate::domain::attempt::Attempt,
    amount: i64,
    v: &Value,
) -> Result<()> {
    let reserved = refund_reserved(tx, &p.tenant, &p.id).await?;
    if ![
        "captured",
        "captured_late",
        "partially_refunded",
        "partially_captured",
    ]
    .contains(&p.state.as_str())
        || !p
            .refunded
            .checked_add(reserved)
            .and_then(|consumed| {
                Some((
                    u64::try_from(settlements::captured(p)).ok()?,
                    u64::try_from(consumed).ok()?,
                ))
            })
            .is_some_and(|(captured, consumed)| {
                verified_kernel::refund_admissible(captured, consumed, amount as u64)
            })
    {
        return Err(conflict("Refund exceeds the remaining captured amount"));
    }
    refund_allocation::validate(tx, p, v).await
}

/// The order payment an app command names through its order event.
pub async fn order_attempt(a: &State, tenant: &str, order: &str) -> Result<Option<String>> {
    veyndo_orders::store::payment_ledger::order_attempt_id(&a.db, tenant, order).await
}

/// The attempt exists in the shop and the given provider owns it.
pub async fn provider_owns(a: &State, tenant: &str, id: &str, provider: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM payment_attempts WHERE tenant=$1 AND id=$2 AND provider=$3) AS "owned!""#,
        tenant,
        id,
        provider
    )
    .fetch_one(&a.db)
    .await?)
}

/// The attempt belongs to the order of the request's cart (by cart token).
pub async fn customer(a: &State, h: &RequestContext, id: &str) -> Result<()> {
    let t = tenant(h)?;
    let tok = token(h)?;
    let ok = match crate::store::attempts::find(&a.db, &t, id).await? {
        Some(p) => {
            match veyndo_orders::store::payment_ledger::order_cart_id(&a.db, &t, &p.order).await? {
                Some(cart_id) => {
                    crate::ports::carts()?
                        .has_token(a, &t, &cart_id, tok)
                        .await?
                }
                None => false,
            }
        }
        None => false,
    };
    if !ok {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "Payment not found in this customer context".into(),
        ));
    }
    Ok(())
}
