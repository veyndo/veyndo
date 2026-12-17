//! Capture a coherent decision, replay it without writers and revalidate a selected branch under publication locks.
use super::{
    Baseline, Tx, live, owned,
    release::{self, Selection},
    snapshot,
    versions::Fork,
};
use crate::domain::{
    decision::{Evaluation, Frame, Keys, Model, Values, scalar},
    staging_access as access,
};
use crate::ports::ReleaseHost;
use crate::store::staging_release as db;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_model::manifest::value_digest as digest;
use veyndo_app_platform::store::{locks, package_contracts};
use veyndo_cognition::inference::settings;
use veyndo_core::{RequestContext, Result, bad, conflict, document::view};
use veyndo_identity::{SCOPES, allowed, permit};
use veyndo_kernel::verified_kernel;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    model: Option<Model>,
    ticket: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frozen {
    model: Model,
    frame: Frame,
    changes: BTreeMap<String, Selection>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Choice {
    ticket: String,
    variant: String,
    digest: String,
}

pub(super) struct Decision {
    frozen: Frozen,
    keys: Keys,
    expected: Evaluation,
    digest: String,
}

fn authority(h: &RequestContext, live: &str, stage: &str) -> Result<String> {
    if !h.principal.personal_session || h.principal.app.is_some() || h.principal.agent_key.is_some()
    {
        return Err(bad("A personal environment session is required"));
    }
    for right in [
        "environments.read",
        "settings.read",
        "apps.read",
        "automation.read",
    ] {
        permit(h, right)?;
    }
    let actor = h
        .principal
        .user
        .as_deref()
        .ok_or(bad("Missing decision owner"))?;
    let granted = SCOPES.iter().filter(|s| allowed(h, s)).collect::<Vec<_>>();
    Ok(digest(&json!([
        "veyndo.decision/1",
        live,
        stage,
        actor,
        granted
    ])))
}

fn readable(h: &RequestContext, key: &str) -> Result<()> {
    let kind = key.split(':').next().unwrap_or("");
    if key.len() > 180
        || !matches!(
            kind,
            "product"
                | "category"
                | "document"
                | "rule"
                | "promotion"
                | "flow"
                | "channel"
                | "experience"
                | "app"
        )
        || !access::can_read(h, key)
    {
        return Err(bad("Unsupported or unreadable decision unit"));
    }
    Ok(())
}
/// Only project expressly allowed scalar state. Credentials, operational data,
/// customer records, document contents and complete manifests never leave their owners.
fn project(model: &Model, world: &Value) -> Result<Values> {
    let mut values = Values::new();
    for (name, input) in &model.inputs {
        let kind = input.unit.split(':').next().unwrap_or("");
        let path = input.field.as_str();
        let translation = path
            .strip_prefix("/translations/")
            .and_then(|p| p.split_once('/'))
            .filter(|(locale, field)| {
                !locale.is_empty()
                    && locale.len() <= 32
                    && locale
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    && matches!(*field, "name" | "description")
            });
        let permitted = match kind {
            "document" => matches!(
                path,
                "/visibility" | "/kind" | "/locale" | "/archived" | "/content_hash"
            ),
            "app" => matches!(path, "/active" | "/manifest/version"),
            "product" => {
                translation.is_some()
                    || matches!(
                        path,
                        "/active"
                            | "/name"
                            | "/description"
                            | "/category"
                            | "/price_decimal"
                            | "/tax_rate_decimal"
                            | "/product_number"
                            | "/min_purchase"
                            | "/max_purchase"
                    )
            }
            "experience" => matches!(path, "/headline" | "/headlineLocale"),
            "category" | "rule" | "flow" | "channel" | "promotion" => matches!(
                path,
                "/name" | "/active" | "/priority" | "/kind" | "/position" | "/enabled"
            ),
            _ => false,
        };
        if !permitted {
            return Err(bad("Field outside the decision vocabulary"));
        }
        let v = world
            .get(&input.unit)
            .and_then(|v| match translation {
                Some((locale, field)) => v
                    .get("translations")?
                    .as_array()?
                    .iter()
                    .find(|row| row.get("language_id").and_then(Value::as_str) == Some(locale))?
                    .get(field),
                None => v.pointer(path),
            })
            .filter(|v| scalar(v))
            .cloned()
            .unwrap_or_default();
        values.insert(name.clone(), v);
    }
    Ok(values)
}

async fn context(tx: &mut Tx<'_>, scope: &str, state: &Value) -> Result<String> {
    let (_, settings_revision) =
        veyndo_shop::store::settings::scoped_locked(tx, scope, "default", &|_| Ok(())).await?;
    let policies = state
        .as_object()
        .ok_or(bad("Invalid environment"))?
        .iter()
        .filter(|(k, _)| {
            matches!(
                k.split(':').next(),
                Some(
                    "settings"
                        | "settings-channel"
                        | "rule"
                        | "flow"
                        | "promotion"
                        | "order-workflow"
                        | "app"
                )
            )
        })
        .map(|(k, v)| (k, digest(v)))
        .collect::<BTreeMap<_, _>>();
    let contracts = package_contracts::active(&mut **tx, scope).await?;
    Ok(digest(&json!([
        scope,
        settings_revision,
        policies,
        contracts
    ])))
}

async fn revision(tx: &mut Tx<'_>, scope: &str, key: &str, unit: Option<&Value>) -> Result<Value> {
    if unit.is_none() {
        return Ok(Value::Null);
    }
    if let Some(id) = key.strip_prefix("product:") {
        let clocks = veyndo_catalog::store::product_edit::lock_clocks(tx, scope, id)
            .await?
            .ok_or(conflict("Product version unavailable"))?;
        return Ok(json!(clocks.content_revision));
    }
    if let Some(id) = key.strip_prefix("document:") {
        let doc = veyndo_intelligence::store::documents::lock_detail(tx, scope, id).await?;
        return Ok(json!([doc.get("revision"), doc.get("content_hash")]));
    }
    Ok(json!(unit.map(digest)))
}

struct Snapshot<'a> {
    fork: Fork<'a>,
    current: &'a Value,
}
impl Snapshot<'_> {
    async fn capture(
        &self,
        tx: &mut Tx<'_>,
        h: &RequestContext,
        model: &Model,
        keys: &Keys,
    ) -> Result<(Frame, BTreeMap<String, Selection>)> {
        let fork = &self.fork;
        let observed = model
            .inputs
            .values()
            .map(|i| i.unit.clone())
            .collect::<Keys>();
        let mut originals = BTreeMap::new();
        let mut locks = BTreeMap::new();
        let mut changes = BTreeMap::new();
        let mut next = serde_json::Map::new();
        for key in keys.union(&observed) {
            readable(h, key)?;
            let original = fork.actual.get(key);
            let staged = self.current.get(key);
            let live_revision = revision(tx, fork.live_id, key, original).await?;
            let mut proof = json!([live_revision, original.map(digest)]);
            originals.insert(key.clone(), digest(&proof));
            if keys.contains(key) {
                if key.starts_with("app:") {
                    return Err(bad("Package installation requires its own admission"));
                }
                let stage = staged.ok_or(conflict("Staged unit unavailable"))?;
                let undo = model.undo.get(key).cloned();
                let review = if undo.is_some() {
                    fork.revert(key, stage)
                } else {
                    fork.change(key, stage)
                }
                .ok_or(conflict("No pending change for this unit"))?;
                let change = Selection {
                    key: key.clone(),
                    digest: review.digest.clone(),
                    revert: undo,
                };
                let after = fork.selected(key, stage, change.revert.as_deref(), &change.digest)?;
                let stage_revision = revision(tx, fork.stage_id, key, staged).await?;
                proof = json!([proof, stage_revision, change, digest(&after)]);
                changes.insert(key.clone(), change);
                next.insert(key.clone(), after);
            } else {
                next.insert(
                    key.clone(),
                    original
                        .ok_or(conflict("Unknown live observation"))?
                        .clone(),
                );
            }
            locks.insert(key.clone(), digest(&proof));
        }
        let context = digest(&json!([
            authority(h, fork.live_id, fork.stage_id)?,
            context(tx, fork.live_id, fork.actual).await?,
            context(tx, fork.stage_id, self.current).await?
        ]));
        let frame = Frame {
            context,
            originals,
            locks,
            before: project(model, fork.actual)?,
            proposed: project(model, &Value::Object(next))?,
        };
        Ok((frame, changes))
    }
}

impl Frozen {
    fn open(owner: &str, ticket: &str) -> Result<Self> {
        if ticket.len() > 400_000 {
            return Err(bad("Oversized decision ticket"));
        }
        let raw = settings::open(owner, ticket)
            .map_err(|_| conflict("Decision ticket or current authority differs"))?;
        serde_json::from_str(&raw).map_err(|_| bad("Invalid decision format"))
    }
    fn variant(&self, id: &str) -> Result<(Keys, Evaluation, String)> {
        let keys = self
            .model
            .closure(self.model.variants.get(id).ok_or(bad("Unknown variant"))?)?;
        let result = self.frame.branch(&self.model, &keys)?;
        let digest = digest(&json!([
            "decision.variant/1",
            self.frame.fingerprint(),
            self.model,
            id,
            keys,
            result
        ]));
        Ok((keys, result, digest))
    }
    fn report(&self, ticket: &str, replay: bool) -> Result<Value> {
        let control = self.frame.branch(&self.model, &Keys::new())?;
        let mut variants = BTreeMap::new();
        for id in self.model.variants.keys() {
            let (keys, result, digest) = self.variant(id)?;
            let delta = result
                .values
                .iter()
                .filter(|(k, v)| control.values.get(*k) != Some(*v))
                .map(|(k, v)| (k, json!({"before":control.values.get(k),"after":v})))
                .collect::<BTreeMap<_, _>>();
            variants.insert(
                id,
                json!({"units":keys,"delta":delta,"result":result,"digest":digest}),
            );
        }
        Ok(
            json!({"version":1,"snapshot":self.frame.fingerprint(),"modelDigest":digest(&json!(self.model)),
            "versions":self.frame.locks,"control":control,"changes":self.changes,"model":self.model,"externalOutcome":null,
            "variants":variants,"assumptions":self.model.assumptions,"ticket":ticket,
            "replayed":replay,"published":false,"externalEffects":false}),
        )
    }
}

pub async fn compare<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    body: Value,
) -> Result<Value> {
    let a = host.core();
    let t = live(a, &h).await?;
    owned(a, &t, &id).await?;
    let owner = authority(&h, &t, &id)?;
    let req: Request = serde_json::from_value(body).map_err(|_| bad("Invalid comparison"))?;
    let model = match (req.model, req.ticket) {
        (Some(m), None) => m,
        (None, Some(ticket)) => return Frozen::open(&owner, &ticket)?.report(&ticket, true),
        _ => return Err(bad("Supply one decision model or one frozen ticket")),
    };
    if json!(model).to_string().len() > 32768 {
        return Err(bad("Model exceeds 32 KiB"));
    }
    let keys = model.validate()?;
    let mut tx = a.db.begin_locked_snapshot().await?;
    locks::review_timeouts(&mut tx).await?;
    release::lock_units(
        host,
        &mut tx,
        &t,
        &id,
        &keys.iter().cloned().collect::<Vec<_>>(),
    )
    .await?;
    let base: Baseline = view(&db::baseline(&mut tx, &id, &t).await?);
    let current = snapshot(&mut tx, &id).await?;
    let actual = snapshot(&mut tx, &t).await?;
    let state = Snapshot {
        fork: Fork {
            live_id: &t,
            stage_id: &id,
            base: &base,
            actual: &actual,
        },
        current: &current,
    };
    let (frame, changes) = state.capture(&mut tx, &h, &model, &keys).await?;
    tx.rollback().await?;
    let frozen = Frozen {
        frame,
        model,
        changes,
    };
    let raw = json!(frozen).to_string();
    if raw.len() > 250_000 {
        return Err(bad("Decision too large to seal"));
    }
    let ticket = settings::seal(&owner, &raw).map_err(|_| bad("Configure decision encryption"))?;
    frozen.report(&ticket, false)
}

impl Decision {
    pub(super) fn select(h: &RequestContext, t: &str, id: &str, choice: Choice) -> Result<Self> {
        let frozen = Frozen::open(&authority(h, t, id)?, &choice.ticket)?;
        let (keys, expected, digest) = frozen.variant(&choice.variant)?;
        if digest != choice.digest || expected.passed != Some(true) {
            return Err(conflict(
                "Variant changed, incomplete or does not meet its goals",
            ));
        }
        Ok(Self {
            frozen,
            keys,
            expected,
            digest,
        })
    }
    pub(super) fn selections(&self) -> Vec<Selection> {
        self.keys
            .iter()
            .map(|k| self.frozen.changes[k].clone())
            .collect()
    }
    pub(super) async fn guard(
        &self,
        tx: &mut Tx<'_>,
        h: &RequestContext,
        fork: Fork<'_>,
        current: &Value,
    ) -> Result<()> {
        let state = Snapshot { fork, current };
        let (now, _) = state.capture(tx, h, &self.frozen.model, &self.keys).await?;
        let prior = &self.frozen.frame;
        let outcome = now.branch(&self.frozen.model, &self.keys)?;
        let versions = self
            .keys
            .iter()
            .all(|k| prior.locks.get(k) == now.locks.get(k))
            && now
                .originals
                .iter()
                .all(|(key, revision)| prior.originals.get(key) == Some(revision));
        if !verified_kernel::decision_admissible(
            prior.context == now.context,
            versions,
            prior.before == now.before && outcome == self.expected,
            outcome.unknown.is_empty(),
            outcome.passed == Some(true),
        ) {
            return Err(conflict("Decision inputs changed. Compare again"));
        }
        Ok(())
    }
    pub(super) async fn verify(&self, tx: &mut Tx<'_>, t: &str) -> Result<Value> {
        let observed = project(&self.frozen.model, &snapshot(tx, t).await?)?;
        let actual = self.frozen.model.evaluate(observed)?;
        if actual != self.expected {
            return Err(conflict("Native outcome differs from the comparison"));
        }
        Ok(
            json!({"variantDigest":self.digest,"observed":actual,"snapshot":self.frozen.frame.fingerprint()}),
        )
    }
}
