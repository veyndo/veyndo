//! The provider-neutral risk layer on the payment ledger: a signals snapshot at checkout, the gate that holds a capture or authorization until a decision, the decision from risk provider apps, payment provider receipt signals and the merchant's Rule Builder rules, the merchant review, the money action of a decline through the existing payment jobs, the fulfillment hold in the order document, `risk.*` events, and the chargeback loop back to providers and velocity.
use crate::domain::attempt::Attempt;
use crate::domain::risk::{
    self, AgentSignals, Decision, Expect, Guarantee, Outcome, Policy, Signals, Velocity, Verdict,
};
use crate::domain::settlements;
use crate::ports::{Gateway, Host};
use crate::store::jobs::enqueue_tx;
use crate::store::order_ledger::{order_document, project_risk};
use crate::store::risk::{self as store, Decided, NewAssessment};
use crate::store::{attempts, commands};
use crate::types::events::RiskChanged;
use crate::types::risk::AssessmentRow;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash, uid};
use veyndo_identity::{merchant, permit};
use veyndo_orders::domain::order_patches::strip_cart_token;
use veyndo_shop::types::cart::{StoredCart, selection};

/// The risk operations of an attempt; each is a durable payment job.
pub const OPERATIONS: [&str; 3] = ["risk_assess", "risk_feedback", "risk_claim"];

/// The storefront header that carries an opaque device or session reference (for example a fraud provider's beacon ID).
pub const DEVICE_HEADER: &str = "x-risk-session";

type Tx<'t> = sqlx::Transaction<'t, sqlx::Postgres>;

/// The shop's policy; a shop without one has risk switched off.
pub async fn policy<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
) -> Result<(Policy, i64)> {
    Ok(match store::policy(db, tenant).await? {
        Some(row) => (
            serde_json::from_value(row.data).map_err(|_| bad("Stored risk policy is invalid"))?,
            row.revision,
        ),
        None => (Policy::default(), 0),
    })
}

/// The order fields the snapshot reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PlacedOrder {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payment: PlacedPayment,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlacedPayment {
    #[serde(deserialize_with = "lenient")]
    attempt_id: Option<String>,
}

/// A bounded opaque device reference from the storefront; anything else is ignored.
fn device(v: Option<&str>) -> Option<String> {
    v.filter(|s| {
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
    })
    .map(str::to_owned)
}

/// The agent side of the purchase, as the protocol adapter presented it on the request.
fn agent_signals(h: &RequestContext) -> (AgentSignals, Option<String>) {
    let Some(p) = h.agent_purchase.as_ref() else {
        return (AgentSignals::default(), None);
    };
    let identity = p.agent.as_ref();
    (
        AgentSignals {
            present: true,
            verified: identity.is_some_and(|a| a.verified),
            agent_id: identity.filter(|a| a.verified).map(|a| a.agent_id.clone()),
            scheme: identity.map(|a| a.scheme.clone()),
            protocol: Some(p.protocol.to_string()),
            mandate: p.mandates.is_some(),
            credential: p.credential.is_some(),
            credential_kind: p.credential.as_ref().map(|c| c.kind.clone()),
            // The shopper connected this agent to their account; the gate checked that the cart is theirs.
            linked: p.link.is_some(),
        },
        Some(p.agent_key().to_owned()),
    )
}

/// Records the pending risk assessment of a new external payment inside the checkout transaction and marks the order as held until a decision. A shop without an enabled policy is unchanged.
pub async fn open(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    c: &StoredCart,
    order: &mut Value,
) -> Result<()> {
    let (p, _) = policy(&mut **tx, &c.tenant).await?;
    if !p.enabled {
        return Ok(());
    }
    let placed: PlacedOrder = view(order);
    let (Some(order_id), Some(attempt_id)) = (placed.id, placed.payment.attempt_id) else {
        return Ok(());
    };
    let attempt = attempts::get(&mut **tx, &c.tenant, &attempt_id).await?;
    let s = selection(&c.data);
    let billing = s
        .billing_address
        .as_ref()
        .map(|a| a.country.clone())
        .or_else(|| Some(s.country.clone()));
    let shipping = s
        .address
        .as_ref()
        .map(|a| a.country.clone())
        .or_else(|| Some(s.country.clone()));
    let different = match (&s.billing_address, &s.address) {
        (Some(b), Some(d)) => {
            (
                b.street.as_str(),
                b.postal_code.as_str(),
                b.country.as_str(),
            ) != (
                d.street.as_str(),
                d.postal_code.as_str(),
                d.country.as_str(),
            )
        }
        _ => false,
    };
    let customer = c.data.customer_id.clone();
    let age = match customer.as_deref() {
        Some(id) => store::account_age_days(tx, &c.tenant, id).await?,
        None => None,
    };
    let (agent, agent_key) = agent_signals(h);
    let signals = Signals {
        logged_in: customer.is_some(),
        account_age_days: age,
        billing_country: billing,
        shipping_country: shipping,
        different_addresses: different,
        device_session: device(header(h, DEVICE_HEADER)),
        agent,
    };
    let email = s
        .customer_email
        .as_deref()
        .or(c.data.email.as_deref())
        .map(|e| e.trim().to_ascii_lowercase());
    // Velocity keys are a verified ID or a digest, never raw contact data.
    let customer_key = customer
        .map(|id| format!("customer:{id}"))
        .or_else(|| email.map(|e| format!("email:{}", hash(&e))));
    let id = uid();
    store::insert(
        tx,
        &c.tenant,
        &NewAssessment {
            id: &id,
            attempt_id: &attempt_id,
            order_id: &order_id,
            signals: &json!(signals),
            amount_minor: attempt.amount,
            currency: &attempt.currency,
            currency_scale: attempt.currency_scale,
            agent_key: agent_key.as_deref(),
            customer_key: customer_key.as_deref(),
        },
    )
    .await?;
    if let Some(payment) = order.get_mut("payment").and_then(Value::as_object_mut) {
        payment.insert("risk".into(), projection(&id, "pending", None, None, None));
    }
    Ok(())
}

/// The risk state the order document carries; `hold` stops fulfillment.
fn projection(
    id: &str,
    status: &str,
    decision: Option<&str>,
    score: Option<i16>,
    guarantee: Option<&Value>,
) -> Value {
    json!({"assessmentId":id,"status":status,"decision":decision,"score":score,"hold":risk::holds(status, decision),"guaranteed":guarantee.is_some()})
}

/// Stores a payment provider's receipt signals (for example Stripe Radar) on the pending assessment of the attempt.
pub async fn observe(tx: &mut Tx<'_>, p: &Attempt, receipt: &Value) -> Result<()> {
    // Malformed signals never block the ledger; they count as a failed source instead.
    let (verdict, fingerprint) = match risk::receipt_signals(&p.provider, receipt) {
        Ok(None) => return Ok(()),
        Ok(Some(found)) => found,
        Err(e) => (risk::failed(&format!("payment:{}", p.provider), &e.1), None),
    };
    let Some(a) = store::lock_of_attempt(tx, &p.tenant, &p.id).await? else {
        return Ok(());
    };
    if a.status != "pending" {
        return Ok(());
    }
    let mut sources: Vec<Verdict> = serde_json::from_value(a.sources).unwrap_or_default();
    sources.retain(|v| v.source != verdict.source);
    sources.push(verdict);
    // The fingerprint is the provider's; the key binds it to the provider so two PSPs never collide.
    let instrument =
        fingerprint.map(|f| format!("instrument:{}", hash(&format!("{}:{f}", p.provider))));
    store::observe(tx, &p.tenant, &a.id, &json!(sources), instrument.as_deref()).await
}

/// Before Core captures or authorizes: `true` lets the caller queue the operation now; otherwise the assessment holds it until a decision (queuing the assessment when none ran yet). A captured payment without a decision is assessed afterwards.
pub async fn gate(
    tx: &mut Tx<'_>,
    p: &Attempt,
    state: &str,
    operation: Option<&str>,
) -> Result<bool> {
    let Some(a) = store::lock_of_attempt(tx, &p.tenant, &p.id).await? else {
        return Ok(true);
    };
    if a.status == "decided" {
        if a.decision.as_deref() == Some("approve") {
            return Ok(true);
        }
        if let Some(op) = operation {
            store::hold_operation(tx, &p.tenant, &a.id, op).await?;
        }
        return Ok(false);
    }
    if let Some(op) = operation {
        store::hold_operation(tx, &p.tenant, &a.id, op).await?;
    } else if !["captured", "partially_captured", "authorized"].contains(&state) {
        return Ok(true);
    }
    enqueue_tx(
        tx,
        &p.tenant,
        &p.id,
        "risk_assess",
        &format!("risk:{}:assess", a.id),
        &json!({"assessmentId":a.id}),
    )
    .await?;
    Ok(false)
}

/// The JSON fields of a risk job.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct JobInput {
    #[serde(deserialize_with = "lenient")]
    app: Option<String>,
    #[serde(deserialize_with = "lenient")]
    outcome: Option<String>,
    dispute: Value,
}

/// The service environment of a risk app: the payment's own when configured, else the app's default.
fn environment(app: &str, version: &str, payment_environment: &str) -> Result<String> {
    if crate::store::provider_registry::config(app, version, payment_environment).is_ok() {
        return Ok(payment_environment.into());
    }
    let services = &veyndo_core::process_config::get().payment_services;
    let default = services[app][version]["defaultEnvironment"]
        .as_str()
        .ok_or(bad("Risk provider service is not configured"))?;
    crate::store::provider_registry::config(app, version, default)?;
    Ok(default.into())
}

/// An installed, active risk provider app: a private payment service (runtime `service`, category `payment`, `payments.provider`); a payment provider app may answer risk calls too.
async fn risk_app<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
    app: &str,
) -> Result<String> {
    let row = store::installed_app(db, tenant, app)
        .await?
        .ok_or(conflict("Risk provider app is not installed or inactive"))?;
    let m: veyndo_app_model::manifest::Manifest =
        serde_json::from_value(row.manifest).map_err(|_| bad("Invalid risk provider manifest"))?;
    if m.runtime != "service"
        || m.category.as_deref() != Some("payment")
        || !m.permissions.iter().any(|p| p == "payments.provider")
    {
        return Err(bad(
            "A risk provider is a payment service app with payments.provider",
        ));
    }
    Ok(row.version)
}

/// One provider call body: identity, the assessment, the payment, the snapshot and the order without its cart token.
fn body(
    (app, version, env): (&str, &str, &str),
    p: &Attempt,
    a: &AssessmentRow,
    (operation, key): (&str, &str),
    (extra, order): (Value, &Value),
) -> Value {
    json!({"apiVersion":"1","provider":app,"adapterVersion":version,"tenant":p.tenant,"environment":env,"operation":operation,"requestKey":key,
        "assessmentId":a.id,"attemptId":p.id,"orderId":p.order,"amountMinor":a.amount_minor,"currency":a.currency,"currencyScale":a.currency_scale,
        "payment":{"provider":p.provider,"method":p.ctx().method,"intent":p.ctx().intent,"state":p.state,"environment":p.environment},
        "signals":a.signals,"input":extra,"order":order})
}

/// Calls the risk providers of a risk job; an assessment collects every provider's answer or failure, never failing itself.
pub async fn remote(
    gateway: &dyn Gateway,
    a: &State,
    p: &Attempt,
    op: &str,
    key: &str,
    input: &Value,
) -> Result<Value> {
    let assessment = store::of_attempt(&a.db, &p.tenant, &p.id)
        .await?
        .ok_or(bad("Risk assessment missing"))?;
    if op == "risk_assess" {
        let (policy, _) = policy(&a.db, &p.tenant).await?;
        let mut order = order_document(&a.db, &p.tenant, &p.order).await?;
        strip_cart_token(&mut order)?;
        let mut results = vec![];
        for app in policy.providers.iter().filter(|_| policy.enabled) {
            let source = format!("app:{app}");
            let answer = async {
                let version = risk_app(&a.db, &p.tenant, app).await?;
                let env = environment(app, &version, &p.environment)?;
                let b = body(
                    (app, &version, &env),
                    p,
                    &assessment,
                    ("assess", &format!("{key}:{app}")),
                    (json!({}), &order),
                );
                gateway
                    .call(&p.tenant, app, &version, &env, "risk/assess", &b)
                    .await
            }
            .await;
            results.push(match answer {
                Ok(v) => json!({"source":source,"app":app,"answer":v}),
                Err(e) => json!({"source":source,"app":app,"error":e.1}),
            });
        }
        return Ok(json!({"results":results}));
    }
    let args: JobInput = view(input);
    let app = args.app.as_deref().ok_or(bad("Risk app required"))?;
    let version = risk_app(&a.db, &p.tenant, app).await?;
    let env = environment(app, &version, &p.environment)?;
    let operation = if op == "risk_claim" {
        "claim"
    } else {
        "feedback"
    };
    let b = body(
        (app, &version, &env),
        p,
        &assessment,
        (operation, key),
        (
            json!({"outcome":args.outcome,"dispute":args.dispute,"reference":reference_of(&assessment, app),"guarantee":assessment.guarantee}),
            &Value::Null,
        ),
    );
    gateway
        .call(&p.tenant, app, &version, &env, "risk/assess", &b)
        .await
}

/// The provider's own case reference from its earlier verdict.
fn reference_of(a: &AssessmentRow, app: &str) -> Option<String> {
    let sources: Vec<Verdict> = serde_json::from_value(a.sources.clone()).unwrap_or_default();
    sources
        .into_iter()
        .find(|v| v.source == format!("app:{app}"))
        .and_then(|v| v.reference)
}

/// Admits the answer of a risk job inside the worker transaction.
pub async fn admit(
    host: &dyn Host,
    tx: &mut Tx<'_>,
    p: &Attempt,
    op: &str,
    input: &Value,
    v: &Value,
) -> Result<()> {
    let a = store::lock_of_attempt(tx, &p.tenant, &p.id)
        .await?
        .ok_or(bad("Risk assessment missing"))?;
    match op {
        "risk_assess" => decide(host, tx, p, a, v).await,
        _ => {
            let args: JobInput = view(input);
            let app = args.app.as_deref().unwrap_or("");
            echo(v, app, &p.tenant, &a.id)?;
            if op == "risk_claim" {
                let claim = claim_of(v, &a)?;
                store::feedback(
                    tx,
                    &p.tenant,
                    &a.id,
                    a.outcome.as_deref().unwrap_or("chargeback"),
                    Some(&claim),
                )
                .await?;
                event(
                    tx,
                    p,
                    &a,
                    "risk.claim_submitted",
                    (None, a.outcome.as_deref()),
                )
                .await?;
            }
            Ok(())
        }
    }
}

/// The identity every risk answer echoes, and a claim answer's claim.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    api_version: Value,
    provider: Value,
    tenant: Value,
    assessment_id: Value,
    #[serde(deserialize_with = "lenient")]
    claim: Claim,
}

/// A provider's guarantee claim.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Claim {
    id: Value,
    status: Value,
    amount_minor: Value,
}

/// A feedback or claim answer echoes the provider, tenant and assessment.
fn echo(v: &Value, app: &str, tenant: &str, assessment: &str) -> Result<()> {
    let a: Answer = view(v);
    if a.api_version != "1"
        || a.provider != app
        || a.tenant != tenant
        || a.assessment_id != assessment
    {
        return Err(bad("Risk answer identity mismatch"));
    }
    Ok(())
}

/// A provider's answer to a guarantee claim: its ID, state and the exact amount it covers.
fn claim_of(v: &Value, a: &AssessmentRow) -> Result<Value> {
    let c = view::<Answer>(v).claim;
    let status = c
        .status
        .as_str()
        .filter(|s| ["submitted", "approved", "denied"].contains(s))
        .ok_or(bad("Claim status must be submitted, approved or denied"))?;
    let amount = c
        .amount_minor
        .as_i64()
        .filter(|m| *m >= 0 && *m <= a.amount_minor)
        .ok_or(bad("Claim amount must be within the payment"))?;
    let id = risk::reference(&c.id)?.ok_or(bad("Claim ID required"))?;
    let source = a.guarantee.as_ref().map(|g| view::<Guarantee>(g).source);
    Ok(json!({"id":id,"status":status,"amountMinor":amount,"currency":a.currency,"source":source}))
}

/// What the assessment job collected: one row per consulted provider.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Collected {
    #[serde(deserialize_with = "lenient")]
    results: Vec<Collection>,
}

/// One provider's answer or the reason it has none.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Collection {
    #[serde(deserialize_with = "lenient")]
    app: String,
    answer: Option<Value>,
    #[serde(deserialize_with = "lenient")]
    error: Option<String>,
}

/// The automatic decision of a pending assessment from every source, the rules and the thresholds.
async fn decide(
    host: &dyn Host,
    tx: &mut Tx<'_>,
    p: &Attempt,
    a: AssessmentRow,
    v: &Value,
) -> Result<()> {
    if a.status == "decided" {
        return Ok(());
    }
    let (policy, _) = policy(&mut **tx, &p.tenant).await?;
    let mut verdicts: Vec<Verdict> = if policy.payment_signals {
        serde_json::from_value(a.sources.clone()).unwrap_or_default()
    } else {
        vec![]
    };
    verdicts.retain(|v| v.source.starts_with("payment:"));
    let expected: Vec<String> = policy
        .providers
        .iter()
        .filter(|_| policy.enabled)
        .cloned()
        .collect();
    let collected: Collected = view(v);
    for app in &expected {
        let source = format!("app:{app}");
        let row = collected.results.iter().find(|r| &r.app == app);
        verdicts.push(match row {
            Some(Collection {
                answer: Some(answer),
                ..
            }) => risk::verdict(
                &Expect {
                    provider: app,
                    tenant: &p.tenant,
                    assessment: &a.id,
                    amount_minor: a.amount_minor,
                    currency: &a.currency,
                },
                answer,
            )
            .unwrap_or_else(|e| risk::failed(&source, &e.1)),
            Some(r) => risk::failed(&source, r.error.as_deref().unwrap_or("unavailable")),
            None => risk::failed(&source, "not consulted"),
        });
    }
    let signals: Signals = serde_json::from_value(a.signals.clone()).unwrap_or_default();
    let (agent, instrument, customer, chargebacks) = store::velocity(
        tx,
        &p.tenant,
        &a.id,
        (
            a.agent_key.as_deref(),
            a.instrument_key.as_deref(),
            a.customer_key.as_deref(),
        ),
        i32::from(policy.velocity_hours),
    )
    .await?;
    let velocity = Velocity {
        agent,
        instrument,
        customer,
        chargebacks,
    };
    let facts = risk::facts(
        &signals,
        &velocity,
        (a.amount_minor, a.currency_scale),
        Some(risk::score(&verdicts)),
        risk::provider_decision(&verdicts),
    );
    for v in verdicts.iter().filter(|v| v.failed) {
        log_failed_source(&p.tenant, &v.source, v.error.as_deref().unwrap_or(""));
    }
    let mut outcome = risk::combine(&policy, &verdicts, &risk::hits(&policy, &facts));
    if !policy.enabled {
        outcome = Outcome {
            score: 0,
            decision: Decision::Approve,
            reasons: vec!["policy_disabled".into()],
            guarantee: None,
        };
    }
    let mut reasons = outcome.reasons.clone();
    let sources = json!(verdicts);
    let guarantee = outcome.guarantee.as_ref().map(|g| json!(g));
    let mut signals_with_velocity = a.signals.clone();
    if let Some(s) = signals_with_velocity.as_object_mut() {
        s.insert("velocity".into(), json!(velocity));
    }
    let action = act(tx, p, &a, outcome.decision, &mut reasons).await?;
    let review = (outcome.decision == Decision::Review).then_some("open");
    store::decide(
        tx,
        &p.tenant,
        &a.id,
        &Decided {
            status: "decided",
            decision: outcome.decision.as_str(),
            review,
            action,
            score: i16::from(outcome.score),
            reasons: &json!(reasons),
            sources: &sources,
            guarantee: guarantee.as_ref(),
            held_operation: a.held_operation.as_deref(),
            decided_by: None,
        },
    )
    .await?;
    store::record_signals(tx, &p.tenant, &a.id, &signals_with_velocity).await?;
    let decided = store::lock_of_attempt(tx, &p.tenant, &p.id)
        .await?
        .ok_or(bad("Risk assessment missing"))?;
    project(host, tx, &p.tenant, &decided).await?;
    event(tx, p, &decided, "risk.assessed", (Some(action), None)).await?;
    match outcome.decision {
        Decision::Review => {
            event(
                tx,
                p,
                &decided,
                "risk.review_required",
                (Some(action), None),
            )
            .await
        }
        Decision::Decline => event(tx, p, &decided, "risk.declined", (Some(action), None)).await,
        Decision::Approve => Ok(()),
    }
}

/// One bounded operator log line per failed risk source: shop, source and a sanitized reason, never payloads or customer data.
fn log_failed_source(tenant: &str, source: &str, error: &str) {
    let detail: String = error
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '@')
        .take(160)
        .collect();
    eprintln!("risk_source_failed tenant={tenant} source={source} detail=\"{detail}\"");
}

/// The fleet-wide risk health for operators (all shops).
pub async fn health(a: &State) -> Result<crate::types::risk::Health> {
    store::health(&a.db).await
}

/// What a decision does with the payment through the existing payment jobs: release the held capture, hold, or cancel, void or refund.
async fn act(
    tx: &mut Tx<'_>,
    p: &Attempt,
    a: &AssessmentRow,
    decision: Decision,
    reasons: &mut Vec<String>,
) -> Result<&'static str> {
    // The current ledger state; the job that queued this decision may predate a capture.
    let p = attempts::lock(&mut **tx, &p.tenant, &p.id)
        .await?
        .ok_or(bad("Payment missing"))?;
    match decision {
        Decision::Review => Ok("hold"),
        Decision::Approve => {
            if let Some(op) = a.held_operation.as_deref()
                && ["approved", "authorized"].contains(&p.state.as_str())
            {
                // The same key as the ledger's own queued capture: at most one job, whoever queues first.
                enqueue_tx(
                    tx,
                    &p.tenant,
                    &p.id,
                    op,
                    &format!("approved:{}", p.id),
                    &json!({}),
                )
                .await?;
            }
            Ok("proceed")
        }
        Decision::Decline => match risk::decline_action(&p.state) {
            Some("cancel") => {
                enqueue_tx(
                    tx,
                    &p.tenant,
                    &p.id,
                    "cancel",
                    &format!("risk:{}:cancel", a.id),
                    &json!({}),
                )
                .await?;
                Ok("cancel")
            }
            Some("void") if p.ctx().can("void") => {
                enqueue_tx(
                    tx,
                    &p.tenant,
                    &p.id,
                    "void",
                    &format!("risk:{}:void", a.id),
                    &json!({}),
                )
                .await?;
                Ok("void")
            }
            Some("refund") if p.ctx().can("refund") => {
                let reserved = commands::refund_reserved(tx, &p.tenant, &p.id).await?;
                let amount = settlements::captured(&p)
                    .saturating_sub(p.refunded)
                    .saturating_sub(reserved);
                if amount <= 0 {
                    reasons.push("nothing_to_refund".into());
                    return Ok("none");
                }
                let input = json!({"amountMinor":amount});
                // The same serial admission (and proved bound) as a merchant refund.
                if commands::admit_refund(tx, &p, amount, &input)
                    .await
                    .is_err()
                {
                    reasons.push("refund_needs_merchant".into());
                    return Ok("none");
                }
                enqueue_tx(
                    tx,
                    &p.tenant,
                    &p.id,
                    "refund",
                    &format!("risk:{}:refund", a.id),
                    &input,
                )
                .await?;
                Ok("refund")
            }
            _ => {
                reasons.push("no_payment_action".into());
                Ok("none")
            }
        },
    }
}

/// Projects the assessment into the order document so fulfillment sees the hold.
async fn project(host: &dyn Host, tx: &mut Tx<'_>, tenant: &str, a: &AssessmentRow) -> Result<()> {
    let risk = projection(
        &a.id,
        &a.status,
        a.decision.as_deref(),
        a.score,
        a.guarantee.as_ref(),
    );
    project_risk(host, tx, tenant, &a.order_id, &risk).await
}

/// Emits one `risk.*` event in the transaction that stored the change.
async fn event(
    tx: &mut Tx<'_>,
    p: &Attempt,
    a: &AssessmentRow,
    kind: &str,
    (action, outcome): (Option<&str>, Option<&str>),
) -> Result<()> {
    let e = RiskChanged {
        assessment_id: &a.id,
        attempt_id: &p.id,
        order_id: &p.order,
        decision: a.decision.as_deref(),
        review: a.review.as_deref(),
        action: action.or(a.action.as_deref()),
        score: a.score,
        reasons: a.reasons.clone(),
        guaranteed: a.guarantee.is_some(),
        outcome: outcome.or(a.outcome.as_deref()),
        amount_minor: a.amount_minor,
        currency: &a.currency,
        currency_scale: a.currency_scale,
    };
    veyndo_core::events::emit_as(&mut **tx, &p.tenant, kind, &e).await
}

/// Teaches the risk history what a dispute showed: the outcome on the assessment, feedback jobs to every provider that judged the order, and a guarantee claim when a guaranteed order is charged back.
pub async fn dispute(
    tx: &mut Tx<'_>,
    p: &Attempt,
    (dispute_id, status, reason, amount): (&str, &str, &str, i64),
) -> Result<()> {
    let Some(a) = store::lock_of_attempt(tx, &p.tenant, &p.id).await? else {
        return Ok(());
    };
    let outcome = match status {
        "warning_needs_response" | "warning_under_review" | "warning_closed" => "fraud_warning",
        "won" => "chargeback_won",
        "lost" => "chargeback_lost",
        _ => "chargeback",
    };
    if a.outcome.as_deref() == Some(outcome) {
        return Ok(());
    }
    let sources: Vec<Verdict> = serde_json::from_value(a.sources.clone()).unwrap_or_default();
    let guarantee: Option<Guarantee> = a
        .guarantee
        .clone()
        .and_then(|g| serde_json::from_value(g).ok());
    let claimable = outcome == "chargeback"
        && guarantee.is_some()
        && a.claim.is_none()
        && ["fraudulent", "unrecognized"].contains(&reason);
    let claim = claimable
        .then(|| json!({"status":"queued","source":guarantee.as_ref().map(|g| g.source.clone())}));
    store::feedback(tx, &p.tenant, &a.id, outcome, claim.as_ref()).await?;
    let dispute = json!({"id":dispute_id,"status":status,"reason":reason,"amountMinor":amount,"currency":p.currency,"currencyScale":p.currency_scale});
    for app in sources.iter().filter_map(|v| v.source.strip_prefix("app:")) {
        enqueue_tx(
            tx,
            &p.tenant,
            &p.id,
            "risk_feedback",
            &format!("risk:{}:feedback:{outcome}:{app}", a.id),
            &json!({"app":app,"outcome":outcome,"dispute":dispute}),
        )
        .await?;
    }
    if let Some(app) = claimable
        .then(|| {
            guarantee
                .as_ref()
                .and_then(|g| g.source.strip_prefix("app:"))
        })
        .flatten()
    {
        enqueue_tx(
            tx,
            &p.tenant,
            &p.id,
            "risk_claim",
            &format!("risk:{}:claim", a.id),
            &json!({"app":app,"outcome":outcome,"dispute":dispute}),
        )
        .await?;
    }
    let updated = store::lock_of_attempt(tx, &p.tenant, &p.id)
        .await?
        .ok_or(bad("Risk assessment missing"))?;
    event(tx, p, &updated, "risk.chargeback", (None, Some(outcome))).await
}

/// Refuses a merchant capture or authorization while risk holds the payment.
pub async fn admit_capture(tx: &mut Tx<'_>, p: &Attempt) -> Result<()> {
    if let Some(a) = store::lock_of_attempt(tx, &p.tenant, &p.id).await?
        && risk::holds(&a.status, a.decision.as_deref())
    {
        return Err(conflict(
            "Risk review holds this payment; decide the review first",
        ));
    }
    Ok(())
}

/// The merchant projection of one assessment.
fn merchant_view(a: &AssessmentRow) -> Value {
    let mut v = json!(a);
    if let Some(o) = v.as_object_mut() {
        o.insert(
            "hold".into(),
            json!(risk::holds(&a.status, a.decision.as_deref())),
        );
        o.insert(
            "canReview".into(),
            json!(a.review.as_deref() == Some("open") || a.status == "pending"),
        );
    }
    v
}

/// The shop's assessments (open reviews first) with their counts.
pub async fn list(a: &State, h: &RequestContext, filter: Option<&str>) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    if filter.is_some_and(|f| {
        ![
            "open",
            "approve",
            "review",
            "decline",
            "chargeback",
            "chargeback_lost",
            "chargeback_won",
            "fraud_warning",
        ]
        .contains(&f)
    }) {
        return Err(bad("Unknown risk filter"));
    }
    let rows = store::list(a, &t, filter).await?;
    let open = rows
        .iter()
        .filter(|r| r.review.as_deref() == Some("open"))
        .count();
    Ok(
        json!({"assessments":rows.iter().map(merchant_view).collect::<Vec<_>>(),"open":open,"limit":200}),
    )
}

/// One assessment of the shop.
pub async fn read(a: &State, h: &RequestContext, id: &str) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let row = store::get(a, &t, id).await?.ok_or(Error(
        StatusCode::NOT_FOUND,
        "Risk assessment not found".into(),
    ))?;
    Ok(merchant_view(&row))
}

/// The shop's risk policy with the condition and signal vocabulary its rule editor offers.
pub async fn settings(a: &State, h: &RequestContext) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let (p, revision) = policy(&a.db, &t).await?;
    Ok(
        json!({"policy":p,"revision":revision,"conditions":risk::CONDITIONS,"signals":risk::SIGNALS.iter().map(|(n,k)| json!({"name":n,"type":k})).collect::<Vec<_>>()}),
    )
}

/// The JSON fields of a policy save.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SaveInput {
    revision: i64,
    policy: Value,
}

/// Saves the policy under optimistic concurrency; every listed provider must be an installed risk app.
pub async fn save_settings(a: &State, h: &RequestContext, input: &Value) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    let args: SaveInput =
        serde_json::from_value(input.clone()).map_err(|_| bad("revision and policy required"))?;
    let p: Policy = serde_json::from_value(args.policy)
        .map_err(|e| bad(format!("Invalid risk policy: {e}")))?;
    p.validate()?;
    let mut tx = a.db.begin().await?;
    for app in &p.providers {
        risk_app(&mut *tx, &t, app).await?;
    }
    let revision = store::save_policy(
        &mut tx,
        &t,
        args.revision,
        &json!(p),
        header(h, "x-rac-user"),
    )
    .await?;
    tx.commit().await?;
    Ok(json!({"policy":p,"revision":revision}))
}

/// The JSON fields of a review decision.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewInput {
    decision: String,
    revision: i64,
}

/// The merchant decides an open review: approve releases the held capture and fulfillment, decline cancels, voids or refunds.
pub async fn review(
    a: &State,
    host: &dyn Host,
    h: &RequestContext,
    id: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    let args: ReviewInput =
        serde_json::from_value(input.clone()).map_err(|_| bad("decision and revision required"))?;
    let decision = match args.decision.as_str() {
        "approve" => Decision::Approve,
        "decline" => Decision::Decline,
        _ => return Err(bad("decision must be approve or decline")),
    };
    let found = store::get(a, &t, id).await?.ok_or(Error(
        StatusCode::NOT_FOUND,
        "Risk assessment not found".into(),
    ))?;
    let mut tx = a.db.begin().await?;
    // Attempt before assessment, the ledger's lock order.
    let p = attempts::lock(&mut *tx, &t, &found.attempt_id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Payment not found".into()))?;
    let current = store::lock_of_attempt(&mut tx, &t, &p.id)
        .await?
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Risk assessment not found".into(),
        ))?;
    // An open review, or an assessment that has not been decided yet (for example while a provider is down).
    if current.review.as_deref() != Some("open") && current.status != "pending" {
        return Err(conflict("Risk review is no longer open"));
    }
    if current.revision != args.revision {
        return Err(conflict(
            "Risk assessment changed; reload it before deciding",
        ));
    }
    let mut reasons: Vec<String> =
        serde_json::from_value(current.reasons.clone()).unwrap_or_default();
    reasons.push(format!("merchant_{}", decision.as_str()));
    let action = act(&mut tx, &p, &current, decision, &mut reasons).await?;
    let actor = header(h, "x-rac-user").unwrap_or("merchant").to_owned();
    // A merchant approval keeps a provider guarantee only when that provider approved the order itself.
    store::decide(
        &mut tx,
        &t,
        &current.id,
        &Decided {
            status: "decided",
            decision: decision.as_str(),
            review: Some(if decision == Decision::Approve {
                "approved"
            } else {
                "declined"
            }),
            action,
            score: current.score.unwrap_or(0),
            reasons: &json!(reasons),
            sources: &current.sources,
            guarantee: current.guarantee.as_ref(),
            held_operation: current.held_operation.as_deref(),
            decided_by: Some(&actor),
        },
    )
    .await?;
    let decided = store::lock_of_attempt(&mut tx, &t, &p.id)
        .await?
        .ok_or(bad("Risk assessment missing"))?;
    project(host, &mut tx, &t, &decided).await?;
    let kind = if decision == Decision::Approve {
        "risk.approved"
    } else {
        "risk.declined"
    };
    event(&mut tx, &p, &decided, kind, (Some(action), None)).await?;
    let sources: Vec<Verdict> = serde_json::from_value(current.sources.clone()).unwrap_or_default();
    // Providers learn the merchant's decision on a case they flagged.
    for app in sources.iter().filter_map(|v| v.source.strip_prefix("app:")) {
        enqueue_tx(
            &mut tx,
            &t,
            &p.id,
            "risk_feedback",
            &format!("risk:{}:feedback:merchant:{app}", current.id),
            &json!({"app":app,"outcome":format!("merchant_{}", decision.as_str())}),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(
        json!({"id":current.id,"decision":decision.as_str(),"action":action,"revision":decided.revision}),
    )
}
