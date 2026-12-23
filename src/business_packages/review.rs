//! What a package brings before anything is written: that its publisher signed exactly these files, that only released
//! fields are in them, and every permission, price and address a person of this shop has to agree to. The same check
//! runs again when the package is imported.
use super::export::refusal;
use super::leaving::carried;
use super::{Tx, origin, units};
use crate::auth::permit;
use crate::commerce;
use crate::foundation::App;
use crate::modular_commerce::sharing;
use crate::sharing::own_values;
use crate::staging::{Releases, live, owned, snapshot};
use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::distribution::{Registered, signed_by};
use veyndo_app_storage::build_versions::digest as package_digest;
use veyndo_core::document::view;
use veyndo_core::document_release::{Kind, Own, Reason, Release, input, release, serves};
use veyndo_core::process_config;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_host::business_package::{Fault, Files, Package, Signature, message};
use veyndo_host::plan::digest;
use veyndo_marketing::domain::flow_actions;
use veyndo_shop::types::settings::Settings;
use veyndo_studio::store::staging_clone::active_manifests;

/// Something a person of the shop agrees to before the package is imported.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Ask {
    /// The digest of the rest, so an approval holds for exactly this value.
    pub id: String,
    /// `permission`, `price` or `address`.
    pub kind: &'static str,
    pub unit: String,
    pub pointer: String,
    pub value: Value,
}

/// A package whose files, signature and fields hold.
pub(super) struct Checked {
    pub package: Package,
    pub signature: Signature,
    pub asks: Vec<Ask>,
    /// Where each input stands: the unit and the place in it.
    pub used: BTreeMap<String, Vec<Value>>,
}

/// Refuses the package with a reason and a name a client can explain.
pub(super) fn refused(status: StatusCode, reason: &str, name: &str, detail: String) -> Error {
    Error(status, detail).at(&refusal(reason, name))
}
fn conflicts(reason: &str, name: &str, detail: String) -> Error {
    refused(StatusCode::CONFLICT, reason, name, detail)
}

/// Whether the publisher signed exactly this head with a key this installation accepts.
fn authentic(package: &Package, signature: Option<Signature>, keys: &Value) -> Result<Signature> {
    let signature = signature.ok_or_else(|| {
        let name = &package.head.publisher;
        refused(
            StatusCode::FORBIDDEN,
            "unsigned",
            name,
            "The package carries no signature of its publisher".into(),
        )
    })?;
    let (publisher, key) = (&signature.publisher, &signature.key_id);
    let reason = match Registered::of(keys, (publisher, key)) {
        Registered::Unknown => "key",
        Registered::Revoked => "revoked",
        Registered::Public(_) => "signature",
    };
    signed_by(
        keys,
        (publisher, key),
        &message(publisher, key, &package.digest()),
        &signature.signature,
        "The signature does not match the content of the package",
    )
    .map_err(|error| refused(error.0, reason, &format!("{publisher}/{key}"), error.1))?;
    Ok(signature)
}

/// Whether every field of a unit is one a package may hold.
fn released(key: &str, kind: Kind, value: &Value, own: &Own) -> Result<Release> {
    let found = release(kind, value, &[], own);
    let place = |pointer: &str| format!("{key}#{pointer}");
    if let Some(pointer) = found.stays.first() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "unknownField",
            &place(pointer),
            format!(
                "{} never leaves a shop, so no package can bring it",
                place(pointer)
            ),
        ));
    }
    let Some(place) = found.findings.iter().find(|finding| !finding.releasable) else {
        return Ok(found);
    };
    let name = format!("{key}#{}", place.pointer);
    let (reason, detail) = match place.reason {
        Reason::UnknownField => ("unknownField", "is on no list of released fields"),
        Reason::Secret => ("secret", "holds a credential"),
        _ => ("shopValue", "names a record of the shop that packed it"),
    };
    Err(refused(
        StatusCode::BAD_REQUEST,
        reason,
        &name,
        format!("{name} {detail}"),
    ))
}

/// What a unit makes the shop do, charge or call.
fn asks(key: &str, kind: Kind, value: &Value, found: &Release) -> Result<Vec<Ask>> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Step {
        action: String,
    }
    let mut asked: Vec<(&'static str, String, Value)> = Vec::new();
    match kind {
        Kind::App => {
            let manifest: Manifest = serde_json::from_value(value.clone())
                .map_err(|_| bad(format!("{key} is no app definition")))?;
            for (at, permission) in manifest.permissions.iter().enumerate() {
                asked.push((
                    "permission",
                    format!("/permissions/{at}"),
                    json!(permission),
                ));
            }
        }
        Kind::Flow => {
            let steps = value.pointer("/pipeline/nodes").and_then(Value::as_array);
            let own = std::iter::once((String::new(), value));
            let steps = steps.into_iter().flatten().enumerate();
            let steps = steps.map(|(at, step)| (format!("/pipeline/nodes/{at}"), step));
            let mut known = BTreeSet::new();
            for (place, step) in own.chain(steps) {
                let action = view::<Step>(step).action;
                if action.is_empty() || action == "pipeline" {
                    continue;
                }
                for permission in flow_actions::permissions(&action) {
                    if known.insert(*permission) {
                        asked.push(("permission", format!("{place}/action"), json!(permission)));
                    }
                }
            }
        }
        // The code decides the price, so a person sees that there is one.
        Kind::PriceRule => {
            let code = value.get("source").cloned().unwrap_or_default();
            asked.push(("price", "/source".into(), code));
        }
        _ => {}
    }
    for field in &found.leaving {
        if field.class == "terms" && !field.value.is_null() {
            asked.push(("price", field.pointer.clone(), field.value.clone()));
        }
    }
    let foreign = [
        Reason::WebAddress,
        Reason::MailAddress,
        Reason::PhoneNumber,
        Reason::AccountNumber,
    ];
    for finding in &found.findings {
        if foreign.contains(&finding.reason) {
            let stated = value.pointer(&finding.pointer).cloned();
            let stated = stated.unwrap_or_else(|| json!(finding.excerpt));
            if stated.as_str().and_then(input).is_none() {
                asked.push(("address", finding.pointer.clone(), stated));
            }
        }
    }
    let mut asks: Vec<Ask> = asked
        .into_iter()
        .map(|(kind, pointer, value)| Ask {
            id: digest(&json!([kind, key, pointer, value])),
            kind,
            unit: key.to_owned(),
            pointer,
            value,
        })
        .collect();
    asks.dedup_by(|a, b| a.id == b.id);
    Ok(asks)
}

/// Checks the files of a package without a look at the shop.
pub(super) fn checked(files: &Files, keys: &Value) -> Result<Checked> {
    let (package, signature) = Package::read(files).map_err(|problem| {
        let detail = match problem.fault {
            Fault::Missing => format!("The package has no file {}", problem.file),
            Fault::Unknown => format!("The package does not name its file {}", problem.file),
            Fault::Layout => format!("{} is not written as a package writes it", problem.file),
            Fault::Digest => format!("{} was changed after the package was made", problem.file),
            Fault::Publisher => {
                "Somebody else signed this package than the publisher it names".into()
            }
            Fault::Format => "This installation reads another format of packages".into(),
            Fault::Size => "The package has too many files or bytes".into(),
        };
        refused(
            StatusCode::BAD_REQUEST,
            problem.fault.name(),
            &problem.file,
            detail,
        )
    })?;
    let signature = authentic(&package, signature, keys)?;
    let own = Own {
        carried: carried(
            package
                .units
                .iter()
                .map(|(key, value)| (key.as_str(), value)),
        ),
        ..Own::default()
    };
    let (mut all, mut inputs) = (Vec::new(), BTreeMap::new());
    let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (key, value) in &package.units {
        let kind = units::kind(key).ok_or_else(|| bad(format!("Unknown unit {key}")))?;
        let found = released(key, kind, value, &own)?;
        all.extend(asks(key, kind, value, &found)?);
        inputs.extend(found.inputs.clone());
        units::texts(value, "", &mut |pointer, text| {
            if let Some((_, name)) = input(text) {
                let place = json!({"unit": key, "pointer": pointer});
                used.entry(name.to_owned()).or_default().push(place);
            }
        });
    }
    let sold = package.head.sells.iter().find(|sold| {
        let key = format!("model:{}@{}", sold.id, sold.version);
        let brought = package.units.get(&key);
        let digest = |unit: &Value| {
            let digest = unit.pointer("/root/digest").and_then(Value::as_str);
            digest.map(str::to_owned)
        };
        brought.is_some_and(|unit| digest(unit) != sold.digest)
    });
    if inputs != package.head.inputs || sold.is_some() {
        let detail = "The head of the package states something else than its files".into();
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "layout",
            "business.json",
            detail,
        ));
    }
    Ok(Checked {
        package,
        signature,
        asks: all,
        used,
    })
}

/// What the shop makes of a checked package.
pub(super) struct Standing {
    pub settings: Arc<Settings>,
    pub locales: units::Locales,
    /// The sandbox already holds exactly this version of the business.
    pub replayed: bool,
    /// Units the sandbox does not have, or has with the same content.
    pub same: BTreeSet<String>,
    /// Every reason why the package cannot be imported, each with what it concerns.
    pub against: Vec<(&'static str, String, String)>,
}
impl Standing {
    pub(super) fn admit(&self) -> Result<()> {
        match self.against.first() {
            Some((reason, name, detail)) => Err(conflicts(reason, name, detail.clone())),
            None => Ok(()),
        }
    }
}

/// Whether two documents of a unit state the same, whatever this shop calls the values of its own.
fn alike(kind: Kind, one: &Value, other: &Value, own: &Own) -> bool {
    let read = |value: &Value| {
        let found = release(kind, value, &[], own);
        (found.document, found.unnamed)
    };
    read(one) == read(other)
}

/// Compares a package with the sandbox `stage`.
pub(super) async fn standing(
    a: &App,
    h: &RequestContext,
    (tx, stage): (&mut Tx<'_>, &str),
    found: &Checked,
    shop: &Value,
    values: &BTreeMap<String, String>,
) -> Result<Standing> {
    let head = &found.package.head;
    let settings = commerce::config(a, stage).await?.0;
    let mut against: Vec<(&'static str, String, String)> = Vec::new();
    let known = origin::all(tx, stage).await?.into_iter();
    let known = known.filter(|k| (&k.publisher, &k.name) == (&head.publisher, &head.name));
    let digest = found.package.digest();
    let mut replayed = false;
    for origin in known {
        replayed = origin.digest == digest;
        if !replayed {
            against.push((
                "version",
                format!("{}/{}", head.publisher, head.name),
                format!(
                    "The shop already has version {} of this business; another version has to be merged with it",
                    origin.version
                ),
            ));
        }
    }
    let shop = shop.as_object().ok_or_else(|| bad("Invalid snapshot"))?;
    if !serves(Some(&head.languages), &settings.main_locale) {
        against.push((
            "language",
            settings.main_locale.clone(),
            format!(
                "The texts of the business lack {}, the main language of this shop",
                settings.main_locale
            ),
        ));
    }
    let currency = &settings.currencies.base_currency;
    if *currency != head.currency {
        against.push((
            "currency",
            head.currency.clone(),
            format!(
                "The business states its prices in {} and this shop in {currency}",
                head.currency
            ),
        ));
    }
    against.extend(requirements(a, h, (&mut *tx, stage), found, shop).await?);
    let own = Own {
        carried: carried(
            found
                .package
                .units
                .iter()
                .map(|(key, value)| (key.as_str(), value)),
        ),
        ..Own::default()
    };
    let locales = units::Locales::of(&mut *tx, shop).await?;
    let mut same = BTreeSet::new();
    for (key, value) in &found.package.units {
        let Some(kind) = units::kind(key) else {
            continue;
        };
        if kind == Kind::Surface {
            against.push(("surface", key.clone(), format!("This installation builds no surface from a package yet, so {key} cannot be imported")));
            continue;
        }
        let equal = if kind == Kind::Model {
            let mut parts = sharing::release_units(value)?.into_iter();
            let mut any = false;
            let equal = parts.all(|(part, unit)| {
                let there = shop.get(&part);
                any |= there.is_some_and(|there| there.get("digest") != unit.get("digest"));
                there == Some(&unit)
            });
            if any { None } else { Some(equal) }
        } else {
            let there = shop
                .get(key)
                .map(|there| units::document(kind, there, &locales));
            match there {
                None => Some(false),
                Some(there) => {
                    let mut value = value.clone();
                    veyndo_core::document_release::fill(&mut value, values);
                    let arrived = units::heard(kind, &value, &head.main_locale, &settings);
                    arrived
                        .is_some_and(|arrived| alike(kind, &arrived, &there, &own))
                        .then_some(true)
                }
            }
        };
        match equal {
            Some(true) => {
                same.insert(key.clone());
            }
            Some(false) => {}
            None => against.push((
                "exists",
                key.clone(),
                format!("This shop already has another {key}, which the package would replace"),
            )),
        }
    }
    Ok(Standing {
        locales,
        settings,
        replayed,
        same,
        against,
    })
}

/// What the business needs and this shop does not have.
async fn requirements(
    a: &App,
    h: &RequestContext,
    (tx, stage): (&mut Tx<'_>, &str),
    found: &Checked,
    shop: &Map<String, Value>,
) -> Result<Vec<(&'static str, String, String)>> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Installed {
        manifest: Value,
        active: bool,
    }
    let head = &found.package.head;
    let mut lacks = Vec::new();
    // An app with a service of its own never runs in a sandbox, so the live shop answers for it.
    let live = live(a, h).await?;
    let mut run: BTreeSet<String> = active_manifests(tx, &live)
        .await?
        .iter()
        .map(package_digest)
        .collect();
    let there = shop.iter().filter(|(key, _)| key.starts_with("app:"));
    let there = there.map(|(_, app)| view::<Installed>(app));
    run.extend(
        there
            .filter(|there| there.active)
            .map(|there| package_digest(&there.manifest)),
    );
    for app in &head.requires.apps {
        let name = format!("{}@{}", app.id, app.version);
        let fits = app.digest.as_ref().is_some_and(|app| run.contains(app));
        if !fits {
            let detail =
                format!("The business needs the app {name} exactly as its publisher had it");
            lacks.push(("app", name, detail));
        }
    }
    // A model may ask for what an app of the package brings; whether it can run is then checked with the app installed.
    if !found
        .package
        .units
        .keys()
        .any(|key| key.starts_with("app:"))
    {
        let asked = head.requires.capabilities.iter();
        let asked = asked.map(|needed| (needed.id.as_str(), needed.version.as_str()));
        for (id, version) in sharing::lacking(a, h, stage, asked).await? {
            let name = format!("{id}@{version}");
            let detail = format!("The business needs the capability {id} in version {version}");
            lacks.push(("capability", name, detail));
        }
    }
    for sold in &head.sells {
        let name = format!("{}@{}", sold.id, sold.version);
        let brought = found.package.units.contains_key(&format!("model:{name}"));
        if !brought && sharing::built_in(&sold.id, &sold.version) != sold.digest {
            let detail =
                format!("This installation has no business model {name} as the publisher sells it");
            lacks.push(("model", name, detail));
        }
    }
    Ok(lacks)
}

/// The values this shop would most likely state: the only record of a kind it has, or the input of the same name.
fn suggested(shop: &Value, name: &str, kind: &str) -> Option<String> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Input {
        kind: String,
        value: Option<String>,
    }
    let known: Input = view(shop.get(format!("input:{name}"))?);
    known.value.filter(|_| known.kind == kind)
}

fn shown(found: &Checked, standing: &Standing, shop: &Value) -> Value {
    let head = &found.package.head;
    let units: Vec<Value> = found
        .package
        .units
        .iter()
        .map(|(key, value)| {
            let title = ["name", "title", "slug"]
                .iter()
                .find_map(|name| value.get(name));
            json!({
                "key": key,
                "kind": units::kind(key),
                "title": title,
                "state": if standing.same.contains(key) { "same" } else { "new" },
            })
        })
        .collect();
    let inputs = head.inputs.iter().map(|(name, kind)| {
        json!({"name": name, "kind": kind, "used": found.used.get(name), "suggested": suggested(shop, name, kind)})
    });
    let against = standing
        .against
        .iter()
        .map(|(reason, name, detail)| json!({"reason": reason, "name": name, "detail": detail}));
    json!({
        "digest": found.signature.digest,
        "publisher": head.publisher, "name": head.name, "version": head.version, "keyId": found.signature.key_id,
        "card": head.card, "software": head.software,
        "mainLocale": head.main_locale, "languages": head.languages, "currency": head.currency,
        "requires": head.requires, "sells": head.sells,
        "inputs": inputs.collect::<Vec<_>>(),
        "units": units,
        "asks": found.asks,
        "against": against.collect::<Vec<_>>(),
        "replayed": standing.replayed,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    files: Files,
}

/// The live shop of the caller, once the environment is one of its own. An environment is a shop beside it, so a request
/// that sees only its own shop asks here.
pub(super) async fn place(a: &App, h: &RequestContext, environment: &str) -> Result<String> {
    permit(h, "environments.manage")?;
    let t = live(a, h).await?;
    scoped(Scope::System, owned(a, &t, environment)).await?;
    Ok(t)
}

pub(super) async fn review_of(
    a: &App,
    h: &RequestContext,
    environment: &str,
    asked: Value,
) -> Result<Value> {
    place(a, h, environment).await?;
    let asked: Asked =
        serde_json::from_value(asked).map_err(|_| bad("State the files of a package"))?;
    let found = checked(&asked.files, &process_config::get().publishers)?;
    scoped(Scope::System, async {
        let mut tx = a.core.db.begin().await?;
        let shop = snapshot(&Releases(a), &mut tx, environment).await?;
        let place = (&mut tx, environment);
        let standing = standing(a, h, place, &found, &shop, &BTreeMap::new()).await?;
        tx.rollback().await?;
        Ok(shown(&found, &standing, &shop))
    })
    .await
}

pub(super) async fn review_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(asked): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(review_of(&a, &h, &id, asked).await?))
}

/// Refuses values that are missing or name nothing in this shop. Returns the inputs a person has to check.
pub(super) async fn stated(
    a: &App,
    stage: &str,
    kinds: &BTreeMap<String, String>,
    values: &BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let empty = |name: &&String| {
        values
            .get(*name)
            .is_none_or(|value| value.trim().is_empty())
    };
    if let Some(missing) = kinds.keys().find(empty) {
        return Err(conflicts(
            "input",
            missing,
            format!("State the value of this shop for {missing}"),
        ));
    }
    if let Some(unknown) = values.keys().find(|name| !kinds.contains_key(*name)) {
        return Err(conflicts(
            "input",
            unknown,
            format!("The package has no input {unknown}"),
        ));
    }
    own_values::chosen(a, stage, kinds, values).await
}
