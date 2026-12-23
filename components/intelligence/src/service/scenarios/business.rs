//! Simulated businesses: several roles act on one private sandbox through the shop's own interfaces, each with its own identity and rights.
use super::super::agent_runs::{enqueue, stop};
use super::{admit, catalogue, identifier};
use crate::ports::AgentHost;
use crate::store::product_reads::scenario_runs;
use crate::store::simulated_year;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::{channel as channel_id, header};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, hash};
use veyndo_identity::allowed;
use veyndo_identity::service::simulated_members as members;
mod decide;
mod moves;
mod plan;
mod run;
pub use plan::{offers, schema};
pub use run::execute;

/// Queues a simulated business. The work costs nothing yet: a model is paid for call by call.
pub async fn create<H: AgentHost>(host: &H, h: &RequestContext, v: &Value) -> Result<Value> {
    let a = host.models().core;
    let t = admit(a, h).await?;
    let wish = plan::Wish::deserialize(v)
        .map_err(|_| bad("Invalid simulation request"))?
        .admitted()?;
    if !identifier(&wish.request_id) {
        return Err(bad("Invalid scenario request ID"));
    }
    wish.granted(|right| allowed(h, right))?;
    let settings = catalogue::settings(a, h, &t).await?;
    let currency = settings.currencies.selected("")?;
    let locale = settings
        .locales
        .iter()
        .find(|locale| **locale == settings.main_locale)
        .or_else(|| settings.locales.first())
        .ok_or(bad(
            "Enable a channel language before simulating a business",
        ))?;
    let names: Vec<&str> = wish.roles.iter().map(|role| role.name()).collect();
    let instruction = wish.instruction.clone().unwrap_or_else(|| {
        format!(
            "Simulate a {} business with {}",
            wish.business.name(),
            names.join(", ")
        )
    });
    let group = &wish.request_id;
    let request = json!({"instruction":instruction,"requestId":format!("{group}-0"),"locale":locale,"channel":channel_id(h),"inference":wish.inference,
        "scenario":{"kind":"business","group":group,"title":wish.title,"business":wish.business,"roles":wish.roles,"decision":wish.decision,"seed":wish.seed,
            "stepLimit":wish.step_limit,"seconds":wish.seconds,"aiCallLimit":wish.ai_call_limit.unwrap_or(0),"instruction":wish.instruction,"inference":wish.inference,"channel":channel_id(h),
            "locale":locale,"currency":currency.code,"scale":currency.scale,"inputDigest":hash(&v.to_string()),"members":1,"index":0}});
    let run = enqueue(a, h, request, None).await?;
    Ok(json!({"id":group,"runs":[run],"private":true,"synthetic":true}))
}

/// Ends every unfinished run of a scenario now. What was recorded stays readable.
pub async fn end<H: AgentHost>(host: &H, h: &RequestContext, group: &str) -> Result<Value> {
    let a = host.models().core;
    let t = admit(a, h).await?;
    let actor = header(h, "x-rac-user").ok_or(bad("Scenario actor required"))?;
    let agent = h.principal.agent_key.as_deref();
    let rows = scenario_runs(&a.db, &t, actor, Some(group), agent).await?;
    if rows.is_empty() {
        return Err(Error(StatusCode::NOT_FOUND, "Scenario not found".into()));
    }
    let mut runs = Vec::new();
    for row in rows {
        let state = stop(a, h, &row.id).await?;
        // A request that is under way finishes; the next one finds no credential.
        members::end(a, &t, &row.id).await?;
        simulated_year::forget_work(&a.db, &t, &row.id).await?;
        runs.push(json!({"taskId":row.id,"state":state}));
    }
    Ok(json!({"id":group,"runs":runs,"synthetic":true}))
}

/// Whether a stored run request plays a business rather than a customer.
pub fn plays(request: &Value) -> bool {
    kind(request).as_deref() == Some("business")
}

/// The kind of scenario a stored run request plays; customer cohorts name none.
pub fn kind(request: &Value) -> Option<String> {
    view::<Stored>(request).scenario.kind
}

/// The kind of a stored scenario.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Stored {
    #[serde(deserialize_with = "lenient")]
    scenario: Kind,
}

/// The kind field of a scenario; customer cohorts have none.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Kind {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
}
