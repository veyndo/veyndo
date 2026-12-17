//! Exercise the real cursor, receipt replay and cart pricing with in-memory carts. No database or provider.
use super::{Approved, Batch, Journal, drive};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_checkout::domain::cart_quote::quote;
use veyndo_commerce_ir::{business::Release, digest};
use veyndo_core::{Result, bad, conflict, document::merge};
use veyndo_pricing::{catalog::Product, service::conversion::amount};
use veyndo_shop::{
    Settings,
    types::cart::{Item, StoredCart},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    #[serde(default)]
    items: Vec<Item>,
    cart_token: Option<String>,
    revision: Option<i64>,
}
#[derive(Deserialize)]
struct ProductWire {
    id: String,
    commerce: veyndo_catalog::types::product_fields::ProductFields,
    extra: Value,
}
fn products(release: &Release) -> Result<Vec<Product>> {
    release.offers.iter().map(|offer|{
        let p:ProductWire=serde_json::from_value(offer.product.clone()).map_err(|_|bad("Invalid trial product"))?;
        let fields=p.commerce;
        serde_json::from_value(json!({"id":p.id,"name":p.id,"category":"","description":"","extra":p.extra,
            "price":fields.price,"tax_rate":fields.tax_rate,"stock":fields.stock,"revision":1,
            "min_purchase":fields.min_purchase,"purchase_steps":fields.purchase_steps,
            "advanced_prices":[],"options":{},"media":[],"properties":{},"delivery_days":fields.delivery_days
        })).map_err(|_|bad("Invalid trial product fields"))
    }).collect()
}
struct Local {
    products: Vec<Product>,
    settings: Settings,
    currency: String,
    cart: Option<StoredCart>,
    saved: BTreeMap<String, (String, Value)>,
    calls: usize,
    stop: Option<usize>,
    choices: BTreeMap<String, Value>,
    decisions: usize,
    awaiting: Option<String>,
}
impl Journal for Local {
    async fn guard(&self, _: &Batch) -> Result<()> {
        if self.stop == Some(self.saved.len()) {
            return Err(conflict("Simulated interruption"));
        }
        Ok(())
    }
    async fn load(&self, key: &str, binding: &str) -> Result<Option<Value>> {
        match self.saved.get(key) {
            Some((tag, row)) if binding == tag => Ok(Some(row.clone())),
            Some(_) => Err(conflict("Receipt for a different call")),
            None => Ok(None),
        }
    }
    async fn save(&mut self, key: &str, binding: &str, row: &Value) -> Result<()> {
        if self
            .saved
            .insert(key.into(), (binding.into(), row.clone()))
            .is_some()
        {
            return Err(conflict("Repeated step"));
        }
        Ok(())
    }
    async fn decide(
        &mut self,
        _: &str,
        _: &super::Model,
        prompt: &Value,
        _: &Value,
    ) -> Result<Value> {
        let id = prompt
            .get("task")
            .and_then(Value::as_str)
            .ok_or(bad("Missing decision ID"))?;
        self.decisions += 1;
        self.choices.remove(id).ok_or_else(|| {
            self.awaiting = Some(id.to_owned());
            bad("Supply an offline decision fixture for this delegate")
        })
    }
    async fn dispatch(&mut self, _: &str, name: &str, args: &Value, _: bool) -> Result<Value> {
        if !matches!(name, "cart.create" | "cart.replace" | "cart.quote") {
            return Err(bad(
                "Offline rehearsal only supports native cart quotes. Use the private worker for other operations",
            ));
        }
        self.calls += 1;
        let input: Input =
            serde_json::from_value(args.clone()).map_err(|_| bad("Invalid cart call"))?;
        if name == "cart.create" {
            self.cart = Some(StoredCart {
                id: format!("basket{}", self.calls),
                tenant: "rehearsal".into(),
                token: format!("session{}", self.calls),
                revision: 1,
                status: "open".into(),
                data: serde_json::from_value(
                    json!({"items":[],"group":"consumer","currency":self.currency,"session":"trial",
                    "email":null,"buyer":null,"order":null,"company":null}),
                )
                .map_err(|_| bad("Invalid trial context"))?,
            });
        }
        let cart = self.cart.as_mut().ok_or(bad("Missing cart"))?;
        if name != "cart.create" && input.cart_token.as_ref() != Some(&cart.token) {
            return Err(bad("Wrong cart"));
        }
        match name {
            "cart.replace" if input.revision == Some(cart.revision) => {
                cart.data.items = input.items;
                cart.revision += 1;
            }
            "cart.create" | "cart.quote" => {}
            _ => return Err(bad("Unexpected trial action or stale revision")),
        }
        let mut result = quote(cart, &self.products, &self.settings)?;
        let currency = self.settings.currencies.selected(&self.currency)?;
        let price = result.get_mut("price").ok_or(bad("Missing price"))?;
        let total = price
            .get("totalPrice")
            .and_then(Value::as_f64)
            .ok_or(bad("Missing cart total"))?;
        let minor = amount(total, &currency.code, currency.scale)?.minor();
        merge(price, json!({"totalMinor":minor.to_string()}))?;
        Ok(result)
    }
}

/// Interrupt at every committed receipt, discard the cursor and start it again from the journal.
pub(crate) async fn run(source: Value, settings: Value) -> Result<Value> {
    rehearse(source, settings, None, json!({})).await
}

pub(crate) async fn rehearse(
    source: Value,
    settings: Value,
    mission: Option<Value>,
    choices: Value,
) -> Result<Value> {
    let settings = serde_json::from_value(settings).map_err(|_| bad("Invalid shop settings"))?;
    let (job, plans, mut local) = prepare(source, settings, mission, choices)?;
    for stop in 1..=job.calls + 9 {
        local.stop = Some(stop);
        match drive(&mut local, "offline", &job, &plans).await {
            Err(e) if e.1 == "Simulated interruption" && local.calls + local.decisions == stop => {}
            Err(e) => return Err(e),
            Ok(report) => {
                if !local.choices.is_empty()
                    || local.calls + local.decisions != stop - 1
                    || report.get("completed").and_then(Value::as_u64) != Some(local.calls as u64)
                {
                    return Err(conflict(
                        "Unused decision or duplicate dispatch after recovery",
                    ));
                }
                return Ok(
                    json!({"report":report,"dispatched":local.calls,"restarts":stop-1,
                    "decisionFixtures":local.decisions,"storage":"memory","pricing":"nativeCartQuote",
                    "database":false,"deadlineChecked":false,"model":false}),
                );
            }
        }
    }
    Err(conflict("Exceeded rehearsal bound"))
}

fn prepare(
    source: Value,
    settings: Settings,
    mission: Option<Value>,
    choices: Value,
) -> Result<(Approved, Vec<super::Plan>, Local)> {
    let package = crate::capabilities::programs::package(&source)?;
    let release: Release = serde_json::from_value(
        package
            .get("business")
            .cloned()
            .ok_or(bad("Business source required"))?,
    )
    .map_err(|_| bad("Invalid business release"))?;
    let mut batch = if let Some(spec) = mission {
        let scope = spec
            .get("scope")
            .and_then(Value::as_str)
            .ok_or(bad("Expected a mission scope"))?;
        json!({"scope":scope,"journeys":[],"mission":spec})
    } else {
        let journeys =
            veyndo_commerce_ir::trials::from_release("rehearsal", &release).map_err(bad)?;
        json!({"scope":"rehearsal","journeys":journeys,"sourceLock":digest(&source)})
    };
    merge(
        &mut batch,
        json!({"actor":"offline","channel":"default","locale":release.locale,"settingsRevision":0,"requestId":"offline"}),
    )?;
    let batch: Batch =
        serde_json::from_value(batch).map_err(|_| bad("Invalid trial or mission"))?;
    let plans = batch.plans(None)?;
    let job = Approved {
        digest: batch.review(&plans),
        calls: batch.capacity(&plans),
        batch,
    };
    let local = Local {
        products: products(&release)?,
        currency: release.currency,
        settings,
        cart: None,
        saved: BTreeMap::new(),
        calls: 0,
        stop: None,
        choices: serde_json::from_value(choices).map_err(|_| bad("Invalid decision fixtures"))?,
        decisions: 0,
        awaiting: None,
    };
    Ok((job, plans, local))
}

/// A missing choice is a branch point in the actual worker. Restart with each
/// permitted answer, including only choices reached on this particular path.
/// Never claim universal success for a partial search or a provider error.
pub(crate) async fn explore(
    source: Value,
    settings: Settings,
    mission: Value,
    require_all: bool,
) -> Result<Value> {
    let source_digest = digest(&source);
    let (job, plans, mut local) = prepare(source, settings, Some(mission), json!({}))?;
    let spec = job.batch.mission.as_ref().ok_or(bad("Mission required"))?;
    if spec
        .tasks
        .iter()
        .flat_map(|t| &t.options)
        .any(|o| !matches!(o.action, super::mission::Action::Basket { .. }))
    {
        return Err(bad("Preflight requires a basket-only mission"));
    }
    let mut pending = vec![BTreeMap::<String, Value>::new()];
    let (mut paths, mut passed, mut work, mut peak) = (0usize, 0usize, 0usize, 0usize);
    let mut success = None;
    let mut failure = None;
    let mut reached = BTreeMap::<_, usize>::new();
    for task in &spec.tasks {
        reached.insert(task.id.clone(), 0);
    }
    let mut evidence = Vec::new();
    while let Some(choices) = pending.pop() {
        local.choices.clone_from(&choices);
        local.awaiting = None;
        local.cart = None;
        local.saved.clear();
        local.calls = 0;
        local.decisions = 0;
        let result = drive(&mut local, "offline", &job, &plans).await;
        work += local.calls;
        if work > 2048 {
            return Err(bad(
                "Preflight exceeds 2048 simulated calls. Split the mission",
            ));
        }
        if let Some(id) = local.awaiting.take() {
            if result.is_ok() || choices.contains_key(&id) {
                return Err(conflict("Inconsistent branch"));
            }
            let task = spec
                .tasks
                .iter()
                .find(|t| t.id == id)
                .ok_or(bad("Unknown decision"))?;
            if paths + pending.len() + task.options.len() > 128 {
                return Err(bad(
                    "Preflight exceeds 128 reachable paths. Split the mission",
                ));
            }
            for option in task.options.iter().rev() {
                let mut next = choices.clone();
                next.insert(id.clone(), json!({"choice":option.id}));
                pending.push(next);
            }
            continue;
        }
        let report = result?;
        if !local.choices.is_empty() || local.decisions != choices.len() {
            return Err(conflict("Inconsistent decision replay"));
        }
        paths += 1;
        peak = peak.max(local.calls);
        for row in report
            .get("tasks")
            .and_then(Value::as_array)
            .ok_or(bad("No task evidence"))?
        {
            if row.get("state").and_then(Value::as_str) == Some("checked") {
                let key = row
                    .get("task")
                    .and_then(Value::as_str)
                    .ok_or(bad("Missing task"))?;
                *reached.get_mut(key).ok_or(bad("Unexpected task"))? += 1;
            }
        }
        let met = report
            .get("passed")
            .and_then(Value::as_bool)
            .ok_or(bad("Missing outcome"))?;
        let decision =
            json!({"choices":choices,"unmet":report.get("unmet"),"tasks":report.get("tasks")});
        evidence.push(digest(&decision));
        if met {
            passed += 1;
            success.get_or_insert(decision);
        } else {
            failure.get_or_insert(decision);
        }
    }
    if paths == 0 {
        return Err(conflict("No reachable outcomes"));
    }
    Ok(
        json!({"version":1,"businessDigest":source_digest,"missionDigest":job.digest,
        "evidenceDigest":digest(&json!(evidence)),"paths":paths,"passed":passed,"failed":paths-passed,
        "maxCallsObserved":peak,"reached":reached,"requireAll":require_all,
        "admissible":!require_all || passed==paths,"allPassed":passed==paths,
        "witness":success,"counterexample":failure,"pricing":"nativeCartQuote","model":false,
        "purchased":false,"published":false}),
    )
}

/// Keep the finite search off async worker threads. Admission is bounded even
/// when many reviewers submit large catalogues at once.
pub(crate) async fn preflight(
    source: Value,
    settings: std::sync::Arc<Settings>,
    mission: Value,
    require_all: bool,
) -> Result<Value> {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let slot = SLOTS
        .try_acquire()
        .map_err(|_| conflict("Preflight capacity in use"))?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        tokio::runtime::Handle::current().block_on(explore(
            source,
            (*settings).clone(),
            mission,
            require_all,
        ))
    })
    .await
    .map_err(|_| conflict("Unable to complete mission preflight"))?
}
