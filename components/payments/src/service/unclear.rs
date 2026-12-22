//! Follows up payment operations whose result nobody heard. The worker asks the provider with the stored request key at
//! growing intervals; the operation ends as confirmed, as failed, or as a task for a person. It is sent again only after
//! the provider said that it does not know it.
use crate::domain::attempt::Attempt;
use crate::domain::unclear::{
    Asked, Finding, FollowUp, ON_ITS_WAY_SECS, known, next, read, unknown_to_provider,
};
use crate::ports::{Gateway, Host};
use crate::service::worker::admit;
use crate::store::attempts;
use crate::store::jobs::{self, Due, Unclear};
use crate::types::events::ClarificationRequired;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, events, hash};
use veyndo_identity::{merchant, permit};

type Tx<'c> = sqlx::Transaction<'c, sqlx::Postgres>;

/// The part of a stored operation a question names.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Sent {
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    capture_id: Option<String>,
}

/// The question in the reconcile input.
#[derive(Serialize)]
struct Questioned {
    effect: Value,
}

/// A job whose worker stopped while it was at the provider: the operation may have taken place.
pub(crate) async fn left_running(mut tx: Tx<'_>, job: &Due) -> Result<bool> {
    let left = "The worker stopped before the provider answered";
    jobs::unclear(&mut tx, &job.id, left, (false, 0)).await?;
    tx.commit().await?;
    Ok(true)
}

/// Asks the provider about one unclear job. `tx` holds the locks of the attempt and the job.
pub(crate) async fn ask(
    (host, gateway): (&dyn Host, &dyn Gateway),
    a: &State,
    mut tx: Tx<'_>,
    job: Due,
) -> Result<bool> {
    let sent: Sent = view(&job.request);
    let checks = job.checks + 1;
    let asked = Asked {
        operation: &job.operation,
        key: &job.id,
        amount_minor: sent.amount_minor,
        capture_id: sent.capture_id.as_deref(),
        age_secs: job.age_secs,
    };
    jobs::lease_question(&mut tx, &job.id, checks).await?;
    let p = attempts::get_claimed(&mut *tx, &job.attempt_id).await?;
    if let Some(found) = known(&p, &asked) {
        decide(&mut tx, (&p, &job, &asked), found, None).await?;
        tx.commit().await?;
        return Ok(true);
    }
    tx.commit().await?;

    let mut input = job.request.clone();
    let effect = asked.question();
    merge(&mut input, Questioned { effect })?;
    // The question has a key of its own, so a provider that remembers keys never mistakes it for the operation.
    let key = hash(&format!("{}:question:{checks}", job.id));
    let answer = gateway.dispatch(&p, "reconcile", &key, &input).await;

    let mut tx = a.db.begin().await?;
    let current = attempts::lock_claimed(&mut *tx, &job.attempt_id).await?;
    let fence = jobs::lock_fence(&mut tx, &job.id).await?;
    if fence.state != "uncertain" || fence.checks != checks {
        return Ok(false);
    }
    let (finding, answer) = match answer {
        Ok(answer) => {
            let admitted =
                record((host, gateway), &mut tx, &current, (&job, &asked), &answer).await?;
            if jobs::lock_fence(&mut tx, &job.id).await?.state == "succeeded" {
                tx.commit().await?;
                return Ok(true);
            }
            let after = attempts::lock_claimed(&mut *tx, &job.attempt_id).await?;
            let finding = if admitted {
                read(&after, &asked, &answer)
            } else {
                Finding::Open
            };
            (finding, Some(answer))
        }
        Err(_) => (Finding::Open, None),
    };
    decide(&mut tx, (&current, &job, &asked), finding, answer.as_ref()).await?;
    tx.commit().await?;
    Ok(true)
}

/// Lets the ledger admit the provider's answer. A receipt it rejects changes nothing and proves nothing.
async fn record(
    ports: (&dyn Host, &dyn Gateway),
    tx: &mut Tx<'_>,
    p: &Attempt,
    (job, asked): (&Due, &Asked<'_>),
    answer: &Value,
) -> Result<bool> {
    if p.provider_order.is_none() && unknown_to_provider(asked, answer) {
        return Ok(true);
    }
    // Only the operation that created a charge may learn that it was declined.
    let op = if job.operation == "create" {
        "create"
    } else {
        "reconcile"
    };
    jobs::begin_receipt(tx).await?;
    if admit(ports, tx, p, (op, &job.request), answer)
        .await
        .is_err()
    {
        jobs::discard_receipt(tx).await?;
        return Ok(false);
    }
    Ok(true)
}

async fn decide(
    tx: &mut Tx<'_>,
    (p, job, asked): (&Attempt, &Due, &Asked<'_>),
    finding: Finding,
    answer: Option<&Value>,
) -> Result<()> {
    let counts = (job.checks + 1, job.attempts);
    match next(finding, asked, counts, job.refused) {
        FollowUp::Succeeded => {
            let known = json!({});
            jobs::succeeded(tx, &job.id, answer.unwrap_or(&known)).await
        }
        FollowUp::Failed => {
            let reason = job
                .error
                .as_deref()
                .filter(|_| job.refused)
                .unwrap_or("The provider did not carry out the operation");
            jobs::not_executed(tx, &job.id, reason, None).await
        }
        FollowUp::SendAgain => jobs::send_again(tx, &job.id).await,
        FollowUp::Ask(wait) => jobs::ask_again(tx, &job.id, wait).await,
        FollowUp::Person => {
            jobs::hand_over(tx, &job.id).await?;
            let event = ClarificationRequired {
                order_id: &p.order,
                attempt_id: &p.id,
                job_id: &job.id,
                operation: &job.operation,
                amount_minor: asked.amount_minor.unwrap_or(p.amount),
                currency: &p.currency,
                currency_scale: p.currency_scale,
                provider: &p.provider,
                environment: &p.environment,
            };
            events::emit(&mut **tx, &p.tenant, &event).await
        }
    }
}

fn shown(entry: &Unclear) -> Value {
    json!({
        "id": entry.id, "paymentId": entry.attempt_id, "orderId": entry.order_id, "provider": entry.provider,
        "environment": entry.environment, "operation": entry.operation, "amountMinor": entry.amount_minor,
        "currency": entry.currency, "currencyScale": entry.currency_scale, "since": entry.since,
        "checks": entry.checks, "nextCheckAt": entry.next_check_at, "reviewSince": entry.review_since,
        "canDecide": can_decide(entry),
    })
}

/// A person can say that nothing happened once a request that is still on its way would have arrived.
fn can_decide(entry: &Unclear) -> bool {
    entry.age_secs >= ON_ITS_WAY_SECS
}

/// The payment operations of the shop nobody knows the result of; the ones that wait for a person come first.
pub async fn list(a: &State, h: &RequestContext) -> Result<Value> {
    let tenant = merchant(h)?;
    permit(h, "payments.read")?;
    let rows = jobs::unclear_of(&a.db, &tenant, None).await?;
    let waiting = rows.iter().filter(|r| r.review_since.is_some()).count();
    Ok(
        json!({"operations": rows.iter().map(shown).collect::<Vec<_>>(), "waiting": waiting, "limit": 100}),
    )
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Decision {
    #[serde(deserialize_with = "lenient")]
    decision: Option<String>,
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
}

/// Who found out that an operation did not take place.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Clarified<'a> {
    not_executed_by: &'a str,
}

/// A person settles an unclear operation: `ask` puts the question to the provider now, `not_executed` records that the
/// provider's own records do not have it. That it took place is only ever confirmed by the provider's receipt.
pub async fn clarify(a: &State, h: &RequestContext, id: &str, v: &Value) -> Result<Value> {
    let tenant = merchant(h)?;
    permit(h, "payments.manage")?;
    let decision: Decision = view(v);
    if decision.approve != Some(true) {
        return Err(bad("approve=true required"));
    }
    let mut tx = a.db.begin().await?;
    let found = |rows: Vec<Unclear>| {
        rows.into_iter().next().ok_or(Error(
            StatusCode::NOT_FOUND,
            "No unclear payment operation with this ID".into(),
        ))
    };
    // The attempt is locked before its job, as the worker does it.
    let seen = found(jobs::unclear_of(&mut *tx, &tenant, Some(id)).await?)?;
    attempts::lock(&mut *tx, &tenant, &seen.attempt_id).await?;
    jobs::lock_fence(&mut tx, id).await?;
    let entry = found(jobs::unclear_of(&mut *tx, &tenant, Some(id)).await?)?;
    match decision.decision.as_deref() {
        Some("ask") => jobs::ask_now(&mut tx, &tenant, id).await?,
        Some("not_executed") if can_decide(&entry) => {
            let by = header(h, "x-rac-user").unwrap_or("merchant");
            let response = json!(Clarified {
                not_executed_by: by
            });
            let reason = "The shop found that the provider did not carry out the operation";
            jobs::not_executed(&mut tx, id, reason, Some(&response)).await?;
        }
        Some("not_executed") => {
            return Err(conflict(
                "The operation can still arrive at the provider; decide in a minute",
            ));
        }
        _ => return Err(bad("decision must be ask or not_executed")),
    }
    tx.commit().await?;
    Ok(json!({"id": id, "decision": decision.decision}))
}
