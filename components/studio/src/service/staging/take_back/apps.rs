//! How an app goes back to the version it had before a release: with the data steps its contract declares or both definitions imply. Values an earlier version does not know go only when a person said so, and an app whose records need the present version stays.
use super::super::meet::fields;
use super::plan::{Ask, State, Step, Unit};
use crate::ports::ReleaseHost;
use crate::store::staging_documents::Tx;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use veyndo_app_model::evolution::Step as DataStep;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::service::released_build::{Loss, losses, way_back};
use veyndo_app_platform::store::package_contracts;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};

/// Whether an app goes back although values are lost with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    Back,
    Stay,
}

/// The steps the records of an app take back to its earlier version.
#[derive(Clone, Default)]
pub struct Journey {
    pub app: String,
    pub steps: Vec<DataStep>,
    pub losses: Vec<Loss>,
}

impl Journey {
    /// A record of the app as the earlier version stores it.
    pub fn converted(&self, key: &str, value: &Value) -> Value {
        let mut value = value.clone();
        let entity = key.split(':').nth(2).unwrap_or_default();
        let Some(fields) = value.as_object_mut() else {
            return value;
        };
        for step in &self.steps {
            match step {
                DataStep::Rename {
                    entity: of,
                    field,
                    to,
                } if of == entity => {
                    if let Some(kept) = fields.remove(field) {
                        fields.insert(to.clone(), kept);
                    }
                }
                DataStep::Remove { entity: of, field } if of == entity => {
                    fields.remove(field);
                }
                _ => {}
            }
        }
        value
    }
}

/// The package an app unit holds.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Package {
    manifest: Value,
    #[serde(deserialize_with = "lenient")]
    active: Option<bool>,
}

fn definition(package: &Package) -> Result<Manifest> {
    serde_json::from_value(package.manifest.clone()).map_err(|_| bad("Invalid app"))
}

/// A recorded app unit with the contract its version has in this shop.
async fn contracted(
    tx: &mut Tx<'_>,
    t: &str,
    app: &str,
    unit: Option<&Value>,
) -> Result<Option<Value>> {
    let mut unit = unit.cloned();
    let version = unit
        .as_ref()
        .and_then(|unit| unit.pointer("/manifest/version"));
    let Some(version) = version.and_then(Value::as_str) else {
        return Ok(unit);
    };
    let stated = package_contracts::published(&mut **tx, t, app, version).await?;
    let members = unit.as_mut().and_then(Value::as_object_mut);
    if let (Some(stated), Some(members)) = (stated, members) {
        members.insert("contract".into(), stated);
    }
    Ok(unit)
}

/// Decides one app.
pub async fn decide<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    unit: Unit<'_>,
    ask: &Ask,
) -> Result<Step> {
    let app = unit.key.strip_prefix("app:").unwrap_or(unit.key);
    let nothing = Value::Null;
    // The contract of a published version never changes, so the version that runs then has the one it was published
    // with, also where an earlier manifest did not state it.
    let (before, released) = (
        contracted(tx, t, app, unit.before).await?,
        contracted(tx, t, app, unit.released).await?,
    );
    let unit = Unit {
        before: before.as_ref(),
        released: released.as_ref(),
        ..unit
    };
    let (Some(before), Some(own)) = (unit.before, unit.own) else {
        return super::plan::decide(host, unit, ask, &nothing);
    };
    let (earlier, present): (Package, Package) = (view(before), view(own));
    let released: Package = unit.released.map(view).unwrap_or_default();
    // Only the switch differs, or a person left the app as it is.
    if ask.keep.contains(unit.key) || earlier.manifest == present.manifest {
        return super::plan::decide(host, unit, ask, &nothing);
    }
    let mut met = None;
    if present.manifest != released.manifest {
        // Somebody changed the app since. One version runs, so a person says which.
        let step = super::plan::decide(host, unit, ask, &nothing)?;
        if step.state != State::Back {
            return Ok(step);
        }
        met = step.met;
    }
    let (from, to) = (definition(&present)?, definition(&earlier)?);
    let Some(way) = way_back(tx, t, &from, &to).await? else {
        return Ok(Step::new(unit.key, State::Stays, Some(own.clone())).because("records"));
    };
    let journey = Journey {
        app: app.to_owned(),
        losses: losses(tx, t, app, &way).await?,
        steps: way,
    };
    let chosen = ask.apps.get(app).copied();
    let state = match (journey.losses.is_empty(), chosen) {
        (_, Some(Way::Stay)) => State::Left,
        (true, _) | (_, Some(Way::Back)) => State::Back,
        (false, None) => State::Waits,
    };
    let after = if state == State::Back { before } else { own };
    let mut step = Step::new(unit.key, state, Some(after.clone()));
    if state == State::Waits {
        step.reason = Some("values");
    }
    step.met = met;
    step.journey = Some(journey);
    Ok(step)
}

/// A record as the version that runs then stores it. A field that version has and the recorded one did not know keeps the
/// value of the shop.
fn fitted(recorded: &Value, own: Option<&Value>, fields: &[String]) -> Value {
    let id = recorded.get("id").cloned().unwrap_or_default();
    let of = |name: &String| recorded.get(name).or_else(|| own?.get(name)).cloned();
    let fields = fields
        .iter()
        .map(|name| (name.clone(), of(name).unwrap_or_default()));
    std::iter::once(("id".to_owned(), id))
        .chain(fields)
        .collect()
}

/// Decides one record of an app. `packages` are the ones the shop runs then, `journeys` those that go back.
pub fn decide_record<H: ReleaseHost>(
    host: &H,
    unit: Unit<'_>,
    ask: &Ask,
    (packages, journeys): (&Value, &[Journey]),
) -> Result<Step> {
    let app = unit.key.split(':').nth(1).unwrap_or_default();
    let journey = journeys.iter().find(|journey| journey.app == app);
    let form = |value: &Value| match journey {
        Some(journey) => journey.converted(unit.key, value),
        None => value.clone(),
    };
    let known = fields(unit.key, packages);
    // The version that runs then knows its fields in every record, also one nobody filled in yet.
    let own = unit.own.map(form).map(|own| match &known {
        Some(fields) => fitted(&own, None, fields),
        None => own,
    });
    let recorded = |value: Option<&Value>| match &known {
        Some(fields) => value.map(|value| fitted(value, own.as_ref(), fields)),
        None => value.cloned(),
    };
    let (before, released) = (
        recorded(unit.before),
        recorded(unit.released.map(form).as_ref()),
    );
    let stated = Unit {
        before: before.as_ref(),
        released: released.as_ref(),
        own: own.as_ref(),
        ..unit
    };
    super::plan::decide(host, stated, ask, packages)
}

#[cfg(test)]
mod tests {
    use super::{Journey, fitted, json};
    use veyndo_app_model::evolution::Step;

    #[test]
    fn a_record_takes_the_form_of_the_version_that_runs() {
        let fields = ["title", "place"].map(str::to_owned);
        let own = json!({"id": "a", "title": "now", "place": "Attic"});
        // The field came with a later version, so the record from before it says nothing about it.
        let before = json!({"id": "a", "title": "then", "old": 1});
        let expected = json!({"id": "a", "title": "then", "place": "Attic"});
        assert_eq!(fitted(&before, Some(&own), &fields), expected);
        assert_eq!(fitted(&before, None, &fields)["place"], json!(null));
        // A value the earlier version did have comes back, also an empty one.
        let empty = json!({"id": "a", "title": "then", "place": null});
        assert_eq!(fitted(&empty, Some(&own), &fields), empty);
        // A record nobody touched is the same before and after, although only one version knows the field.
        let untouched = fitted(&before, None, &fields);
        assert_eq!(fitted(&before, Some(&untouched), &fields), untouched);
    }

    #[test]
    fn the_records_of_an_app_change_their_form_with_it() {
        let journey = Journey {
            app: "notes".into(),
            steps: vec![
                Step::Rename {
                    entity: "notes".into(),
                    field: "headline".into(),
                    to: "title".into(),
                },
                Step::Remove {
                    entity: "notes".into(),
                    field: "place".into(),
                },
            ],
            losses: vec![],
        };
        let record = json!({"id": "a", "headline": "x", "place": "Attic"});
        let of = |key| journey.converted(key, &record);
        assert_eq!(
            of("appdata:notes:notes:a"),
            json!({"id": "a", "title": "x"})
        );
        assert_eq!(of("appdata:notes:other:a"), record);
    }
}
