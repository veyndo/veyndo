//! One reviewed, scope-bound queue entry for a native program or all buyer trials in a business.
use super::{
    extension::projection::{self, Pins},
    programs, registry,
};
use crate::agent_runs::commerce::mission;
use crate::foundation::App;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use veyndo_cognition::inference::settings;
use veyndo_commerce_ir::{
    digest,
    program::{Plan, ReadVersions, basis::Basis, compile},
    trials::{self, Journey},
};
use veyndo_core::{RequestContext, Result, bad, conflict, shop_scope::channel};
use veyndo_intelligence::store::{documents, product_reads::private_sandbox};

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
        "preflight":{"type":"object","properties":{"business":{"type":"object"},"requireAll":{"type":"boolean"}},"required":["business","requireAll"],"additionalProperties":false},
        "digest":{"type":"string","minLength":64,"maxLength":64},
        "approve":{"type":"boolean","enum":[true]}
    },"required":["requestId"],"additionalProperties":false})
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Preflight {
    business: Value,
    require_all: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    preflight: Option<Preflight>,
    source: Option<Value>,
    program: Option<Value>,
    request_id: String,
    approve: Option<bool>,
    digest: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Batch {
    #[serde(default, skip_serializing_if = "Pins::is_empty")]
    pub providers: Pins,
    pub scope: String,
    actor: String,
    channel: String,
    locale: String,
    settings_revision: i64,
    request_id: String,
    source_lock: Option<String>,
    pub journeys: Vec<Journey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<mission::Mission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preflight_digest: Option<String>,
}
/// Compile all paths before a generated proposal is displayed. Actual grants
/// are always re-evaluated in the sandbox before approval and during execution.
pub(crate) fn check_mission(m: &mission::Mission, scope: &str) -> Result<usize> {
    m.compile(scope, |document| {
        compile(document, scope, |name| {
            registry::find(name).map(|op| json!(op.plan()))
        })
        .map_err(bad)
    })
    .map(|plans| plans.len())
}
impl Batch {
    pub async fn lock_inputs(
        &self,
        a: &App,
        h: &RequestContext,
        reads: &ReadVersions,
    ) -> Result<Option<sqlx::Transaction<'static, sqlx::Postgres>>> {
        let mut sources = Vec::<Basis>::new();
        for journey in &self.journeys {
            if let Some(raw) = journey.program.get("basis") {
                sources.extend(
                    serde_json::from_value::<Vec<Basis>>(raw.clone())
                        .map_err(|_| bad("Invalid source references"))?,
                );
            }
        }
        if self.providers.is_empty() && sources.is_empty() && reads.is_empty() {
            return Ok(None);
        }
        let mut tx = a.db.begin().await?;
        veyndo_app_platform::store::locks::review_timeouts(&mut tx).await?;
        projection::verify(&mut tx, h, &self.scope, &self.providers, true).await?;
        sources.sort_by(|a, b| a.document_id.cmp(&b.document_id));
        for source in sources {
            let doc = documents::lock_detail(&mut tx, &self.scope, &source.document_id).await?;
            if !source.matches(&self.scope, &doc) {
                return Err(conflict("Source changed before write"));
            }
        }
        for ((operation, id), revision) in reads {
            let current = match operation.as_str() {
                "knowledge.source.detail" => documents::lock_detail(&mut tx, &self.scope, id)
                    .await?
                    .get("revision")
                    .and_then(Value::as_i64),
                "merchant.product.content" => {
                    veyndo_catalog::store::product_edit::lock_clocks(&mut tx, &self.scope, id)
                        .await?
                        .map(|row| row.revision)
                }
                _ => return Err(bad("Unknown object owner")),
            };
            if current != Some(*revision) {
                return Err(conflict("Observed object changed before write"));
            }
        }
        Ok(Some(tx))
    }
    pub fn plans(&self, h: Option<&RequestContext>) -> Result<Vec<Plan>> {
        let build = |document| {
            compile(document, &self.scope, |name| {
                if let Some(pin) = self.providers.get(name) {
                    return Some(pin.contract(name));
                }
                let op = registry::find(name)?;
                h.is_none_or(|actor| op.admitted_now(actor))
                    .then(|| json!(op.plan()))
            })
            .map_err(bad)
        };
        if !self.providers.is_empty()
            && (self.journeys.len() != 1
                || self.source_lock.is_none()
                || self.providers.keys().any(|name| {
                    !self.journeys[0]
                        .program
                        .get("steps")
                        .and_then(Value::as_array)
                        .is_some_and(|steps| {
                            steps
                                .iter()
                                .any(|step| step.get("name").and_then(Value::as_str) == Some(name))
                        })
                }))
        {
            return Err(bad(
                "Every reviewed provider must participate in one derived program",
            ));
        }
        if let Some(mission) = &self.mission {
            if !self.journeys.is_empty() || self.source_lock.is_some() {
                return Err(bad("A mission cannot contain an unrelated batch"));
            }
            return mission.compile(&self.scope, build);
        }
        if self.journeys.is_empty() || self.journeys.len() > 20 {
            return Err(bad("Invalid journey count"));
        }
        let mut calls = 0;
        let mut plans = Vec::new();
        for journey in &self.journeys {
            let plan = build(journey.program.clone())?;
            calls += plan.contracts().len();
            if !plan.durable_eligible() || calls > 60 {
                return Err(bad("Only bounded, typed sandbox operations may be queued"));
            }
            plans.push(plan);
        }
        Ok(plans)
    }
    pub fn capacity(&self, plans: &[Plan]) -> usize {
        self.mission
            .as_ref()
            .and_then(|m| m.agents.first())
            .map_or_else(
                || plans.iter().map(|plan| plan.contracts().len()).sum(),
                |a| a.max_calls as usize,
            )
    }
    pub fn review(&self, plans: &[Plan]) -> String {
        let contracts = plans
            .iter()
            .map(|plan| plan.report.get("digest"))
            .collect::<Vec<_>>();
        if self.mission.is_some() {
            return digest(
                &json!({"version":2,"batch":self,"contracts":contracts,"selector":mission::SYSTEM}),
            );
        }
        digest(&json!({"version":1,"batch":self,"contracts":contracts}))
    }
    pub async fn check(&self, a: &App, h: &RequestContext) -> Result<()> {
        if let Some(m) = &self.mission {
            m.deadline(chrono::Utc::now().timestamp())?;
        }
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
        if !self.providers.is_empty() {
            let mut tx = a.db.begin().await?;
            projection::verify(&mut tx, h, &self.scope, &self.providers, false).await?;
            tx.commit().await?;
        }
        for journey in &self.journeys {
            if let Some(basis) = journey.program.get("basis") {
                let refs: Vec<Basis> = serde_json::from_value(basis.clone())
                    .map_err(|_| bad("Invalid source references"))?;
                if refs.len() > 8 {
                    return Err(bad("Too many sources"));
                }
                for reference in refs {
                    if reference.scope != self.scope {
                        return Err(conflict("Different source scope"));
                    }
                    let document = veyndo_intelligence::store::documents::detail(
                        &a.core,
                        &self.scope,
                        &reference.document_id,
                    )
                    .await?;
                    if !reference.matches(&self.scope, &document) {
                        return Err(conflict(
                            "Knowledge source changed or withdrawn. Review again",
                        ));
                    }
                }
            }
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

async fn check_routes(a: &App, batch: &Batch) -> Result<()> {
    if let Some(mission) = &batch.mission {
        let mut models = Vec::new();
        for task in &mission.tasks {
            let agent = mission.agent(&task.agent)?;
            if task.decision(agent) {
                models.push(
                    agent
                        .inference
                        .as_ref()
                        .ok_or(bad("Missing decision provider"))?,
                );
            }
        }
        crate::agent_runs::commerce::require_routes(a, &models).await?;
    }
    Ok(())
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
    let mut derivation = None;
    let mut mission = None;
    let mut providers = Pins::new();
    let (journeys, source_lock) = match (request.program, request.source) {
        (Some(program), None) if program.get("format") == Some(&json!(6)) => {
            if !private_sandbox(&a.db, &scope).await? || request.preflight.is_some() {
                return Err(bad(
                    "An intent requires a private sandbox without a mission preflight",
                ));
            }
            let mut document = program;
            providers = projection::extract(a, h, &scope, &mut document).await?;
            let resolution = programs::derive_with(document, &scope, Some(h), &providers)?;
            let Some((program, lock)) = resolution.selection() else {
                if request.approve.is_some() || request.digest.is_some() {
                    return Err(conflict("No unique reviewed derivation"));
                }
                return Ok(
                    json!({"scope":scope,"requestId":request.request_id,"queued":false,"derivation":resolution}),
                );
            };
            derivation = Some(resolution);
            (
                vec![Journey {
                    program,
                    expected: None,
                }],
                Some(lock),
            )
        }
        (Some(program), None) if program.get("format") == Some(&json!(5)) => {
            mission =
                Some(serde_json::from_value(program).map_err(|_| bad("Invalid mission document"))?);
            (vec![], None)
        }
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
    let mut batch = Batch {
        providers,
        preflight_digest: None,
        scope,
        actor: h.principal.user.clone().ok_or(bad("Missing actor"))?,
        channel: channel(h).into(),
        locale: crate::localization::language_context(a, h).await?.0,
        settings_revision: revision,
        request_id: request.request_id,
        journeys,
        source_lock,
        mission,
    };
    batch.check(a, h).await?;
    let plans = batch.plans(Some(h))?;
    let preflight = if let Some(test) = request.preflight {
        let spec = batch
            .mission
            .as_ref()
            .ok_or(bad("Preflight needs a mission"))?;
        if test.business.to_string().len() > 131072
            || test.business.get("currency") != Some(&json!(shop.currencies.base_currency))
            || test.business.get("locale") != Some(&json!(shop.main_locale))
        {
            return Err(bad("Use a matching business document up to 128 KiB"));
        }
        let report = crate::agent_runs::commerce::rehearsal::preflight(
            test.business,
            shop,
            json!(spec),
            test.require_all,
        )
        .await?;
        batch.preflight_digest = Some(digest(&report));
        Some(report)
    } else {
        None
    };
    let review = batch.review(&plans);
    let count = batch.capacity(&plans);
    let instruction = if batch.mission.is_some() {
        "Execute a reviewed delegated mission"
    } else {
        "Execute reviewed private commerce trials"
    };
    let job = json!({"instruction":instruction,"requestId":batch.request_id,
       "locale":batch.locale,"channel":batch.channel,"commerceRun":{"batch":batch,"digest":review,"calls":count}});
    if job.to_string().len() > 32000 {
        return Err(bad("Split this batch into smaller runs"));
    }
    if request.approve.is_none() && request.digest.is_none() {
        return Ok(
            json!({"scope":batch.scope,"channel":batch.channel,"requestId":batch.request_id,
            "calls":count,"digest":review,"providers":batch.providers,"derivation":derivation,"queued":false,"storageReady":settings::encryption_ready(),
            "mission":batch.mission.as_ref().map(mission::Mission::summary),"preflight":preflight,
            "plans":plans.iter().enumerate().map(|(i,p)|json!({"report":p.report,"expected":batch.journeys.get(i).and_then(|j|j.expected.as_ref())})).collect::<Vec<_>>()}),
        );
    }
    if request.approve != Some(true) || request.digest.as_deref() != Some(&review) {
        return Err(conflict(
            "Review the current sandbox, request and operation contracts again",
        ));
    }
    if preflight
        .as_ref()
        .is_some_and(|r| r.get("admissible") != Some(&Value::Bool(true)))
    {
        return Err(conflict(
            "A reachable choice misses the required goal. Revise and review the mission",
        ));
    }
    if !settings::encryption_ready() {
        return Err(bad(
            "Configure platform secret storage for private checkpoints",
        ));
    }
    check_routes(a, &batch).await?;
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
            providers: Pins::new(),
            scope: "private_demo".into(),
            actor: "person".into(),
            channel: "default".into(),
            locale: "en-GB".into(),
            settings_revision: 1,
            request_id: "review".into(),
            mission: None,
            preflight_digest: None,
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
    fn delegated(doc: Value) -> Result<(Batch, Vec<Plan>)> {
        let mut job = batch();
        job.journeys.clear();
        job.source_lock = None;
        job.mission =
            Some(serde_json::from_value(doc).map_err(|_| bad("Invalid mission fixture"))?);
        let plans = job.plans(None)?;
        Ok((job, plans))
    }
    fn sample() -> Value {
        serde_json::from_str(
            &std::fs::read_to_string("sdks/cli/examples/missions/sourcing.json").unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn delegated_program_checks_each_budget_scope_and_peer_signal() {
        let doc = sample();
        let (job, plans) = delegated(doc.clone()).unwrap();
        assert_eq!(job.capacity(&plans), 9);
        let mut pinned = serde_json::to_value(&job).unwrap();
        pinned["preflightDigest"] = json!("analysis");
        let pinned: Batch = serde_json::from_value(pinned).unwrap();
        assert_ne!(pinned.review(&plans), job.review(&plans));
        assert_eq!(plans.len(), 5);
        let commitment = job.review(&plans);
        for (path, value) in [
            ("/scope", json!("another_shop")),
            ("/agents/1/maxDecisions", json!(1)),
            ("/agents/0/maxCalls", json!(8)),
            ("/agents/1/parent", json!("substitute")),
            ("/agents/2/operations/0", json!("checkout.complete")),
            ("/agents/2/resources/0", json!("alien")),
            ("/agents/3/resources", json!([])),
            ("/tasks/0/when", json!({"reorder":true})),
            ("/tasks/1/options/0/action/items/0/quantity", json!(0)),
            ("/success", json!([["missing"]])),
        ] {
            let mut changed = doc.clone();
            *changed.pointer_mut(path).unwrap() = value;
            assert!(delegated(changed).is_err(), "accepted {path}");
        }
        for (path, value) in [
            ("/objective", json!("Changed")),
            ("/agents/1/inference/model", json!("changed")),
            ("/expiresAt", json!(800)),
            ("/tasks/0/options/0/action/limitMinor", json!(34740)),
            ("/tasks/1/when/initial", json!(true)),
            ("/success", json!([["initial"]])),
        ] {
            let mut changed = doc.clone();
            *changed.pointer_mut(path).unwrap() = value;
            let (other, plans) = delegated(changed).unwrap();
            assert_ne!(other.review(&plans), commitment, "unpinned {path}");
        }
    }
    #[test]
    fn mission_probes_compare_only_typed_required_fields_under_the_exact_grant() {
        let mut doc = json!({"format":5,"scope":"private_demo","objective":"Confirm the product revision","expiresAt":1001,
            "agents":[{"id":"owner","maxCalls":1,"maxDecisions":0,"operations":["merchant.product.content"],"resources":["bean"]}],
            "tasks":[{"id":"check","agent":"owner","instruction":"Check current published version",
                "options":[{"id":"version","label":"Original version","action":{"kind":"probe","name":"merchant.product.content",
                "resource":"bean","field":"contentRevision","equals":3}}]}],"success":[["check"]]});
        let (batch, _) = delegated(doc.clone()).unwrap();
        let mission = batch.mission.unwrap();
        assert!(mission.deadline(1000).is_ok());
        assert!(mission.deadline(1001).is_err());
        assert!(mission.deadline(1002).is_err());
        let action = &mission.tasks[0].options[0].action;
        let (passed, result) = action
            .evaluate(&json!({"id":"bean","contentRevision":3,"private":"secret"}))
            .unwrap();
        assert!(passed && !result.to_string().contains("secret"));
        assert!(
            !action
                .evaluate(&json!({"id":"bean","contentRevision":4}))
                .unwrap()
                .0
        );
        assert!(
            action
                .evaluate(&json!({"id":"other","contentRevision":3}))
                .is_err()
        );
        assert!(action.evaluate(&json!({"contentRevision":3})).is_err());
        for (path, value) in [
            ("field", json!("id")),
            ("field", json!("token")),
            ("equals", json!(true)),
            ("resource", json!("outside")),
        ] {
            let mut changed = doc.clone();
            changed["tasks"][0]["options"][0]["action"][path] = value;
            assert!(delegated(changed).is_err());
        }
        doc["agents"][0]["operations"] = json!(["merchant.operations.run"]);
        doc["tasks"][0]["options"][0]["action"]["name"] = json!("merchant.operations.run");
        assert!(delegated(doc).is_err());
    }
}
