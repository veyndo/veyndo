//! What taking a release back does to each unit it changed: the earlier text comes back, a later change of a person stays, a place both changed waits, and what the release added is switched off instead of deleted. Nothing here writes.
use super::super::meet::{How, Outcome, Sides, content, place};
use super::super::release::next_number;
use super::super::{manifest, origins};
use super::apps::{Journey, Way};
use crate::ports::ReleaseHost;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::Result;
use veyndo_core::document_merge::{Decisions, Met};
use veyndo_marketing::domain::inputs::{Input, lasting};

/// What becomes of a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The text from before the release comes back.
    Back,
    /// The release added it. It is switched off and keeps what it has.
    Off,
    /// The earlier text comes back and the later changes stay.
    Merged,
    /// A later change stays whole.
    Kept,
    /// The shop holds the earlier text already.
    Same,
    /// A person decides.
    Waits,
    /// It cannot go back or has no switch, for the stated reason.
    Stays,
    /// A person left it as it is.
    Left,
    /// It was deleted since.
    Gone,
    /// The note where a business came from goes; what it brought does not.
    Forgotten,
    /// The settings name the earlier version of a model.
    Sells,
}

/// One unit on its way back.
pub struct Step {
    pub key: String,
    pub state: State,
    pub reason: Option<&'static str>,
    /// What the shop holds then.
    pub after: Option<Value>,
    pub met: Option<Met>,
    /// How an app goes back to its earlier version.
    pub journey: Option<Journey>,
}

impl Step {
    pub fn new(key: &str, state: State, after: Option<Value>) -> Self {
        Self {
            key: key.to_owned(),
            state,
            reason: None,
            after,
            met: None,
            journey: None,
        }
    }

    pub fn because(mut self, reason: &'static str) -> Self {
        self.reason = Some(reason);
        self
    }
}

/// A unit in the manifest before the release, in that of the release and in the shop now.
#[derive(Clone, Copy)]
pub struct Unit<'a> {
    pub key: &'a str,
    pub before: Option<&'a Value>,
    pub released: Option<&'a Value>,
    pub own: Option<&'a Value>,
}

/// What a person decided about taking a release back.
#[derive(Default)]
pub struct Ask {
    pub decisions: Decisions,
    pub keep: BTreeSet<String>,
    pub apps: BTreeMap<String, Way>,
}

/// The value with `to` at the place `path` names.
fn set(value: &Value, path: &[&str], to: Value) -> Value {
    let mut value = value.clone();
    let (last, parents) = path.split_last().expect("a path has a last part");
    let mut target = &mut value;
    for part in parents {
        target = &mut target[*part];
    }
    target[*last] = to;
    value
}

/// A unit the release added, switched off. Orders, agreements and links may point at it, so nothing is deleted.
fn switched_off(key: &str, own: &Value) -> Option<Value> {
    let data = |value: Value| Some(set(own, &["data", "active"], value));
    match manifest::kind(key) {
        "product" | "rule" | "promotion" | "flow" | "offer" | "app" => {
            Some(set(own, &["active"], json!(false)))
        }
        "channel" if key != "channel:default" => Some(set(own, &["active"], json!(false))),
        "category" | "b2b-company" | "b2b-unit" => data(json!(false)),
        "document" => Some(set(own, &["archived"], json!(true))),
        "company-channel" => Some(json!({"data": {}})),
        "settings-channel" => Some(json!([])),
        "appdata" if own.get("status").and_then(Value::as_str) == Some("published") => {
            Some(set(own, &["status"], json!("draft")))
        }
        _ => None,
    }
}

/// The methods of the settings the release added stay, switched off: orders may name them.
fn with_methods(before: &Value, released: Option<&Value>) -> Value {
    let mut value = before.clone();
    let id = |entry: &Value| entry.get("id").cloned();
    for kind in ["shipping", "payments"] {
        let known: Vec<_> = before[kind]
            .as_array()
            .into_iter()
            .flatten()
            .map(id)
            .collect();
        let added = released.and_then(|released| released.get(kind)?.as_array());
        let added = added.into_iter().flatten();
        let added = added.filter(|entry| !known.contains(&id(entry)));
        let added: Vec<Value> = added
            .map(|entry| set(entry, &["active"], json!(false)))
            .collect();
        if let Some(entries) = value.get_mut(kind).and_then(Value::as_array_mut) {
            entries.extend(added);
        }
    }
    value
}

/// Why a unit is never written back, if so.
fn fixed(unit: Unit<'_>) -> Option<&'static str> {
    match manifest::kind(unit.key) {
        // A published version is what agreements were made on.
        "model" => Some("published"),
        // Agreements look their price rule up among the active ones.
        "price-rule" => {
            let active = unit.before.and_then(|rule| rule.get("active"));
            let ran = active == Some(&Value::Bool(true));
            (!ran).then_some("published")
        }
        // A manifest says of an address or a text only that there is one.
        "input" => {
            let stated = [unit.before, unit.released, unit.own].into_iter().flatten();
            let named = stated
                .into_iter()
                .any(|value| Input::read(value).map_or(true, |input| input.kind.names_people()));
            named.then_some("value")
        }
        _ => None,
    }
}

/// A unit the release added.
fn added(unit: Unit<'_>, own: &Value) -> Step {
    let key = unit.key;
    if key.starts_with(origins::KEY) {
        return Step::new(key, State::Forgotten, None);
    }
    match switched_off(key, own) {
        Some(off) => Step::new(key, State::Off, Some(off)),
        None => Step::new(key, State::Stays, Some(own.clone())).because("added"),
    }
}

/// Decides one unit that is no app. `packages` are the units that hold the packages the shop runs then.
pub fn decide<H: ReleaseHost>(
    host: &H,
    unit: Unit<'_>,
    ask: &Ask,
    packages: &Value,
) -> Result<Step> {
    let Unit {
        key,
        before,
        released,
        own,
    } = unit;
    let present = own.cloned();
    if ask.keep.contains(key) {
        return Ok(Step::new(key, State::Left, present));
    }
    if let Some(reason) = fixed(unit) {
        return Ok(Step::new(key, State::Stays, present).because(reason));
    }
    let Some(before) = before else {
        return Ok(match own {
            Some(own) => added(unit, own),
            None => Step::new(key, State::Gone, None),
        });
    };
    let target = if key == "settings" {
        with_methods(before, released)
    } else {
        before.clone()
    };
    let same = |a: &Value, b: &Value| content(key, a) == content(key, b);
    let untouched = match (own, released) {
        (Some(own), Some(released)) => {
            own == released || manifest::kind(key) == "input" && lasting(own)? == *released
        }
        (None, None) => true,
        _ => false,
    };
    if untouched {
        let state = if own.is_some_and(|own| same(own, &target)) {
            State::Same
        } else {
            State::Back
        };
        let after = if state == State::Same {
            present
        } else {
            Some(target)
        };
        return Ok(Step::new(key, state, numbered(host, key, after, own)?));
    }
    let sides = Sides {
        base: released,
        new: Some(&target),
        own,
    };
    let how = How {
        decided: ask.decisions.get(key),
        terms_wait: true,
        packages: Some(packages),
    };
    let met = place(host, key, sides, how);
    let state = match met.outcome {
        Outcome::Same => State::Same,
        Outcome::Taken | Outcome::New => State::Back,
        Outcome::Kept if own.is_none() => State::Gone,
        Outcome::Kept => State::Kept,
        Outcome::Merged => State::Merged,
        Outcome::Waits => State::Waits,
        Outcome::Gone => State::Gone,
    };
    let after = match state {
        State::Back | State::Merged => numbered(host, key, met.result, own)?,
        _ => met.result,
    };
    let mut step = Step::new(key, state, after);
    step.met = met.met;
    Ok(step)
}

/// An offer that comes back does so under the next number, because a published number stays what it is.
fn numbered<H: ReleaseHost>(
    host: &H,
    key: &str,
    after: Option<Value>,
    own: Option<&Value>,
) -> Result<Option<Value>> {
    match (after, own) {
        (Some(after), Some(own)) if manifest::kind(key) == "offer" && after != *own => {
            next_number(host, after, own).map(Some)
        }
        (after, _) => Ok(after),
    }
}

/// A unit as it has to come out of its writer: without what follows from it, and lists without an order in one.
pub fn settled(key: &str, value: &Value) -> Value {
    let mut value = content(key, value);
    if manifest::kind(key) == "product" {
        for list in ["translations", "categoryIds", "channelVisibility"] {
            if let Some(entries) = value.get_mut(list).and_then(Value::as_array_mut) {
                entries.sort_by_cached_key(Value::to_string);
            }
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{Unit, fixed, switched_off, with_methods};
    use serde_json::{Value, json};

    #[test]
    fn what_a_release_added_is_switched_off_where_it_has_a_switch() {
        let off = |key, value: Value| switched_off(key, &value);
        assert_eq!(
            off("product:a", json!({"active": true, "price": 3})),
            Some(json!({"active": false, "price": 3}))
        );
        assert_eq!(
            off("category:a", json!({"data": {"active": true, "name": "x"}})),
            Some(json!({"data": {"active": false, "name": "x"}}))
        );
        let page = json!({"id": "a", "status": "published"});
        assert_eq!(
            off("appdata:site_builder:pages:a", page),
            Some(json!({"id": "a", "status": "draft"}))
        );
        assert_eq!(off("appdata:notes:notes:a", json!({"id": "a"})), None);
        // The main channel is the shop itself.
        assert_eq!(off("channel:default", json!({"active": true})), None);
        assert_eq!(off("pool:a", json!({"totalCapacity": 3})), None);
    }

    #[test]
    fn a_method_an_order_may_name_stays_in_the_settings() {
        let method = |id: &str, active: bool| json!({"id": id, "active": active});
        let before = json!({"shipping": [method("post", true)], "payments": []});
        let released = json!({"shipping": [method("post", false), method("by-hand", true)], "payments": [method("card", true)]});
        assert_eq!(
            with_methods(&before, Some(&released)),
            json!({"shipping": [method("post", true), method("by-hand", false)], "payments": [method("card", false)]})
        );
        assert_eq!(with_methods(&before, None), before);
    }

    #[test]
    fn a_published_version_and_a_value_of_a_person_never_go_back() {
        let unit = |key, before: Option<&'static str>, value: &Value| {
            let before = before.map(|text| serde_json::from_str::<Value>(text).unwrap());
            fixed(Unit {
                key,
                before: before.as_ref(),
                released: Some(value),
                own: Some(value),
            })
        };
        let rule = json!({"active": true});
        assert_eq!(unit("model:a@1", None, &json!({})), Some("published"));
        assert_eq!(unit("price-rule:a@1", None, &rule), Some("published"));
        let stopped = Some(r#"{"active": false}"#);
        assert_eq!(unit("price-rule:a@1", stopped, &rule), Some("published"));
        let ran = Some(r#"{"active": true}"#);
        assert_eq!(unit("price-rule:a@1", ran, &rule), None);
        let mail = json!({"kind": "email", "value": "a@example.test"});
        assert_eq!(unit("input:boss", None, &mail), Some("value"));
        assert_eq!(unit("product:a", None, &json!({})), None);
    }
}
