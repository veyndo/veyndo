//! Private cloned shops: clone, snapshot, reviewed diff and selective atomic release of changes. The server lends app installation, record saves, flow checks and settings guards through the release port.
use crate::domain::staging_access as access;
use crate::store::staging_release as db;
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use veyndo_core::document::{merge, view};
use veyndo_core::store::environments::{owned_stage as owned_on, parent};
use veyndo_core::{RequestContext, Result, State, bad, hash};
use veyndo_identity::merchant;
use veyndo_orders::store::company::lock as lock_company;
mod clone;
mod comparison;
pub use comparison::compare;
mod final_config;
mod products;
mod release;
mod snapshot;
mod versions;
pub use clone::{create, create_preview};
pub use release::release;
pub use snapshot::{Tx, product_content, snapshot};

/// The sandbox baseline: per release unit, the staged value and the live value at the last clone or release.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Baseline {
    pub stage: Value,
    pub live: Value,
    /// Any other stored field passes through unchanged.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Baseline {
    /// Records the staged and live value of a unit; a missing side becomes an object, as indexed assignment did.
    pub fn record(&mut self, key: &str, stage: Option<Value>, live: Option<Value>) -> Result<()> {
        if let Some(value) = stage {
            merge(&mut self.stage, json!({ key: value }))?;
        }
        if let Some(value) = live {
            merge(&mut self.live, json!({ key: value }))?;
        }
        Ok(())
    }
}

/// The caller's live shop; environment management refuses a sandbox.
pub async fn live(a: &State, h: &RequestContext) -> Result<String> {
    let t = merchant(h)?;
    if parent(a, &t).await?.is_some() {
        return Err(bad("Use the live workspace for environment management"));
    }
    Ok(t)
}
/// A sandbox of the live shop with its baseline.
pub async fn owned(a: &State, live: &str, stage: &str) -> Result<Value> {
    owned_on(&a.db, live, stage).await
}
/// Transactional callers retain their current backend and the same live/stage ownership guard.
/// The live shop's environments and recent releases.
pub async fn list(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    let t = live(&a, &h).await?;
    let rows = db::environments(&a, &t).await?;
    let history = db::releases(&a, &t).await?;
    Ok(Json(
        json!({"live":t,"environments":rows.iter().map(|r|json!({"id":r.tenant,"name":r.name,"createdAt":r.created_at})).collect::<Vec<_>>(),"releases":history.iter().map(|r|json!({"id":r.id,"environment":r.environment,"selections":r.selections,"createdAt":r.created_at})).collect::<Vec<_>>() }),
    ))
}
/// The readable changes of a sandbox against its baseline, with live conflicts.
pub async fn diff(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = live(&a, &h).await?;
    owned(&a, &t, &id).await?;
    let mut tx = a.db.begin().await?;
    lock_company(&mut tx, &t).await?;
    lock_company(&mut tx, &id).await?;
    let base: Baseline = view(&db::baseline(&mut tx, &id, &t).await?);
    let current = snapshot(&mut tx, &id).await?;
    let actual = snapshot(&mut tx, &t).await?;
    let fork = versions::Fork {
        live_id: &t,
        stage_id: &id,
        base: &base,
        actual: &actual,
    };
    Ok(Json(review(&fork, &current, &h)?))
}

/// The optional whole review lock includes the filtered unit index and every
/// actionable digest, including private records visible to this reviewer.
fn review(fork: &versions::Fork<'_>, current: &Value, h: &RequestContext) -> Result<Value> {
    let base = fork.base;
    let actual = fork.actual;
    let mut changes = vec![];
    let mut reverts = vec![];
    let mut units = Map::new();
    for (key, value) in current.as_object().unwrap() {
        if !access::can_read_unit(h, key, current)? {
            continue;
        }
        if !key.starts_with("appdata:") && !key.starts_with("b2b-") {
            units.insert(
                key.clone(),
                json!({
                    "stageBase":base.stage.get(key).map(|v|versions::version(key,v)),
                    "liveBase":base.live.get(key).map(|v|versions::version(key,v)),
                    "stage":versions::version(key,value),
                    "live":actual.get(key).map(|v|versions::version(key,v)),
                    "release":base.rest.get("revisions").and_then(|v|v.get(key))
                }),
            );
        }
        if let Some(review) = fork.change(key, value) {
            let mut row = json!(review);
            merge(
                &mut row,
                json!({"before":access::before(h,key,&base.stage,current)}),
            )?;
            changes.push(row);
        }
        if let Some(revert) = fork.revert(key, value) {
            reverts.push(revert);
        }
    }
    let reviewed = changes
        .iter()
        .map(|row| (row.get("key"), row.get("digest"), row.get("conflict")))
        .collect::<Vec<_>>();
    let revision = hash(
        &json!([
            "shop.lock.v1",
            fork.live_id,
            fork.stage_id,
            units,
            reviewed,
            reverts
        ])
        .to_string(),
    );
    Ok(
        json!({"environment":fork.stage_id,"lock":{"revision":revision,"units":units},"mainLocale":current.get("settings").and_then(|settings| settings.get("mainLocale")),"reviewVersion":1,"changes":changes,"reverts":reverts,"excluded":["inventory","customers","orders","payments","credentials","observations","b2b-employees","b2b-spending","b2b-approvals","b2b-quotes","b2b-lists"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::Baseline;
    use serde_json::json;
    use veyndo_core::document::view;

    #[test]
    fn baseline_records_keep_the_indexed_shape() {
        for stored in [
            json!({"stage":{"settings":{"a":1}},"live":{"settings":{"a":0}}}),
            json!({"stage":{},"live":{},"note":"kept"}),
            json!({}),
        ] {
            let mut old = stored.clone();
            old["stage"]["channel:web"] = json!({"kind":"storefront"});
            old["live"]["channel:web"] = json!({"kind":"pos"});
            old["live"]["settings-channel:pos"] = json!({"x":1});
            let mut new: Baseline = view(&stored);
            new.record(
                "channel:web",
                Some(json!({"kind":"storefront"})),
                Some(json!({"kind":"pos"})),
            )
            .unwrap();
            new.record("settings-channel:pos", None, Some(json!({"x":1})))
                .unwrap();
            assert_eq!(json!(new), old);
        }
    }
}
