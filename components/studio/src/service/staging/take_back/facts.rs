//! What a person has to know before a release goes back and what no writer decides: open carts, runs of flows, bookings, agreements and values of apps. The numbers change while people buy, so they are shown and not approved.
use super::plan::State;
use super::{Opened, Plan};
use crate::ports::ReleaseHost;
use crate::service::staging::manifest;
use crate::service::staging::snapshot::Tx;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_checkout::store::references;
use veyndo_core::Result;
use veyndo_marketing::store::flow_jobs;

/// The units of one kind that change, by the name behind the kind.
fn changing<'a>(plan: &'a Plan, kind: &str) -> Vec<&'a str> {
    let steps = plan.steps.iter();
    steps
        .filter(|step| manifest::kind(&step.key) == kind)
        .filter(|step| plan.written.contains(&step.key) || step.state == State::Waits)
        .filter_map(|step| step.key.split_once(':').map(|(_, name)| name))
        .collect()
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// The facts of each unit.
pub(super) async fn read<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    opened: &Opened,
) -> Result<BTreeMap<String, Value>> {
    let Opened { past, own, plan } = opened;
    let mut found: BTreeMap<String, serde_json::Map<String, Value>> = BTreeMap::new();
    let mut add = |key: String, name: &str, value: Value| {
        found.entry(key).or_default().insert(name.to_owned(), value);
    };
    let price = |shop: &Value, key: &str| shop.get(key).and_then(|p| p.get("price")).cloned();
    let products: Vec<&str> = changing(plan, "product")
        .into_iter()
        .filter(|id| {
            let key = format!("product:{id}");
            price(own, &key) != price(&plan.values, &key)
        })
        .collect();
    if !products.is_empty() {
        for (id, carts) in references::product_carts(tx, t, &owned(&products)).await? {
            add(format!("product:{id}"), "carts", json!(carts));
        }
    }
    let offers = changing(plan, "offer");
    if !offers.is_empty() {
        // A line may state the offer without the prefix of its name.
        let bare = |id: &str| id.strip_prefix("offer:").unwrap_or(id).to_owned();
        let names = offers
            .iter()
            .flat_map(|id| [(*id).to_owned(), bare(id)])
            .collect::<Vec<_>>();
        let mut carts: BTreeMap<String, i64> = BTreeMap::new();
        for (stated, count) in references::offer_carts(tx, t, &names).await? {
            *carts.entry(bare(&stated)).or_default() += count;
        }
        for (id, count) in carts {
            add(format!("offer:offer:{id}"), "carts", json!(count));
        }
    }
    let flows = changing(plan, "flow");
    if !flows.is_empty() {
        for runs in flow_jobs::runs_since(tx, t, &owned(&flows), &past.created_at).await? {
            let count = json!({"done": runs.done, "waiting": runs.waiting});
            add(format!("flow:{}", runs.flow), "runs", count);
        }
    }
    let pools = changing(plan, "pool");
    if !pools.is_empty() {
        let total = |key: &str| plan.values.get(key)?.get("totalCapacity")?.as_i64();
        for (pool, booked) in host.booked(tx, t, &owned(&pools)).await? {
            let key = format!("pool:{pool}");
            if total(&key).is_some_and(|total| booked > total) {
                add(key, "booked", json!(booked));
            }
        }
    }
    for step in &plan.steps {
        if let Some(journey) = step
            .journey
            .as_ref()
            .filter(|journey| !journey.losses.is_empty())
        {
            add(step.key.clone(), "losses", json!(journey.losses));
        }
    }
    let sold = ["model", "offer", "settings"];
    let concerned = plan
        .written
        .iter()
        .filter(|key| sold.contains(&manifest::kind(key)));
    let concerned: Vec<String> = concerned.cloned().collect();
    for (key, consequences) in host
        .consequences(tx, t, &concerned, &plan.values, own)
        .await?
    {
        let agreements = consequences.get("agreements").and_then(Value::as_array);
        if let Some(agreements) = agreements.filter(|agreements| !agreements.is_empty()) {
            add(key, "agreements", json!(agreements));
        }
    }
    Ok(found
        .into_iter()
        .map(|(key, facts)| (key, facts.into()))
        .collect())
}

/// The models the shop sells in another version then.
pub(super) fn sales<H: ReleaseHost>(host: &H, own: &Value, after: &Value) -> Result<Value> {
    let sales = host.sales(own, after)?;
    Ok(sales
        .into_iter()
        .map(|(model, from, to)| json!({"model": model, "from": from, "to": to}))
        .collect())
}
