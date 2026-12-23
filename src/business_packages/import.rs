//! The shop that takes a business over: into a private sandbox, in one transaction, after a person agreed to every
//! permission, price and address in it and stated every value of their own. The writers are those of a release, so what
//! they refuse here is what a release would refuse, and a refusal leaves no row. The live shop changes only with the
//! release of the sandbox.
use super::review::{Checked, Standing, checked, refused, standing, stated};
use super::units;
use crate::auth::permit;
use crate::foundation::App;
use crate::staging::{Releases, live, owned};
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::document::view;
use veyndo_core::document_release::{Kind, fill};
use veyndo_core::process_config;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_host::business_package::{Files, Head, Needed};
use veyndo_host::plan::canonical;
use veyndo_marketing::domain::inputs::{Input, parse};
use veyndo_shop::types::settings::{BusinessModelRef, Settings};
use veyndo_studio::service::staging::package;
use veyndo_studio::store::business_origins::Origin;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    files: Files,
    /// The digest of the package the person looked at.
    digest: String,
    approve: bool,
    /// The permissions, prices and addresses the person agreed to.
    #[serde(default)]
    approved: BTreeSet<String>,
    /// Values of this shop for the inputs of the package.
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

fn conflicts(reason: &str, name: &str, detail: String) -> Error {
    refused(StatusCode::CONFLICT, reason, name, detail)
}

/// Whether a person agreed to exactly this package and everything in it that acts, charges or calls.
fn agreed(asked: &Asked, found: &Checked) -> Result<()> {
    if !asked.approve || asked.digest != found.signature.digest {
        let name = &found.signature.digest;
        return Err(conflicts(
            "review",
            name,
            "Review exactly this package and approve it".into(),
        ));
    }
    let open = found
        .asks
        .iter()
        .find(|ask| !asked.approved.contains(&ask.id));
    open.map_or(Ok(()), |ask| {
        let place = format!("{}#{}", ask.unit, ask.pointer);
        let detail = format!("Nobody approved the {} at {place}", ask.kind);
        Err(conflicts(ask.kind, &place, detail))
    })
}

/// The units of the sandbox a package writes.
struct Arrival {
    units: Map<String, Value>,
    /// Flows, which a person switches on.
    off: Vec<String>,
}

/// Gives the named values of a flow or a rule a name this shop has free, and states them as inputs of the shop. The
/// definition keeps naming them, so another value later needs no change of it.
fn name_inputs(
    value: &mut Value,
    values: &BTreeMap<String, String>,
    shop: &Value,
    arriving: &mut Map<String, Value>,
) -> Result<()> {
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    let mut refused = None;
    units::texts(value, "", &mut |_, text| {
        let Some((kind, name)) = parse(text) else {
            return;
        };
        let stated = Input {
            kind,
            value: values.get(name).cloned(),
        };
        let unit = json!(stated);
        if let Err(error) = Input::read(&unit) {
            refused = Some(conflicts("input", name, error.1));
        }
        let numbered = (2..).map(|number| format!("{name}_{number}"));
        let free = std::iter::once(name.to_owned())
            .chain(numbered)
            .find(|name| {
                let key = format!("input:{name}");
                let there = shop.get(&key).or_else(|| arriving.get(&key));
                there.is_none_or(|there| view::<Option<Input>>(there).as_ref() == Some(&stated))
            });
        if let Some(free) = free {
            let key = format!("input:{free}");
            if shop.get(&key).is_none() {
                arriving.insert(key, unit);
            }
            named.insert(name.to_owned(), free);
        }
    });
    if let Some(refused) = refused {
        return Err(refused);
    }
    units::replace(value, &|kind, name| {
        let text = format!("input:{kind}:{name}");
        parse(&text)?;
        Some(format!("input:{kind}:{}", named.get(name)?))
    });
    Ok(())
}

/// The settings of the sandbox with the models of the business on sale.
fn on_sale(settings: &Value, sells: &[Needed]) -> Option<Value> {
    let mut settings = settings.clone();
    let mut active: Vec<BusinessModelRef> = settings
        .get("activeBusinessModels")
        .map(view)
        .unwrap_or_default();
    let before = active.clone();
    for sold in sells {
        let named = BusinessModelRef {
            id: sold.id.clone(),
            version: sold.version.clone(),
        };
        match active.iter_mut().find(|model| model.id == named.id) {
            Some(there) => *there = named,
            None => active.push(named),
        }
    }
    if active == before {
        return None;
    }
    let fields = settings.as_object_mut()?;
    fields.insert("activeBusinessModels".into(), json!(active));
    Some(settings)
}

fn arrival(found: &Checked, asked: &Asked, shop: &Value, standing: &Standing) -> Result<Arrival> {
    let settings: &Settings = &standing.settings;
    let head = &found.package.head;
    let mut arriving = Map::new();
    let mut off = Vec::new();
    for (key, value) in &found.package.units {
        let kind = units::kind(key).ok_or_else(|| bad(format!("Unknown unit {key}")))?;
        if standing.same.contains(key) {
            continue;
        }
        let mut value =
            units::heard(kind, value, &head.main_locale, settings).ok_or_else(|| {
                let main = &settings.main_locale;
                conflicts(
                    "language",
                    main,
                    format!("{key} has no name in {main}, the main language of this shop"),
                )
            })?;
        if [Kind::Flow, Kind::Rule].contains(&kind) {
            name_inputs(&mut value, &asked.inputs, shop, &mut arriving)?;
        }
        if kind == Kind::Flow {
            off.push(key.clone());
        }
        fill_others(kind, &mut value, &asked.inputs);
        for (key, unit) in units::received(key, kind, &value, &standing.locales)? {
            if shop.get(&key) != Some(&unit) {
                arriving.insert(key, unit);
            }
        }
    }
    if let Some(settings) = shop
        .get("settings")
        .and_then(|settings| on_sale(settings, &head.sells))
    {
        arriving.insert("settings".into(), settings);
    }
    Ok(Arrival {
        units: arriving,
        off,
    })
}

/// Puts the values of this shop in the places of the inputs no shop keeps by name.
fn fill_others(kind: Kind, value: &mut Value, values: &BTreeMap<String, String>) {
    if ![Kind::Flow, Kind::Rule].contains(&kind) {
        fill(value, values);
        return;
    }
    units::replace(value, &|kind, name| {
        let kept = parse(&format!("input:{kind}:{name}")).is_some();
        if kept {
            None
        } else {
            values.get(name).cloned()
        }
    });
}

fn origin(head: &Head, found: &Checked) -> Origin {
    Origin {
        publisher: head.publisher.clone(),
        name: head.name.clone(),
        version: head.version.clone(),
        digest: found.signature.digest.clone(),
        head: canonical(head),
        signature: json!(found.signature),
    }
}

pub(super) async fn import_of(
    a: &App,
    h: &RequestContext,
    environment: &str,
    asked: Value,
) -> Result<Value> {
    permit(h, "environments.manage")?;
    let t = live(a, h).await?;
    owned(a, &t, environment).await?;
    let asked: Asked = serde_json::from_value(asked)
        .map_err(|_| bad("State the files of a package and its approval"))?;
    let found = checked(&asked.files, &process_config::get().publishers)?;
    agreed(&asked, &found)?;
    let head = &found.package.head;
    let business = json!({"publisher": head.publisher, "name": head.name, "version": head.version, "digest": found.signature.digest});
    scoped(Scope::System, async {
        let host = Releases(a);
        let mut keys: Vec<String> = found.package.units.keys().cloned().collect();
        keys.extend(head.inputs.keys().map(|name| format!("input:{name}")));
        keys.push(format!("business:{}/{}", head.publisher, head.name));
        if !head.sells.is_empty() {
            keys.push("settings".into());
        }
        let mut tx = a.core.db.begin().await?;
        let shop = package::open(&host, &mut tx, h, (&t, environment), &keys).await?;
        let place = (&mut tx, environment);
        let standing = standing(a, h, place, &found, &shop, &asked.inputs).await?;
        if standing.replayed {
            tx.rollback().await?;
            return Ok(json!({"business": business, "environment": environment, "written": [], "replayed": true}));
        }
        standing.admit()?;
        let unchecked = stated(a, environment, &head.inputs, &asked.inputs).await?;
        let arrival = arrival(&found, &asked, &shop, &standing)?;
        let written: Vec<String> = arrival.units.keys().cloned().collect();
        let units = Value::Object(arrival.units);
        package::receive(&host, &mut tx, h, environment, &written, (&units, &shop)).await?;
        let digests: Vec<String> = head.units.iter().map(|unit| unit.digest.clone()).collect();
        let values: Vec<String> = head.units.iter().map(|unit| canonical(&found.package.units[&unit.key])).collect();
        package::keep(&mut tx, h, environment, &origin(head, &found), (&digests, &values)).await?;
        tx.commit().await?;
        Ok(json!({
            "business": business, "environment": environment, "written": written, "replayed": false,
            // What a person still does: switch flows on, and look at the values nobody could look up.
            "off": arrival.off, "unchecked": unchecked,
        }))
    })
    .await
}

pub(super) async fn import_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(asked): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(import_of(&a, &h, &id, asked).await?))
}
