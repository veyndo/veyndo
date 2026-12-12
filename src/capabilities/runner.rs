//! One reviewed, scope-bound queue entry for a native program or all buyer trials in a business.
use super::{programs, registry};
use crate::foundation::App;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_cognition::inference::settings;
use veyndo_commerce_ir::{
    digest,
    program::{Plan, compile},
    trials::{self, Journey},
};
use veyndo_core::{RequestContext, Result, bad, conflict, shop_scope::channel};
use veyndo_intelligence::store::product_reads::private_sandbox;

pub(super) const RUN: &str = "merchant.operations.run";
pub(super) const RIGHTS: &[&str] = &[
    "assistant.use",
    "catalog.read",
    "orders.read",
    "knowledge.read",
    "environments.manage",
];
pub(super) fn allowed(h: &RequestContext) -> bool {
    h.principal.personal_session
        && h.principal.agent_key.is_none()
        && h.principal.app.is_none()
        && RIGHTS.iter().all(|right| crate::auth::allowed(h, right))
}
pub(super) fn schema() -> Value {
    json!({"type":"object","properties":{
        "requestId":{"type":"string","minLength":1,"maxLength":64},
        "source":{"type":"object"},"program":{"type":"object"},
        "digest":{"type":"string","minLength":64,"maxLength":64},
        "approve":{"type":"boolean","enum":[true]}
    },"required":["requestId"],"additionalProperties":false})
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    source: Option<Value>,
    program: Option<Value>,
    request_id: String,
    approve: Option<bool>,
    digest: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Batch {
    pub scope: String,
    actor: String,
    channel: String,
    locale: String,
    settings_revision: i64,
    request_id: String,
    source_lock: Option<String>,
    pub journeys: Vec<Journey>,
}
impl Batch {
    pub fn plans(&self, h: Option<&RequestContext>) -> Result<Vec<Plan>> {
        if self.journeys.is_empty() || self.journeys.len() > 20 {
            return Err(bad("Invalid journey count"));
        }
        let mut calls = 0;
        let mut plans = Vec::new();
        for journey in &self.journeys {
            let plan = compile(journey.program.clone(), &self.scope, |name| {
                let op = registry::find(name)?;
                h.is_none_or(|actor| op.admitted_now(actor))
                    .then(|| json!(op.plan()))
            })
            .map_err(bad)?;
            calls += plan.contracts().len();
            if !plan.durable_eligible() || calls > 60 {
                return Err(bad("Only bounded, typed sandbox operations may be queued"));
            }
            plans.push(plan);
        }
        Ok(plans)
    }
    pub fn review(&self, plans: &[Plan]) -> String {
        let contracts = plans
            .iter()
            .map(|plan| plan.report.get("digest"))
            .collect::<Vec<_>>();
        digest(&json!({"version":1,"batch":self,"contracts":contracts}))
    }
    pub async fn check(&self, a: &App, h: &RequestContext) -> Result<()> {
        if !allowed(h)
            || veyndo_identity::merchant(h)? != self.scope
            || h.principal.user.as_deref() != Some(&self.actor)
            || self.channel != channel(h)
            || !private_sandbox(&a.db, &self.scope).await?
            || crate::commerce::config(a, &self.scope).await?.1 != self.settings_revision
        {
            return Err(conflict(
                "Run owner, authority or private shop settings changed",
            ));
        }
        Ok(())
    }
}
pub(crate) fn business(source: &Value, scope: &str) -> Result<(Vec<Journey>, String)> {
    let package = programs::package(source)?;
    let release = serde_json::from_value(
        package
            .get("business")
            .cloned()
            .ok_or(bad("Business source required"))?,
    )
    .map_err(|_| bad("Invalid business release"))?;
    let journeys = trials::from_release(scope, &release).map_err(bad)?;
    Ok((
        journeys,
        digest(package.get("lock").ok_or(bad("Missing business lock"))?),
    ))
}

pub(super) async fn invoke(a: &App, h: &RequestContext, v: &Value) -> Result<Value> {
    let request: Request =
        serde_json::from_value(v.clone()).map_err(|_| bad("Invalid run request"))?;
    let scope = veyndo_identity::merchant(h)?;
    if !allowed(h)
        || request.request_id.is_empty()
        || request.request_id.len() > 64
        || !request
            .request_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(bad("A personal session and unique request ID are required"));
    }
    let (shop, revision) = crate::commerce::config(a, &scope).await?;
    let (journeys, source_lock) = match (request.program, request.source) {
        (Some(program), None) => (
            vec![Journey {
                program,
                expected: None,
            }],
            None,
        ),
        (None, Some(source)) => {
            if source.get("currency") != Some(&json!(shop.currencies.base_currency))
                || source.get("locale") != Some(&json!(shop.main_locale))
            {
                return Err(conflict("Business locale or currency differs from target"));
            }
            let (journeys, lock) = business(&source, &scope)?;
            (journeys, Some(lock))
        }
        _ => return Err(bad("Select exactly one program or business source")),
    };
    let batch = Batch {
        scope,
        actor: h.principal.user.clone().ok_or(bad("Missing actor"))?,
        channel: channel(h).into(),
        locale: crate::localization::language_context(a, h).await?.0,
        settings_revision: revision,
        request_id: request.request_id,
        journeys,
        source_lock,
    };
    batch.check(a, h).await?;
    let plans = batch.plans(Some(h))?;
    let review = batch.review(&plans);
    let count = plans.iter().map(|p| p.contracts().len()).sum::<usize>();
    let job = json!({"instruction":"Execute reviewed private commerce trials","requestId":batch.request_id,
       "locale":batch.locale,"channel":batch.channel,"commerceRun":{"batch":batch,"digest":review,"calls":count}});
    if job.to_string().len() > 32000 {
        return Err(bad("Split this batch into smaller runs"));
    }
    if request.approve.is_none() && request.digest.is_none() {
        return Ok(
            json!({"scope":batch.scope,"channel":batch.channel,"requestId":batch.request_id,
            "calls":count,"digest":review,"queued":false,"storageReady":settings::encryption_ready(),
            "plans":plans.iter().zip(&batch.journeys).map(|(p,j)|json!({"report":p.report,"expected":j.expected})).collect::<Vec<_>>()}),
        );
    }
    if request.approve != Some(true) || request.digest.as_deref() != Some(&review) {
        return Err(conflict(
            "Review the current sandbox, request and operation contracts again",
        ));
    }
    if !settings::encryption_ready() {
        return Err(bad(
            "Configure platform secret storage for private checkpoints",
        ));
    }
    crate::agent_runs::enqueue(a, h, job, None).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn batch() -> Batch {
        let doc = serde_json::from_str(
            &std::fs::read_to_string("sdks/cli/examples/business/trade_roast.json").unwrap(),
        )
        .unwrap();
        let (journeys, source_lock) = business(&doc, "private_demo").unwrap();
        Batch {
            scope: "private_demo".into(),
            actor: "person".into(),
            channel: "default".into(),
            locale: "en-GB".into(),
            settings_revision: 1,
            request_id: "review".into(),
            source_lock: Some(source_lock),
            journeys,
        }
    }
    #[test]
    fn run_pins_identity_budget_channel_and_version() {
        let original = batch();
        let plans = original.plans(None).unwrap();
        let digest = original.review(&plans);
        for (path, new) in [
            ("/actor", json!("someone")),
            ("/requestId", json!("twice")),
            ("/channel", json!("mobile")),
            ("/settingsRevision", json!(2)),
            ("/journeys/0/expected/grossMinor", json!("22201")),
            ("/journeys/0/program/maxCalls", json!(5)),
        ] {
            let mut changed = json!(original);
            *changed.pointer_mut(path).unwrap() = new;
            let other: Batch = serde_json::from_value(changed).unwrap();
            assert_ne!(other.review(&other.plans(None).unwrap()), digest);
        }
        let mut other = batch();
        other.scope = "other".into();
        assert!(other.plans(None).is_err());
        other = batch();
        other.journeys[0].program["steps"][2]["name"] = json!("checkout.complete");
        assert!(other.plans(None).is_err());
    }
    #[test]
    fn native_pricing_comparison_rejects_wrong_line_quantity_scale_currency_and_amount() {
        let batch = batch();
        let target = batch.journeys[0].expected.as_ref().unwrap();
        let quoted = json!({"price":{"totalMinor":"22200","currency":"EUR","currencyScale":2},"lineItems":[{"id":"twelve_bags","quantity":12}]});
        assert_eq!(target.compare(&quoted).unwrap()["passed"], true);
        for (path, new) in [
            ("/lineItems/0/id", json!("other")),
            ("/lineItems/0/quantity", json!(24)),
            ("/price/totalMinor", json!("22201")),
            ("/price/currency", json!("USD")),
            ("/price/currencyScale", json!(3)),
        ] {
            let mut changed = quoted.clone();
            *changed.pointer_mut(path).unwrap() = new;
            assert_eq!(target.compare(&changed).unwrap()["passed"], false);
        }
    }
    #[test]
    fn typed_offer_chain_can_resume_but_arbitrary_authority_cannot() {
        let mut batch = batch();
        let offer = serde_json::from_str(
            &std::fs::read_to_string("sdks/cli/examples/commerce/offer.json").unwrap(),
        )
        .unwrap();
        batch.journeys = vec![Journey {
            program: offer,
            expected: None,
        }];
        let plans = batch.plans(None).unwrap();
        let rows: Vec<Value> = serde_json::from_str(
            &std::fs::read_to_string("sdks/cli/examples/commerce/offer_results.json").unwrap(),
        )
        .unwrap();
        let mut receipts = vec![];
        for result in &rows {
            let mut cursor = plans[0].cursor();
            for row in &receipts {
                cursor.next_call(&batch.scope).unwrap();
                cursor.accept(Value::clone(row)).unwrap();
            }
            cursor.next_call(&batch.scope).unwrap();
            let receipt = cursor.checkpoint(result).unwrap();
            cursor.accept(receipt.clone()).unwrap();
            receipts.push(receipt);
        }
        batch.journeys[0].program["steps"][0]["arguments"] = json!({"session":"external"});
        assert!(batch.plans(None).is_err());
    }
}
