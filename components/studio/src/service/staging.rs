//! Private cloned shops: clone, snapshot, reviewed diff and selective atomic release of changes. The server lends app installation, record saves, flow checks and settings guards through the release port.
use crate::domain::staging_access as access;
use crate::store::{staging_release as db, unit_names};
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use veyndo_core::document::{merge, view};
use veyndo_core::store::environments::{owned_stage as owned_on, parent};
use veyndo_core::{RequestContext, Result, State, bad, hash};
use veyndo_identity::merchant;
use veyndo_identity::store::shop_reads::actor_names;
use veyndo_orders::store::company::lock as lock_company;
use veyndo_shop::store::languages;
mod clone;
mod final_config;
mod manifest;
mod meet;
mod origins;
pub mod package;
mod products;
mod release;
mod snapshot;
mod take_back;
pub use clone::{create, create_preview};
pub use manifest::{contents, record};
pub use meet::{How, Outcome, Place, Sides, place};
pub use origins::{KEY as ORIGIN, named as origin_units};
pub use release::{LIMIT, REQUEST, release};
pub use snapshot::{Tx, product_content, snapshot};
pub use take_back::{review as review_take_back, take_back};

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

    /// Leaves a unit out that neither shop has any more.
    pub fn forget(&mut self, key: &str) {
        for shop in [&mut self.stage, &mut self.live] {
            if let Some(units) = shop.as_object_mut() {
                units.remove(key);
            }
        }
    }

    /// Whether the sandbox changed a unit since the baseline. A unit that both shops hold alike and the baseline never
    /// recorded was there before its kind became reviewable, so it is no change. Neither is another number of the same offer.
    fn changed(&self, key: &str, value: &Value, live: Option<&Value>) -> bool {
        match self.stage.get(key) {
            Some(known) if key.starts_with("offer:") => {
                meet::content(key, known) != meet::content(key, value)
            }
            Some(known) => known != value,
            None => self.live.get(key).is_some() || live != Some(value),
        }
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
/// The live shop's environments and recent releases.
pub async fn list(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    let t = live(&a, &h).await?;
    let rows = db::environments(&a, &t).await?;
    Ok(Json(json!({
        "live": t,
        "environments": rows.iter().map(|r|json!({"id":r.tenant,"name":r.name,"createdAt":r.created_at})).collect::<Vec<_>>(),
        "releases": history(&a, &h, &t).await?,
    })))
}
/// How many units a release in the history names; it counts the others.
const NAMED: usize = 5;
/// The first units of a release the reader may see.
fn named<'r>(h: &RequestContext, release: &'r db::ReleaseRecord) -> Vec<&'r str> {
    let keys = release.selections.as_ref().and_then(Value::as_array);
    keys.into_iter()
        .flatten()
        .take(NAMED)
        .filter_map(Value::as_str)
        .filter(|key| access::can_read(h, key))
        .collect()
}
/// The recent releases of the live shop. One that was taken back says by whom, and the one that did it says of which.
/// `names` holds what the first units are called today.
pub async fn history(a: &State, h: &RequestContext, t: &str) -> Result<Vec<Value>> {
    let releases = db::releases(a, t).await?;
    let units: Vec<&str> = releases
        .iter()
        .flat_map(|release| named(h, release))
        .collect();
    let units = unit_names::read(a, h, t, &units).await?;
    let actors: Vec<String> = releases
        .iter()
        .map(|release| release.actor.clone())
        .collect();
    let names = actor_names(a, t, &actors).await?;
    let taken = |id: &str| {
        // The release that takes one back is younger, so it is among the recent ones too.
        let next = take_back::next_link(id);
        let by = releases.iter().find(|release| release.id == next)?;
        Some(
            json!({"id": by.id, "at": by.created_at, "by": names.get(&by.actor).unwrap_or(&by.actor)}),
        )
    };
    Ok(releases
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "environment": r.environment,
                "selections": r.selections,
                "createdAt": r.created_at,
                "actor": r.actor,
                "recorded": r.recorded,
                "names": named(h, r).into_iter().filter_map(|key| Some((key, units.get(key)?))).collect::<BTreeMap<_, _>>(),
                "takesBack": take_back::taken_link(&r.id),
                "takenBack": taken(&r.id),
            })
        })
        .collect())
}
/// What a person needs beside the units of a shop to read them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reading {
    main_locale: Option<String>,
    /// The currency of prices that name none.
    currency: String,
    /// The locales by the ids texts are stored under.
    languages: BTreeMap<String, String>,
}
async fn reading(tx: &mut snapshot::Tx<'_>, shop: &Value) -> Result<Reading> {
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Terms {
        main_locale: Option<String>,
        currencies: Prices,
    }
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Prices {
        pricing_currency: Option<String>,
    }
    let terms: Terms = shop.get("settings").map(view).unwrap_or_default();
    Ok(Reading {
        main_locale: terms.main_locale,
        currency: terms
            .currencies
            .pricing_currency
            .unwrap_or_else(|| "EUR".into()),
        languages: languages::registered(tx).await?,
    })
}
/// The readable changes of a sandbox against its baseline, with live conflicts.
pub async fn diff(
    host: &impl crate::ports::ReleaseHost,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let a = host.core();
    let t = live(a, &h).await?;
    let base: Baseline = view(&owned(a, &t, &id).await?);
    let mut tx = a.db.begin().await?;
    lock_company(&mut tx, &t).await?;
    lock_company(&mut tx, &id).await?;
    let current = snapshot(host, &mut tx, &id).await?;
    let actual = snapshot(host, &mut tx, &t).await?;
    let mut changed = vec![];
    for (key, value) in current.as_object().unwrap() {
        if access::can_read_unit(&h, key, &current)? && base.changed(key, value, actual.get(key)) {
            changed.push(key.clone());
        }
    }
    // What a change means for the agreements already made is counted in the same transaction.
    let mut consequences = host
        .consequences(&mut tx, &t, &changed, &current, &actual)
        .await?;
    let mut changes = vec![];
    let shown = (&current, &actual);
    let numbers = release::numbers(&actual);
    for key in &changed {
        let value = &current[key];
        let there = actual.get(key);
        let mut change = json!({"key":key,"before":access::before(&h,key,&base.stage,&current),"after":value,"digest":hash(&host.canonical(value)),"live":release::live_digest(host,there),"conflict":there!=base.live.get(key)});
        // What a release makes of it where that is not simply what the sandbox has.
        if access::sees_both(&h, key, &current, &actual)? {
            let met = release::onto_live(host, &t, key, shown, &base, None);
            if let Some(met) = met.met {
                merge(&mut change, json!({"merge":met}))?;
            }
        }
        if key.starts_with("product:")
            && let Some(number) = release::product_number(value)
            && let Some(other) = numbers.get(number).filter(|other| *other != key)
            && current.get(*other).is_none()
        {
            merge(&mut change, json!({"taken":{"number":number,"by":other}}))?;
        }
        if let Some(found) = consequences.remove(key) {
            merge(&mut change, found)?;
        }
        if key.starts_with(ORIGIN) {
            let parts = origin_units(value).into_iter().map(|unit| unit.key);
            let needs: Vec<String> = parts.filter(|part| changed.contains(part)).collect();
            merge(&mut change, json!({"needs":needs}))?;
        }
        changes.push(change);
    }
    let mut found = json!(reading(&mut tx, &current).await?);
    merge(
        &mut found,
        json!({"environment":id,"limit":LIMIT,"changes":changes,"excluded":["inventory","customers","orders","agreements","bookings","payments","credentials","observations","b2b-employees","b2b-spending","b2b-approvals","b2b-quotes","b2b-lists"]}),
    )?;
    Ok(Json(found))
}

#[cfg(test)]
mod tests {
    use super::Baseline;
    use serde_json::json;
    use veyndo_core::document::view;

    #[test]
    fn a_unit_the_baseline_never_recorded_is_a_change_only_where_the_shops_differ() {
        let base: Baseline = view(&json!({"stage":{"pool:a":1},"live":{"pool:a":1,"pool:b":1}}));
        assert!(!base.changed("pool:a", &json!(1), Some(&json!(2))));
        assert!(base.changed("pool:a", &json!(2), Some(&json!(2))));
        assert!(!base.changed("model:x@1.0.0", &json!(1), Some(&json!(1))));
        assert!(base.changed("model:x@1.0.0", &json!(1), Some(&json!(2))));
        assert!(base.changed("model:x@1.0.0", &json!(1), None));
        // The baseline knows the live side, so the sandbox added it.
        assert!(base.changed("pool:b", &json!(1), Some(&json!(1))));
    }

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
