//! `effect.psp`: kernel effects that move money become commands of the shop's one payment ledger.
//!
//! The adapter owns no provider protocol, address or credential. A capture, authorization, void or refund
//! names an existing payment; the payments component admits it, its worker calls the provider the operator
//! configured, and the kernel effect is confirmed only by the reference that provider returned. The payment worker
//! settles an effect once its payment job has ended, and a signed notice only makes the shop look at that job earlier.
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, hash};
use veyndo_kernel::effects::{EffectOutcome, EffectState, OutboxEffect};
use veyndo_kernel::traits::{EffectAdapterPort, KernelRegistry, PortRuntimeKind, VersionedPortId};
use veyndo_payments::domain::attempt::Attempt;
use veyndo_payments::store::{attempts, commands, jobs, kernel_effects};
use veyndo_runtime::tenant_scope::{Scope, scoped};

const ADAPTER: &str = "effect.psp";

/// The ledger the statically registered adapter reaches; set once when the server state exists.
static LEDGER: OnceLock<veyndo_core::State> = OnceLock::new();

/// Binds the adapter to this process's database. Before that every effect is refused, never confirmed.
pub(crate) fn install(a: &App) {
    let _ = LEDGER.set(a.core.clone());
}

fn adapter() -> PaymentLedgerEffectAdapter {
    PaymentLedgerEffectAdapter {
        id: VersionedPortId {
            port_id: ADAPTER.into(),
            version: "2.0.0".into(),
            runtime_kind: PortRuntimeKind::NativeRust,
            digest: hash("effect.psp:2.0.0:payment-ledger"),
        },
    }
}

/// Registers `effect.psp` in the host's kernel registry.
pub(crate) fn register(reg: &mut KernelRegistry) {
    let _ = reg.register_effect_adapter(Arc::new(adapter()));
}

/// The adapter an EIS call asks for, as far as the admission needs it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct EffectRequest {
    #[serde(alias = "outboxEffect")]
    outbox_effect: Option<Value>,
}

/// Rights for the external effect inside a merchant's EIS call: money needs `payments.manage`. The kernel refuses every effect of a storefront caller (`eis/buyer.rs`).
pub(crate) fn admit_effect_request(h: &RequestContext, args: &Value) -> Result<()> {
    let request: EffectRequest = view(args);
    let Some(effect) = request.outbox_effect.filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let adapter = effect
        .get("adapterId")
        .or_else(|| effect.get("adapter_id"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if adapter.trim().starts_with(ADAPTER) {
        crate::auth::permit(h, "payments.manage")?;
    }
    Ok(())
}

/// The payload fields the adapter reads. An address in the payload is not one of them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MoneyEffect {
    #[serde(deserialize_with = "lenient")]
    payment_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    capture_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    final_capture: Option<bool>,
}

impl MoneyEffect {
    /// The ledger command body: only fields the payment command contract knows.
    fn command(&self) -> Value {
        let mut body = serde_json::Map::new();
        if let Some(n) = self.amount_minor {
            body.insert("amountMinor".into(), n.into());
        }
        if let Some(id) = &self.capture_id {
            body.insert("captureId".into(), id.as_str().into());
        }
        if let Some(last) = self.final_capture {
            body.insert("finalCapture".into(), last.into());
        }
        Value::Object(body)
    }
}

fn refused(reason: impl Into<String>) -> EffectOutcome {
    EffectOutcome::Failed {
        reason: reason.into(),
        retryable: false,
    }
}

fn uncertain(detail: impl Into<String>) -> EffectOutcome {
    EffectOutcome::Unknown {
        detail: detail.into(),
    }
}

/// The ledger operation of an effect action; everything else is refused rather than guessed.
fn operation(action: &str) -> Option<&'static str> {
    ["capture", "authorize", "void", "refund"]
        .into_iter()
        .find(|op| *op == action)
}

/// One effect is one payment command, however often it is dispatched.
fn ledger_key(effect: &OutboxEffect) -> String {
    format!("{}{}", kernel_effects::KEY, hash(&effect.idempotency_key))
}

/// The provider's own reference for a finished operation.
fn provider_reference(op: &str, response: &Value, p: &Attempt) -> Option<String> {
    let text = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|s| !s.is_empty())
    };
    match op {
        "refund" => text(response.pointer("/refund/id")).or_else(|| text(response.get("id"))),
        "capture" => text(response.get("captureId")).or_else(|| p.capture.clone()),
        "authorize" => {
            text(response.get("authorizationId")).or_else(|| text(Some(&p.ctx().authorization_id)))
        }
        _ => text(response.get("reference")).or_else(|| p.provider_order.clone()),
    }
}

/// What the ledger job proves about the effect. Only a succeeded job with a provider reference confirms it.
fn outcome_of(job: &jobs::Outcome, p: &Attempt) -> EffectOutcome {
    match job.state.as_str() {
        "succeeded" => match provider_reference(
            &job.operation,
            job.response.as_ref().unwrap_or(&Value::Null),
            p,
        ) {
            Some(external_ref) => EffectOutcome::Confirmed { external_ref },
            None => uncertain(kernel_effects::NO_REFERENCE),
        },
        "failed" => refused(
            job.error
                .clone()
                .unwrap_or_else(|| "The provider refused the payment operation".into()),
        ),
        state => uncertain(match &job.error {
            Some(error) => format!("Payment job {} is {state}: {error}", job.id),
            None => format!("Payment job {} is {state}", job.id),
        }),
    }
}

async fn read_job(a: &veyndo_core::State, effect: &OutboxEffect) -> Result<Option<EffectOutcome>> {
    let job = jobs::id_of(&effect.tenant, &ledger_key(effect));
    let Some(job) = jobs::outcome(&a.db, &effect.tenant, &job).await? else {
        return Ok(None);
    };
    let p = attempts::find(&a.db, &effect.tenant, &job.attempt_id)
        .await?
        .ok_or(veyndo_core::bad("The payment of this job is missing"))?;
    Ok(Some(outcome_of(&job, &p)))
}

/// Resolves the named payment and queues the operation under the effect's own key.
async fn command(a: &veyndo_core::State, effect: &OutboxEffect) -> Result<EffectOutcome> {
    let Some(op) = operation(&effect.action) else {
        return Ok(refused(format!(
            "effect.psp does not support the action '{}'",
            effect.action
        )));
    };
    let money: MoneyEffect = view(&effect.payload);
    let attempt = match (&money.payment_id, &money.order_id) {
        (Some(id), _) => Some(id.clone()),
        (None, Some(order)) => commands::order_attempt(a, &effect.tenant, order).await?,
        (None, None) => None,
    };
    let Some(attempt) = attempt else {
        return Ok(refused(
            "No payment provider is involved: the effect names no payment of this shop",
        ));
    };
    let Some(p) = attempts::find(&a.db, &effect.tenant, &attempt).await? else {
        return Ok(refused("Payment not found"));
    };
    if money.order_id.as_ref().is_some_and(|o| *o != p.order) {
        return Ok(refused("The payment belongs to another order"));
    }
    if money.currency.as_ref().is_some_and(|c| *c != p.currency) {
        return Ok(refused("The payment uses another currency"));
    }
    let mut h = RequestContext::new();
    h.insert(
        "x-tenant",
        effect
            .tenant
            .parse()
            .map_err(|_| veyndo_core::bad("Invalid shop scope"))?,
    );
    commands::enqueue(a, &h, &attempt, op, &ledger_key(effect), &money.command()).await?;
    Ok(read_job(a, effect)
        .await?
        .unwrap_or_else(|| uncertain("The payment job is not visible yet")))
}

/// A refusal by the ledger is final; anything the server could not decide stays unknown.
fn settle(result: Result<EffectOutcome>) -> EffectOutcome {
    match result {
        Ok(outcome) => outcome,
        Err(e) if e.0.is_client_error() => refused(e.1),
        Err(e) => uncertain(e.1),
    }
}

fn ledger() -> Option<&'static veyndo_core::State> {
    LEDGER
        .get()
        .filter(|_| crate::project::process_includes("payments"))
}

const NO_LEDGER: &str = "No payment provider is configured: this project has no payment ledger";

#[derive(Clone, Debug)]
struct PaymentLedgerEffectAdapter {
    id: VersionedPortId,
}

#[veyndo_kernel::async_trait::async_trait]
impl EffectAdapterPort for PaymentLedgerEffectAdapter {
    fn adapter_id(&self) -> &VersionedPortId {
        &self.id
    }

    async fn dispatch(&self, effect: &OutboxEffect) -> EffectOutcome {
        match ledger() {
            Some(a) => settle(command(a, effect).await),
            None => refused(NO_LEDGER),
        }
    }

    /// Reads the job the effect created; a reconciliation never starts a payment operation.
    async fn reconcile(&self, effect: &OutboxEffect) -> EffectOutcome {
        let Some(a) = ledger() else {
            return refused(NO_LEDGER);
        };
        match read_job(a, effect).await {
            Ok(Some(outcome)) => outcome,
            Ok(None) if effect.state == EffectState::Failed => refused(
                effect
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "The effect was refused".into()),
            ),
            Ok(None) => refused(
                "The payment ledger has no command for this effect; nothing was sent to a provider",
            ),
            Err(e) => uncertain(e.1),
        }
    }
}

/// Reads what the payment records say about an effect and keeps it with the effect.
async fn look_up(a: &App, tenant: &str, effect: &str) -> Result<OutboxEffect> {
    crate::modular_commerce::kernel_store_for_app(a)
        .reconcile_effect_outside_tx(tenant, effect, &adapter())
        .await
        .map_err(crate::modular_commerce::map_kernel_err)
}

/// One step of the payment worker: an effect whose payment job has ended takes over its result.
pub(crate) async fn settle_one(a: &App, shop: Option<&str>) -> Result<bool> {
    let Some((tenant, effect)) = kernel_effects::ended(&a.core.db, ADAPTER, shop).await? else {
        return Ok(false);
    };
    let settled = scoped(Scope::Tenant(tenant.clone()), look_up(a, &tenant, &effect)).await?;
    Ok(!settled.state.requires_reconciliation())
}

/// A signed notice that a kernel effect took place or failed. It carries no amount: money is booked from the
/// receipt its payment provider reported.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Notice {
    event_id: String,
    event_type: String,
    effect_id: Option<String>,
    agreement_id: Option<String>,
    external_ref: Option<String>,
}

/// A notice settles nothing by itself: the shop reads its payment records, and the notice has to name what they say.
pub(crate) async fn heard(a: &App, tenant: &str, notice: &Notice) -> Result<Value> {
    if notice.event_id.trim().is_empty() || notice.event_type.trim().is_empty() {
        return Err(bad("PSP webhook requires eventId and eventType"));
    }
    let Some(id) = notice.effect_id.as_deref() else {
        return Err(conflict(
            "A payment is reported to the webhook of its payment provider; this notice names no kernel effect",
        ));
    };
    let before = crate::modular_commerce::kernel_store_for_app(a)
        .get_outbox_effect(tenant, id)
        .await
        .map_err(|failed| match failed.code.as_str() {
            "validation_error" => Error(StatusCode::NOT_FOUND, "Effect not found".into()),
            _ => crate::modular_commerce::map_kernel_err(failed),
        })?;
    if before.adapter_id != ADAPTER
        || notice.agreement_id.is_some() && notice.agreement_id != before.agreement_id
    {
        return Err(conflict("This notice belongs to another effect"));
    }
    let after = look_up(a, tenant, id).await?;
    let known = match after.state {
        EffectState::Confirmed => {
            notice.external_ref.is_some() && notice.external_ref == after.external_ref
        }
        EffectState::Failed => notice.external_ref.is_none(),
        _ => false,
    };
    if !known {
        return Err(conflict(
            "The payment records of this shop do not know this result of the effect",
        ));
    }
    let applied = before.state != after.state;
    Ok(json!({
        "eventId": notice.event_id,
        "eventType": notice.event_type,
        "applied": applied,
        "duplicate": !applied,
        "effect": { "id": after.id, "state": after.state, "externalRef": after.external_ref },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(action: &str, payload: Value) -> OutboxEffect {
        OutboxEffect {
            tenant: "workshop".into(),
            id: "eff-1".into(),
            agreement_id: Some("agr-1".into()),
            obligation_id: None,
            adapter_id: ADAPTER.into(),
            action: action.into(),
            payload,
            idempotency_key: "eff:one".into(),
            state: EffectState::Dispatched,
            external_ref: None,
            attempts: 1,
            last_error: None,
        }
    }

    fn attempt(capture: Option<&str>) -> Attempt {
        Attempt {
            id: "pay-1".into(),
            provider: "example".into(),
            context: json!({}),
            tenant: "workshop".into(),
            order: "order-1".into(),
            amount: 2500,
            currency: "EUR".into(),
            currency_scale: 2,
            state: "captured".into(),
            provider_order: Some("REF-1".into()),
            capture: capture.map(str::to_owned),
            refunded: 0,
            adapter_version: "1.0.0".into(),
            environment: "contract-fixture".into(),
            bn_code: String::new(),
        }
    }

    fn job(state: &str, operation: &str, response: Option<Value>) -> jobs::Outcome {
        jobs::Outcome {
            id: "job-1".into(),
            attempt_id: "pay-1".into(),
            operation: operation.into(),
            state: state.into(),
            error: None,
            response,
        }
    }

    #[tokio::test]
    async fn without_a_ledger_nothing_is_confirmed_even_with_an_address_in_the_payload() {
        let e = effect(
            "capture",
            json!({"amountMinor":2500,"sandboxUrl":"http://127.0.0.1:9"}),
        );
        for outcome in [adapter().dispatch(&e).await, adapter().reconcile(&e).await] {
            assert!(matches!(
                outcome,
                EffectOutcome::Failed {
                    retryable: false,
                    ..
                }
            ));
        }
    }

    #[test]
    fn only_a_succeeded_job_with_a_provider_reference_confirms() {
        assert!(matches!(
            outcome_of(&job("succeeded", "capture", Some(json!({}))), &attempt(Some("CAP-1"))),
            EffectOutcome::Confirmed { external_ref } if external_ref == "CAP-1"
        ));
        assert!(matches!(
            outcome_of(&job("succeeded", "refund", Some(json!({"refund":{"id":"RF-1"}}))), &attempt(None)),
            EffectOutcome::Confirmed { external_ref } if external_ref == "RF-1"
        ));
        assert!(matches!(
            outcome_of(&job("succeeded", "refund", None), &attempt(None)),
            EffectOutcome::Unknown { .. }
        ));
        for state in ["queued", "running", "uncertain"] {
            assert!(matches!(
                outcome_of(&job(state, "capture", None), &attempt(Some("CAP-1"))),
                EffectOutcome::Unknown { .. }
            ));
        }
        assert!(matches!(
            outcome_of(&job("failed", "capture", None), &attempt(Some("CAP-1"))),
            EffectOutcome::Failed { .. }
        ));
    }

    #[test]
    fn buyers_request_no_effects_and_money_needs_the_payment_right() {
        let args = json!({"outboxEffect":{"adapterId":"effect.psp","action":"refund"}});
        let mut h = RequestContext::new();
        assert!(admit_effect_request(&h, &json!({})).is_ok());
        assert!(admit_effect_request(&h, &json!({"outboxEffect":null})).is_ok());
        h.insert("x-rac-role", "custom".parse().unwrap());
        h.insert("x-rac-permissions", r#"["orders.write"]"#.parse().unwrap());
        assert!(admit_effect_request(&h, &args).is_err());
        h.insert(
            "x-rac-permissions",
            r#"["orders.write","payments.manage"]"#.parse().unwrap(),
        );
        assert!(admit_effect_request(&h, &args).is_ok());
    }

    #[test]
    fn the_command_body_carries_no_foreign_fields() {
        let money: MoneyEffect = view(&json!({
            "paymentId":"p","amountMinor":100,"sandboxUrl":"http://x","ledgerJobKey":"y"
        }));
        assert_eq!(money.command(), json!({"amountMinor":100}));
        assert!(operation("authorize_capture").is_none());
    }
}
