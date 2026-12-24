//! A release goes back in one step: the shop holds what it held before, later changes of people stay, and what the release added is switched off. It is a release of its own, with a manifest, and can be taken back again. The review runs the same writers and writes nothing.
use super::manifest::{self, Recorded};
use super::meet::moved;
use super::release::{actor, admit_channels, admit_numbers, lock_units, write};
use super::snapshot::{Tx, live_asset_urls, snapshot};
use super::{Baseline, Reading, live, origins, products, reading};
use crate::domain::staging_access as access;
use crate::ports::{ReleaseHost, ReleasePath, Sale, Source};
use crate::store::staging_documents::limit_waiting;
use crate::store::{release_manifests as records, staging_clone as clone, staging_release as db};
use crate::types::events::ReleasePublished;
use apps::Way;
use plan::{Ask, State, Step, Unit, settled};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::{merge, view};
use veyndo_core::document_merge::{Decisions, Met};
use veyndo_core::document_release::child;
use veyndo_core::store::history_context::context;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, hash};
use veyndo_identity::permit;
use veyndo_identity::store::shop_reads::actor_names;
use veyndo_runtime::tenant_scope::{Scope, scoped};

mod apps;
mod facts;
mod plan;

/// `POST /api/releases/{id}/take-back/review`.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Review {
    decisions: Decisions,
    keep: BTreeSet<String>,
    apps: BTreeMap<String, Way>,
}

/// `POST /api/releases/{id}/take-back`: the review a person approved, by its digest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approved {
    approve: bool,
    digest: String,
    #[serde(default)]
    decisions: Decisions,
    #[serde(default)]
    keep: BTreeSet<String>,
    #[serde(default)]
    apps: BTreeMap<String, Way>,
}

/// The release a chain of taking back starts with, and how often it went back and forth: `R` is link 0, `R~1` takes `R`
/// back, `R~2` takes `R~1` back. The ids of releases are hexadecimal, so the sign occurs nowhere else.
fn link(id: &str) -> (&str, u32) {
    id.split_once('~')
        .and_then(|(first, link)| Some((first, link.parse().ok()?)))
        .unwrap_or((id, 0))
}

/// The id of the release that takes this one back.
pub(super) fn next_link(id: &str) -> String {
    let (first, link) = link(id);
    format!("{first}~{}", link + 1)
}

/// The id of the release this one takes back.
pub(super) fn taken_link(id: &str) -> Option<String> {
    match link(id) {
        (_, 0) => None,
        (first, 1) => Some(first.to_owned()),
        (first, link) => Some(format!("{first}~{}", link - 1)),
    }
}

/// A release with the shop before and after it.
struct Past {
    id: String,
    /// The sandbox it came from, if this installation still knows it.
    stage: Option<String>,
    created_at: String,
    /// What it changed.
    keys: BTreeSet<String>,
    /// The inputs a person selected for it.
    inputs: Vec<String>,
    before: Value,
    released: Value,
}

/// Reads a release from the history of the shop. `None`: no contents are recorded for it.
async fn past(tx: &mut Tx<'_>, t: &str, id: &str) -> Result<Option<Past>> {
    let Some(stored) = records::manifest(tx, t, id).await? else {
        return Ok(None);
    };
    if stored.origin != manifest::RELEASE {
        return Err(bad("Only a release can be taken back"));
    }
    let after = manifest::decode(&stored.document)?;
    let Some(parent) = after.parent else {
        return Ok(None);
    };
    let Some(parent) = records::manifest(tx, t, &parent.id).await? else {
        return Ok(None);
    };
    let by_key = |units: Vec<manifest::Unit>| -> BTreeMap<String, String> {
        units
            .into_iter()
            .map(|unit| (unit.key, unit.digest))
            .collect()
    };
    let before = by_key(manifest::decode(&parent.document)?.units);
    let released = by_key(after.units);
    let keys: BTreeSet<String> = before
        .keys()
        .chain(released.keys())
        .filter(|key| before.get(*key) != released.get(*key))
        .cloned()
        .collect();
    // What the shop sold is read from its models, offers and settings together.
    let concerns = |key: &str| {
        keys.contains(key) || ["model", "offer", "settings", "app"].contains(&manifest::kind(key))
    };
    let shops = [&before, &released].into_iter().flatten();
    let wanted: BTreeSet<String> = shops
        .filter(|(key, _)| concerns(key))
        .map(|(_, digest)| digest.clone())
        .collect();
    let wanted: Vec<String> = wanted.into_iter().collect();
    let mut values = BTreeMap::new();
    for (digest, text) in records::values(tx, t, &wanted).await? {
        let value: Value = serde_json::from_str(&text).map_err(|_| bad("Invalid unit"))?;
        values.insert(digest, value);
    }
    let shop = |units: &BTreeMap<String, String>| -> Value {
        units
            .iter()
            .filter(|(key, _)| concerns(key))
            .filter_map(|(key, digest)| Some((key.clone(), values.get(digest)?.clone())))
            .collect::<Map<_, _>>()
            .into()
    };
    let register = records::release(tx, t, id).await?;
    let (stage, selections) = register.unzip();
    let inputs = selections.as_ref().and_then(Value::as_array);
    let inputs = inputs.into_iter().flatten().filter_map(Value::as_str);
    Ok(Some(Past {
        id: id.to_owned(),
        stage,
        created_at: stored.created_at,
        inputs: inputs
            .filter(|key| key.starts_with("input:") && !keys.contains(*key))
            .map(str::to_owned)
            .collect(),
        before: shop(&before),
        released: shop(&released),
        keys,
    }))
}

/// Everything taking a release back does, decided and not yet written.
struct Plan {
    steps: Vec<Step>,
    /// The units of the shop as they are then.
    values: Value,
    /// The units a writer is called for.
    written: Vec<String>,
}

impl Plan {
    fn waiting(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter().filter(|step| step.state == State::Waits)
    }

    /// Every unit that is another one then.
    fn changed(&self) -> Vec<String> {
        let forgotten = self.forgotten().map(|step| step.key.clone());
        self.written.iter().cloned().chain(forgotten).collect()
    }

    fn forgotten(&self) -> impl Iterator<Item = &Step> {
        self.steps
            .iter()
            .filter(|step| step.state == State::Forgotten)
    }

    /// The apps that go back to an earlier version; their records change with them.
    fn returning(&self) -> impl Iterator<Item = &apps::Journey> {
        let back = self.steps.iter().filter(|step| step.state == State::Back);
        back.filter_map(|step| step.journey.as_ref())
    }

    /// The release of the plan: what a person approved is this and nothing else.
    fn digest<H: ReleaseHost>(&self, host: &H, past: &Past, own: &Value, ask: &Ask) -> String {
        let of = |value: Option<&Value>| hash(&host.canonical(value.unwrap_or(&Value::Null)));
        let units: Map<String, Value> = self
            .steps
            .iter()
            .map(|step| {
                let unit = json!({
                    "now": of(own.get(&step.key)),
                    "after": of(step.after.as_ref()),
                    "state": step.state,
                    // Values an app loses are gone for good, so a person agrees to exactly these.
                    "losses": step.journey.as_ref().map(|journey| &journey.losses),
                });
                (step.key.clone(), unit)
            })
            .collect();
        let bound = json!({
            "release": past.id,
            "units": units,
            "decisions": ask.decisions,
            "keep": ask.keep,
            "apps": ask.apps,
        });
        hash(&host.canonical(&bound))
    }
}

/// Decides every unit the release changed.
async fn decide<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    past: &Past,
    own: &Value,
    ask: &Ask,
) -> Result<Plan> {
    let unit = |key| Unit {
        key,
        before: past.before.get(key),
        released: past.released.get(key),
        own: own.get(key),
    };
    let mut steps = Vec::with_capacity(past.keys.len());
    let mut values = own.clone();
    let mut put = |step: Step| {
        if let (Some(after), Some(values)) = (&step.after, values.as_object_mut()) {
            values.insert(step.key.clone(), after.clone());
        }
        steps.push(step);
    };
    let (apps, others): (Vec<&String>, Vec<&String>) =
        past.keys.iter().partition(|key| key.starts_with("app:"));
    // The packages the shop runs then.
    let mut packages: Map<String, Value> = [&past.released, own]
        .into_iter()
        .filter_map(Value::as_object)
        .flatten()
        .filter(|(key, _)| key.starts_with("app:"))
        .map(|(key, package)| (key.clone(), package.clone()))
        .collect();
    let mut journeys = Vec::new();
    for key in apps {
        let step = apps::decide(host, tx, t, unit(key), ask).await?;
        if step.state == State::Back {
            journeys.extend(step.journey.clone());
        }
        if let Some(package) = &step.after {
            packages.insert(key.clone(), package.clone());
        }
        put(step);
    }
    let packages = Value::Object(packages);
    let rests = |key: &str| {
        let app = key.split(':').nth(1).unwrap_or_default();
        let package = packages.get(format!("app:{app}"));
        package.is_some_and(|package| package.get("active") == Some(&Value::Bool(false)))
    };
    for key in others {
        let stated = unit(key);
        put(if key.starts_with("appdata:") && rests(key) {
            // An app that is switched off keeps its records as they are, and nobody can write them.
            Step::new(key, State::Stays, stated.own.cloned()).because("app")
        } else if key.starts_with("appdata:") {
            apps::decide_record(host, stated, ask, (&packages, &journeys))?
        } else {
            plan::decide(host, stated, ask, &packages)?
        });
    }
    name_earlier_versions(host, past, own, ask, (&mut steps, &mut values))?;
    let listed: BTreeSet<&String> = steps.iter().map(|step| &step.key).collect();
    if let Some(other) = ask.keep.iter().find(|key| !listed.contains(key)) {
        return Err(bad(format!("{other} is no change of this release")));
    }
    let changes = |step: &&Step| {
        matches!(
            step.state,
            State::Back | State::Off | State::Merged | State::Sells
        ) && step.after.as_ref() != own.get(&step.key)
    };
    let mut written: Vec<String> = steps
        .iter()
        .filter(changes)
        .map(|s| s.key.clone())
        .collect();
    written.sort();
    Ok(Plan {
        steps,
        values,
        written,
    })
}

/// A model no setting names is sold in its highest version, which stays published. Its earlier version is on sale again
/// only when the settings name it, unless a person leaves the settings as they are.
fn name_earlier_versions<H: ReleaseHost>(
    host: &H,
    past: &Past,
    own: &Value,
    ask: &Ask,
    (steps, values): (&mut Vec<Step>, &mut Value),
) -> Result<()> {
    let again = host.sold_again((&past.before, &past.released), own, values)?;
    if again.is_empty() {
        return Ok(());
    }
    if ask.keep.contains("settings") {
        if !steps.iter().any(|step| step.key == "settings") {
            steps.push(Step::new(
                "settings",
                State::Left,
                own.get("settings").cloned(),
            ));
        }
        return Ok(());
    }
    let named = again
        .into_iter()
        .map(|(id, version)| json!({"id": id, "version": version}));
    let Some(settings) = values.get_mut("settings") else {
        return Ok(());
    };
    match settings
        .get_mut("activeBusinessModels")
        .and_then(Value::as_array_mut)
    {
        Some(models) => models.extend(named),
        None => merge(
            settings,
            json!({"activeBusinessModels": named.collect::<Value>()}),
        )?,
    }
    let after = Some(settings.clone());
    match steps.iter_mut().find(|step| step.key == "settings") {
        // A waiting place of the settings is decided first; the version is named with the next look.
        Some(step) if step.state == State::Waits => {}
        Some(step) => {
            step.after = after;
            if matches!(step.state, State::Same | State::Kept) {
                step.state = State::Sells;
            }
        }
        None => steps.push(Step::new("settings", State::Sells, after)),
    }
    Ok(())
}

/// The shop and everything it takes to take a release of it back.
struct Opened {
    past: Past,
    own: Value,
    plan: Plan,
}

/// Takes the locks of a release, reads the shop and decides.
async fn open<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    past: Past,
    ask: &Ask,
) -> Result<Opened> {
    let mut keys: Vec<String> = past.keys.iter().cloned().collect();
    keys.sort();
    // A release that came with the shop from another installation has no sandbox here.
    let stage = past.stage.as_deref().unwrap_or(t);
    lock_units(host, tx, t, stage, &keys).await?;
    let own = snapshot(host, tx, t).await?;
    let plan = decide(host, tx, t, &past, &own, ask).await?;
    Ok(Opened { past, own, plan })
}

/// Whether the person may see a unit in every form taking it back shows.
fn sees(h: &RequestContext, key: &str, opened: &Opened) -> Result<bool> {
    let Opened { past, own, .. } = opened;
    for shop in [&past.before, &past.released, own] {
        if shop.get(key).is_some() && !access::can_read_unit(h, key, shop)? {
            return Ok(false);
        }
    }
    Ok(access::can_read(h, key))
}

/// Whether the plan is only tried or carried out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Review,
    Action,
}

/// Writes the plan through the writers of a release and refuses whatever came out differently. A review asks for what can
/// refuse a product the shop has and leaves writing it to the action.
async fn carry_out<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    t: &str,
    opened: &Opened,
    purpose: Purpose,
) -> Result<Value> {
    let Opened { own, plan, .. } = opened;
    for key in plan.changed() {
        access::permit(h, std::slice::from_ref(&key))
            .map_err(|refusal| refusal.or_at(|| child("/release/unit", &key)))?;
    }
    for key in plan.written.iter().filter(|key| key.starts_with("flow:")) {
        host.authorize_flow(h, &plan.values[key])
            .map_err(|refusal| refusal.or_at(|| child("/release/unit", key)))?;
    }
    admit_channels(&plan.written, &plan.values, own)?;
    admit_numbers(&plan.written, &plan.values, own)?;
    let shops = ReleasePath {
        live: t,
        from: Source::History,
    };
    let only_asked = |key: &String| {
        purpose == Purpose::Review && key.starts_with("product:") && own.get(key).is_some()
    };
    let (asked, written): (Vec<String>, Vec<String>) =
        plan.written.iter().cloned().partition(only_asked);
    let (values, mut unused) = ((&plan.values, own), Baseline::default());
    write(host, tx, h, shops, &written, values, &mut unused).await?;
    products::admit(tx, t, &plan.values, &asked).await?;
    for step in plan.forgotten() {
        origins::forget(tx, t, &step.key).await?;
    }
    let published = snapshot(host, tx, t).await?;
    still_sold(host, tx, t, plan, own).await?;
    as_decided(plan, own, &published, &asked)?;
    Ok(published)
}

/// Refuses to take a product out of the shop while a model on sale takes its price from it: a later release sells it, or a
/// person does.
async fn still_sold<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    plan: &Plan,
    own: &Value,
) -> Result<()> {
    let active = |shop: &Value, key: &str| {
        let switch = shop.get(key).and_then(|product| product.get("active"));
        switch == Some(&Value::Bool(true))
    };
    let products = plan
        .written
        .iter()
        .filter(|key| key.starts_with("product:"));
    let mut leaving = products.filter(|key| active(own, key) && !active(&plan.values, key));
    let Some(first) = leaving.next() else {
        return Ok(());
    };
    let leaving: Vec<&String> = std::iter::once(first).chain(leaving).collect();
    for (model, needs) in host.sold_with(tx, t, &plan.values).await? {
        if let Some(product) = leaving.iter().find(|key| needs.contains(**key)) {
            return Err(Error::conflict_at(
                &child("/release/needed", product),
                format!(
                    "Business model {model} is on sale and needs this product; leave the product as it is"
                ),
            ));
        }
    }
    Ok(())
}

/// Compares the shop with the plan: every unit of the release holds what was decided, and no other one changed. `asked`
/// are the units a review did not write.
fn as_decided(plan: &Plan, own: &Value, published: &Value, asked: &[String]) -> Result<()> {
    let asked: BTreeSet<&String> = asked.iter().collect();
    let decided: BTreeMap<&str, &Step> = plan
        .steps
        .iter()
        .map(|step| (step.key.as_str(), step))
        .collect();
    let converted: Vec<String> = plan
        .returning()
        .map(|journey| format!("appdata:{}:", journey.app))
        .collect();
    let units = [own, published].into_iter().filter_map(Value::as_object);
    let keys: BTreeSet<&String> = units.flat_map(Map::keys).collect();
    for key in keys {
        let there = published.get(key);
        let holds = match decided.get(key.as_str()) {
            Some(_) if asked.contains(key) => true,
            Some(step) if step.state == State::Forgotten => there.is_none(),
            Some(step) => {
                there.map(|value| settled(key, value))
                    == step.after.as_ref().map(|value| settled(key, value))
            }
            None if converted.iter().any(|app| key.starts_with(app)) => true,
            None => own.get(key) == there,
        };
        if !holds {
            return Err(Error::conflict_at(
                &child("/release/takeback", key),
                format!("{key} would not be what it was; nothing was changed"),
            ));
        }
    }
    Ok(())
}

/// The sandbox a release came from still has what was taken back. Its baseline moves with the shop, so the comparison lists
/// the change again and a person can correct and release it.
async fn move_baseline<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    (t, stage): (&str, &str),
    (own, published): (&Value, &Value),
) -> Result<()> {
    let mut base: Baseline = view(&db::baseline(tx, stage, t).await?);
    let units = [own, published].into_iter().filter_map(Value::as_object);
    let keys: BTreeSet<&String> = units.flat_map(Map::keys).collect();
    for key in keys {
        let (now, then) = (own.get(key), published.get(key));
        if now == then {
            continue;
        }
        let Some(then) = then else {
            base.forget(key);
            continue;
        };
        // What somebody changed in the live shop after the sandbox last met it stays a change it has not seen.
        let known = base.live.get(key);
        let after = known.map(|known| moved(host, key, known, (now, then), published));
        let there = |value: &Value| {
            let mut value = value.clone();
            live_asset_urls(&mut value, stage);
            value
        };
        let (now, then) = (now.map(there), there(then));
        let staged = base.stage.get(key);
        let staged = staged.map(|known| moved(host, key, known, (now.as_ref(), &then), published));
        base.record(key, staged, after)?;
    }
    clone::set_baseline(tx, stage, &json!(base)).await
}

/// The release that took this one back.
pub(super) async fn taken(tx: &mut Tx<'_>, t: &str, id: &str) -> Result<Option<records::Stored>> {
    records::manifest(tx, t, &next_link(id)).await
}

/// Who took a release back, and when. Somebody who is no member of the shop keeps the ID.
pub(super) async fn taken_by(
    a: &veyndo_core::State,
    t: &str,
    by: &records::Stored,
) -> Result<Value> {
    let names = actor_names(a, t, std::slice::from_ref(&by.actor)).await?;
    let person = names.get(&by.actor).unwrap_or(&by.actor);
    Ok(json!({"id": by.id, "at": by.created_at, "by": person}))
}

fn missing() -> Error {
    Error(
        StatusCode::NOT_FOUND,
        "No contents are recorded for this release".into(),
    )
}

/// What a person looks at before a release goes back.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Looked<'a> {
    release: &'a str,
    state: &'static str,
    created_at: &'a str,
    /// Names exactly this plan; the approval repeats it.
    digest: String,
    /// How many units wait for a choice.
    open: usize,
    units: Vec<Shown<'a>>,
    /// Inputs of the release that keep their present value.
    inputs: &'a [String],
    sells: Vec<Sale>,
    written: usize,
    #[serde(flatten)]
    reading: Reading,
    /// Why it cannot go back as it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked: Option<Value>,
}

/// One unit as the review shows it. Whoever may not read it learns only that it is concerned.
#[derive(Serialize)]
struct Shown<'a> {
    key: &'a str,
    state: State,
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
    #[serde(flatten)]
    contents: Option<Contents<'a>>,
}

#[derive(Serialize)]
struct Contents<'a> {
    /// The unit in the shop now.
    before: Option<&'a Value>,
    /// The unit after the release went back.
    after: Option<&'a Value>,
    merge: Option<&'a Met>,
    facts: Option<Value>,
}

/// `POST /api/releases/{id}/take-back/review`: what would happen, down to the refusal of a writer. Everything is rolled back.
pub async fn review<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    v: Value,
) -> Result<Value> {
    let a = host.core();
    permit(&h, "environments.manage")?;
    let t = live(a, &h).await?;
    let asked: Review = serde_json::from_value(v).map_err(|_| bad("Invalid review"))?;
    let ask = Ask {
        decisions: asked.decisions,
        keep: asked.keep,
        apps: asked.apps,
    };
    // A release belongs to the live shop and its sandbox alike, as when it was made.
    scoped(Scope::System, look(host, &h, &t, &id, &ask)).await
}

async fn look<H: ReleaseHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    id: &str,
    ask: &Ask,
) -> Result<Value> {
    let mut tx = host.core().db.begin().await?;
    context(&mut tx, h, "staging.takeback").await?;
    limit_waiting(&mut tx).await?;
    if let Some(by) = taken(&mut tx, t, id).await? {
        tx.commit().await?;
        let by = taken_by(host.core(), t, &by).await?;
        return Ok(json!({"release": id, "state": "taken", "takenBack": by, "units": []}));
    }
    let Some(past) = past(&mut tx, t, id).await? else {
        if records::release(&mut tx, t, id).await?.is_none() {
            return Err(missing());
        }
        return Ok(json!({"release": id, "state": "notRecorded", "units": []}));
    };
    let opened = open(host, &mut tx, t, past, ask).await?;
    let Opened { past, own, plan } = &opened;
    let mut found = facts::read(host, &mut tx, t, &opened).await?;
    let reading = reading(&mut tx, own).await?;
    let mut units = Vec::with_capacity(plan.steps.len());
    for step in &plan.steps {
        let key = &step.key;
        let seen = sees(h, key, &opened)?;
        units.push(Shown {
            key,
            state: step.state,
            reason: step.reason,
            hidden: !seen,
            contents: seen.then(|| Contents {
                before: own.get(key),
                after: step.after.as_ref(),
                merge: step.met.as_ref(),
                facts: found.remove(key),
            }),
        });
    }
    let open = plan.waiting().count();
    // What waits is decided first; the writers are asked about the shop a person chose.
    let refusal = if open > 0 {
        None
    } else if let Err(refusal) = admit(h, &opened) {
        Some(refusal)
    } else {
        let tried = carry_out(host, &mut tx, h, t, &opened, Purpose::Review);
        tried.await.err()
    };
    let answer = json!(Looked {
        release: id,
        state: "possible",
        created_at: &past.created_at,
        digest: plan.digest(host, past, own, ask),
        open,
        units,
        inputs: &past.inputs,
        sells: host.sales(own, &plan.values)?,
        written: plan.changed().len(),
        reading,
        blocked: refusal
            .as_ref()
            .map(|refusal| blocked(refusal, &plan.changed())),
    });
    tx.rollback().await?;
    Ok(answer)
}

/// The refusal of a writer with the unit it comes from, if a person can leave that one as it is: it is one of the
/// `changed` ones.
fn blocked(refusal: &Error, changed: &[String]) -> Value {
    let pointer = refusal.pointer().unwrap_or_default();
    let name = |reason: &str| {
        pointer
            .strip_prefix(reason)
            .map(|n| n.replace("~1", "/").replace("~0", "~"))
    };
    let stated = [
        "/release/unit/",
        "/release/needed/",
        "/release/takeback/",
        "/release/number/",
        "/release/file/",
    ]
    .into_iter()
    .find_map(name);
    let unit = refusal.unit().map(str::to_owned).or(stated);
    let unit = unit.filter(|unit| changed.contains(unit));
    json!({"unit": unit, "pointer": pointer, "detail": refusal.1, "status": refusal.0.as_u16()})
}

/// Refuses to act on a plan with a place nobody decided or a unit the person cannot see.
fn admit(h: &RequestContext, opened: &Opened) -> Result<()> {
    let plan = &opened.plan;
    let changed = plan.changed();
    for step in &plan.steps {
        let concerned = step.state == State::Waits || changed.contains(&step.key);
        if concerned && !sees(h, &step.key, opened)? {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "This release changed something your role may not see; leave it as it is or ask somebody who may".into(),
            )
            .at(&child("/release/unit", &step.key)));
        }
    }
    let waiting: Vec<_> = plan.waiting().filter_map(|step| step.met.clone()).collect();
    if !waiting.is_empty() {
        return Err(Error::merge(waiting));
    }
    if let Some(app) = plan.waiting().next() {
        return Err(Error::conflict_at(
            &child("/release/values", &app.key),
            format!(
                "{} would lose values its earlier version does not know; say whether it goes back or stays",
                app.key
            ),
        ));
    }
    Ok(())
}

/// `POST /api/releases/{id}/take-back`: does what the review showed, or nothing.
pub async fn take_back<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    v: Value,
) -> Result<Value> {
    let a = host.core();
    permit(&h, "environments.manage")?;
    let t = live(a, &h).await?;
    let approved: Approved =
        serde_json::from_value(v).map_err(|_| bad("Invalid request to take a release back"))?;
    if !approved.approve {
        return Err(bad("Look at what comes back and approve it"));
    }
    let ask = Ask {
        decisions: approved.decisions,
        keep: approved.keep,
        apps: approved.apps,
    };
    let what = (id.as_str(), approved.digest.as_str());
    scoped(Scope::System, act(host, &h, &t, what, &ask)).await
}

async fn act<H: ReleaseHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    (id, digest): (&str, &str),
    ask: &Ask,
) -> Result<Value> {
    let mut tx = host.core().db.begin().await?;
    context(&mut tx, h, "staging.takeback").await?;
    let past = past(&mut tx, t, id).await?.ok_or_else(missing)?;
    let opened = open(host, &mut tx, t, past, ask).await?;
    // Asked under the locks: of two people who take the same release back, the second one finds this link.
    if taken(&mut tx, t, id).await?.is_some() {
        return Err(Error::conflict_at(
            &child("/release/taken", &next_link(id)),
            "This release was taken back already".into(),
        ));
    }
    let Opened { past, own, plan } = &opened;
    if plan.digest(host, past, own, ask) != digest {
        return Err(Error::conflict_at(
            &child("/release/looked", id),
            "The shop changed since you looked; look again".into(),
        ));
    }
    admit(h, &opened)?;
    let changed = plan.changed();
    if changed.is_empty() {
        return Err(Error::conflict_at(
            &child("/release/nothing", id),
            "Nothing of this release goes back".into(),
        ));
    }
    let actor = actor(h);
    manifest::record_live(host, &mut tx, t, own, actor).await?;
    let published = carry_out(host, &mut tx, h, t, &opened, Purpose::Action).await?;
    let release = next_link(id);
    if let Some(stage) = &past.stage {
        move_baseline(host, &mut tx, (t, stage), (own, &published)).await?;
        db::insert_release(&mut tx, &release, t, stage, &json!(changed), actor).await?;
    }
    let Recorded { digest, .. } =
        manifest::record_release(host, &mut tx, t, (&release, actor), &published).await?;
    let event = ReleasePublished {
        release_id: &release,
        selections: &changed,
    };
    veyndo_core::events::emit(&mut *tx, t, &event).await?;
    tx.commit().await?;
    let kept = plan
        .steps
        .iter()
        .filter(|step| !changed.contains(&step.key));
    let kept: Vec<&String> = kept.map(|step| &step.key).collect();
    Ok(json!({"id": release, "takesBack": id, "digest": digest, "written": changed, "kept": kept}))
}

#[cfg(test)]
mod tests {
    use super::{blocked, link, next_link, taken_link};
    use serde_json::json;
    use veyndo_core::Error;

    #[test]
    fn a_refusal_offers_the_unit_it_comes_from_and_only_one_that_would_change() {
        let changed = ["app:notes".to_owned(), "product:a/b".to_owned()];
        let unit = |refusal: Error| blocked(&refusal, &changed)["unit"].clone();
        let of = |pointer: &str| Error::conflict_at(pointer, "Refused".into());
        assert_eq!(unit(of("/release/number/product:a~1b")), "product:a/b");
        assert_eq!(unit(of("/release/app/gifts@1.0.0")), json!(null));
        assert_eq!(
            unit(of("/release/app/gifts@1.0.0").about("app:notes")),
            "app:notes"
        );
        let port = blocked(&of("/contract/provides").about("app:notes"), &changed);
        assert_eq!(
            (&port["unit"], &port["pointer"]),
            (&json!("app:notes"), &json!("/contract/provides"))
        );
        assert_eq!(
            unit(of("/release/unit/rule:big").about("rule:big")),
            json!(null)
        );
    }

    #[test]
    fn a_chain_of_taking_back_counts_its_links() {
        assert_eq!(link("0af"), ("0af", 0));
        assert_eq!(link("0af~2"), ("0af", 2));
        assert_eq!(next_link("0af"), "0af~1");
        assert_eq!(next_link("0af~1"), "0af~2");
        assert_eq!(taken_link("0af"), None);
        assert_eq!(taken_link("0af~1").as_deref(), Some("0af"));
        assert_eq!(taken_link("0af~2").as_deref(), Some("0af~1"));
    }
}
