//! One unit of a shop meets a change that started from another state of it: a release onto a shop somebody changed meanwhile, a release that is taken back, a new version of a business. What stands here stays, what only the other side changed is taken, and a place both changed waits for a person. The merge itself is the shared one of `veyndo_core::document_merge`; this module only says what of a unit is content and which table a kind has.
use super::manifest::kind;
use crate::ports::ReleaseHost;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::field_values;
use veyndo_core::document::view;
use veyndo_core::document_merge::{Decided, DocumentKind, Kind, Met, Started, meet};
use veyndo_marketing::service::configuration_merge::valid as fits;
use veyndo_shop::types::settings::Settings;

/// The three states of one unit; `None` where the unit is missing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sides<'a> {
    /// What both sides started from.
    pub base: Option<&'a Value>,
    /// What the other side wants.
    pub new: Option<&'a Value>,
    /// What stands in the shop that is written to.
    pub own: Option<&'a Value>,
}

/// How a unit meets the other side.
#[derive(Clone, Copy, Debug, Default)]
pub struct How<'a> {
    pub decided: Option<&'a Decided>,
    /// A price, a tax or a term waits also where only the other side changed it.
    pub terms_wait: bool,
    /// The units that hold the package of an app, for the records of that app.
    pub packages: Option<&'a Value>,
}

/// What became of a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Both sides hold the same.
    Same,
    /// Only the other side changed it.
    Taken,
    /// What stands here stays.
    Kept,
    /// Parts of both sides.
    Merged,
    /// A place waits for a person.
    Waits,
    /// It was never here.
    New,
    /// It was deleted here and the other side left it as it was.
    Gone,
}

/// A unit after it met the other side. `result` is what the shop holds then: its own version as long as a place waits.
#[derive(Clone, Debug)]
pub struct Place {
    pub result: Option<Value>,
    /// The places both sides changed, where there was something to merge.
    pub met: Option<Met>,
    pub outcome: Outcome,
}

impl Place {
    fn whole(outcome: Outcome, result: Option<&Value>) -> Self {
        Self {
            result: result.cloned(),
            met: None,
            outcome,
        }
    }
}

/// The columns of a product the database derives from its exact prices.
const DERIVED: [&str; 4] = ["price", "tax_rate", "list_price", "regulation_price"];

/// The app and the entity a record unit belongs to, as `packages` states them.
fn entity(key: &str, packages: Option<&Value>) -> Option<(Manifest, Entity)> {
    let mut parts = key.strip_prefix("appdata:")?.splitn(3, ':');
    let (app, name) = (parts.next()?, parts.next()?);
    let package = packages?.get(format!("app:{app}"))?.get("manifest")?;
    let m: Manifest = serde_json::from_value(package.clone()).ok()?;
    let e = m.entities.iter().find(|e| e.name == name)?.clone();
    Some((m, e))
}

/// The logo of a company unit: its digest, and the id one shop gave it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Logo {
    logo_digest: Value,
    data: LogoOf,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LogoOf {
    logo_id: Value,
}

/// The kind of document a unit is.
fn document<H: ReleaseHost>(host: &H, key: &str, app: Option<&(Manifest, Entity)>) -> DocumentKind {
    match kind(key) {
        "product" => DocumentKind::Product,
        "category" => DocumentKind::Category,
        "settings" => DocumentKind::Settings,
        "company" | "company-channel" | "b2b-company" | "b2b-unit" => DocumentKind::Company,
        "asset" => DocumentKind::Record,
        "rule" => DocumentKind::Rule,
        "promotion" => DocumentKind::Promotion,
        "flow" => DocumentKind::Flow,
        "channel" => DocumentKind::Channel,
        "appdata" => app.map_or(DocumentKind::Whole, |(m, e)| {
            host.record_rules().document(m, e)
        }),
        _ => DocumentKind::Whole,
    }
}

/// What of a unit people change. The rest follows from it or from who writes it: who published a flow, when a product
/// was created and its derived prices, the number of an offer, the id a shop gave its logo.
pub fn content(key: &str, value: &Value) -> Value {
    let mut value = value.clone();
    let Some(members) = value.as_object_mut() else {
        return value;
    };
    match kind(key) {
        "product" => {
            members.remove("created_at");
            for name in DERIVED {
                if members.contains_key(&format!("{name}_decimal")) {
                    members.remove(name);
                }
            }
        }
        "rule" | "promotion" | "flow" | "channel" => {
            members.remove("actor");
            members.retain(|_, value| !value.is_null());
        }
        "offer" => {
            for name in ["id", "version", "digest"] {
                members.remove(name);
            }
        }
        "company" | "company-channel" => {
            if let Some(digest) = members.remove("logoDigest")
                && let Some(data) = members.get_mut("data").and_then(Value::as_object_mut)
            {
                data.insert("logoId".into(), digest);
            }
        }
        _ => {}
    }
    value
}

/// The unit a shop stores for merged content: `content` left out what one of the two sides still states.
fn stored(key: &str, mut merged: Value, new: &Value, own: &Value) -> Value {
    let Some(members) = merged.as_object_mut() else {
        return merged;
    };
    match kind(key) {
        "product" => {
            for name in DERIVED {
                if let Some(exact) = members.get(&format!("{name}_decimal")).cloned() {
                    members.insert(name.into(), exact);
                }
            }
            if let Some(created) = own.get("created_at") {
                members.insert("created_at".into(), created.clone());
            }
        }
        "rule" | "promotion" | "flow" | "channel" => {
            // A member either side carries empty stays empty instead of disappearing.
            for side in [own, new].into_iter().filter_map(Value::as_object) {
                for (name, _) in side.iter().filter(|(_, value)| value.is_null()) {
                    members.entry(name).or_insert(Value::Null);
                }
            }
            if let Some(actor) = own.get("actor") {
                members.insert("actor".into(), actor.clone());
            }
        }
        "company" | "company-channel" => {
            let digest = members.get("data").and_then(|data| data.get("logoId"));
            let side = [own, new]
                .into_iter()
                .find(|side| side.get("logoDigest").is_some_and(|d| Some(d) == digest));
            if let Some(Logo { logo_digest, data }) = side.map(view) {
                members.insert("logoDigest".into(), logo_digest);
                if let Some(merged) = members.get_mut("data").and_then(Value::as_object_mut) {
                    merged.insert("logoId".into(), data.logo_id);
                }
            }
        }
        _ => {}
    }
    merged
}

/// Whether merged parts still form one working unit. Everything else is checked by the writer of the unit.
fn works<H: ReleaseHost>(
    host: &H,
    kind: DocumentKind,
    app: Option<&(Manifest, Entity)>,
    value: &Value,
) -> bool {
    if let Some((m, e)) = app {
        let mut fields = value.clone();
        fields
            .as_object_mut()
            .and_then(|fields| fields.remove("id"));
        return host.record_rules().check(m, e, &fields).is_ok()
            && field_values::validate(e, &fields).is_ok();
    }
    match kind {
        DocumentKind::Settings => serde_json::from_value::<Settings>(value.clone()).is_ok(),
        kind => fits(kind, value),
    }
}

/// Merges one unit. The unit `None` of a side is missing there; a unit both sides have without a common start, or that one
/// side took away while the other changed it, is one place.
pub fn place<H: ReleaseHost>(host: &H, key: &str, sides: Sides<'_>, how: How<'_>) -> Place {
    let read = |side: Option<&Value>| side.map(|value| content(key, value));
    let (base, new, own) = (read(sides.base), read(sides.new), read(sides.own));
    if own == new {
        return Place::whole(Outcome::Same, sides.own);
    }
    if new == base {
        let gone = own.is_none();
        return Place::whole(if gone { Outcome::Gone } else { Outcome::Kept }, sides.own);
    }
    if base.is_none() && own.is_none() {
        return Place::whole(Outcome::New, sides.new);
    }
    let app = entity(key, how.packages);
    let kind = document(host, key, app.as_ref());
    let mut shape = kind.shape().clone();
    if how.terms_wait && kind != DocumentKind::Whole {
        shape = shape.with_terms_waiting();
    }
    let missing = base.is_none() || new.is_none() || own.is_none();
    if missing {
        shape = shape.undivided();
    }
    let none = Value::Null;
    let started = Started {
        base: base.as_ref().unwrap_or(&none),
        proposed: new.as_ref().unwrap_or(&none),
    };
    let current = own.as_ref().unwrap_or(&none);
    let (document, mut conflicts, open) = meet(&shape, started, current, 0, how.decided, |value| {
        missing || works(host, kind, app.as_ref(), value)
    });
    if own.is_none() {
        for conflict in &mut conflicts {
            conflict.kind = Kind::Restored;
        }
    }
    let (as_new, as_own) = (document == *started.proposed, document == *current);
    let outcome = match (open, as_own, as_new) {
        (true, ..) => Outcome::Waits,
        (_, true, _) => Outcome::Kept,
        (_, _, true) => Outcome::Taken,
        _ => Outcome::Merged,
    };
    let result = match outcome {
        Outcome::Waits | Outcome::Kept => sides.own.cloned(),
        Outcome::Taken => sides.new.cloned(),
        _ => Some(stored(
            key,
            document.clone(),
            sides.new.unwrap_or(&none),
            sides.own.unwrap_or(&none),
        )),
    };
    let nothing_to_say = outcome == Outcome::Taken && conflicts.is_empty();
    let met = (!nothing_to_say).then(|| Met {
        key: key.to_owned(),
        kind: kind.name(),
        id: key.split_once(':').map_or(key, |(_, id)| id).to_owned(),
        revision: 0,
        started: 0,
        document,
        conflicts,
        protected: Vec::new(),
        open,
    });
    Place {
        result,
        met,
        outcome,
    }
}
