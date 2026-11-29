//! Agent payment admission inside the checkout transaction: the merchant's agent policy (limits, mandate, blocked categories, operations-graph approval), the delegated credential's own constraints, single use, and the evidence bound to the payment attempt. Protocol adapters only present the purchase; this owner decides.
use crate::domain::agent_policy::{self, Policy, Purchase, Verdict};
use crate::domain::attempt::context_of;
use crate::domain::delegated::{self, Charge, Outcome, Presented};
use crate::store::agent_payments as store;
use crate::types::agent_payments::{NewAgentPayment, PolicyRow};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::agent_purchase::AgentPurchase;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, StatusCode, uid};
use veyndo_shop::types::cart::StoredCart;

/// The policy row as the domain reads it.
pub fn policy_of(r: PolicyRow) -> Policy {
    Policy {
        agent: r.agent,
        allowed: r.allowed,
        max_order_minor: r.max_order_minor,
        max_day_minor: r.max_day_minor,
        mandate_required: r.mandate_required,
        approval_threshold_minor: r.approval_threshold_minor,
        blocked_categories: serde_json::from_value(r.blocked_categories).unwrap_or_default(),
        revision: r.revision,
    }
}

/// A refusal an agent can act on: a stable code first, then a sentence.
fn refuse(status: StatusCode, code: &str, text: &str) -> Error {
    Error(status, format!("{code}: {text}"))
}

fn policy_refusal(code: &str) -> Error {
    let text = match code {
        "agent_not_allowed" => "this shop does not accept purchases from this agent",
        "agent_category_blocked" => "the cart contains a product category agents may not buy here",
        "agent_order_limit_exceeded" => {
            "the order total exceeds this shop's per-order limit for agents"
        }
        "agent_daily_limit_exceeded" => {
            "the order would exceed this shop's daily limit for this agent"
        }
        _ => "autonomous agent purchases in this shop require a signed AP2 mandate",
    };
    refuse(StatusCode::FORBIDDEN, code, text)
}

/// The shop's verdict on an agent purchase of `minor` in `currency`, inside the caller's transaction.
async fn verdict(
    tx: &mut PgConnection,
    c: &StoredCart,
    p: &AgentPurchase,
    (minor, currency): (i64, &str),
    categories: &[String],
) -> Result<(Verdict, Option<String>)> {
    let rows: Vec<Policy> = store::policies(&mut *tx, &c.tenant)
        .await?
        .into_iter()
        .map(policy_of)
        .collect();
    let agent = p.agent_key();
    let policy = agent_policy::effective(&rows, agent);
    let spent = store::lock_spent_today(tx, &c.tenant, agent, currency).await?;
    let approval = store::open_approval(tx, &c.tenant, (&c.id, c.revision), agent, minor).await?;
    let approved = approval.as_ref().is_some_and(|(_, s)| s == "approved");
    let v = agent_policy::decide(
        &policy,
        &Purchase {
            amount_minor: minor,
            spent_today_minor: spent,
            categories,
            autonomous: p.autonomous(),
            mandate: p.mandates.is_some(),
            operation_requires_approval: p.operation_requires_approval,
            approved,
        },
    );
    Ok((v, approval.filter(|_| approved).map(|(id, _)| id)))
}

/// Before checkout: a purchase above the approval threshold records one merchant approval request and is refused until a person approves it.
pub async fn preflight(
    tx: &mut PgConnection,
    h: &RequestContext,
    c: &StoredCart,
    (minor, currency): (i64, &str),
    categories: &[String],
) -> Result<Option<Error>> {
    let Some(p) = &h.agent_purchase else {
        return Ok(None);
    };
    match verdict(tx, c, p, (minor, currency), categories).await?.0 {
        Verdict::Admit => Ok(None),
        Verdict::Refuse(code) => Ok(Some(policy_refusal(code))),
        Verdict::Approval => {
            let id = store::request_approval(
                tx,
                &c.tenant,
                &uid(),
                (&c.id, c.revision),
                (p.agent_key(), minor, currency),
                "approval_threshold",
            )
            .await?;
            Ok(Some(refuse(
                StatusCode::CONFLICT,
                "agent_approval_required",
                &format!(
                    "the merchant must approve this purchase first (approval {id}); retry the same cart afterwards"
                ),
            )))
        }
    }
}

/// The order's provider payment attempt.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AgentOrder {
    id: Value,
    #[serde(deserialize_with = "lenient")]
    payment: AgentOrderPayment,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AgentOrderPayment {
    attempt_id: Value,
}

/// The authoritative admission in the checkout transaction: policy, credential constraints, single use and evidence on the attempt.
pub async fn admit(
    tx: &mut PgConnection,
    h: &RequestContext,
    c: &StoredCart,
    order: &Value,
    (minor, currency): (i64, &str),
    categories: &[String],
) -> Result<()> {
    let Some(p) = &h.agent_purchase else {
        return Ok(());
    };
    let (v, approval) = verdict(tx, c, p, (minor, currency), categories).await?;
    match v {
        Verdict::Admit => {}
        Verdict::Refuse(code) => return Err(policy_refusal(code)),
        Verdict::Approval => {
            return Err(refuse(
                StatusCode::CONFLICT,
                "agent_approval_required",
                "the merchant must approve this purchase first",
            ));
        }
    }
    let o: AgentOrder = view(order);
    let order_id = o.id.as_str().unwrap_or_default();
    let attempt = o.payment.attempt_id.as_str();
    let mut credential = None;
    let mut presented = None;
    let id = uid();
    if let Some(cred) = &p.credential {
        let attempt = attempt.ok_or(refuse(
            StatusCode::PAYMENT_REQUIRED,
            "credential_unsupported",
            "the selected payment method cannot charge an agent credential",
        ))?;
        let context = crate::store::attempts::get(&mut *tx, &c.tenant, attempt)
            .await?
            .context;
        let account = context_of(&context).account_ref;
        delegated::admit(
            cred,
            &Charge {
                tenant: &c.tenant,
                account_ref: account.as_str(),
                cart_id: &c.id,
                amount_minor: minor,
                currency,
                now: chrono::Utc::now().timestamp(),
            },
        )
        .map_err(|code| {
            refuse(
                StatusCode::PAYMENT_REQUIRED,
                code,
                "the delegated payment credential does not cover this purchase",
            )
        })?;
        if !context_of(&context).accepts_credential(&cred.kind) {
            return Err(refuse(
                StatusCode::PAYMENT_REQUIRED,
                "credential_unsupported",
                "the selected payment method cannot charge this kind of agent credential",
            ));
        }
        let mandates = p.mandates.as_ref().map(|m| json!(m));
        let evidence = Presented::of(
            &id,
            cred,
            &context_of(&context).account_ref,
            p.agent.as_ref(),
            mandates,
        );
        credential = Some((
            cred.kind.as_str(),
            cred.scheme.as_str(),
            evidence.token_digest.clone(),
            json!(cred.constraints),
        ));
        presented = Some(evidence);
    }
    let mut public = p.mandates.clone();
    if let Some(m) = public.as_mut() {
        // The payment mandate is forwarded to the provider; the evidence keeps its digest.
        m.payment_mandate = m.payment_mandate.as_deref().map(delegated::digest);
    }
    let digest = credential.as_ref().map(|c| c.2.clone());
    let inserted = store::insert(
        tx,
        &c.tenant,
        &NewAgentPayment {
            id: &id,
            cart_id: &c.id,
            order_id,
            attempt_id: attempt,
            agent: p.agent_key(),
            identity: p.agent.as_ref().map(|a| json!(a)),
            protocol: p.protocol,
            amount_minor: minor,
            currency,
            credential: credential
                .as_ref()
                .zip(digest.as_deref())
                .map(|(c, d)| (c.0, c.1, d, c.3.clone())),
            mandate_id: p.mandates.as_ref().map(|m| m.mandate_id.as_str()),
            mandates: public.map(|m| json!(m)),
            approval_id: approval.as_deref(),
        },
    )
    .await?;
    if inserted.is_none() {
        let replayed = match &p.mandates {
            Some(m) => store::mandate_used(tx, &c.tenant, &m.mandate_id).await?,
            None => false,
        };
        return Err(if replayed {
            refuse(
                StatusCode::CONFLICT,
                "mandate_replayed",
                "this checkout mandate was already used",
            )
        } else {
            refuse(
                StatusCode::PAYMENT_REQUIRED,
                "credential_already_used",
                "this delegated payment credential was already used",
            )
        });
    }
    if let Some(approval) = &approval {
        store::use_approval(tx, &c.tenant, approval).await?;
    }
    if let (Some(attempt), Some(presented)) = (attempt, presented) {
        store::bind_attempt(tx, &c.tenant, attempt, &json!(presented)).await?;
    }
    Ok(())
}

/// The presented credential of an attempt, if any.
pub fn presented(context: &Value) -> Option<Presented> {
    let raw = &context_of(context).delegated_credential;
    if raw.is_object() {
        serde_json::from_value(raw.clone()).ok()
    } else {
        None
    }
}

/// Checks a receipt's credential echo; on a confirmed outcome the token is erased from the attempt context and the evidence settled.
pub async fn observe(
    tx: &mut PgConnection,
    tenant: &str,
    attempt: &str,
    context: &mut Value,
    receipt: &Value,
    status: &str,
) -> Result<Outcome> {
    let p = presented(context);
    let outcome = delegated::check_echo(p.as_ref(), receipt, status)
        .map_err(|e| Error(StatusCode::BAD_REQUEST, e.into()))?;
    let (state, refusal, provider_ref) = match &outcome {
        Outcome::None => return Ok(outcome),
        Outcome::Consumed { provider_ref } => ("consumed", None, provider_ref.as_deref()),
        Outcome::Refused { code } => ("refused", Some(code.as_str()), None),
    };
    if let Some(slot) = context
        .get_mut("delegatedCredential")
        .and_then(Value::as_object_mut)
    {
        slot.remove("token");
    }
    store::erase_token(&mut *tx, tenant, attempt).await?;
    store::settle_credential(tx, tenant, attempt, state, refusal, provider_ref).await?;
    Ok(outcome)
}

/// The provider-facing credential of an operation: only `create` and `authorize` carry it, and only while the token is held.
pub fn for_operation(context: &Value, op: &str) -> Option<Value> {
    if !["create", "authorize"].contains(&op) {
        return None;
    }
    presented(context)
        .filter(|p| p.token.is_some())
        .map(|p| json!(p))
}
