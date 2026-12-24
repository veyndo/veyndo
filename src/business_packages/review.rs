//! What a package brings before anything is written: that its publisher signed exactly these files, that only released
//! fields are in them, and every permission, price, address and statement of a contract a person of this shop has to
//! agree to. The same check runs again when the package is imported.
use super::export::{CARD, card, refusal};
use super::inputs::Inputs;
use super::leaving::carried;
use super::origin::{self, Base};
use super::upgrade::{self, Plan, Said, State as Became};
use super::{Tx, pages, understood, units};
use crate::auth::permit;
use crate::foundation::App;
use crate::modular_commerce::sharing::{self, Share};
use crate::sharing::own_values;
use crate::staging::{Releases, live, owned, snapshot};
use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::distribution::{Registered, signed_by};
use veyndo_app_platform::domain::package_contract::{apart, beside, statements};
use veyndo_app_storage::build_versions::digest as package_digest;
use veyndo_core::document::view;
use veyndo_core::document_merge::Decisions;
use veyndo_core::document_release::{Kind, Own, Reason, Release, child, input, release, serves};
use veyndo_core::localized::valid_locale_key;
use veyndo_core::process_config;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_host::business_package::{FORMAT, Fault, Files, Head, Package, Signature, message};
use veyndo_host::plan::digest;
use veyndo_marketing::domain::flow_actions;
use veyndo_shop::domain::defaults::decode;
use veyndo_shop::types::settings::Settings;
use veyndo_studio::domain::staging_access::can_read;
use veyndo_studio::store::staging_clone::active_manifests;

/// Something a person of the shop agrees to before the package is imported.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Ask {
    /// The digest of the rest, so an approval holds for exactly this value.
    pub id: String,
    /// `permission`, `contract`, `code`, `price` or `address`.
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
    /// What the models give partners of every payment.
    pub shares: Vec<Share>,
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
        &message(package.head.format, publisher, key, &package.digest()),
        &signature.signature,
        "The signature does not match the content of the package",
    )
    .map_err(|error| refused(error.0, reason, &format!("{publisher}/{key}"), error.1))?;
    Ok(signature)
}

/// Whether every field of a unit is one a package may hold.
fn released(key: &str, found: Release) -> Result<Release> {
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

fn items<'a>(value: &'a Value, pointer: &str) -> impl Iterator<Item = (usize, &'a Value)> {
    let items = value.pointer(pointer).and_then(Value::as_array);
    items.into_iter().flatten().enumerate()
}

/// The definition of an app and its contract, as one unit of a package holds them.
fn definition(key: &str, value: &Value) -> Result<(Manifest, Option<Value>)> {
    let (manifest, contract) = apart(value.clone());
    let manifest =
        serde_json::from_value(manifest).map_err(|_| bad(format!("{key} is no app definition")))?;
    Ok((manifest, contract))
}

/// Refuses a contract an installation of this app would refuse.
fn contracted(key: &str, value: &Value, keys: &Value) -> Result<()> {
    let (manifest, contract) = definition(key, value)?;
    let read = contract.map(|contract| beside(&manifest, &contract, keys));
    read.transpose().map(|_| ()).map_err(|error| {
        let place = format!("{key}#/contract");
        refused(
            StatusCode::BAD_REQUEST,
            "invalid",
            &place,
            format!("{place}: {}", error.1),
        )
    })
}

/// What a unit makes the shop do, charge or call.
pub(super) fn asks(key: &str, kind: Kind, value: &Value, found: &Release) -> Result<Vec<Ask>> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Step {
        action: String,
    }
    let mut asked: Vec<(&'static str, String, Value)> = Vec::new();
    match kind {
        Kind::App => {
            let (manifest, contract) = definition(key, value)?;
            for (at, permission) in manifest.permissions.iter().enumerate() {
                asked.push((
                    "permission",
                    format!("/permissions/{at}"),
                    json!(permission),
                ));
            }
            // By its contract an agent runs a tool without asking, another app calls it, and a way back changes records.
            let stated = contract.iter().flat_map(statements);
            asked.extend(stated.map(|(at, stated)| ("contract", format!("/contract{at}"), stated)));
        }
        Kind::Flow => {
            let own = std::iter::once((String::new(), value));
            let steps = items(value, "/pipeline/nodes");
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
        // What a buyer gets under a parameter an offer does not state.
        Kind::Model => {
            for (at, definition) in items(value, "/definitions") {
                let parameters = definition.get("parameters").and_then(Value::as_object);
                for (name, parameter) in parameters.into_iter().flatten() {
                    let stated = parameter.get("default").filter(|value| !value.is_null());
                    if let Some(stated) = stated {
                        let place = child(&format!("/definitions/{at}/parameters"), name);
                        asked.push(("price", format!("{place}/default"), stated.clone()));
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
    for field in found.leaving.iter().filter(|field| !field.value.is_null()) {
        match field.class {
            "terms" => asked.push(("price", field.pointer.clone(), field.value.clone())),
            // An app changes the amounts of a cart with its programs.
            "code" if kind == Kind::App => {
                asked.push(("price", field.pointer.clone(), field.value.clone()));
            }
            // What somebody wrote for a page runs in the browser of whoever opens it.
            "code" if kind == Kind::Surface => {
                asked.push(("code", field.pointer.clone(), field.value.clone()));
            }
            // Nobody reads a compiled program, so its digest stands for it.
            "component" if kind == Kind::App => {
                asked.push(("price", field.pointer.clone(), json!(digest(&field.value))));
            }
            _ => {}
        }
    }
    let foreign = [
        Reason::WebAddress,
        Reason::MailAddress,
        Reason::PhoneNumber,
        Reason::AccountNumber,
    ];
    // A person agrees to the sources of a page as a whole, with every address in them.
    let findings = found.findings.iter().filter(|_| kind != Kind::Surface);
    for finding in findings {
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
            Fault::Format => {
                format!("This installation reads packages up to format {FORMAT} and not this one")
            }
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
    let head = &package.head;
    let misstated = || {
        let detail = "The head of the package states something else than its files".into();
        refused(StatusCode::BAD_REQUEST, "layout", "business.json", detail)
    };
    if !head.languages.contains(&head.main_locale)
        || !head.languages.iter().all(|locale| valid_locale_key(locale))
    {
        return Err(misstated());
    }
    // The card is shown before anything else, so it holds a title and nothing that stays in a shop.
    let (_, about) = card(&head.card, &[], &own, &head.main_locale)?;
    released(CARD, about)?;
    let (mut all, mut inputs, mut shares) = (Vec::new(), BTreeMap::new(), Vec::new());
    let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (key, value) in &package.units {
        let kind = units::kind(key).ok_or_else(|| bad(format!("Unknown unit {key}")))?;
        if !units::is_named(key, kind, value) {
            let detail = format!("The file of {key} describes something else than {key}");
            return Err(refused(StatusCode::BAD_REQUEST, "layout", key, detail));
        }
        let found = released(key, release(kind, value, &[], &own))?;
        if kind == Kind::App {
            contracted(key, value, keys)?;
        }
        if kind == Kind::Surface {
            pages::sound(key, value, &package)?;
        }
        all.extend(asks(key, kind, value, &found)?);
        inputs.extend(found.inputs.clone());
        if kind == Kind::Model {
            shares.extend(sharing::shares(value)?);
        }
        units::texts(value, "", &mut |pointer, text| {
            if let Some((_, name)) = input(text) {
                let place = json!({"unit": key, "pointer": pointer});
                used.entry(name.to_owned()).or_default().push(place);
            }
        });
    }
    let sold = head.sells.iter().find(|sold| {
        let key = format!("model:{}@{}", sold.id, sold.version);
        let brought = package.units.get(&key);
        let digest = |unit: &Value| {
            let digest = unit.pointer("/root/digest").and_then(Value::as_str);
            digest.map(str::to_owned)
        };
        brought.is_some_and(|unit| digest(unit) != sold.digest)
    });
    if inputs != head.inputs || sold.is_some() {
        return Err(misstated());
    }
    Ok(Checked {
        package,
        signature,
        asks: all,
        used,
        shares,
    })
}

/// A reason why a package cannot be imported, what it concerns and the sentence for a client without its own words.
pub(super) type Against = (&'static str, String, String);

/// What this shop is to the package as a whole.
pub(super) struct Standing {
    pub settings: Settings,
    pub locales: units::Locales,
    /// The version of the business the shop took over before.
    pub base: Option<Base>,
    /// The sandbox already holds exactly this version of the business.
    pub replayed: bool,
    /// Whether the package has texts in the main language of the shop, and whether its prices fit too.
    pub speaks: bool,
    pub fits: bool,
    pub against: Vec<Against>,
}

impl Standing {
    pub(super) fn inputs(
        &self,
        found: &Checked,
        shop: &Value,
        stated: &BTreeMap<String, String>,
    ) -> Result<Inputs> {
        let shop = shop.as_object().ok_or_else(|| bad("Invalid snapshot"))?;
        let asked = &found.package.head.inputs;
        let inputs = Inputs::of(asked, self.base.as_ref(), (shop, &self.locales), stated)?;
        inputs.partners(&found.shares)?;
        Ok(inputs)
    }
}

/// Refuses an import for the first of these reasons.
pub(super) fn admit(against: &[Against]) -> Result<()> {
    match against.first() {
        Some((reason, name, detail)) => Err(conflicts(reason, name, detail.clone())),
        None => Ok(()),
    }
}

/// Where a package is to arrive: the live shop of the caller and one of its sandboxes, in one transaction.
pub(super) struct Place<'a, 't> {
    pub tx: &'a mut Tx<'t>,
    pub live: &'a str,
    pub stage: &'a str,
}

/// Compares a package with the sandbox. Everything is read on the connection of the caller: a request that waited for
/// a second one while it holds the first would stop every other request of the server.
pub(super) async fn standing(
    h: &RequestContext,
    Place { tx, live, stage }: Place<'_, '_>,
    found: &Checked,
    shop: &Value,
) -> Result<Standing> {
    let head = &found.package.head;
    let settings = decode(shop.get("settings").cloned().unwrap_or_default())?;
    let mut against: Vec<Against> = Vec::new();
    let base = origin::of(tx, stage, &head.publisher, &head.name).await?;
    let replayed = base
        .as_ref()
        .is_some_and(|base| base.origin.digest == found.package.digest());
    if !replayed {
        against.extend(succeeds(&mut *tx, live, head, base.as_ref()).await?);
    }
    let shop = shop.as_object().ok_or_else(|| bad("Invalid snapshot"))?;
    let speaks = serves(Some(&head.languages), &settings.main_locale);
    if !speaks {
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
    against.extend(requirements(h, (&mut *tx, live, stage), found, shop).await?);
    Ok(Standing {
        locales: units::Locales::of(&mut *tx, shop).await?,
        fits: speaks && *currency == head.currency,
        settings,
        base,
        replayed,
        speaks,
        against,
    })
}

/// Why this version cannot follow the one the sandbox has. A version is taken over once, only a higher one follows it, and
/// a sandbox that knows less than the live shop would take changes of the live shop for changes of the publisher.
async fn succeeds(
    tx: &mut Tx<'_>,
    live: &str,
    head: &Head,
    base: Option<&Base>,
) -> Result<Option<Against>> {
    let business = format!("{}/{}", head.publisher, head.name);
    let number = |version: &str| semver::Version::parse(version).ok();
    let after = |one: &str, other: &str| {
        number(one)
            .zip(number(other))
            .is_some_and(|(one, other)| one.cmp_precedence(&other).is_gt())
    };
    let known = origin::all(tx, live).await?.into_iter();
    let known = known
        .filter(|known| (&known.publisher, &known.name) == (&head.publisher, &head.name))
        .map(|known| known.version);
    let here = base.map(|base| base.origin.version.as_str());
    for live in known {
        if here.is_none_or(|here| after(&live, here)) {
            let detail = format!(
                "The live shop has version {live} of this business already; import it into a new sandbox"
            );
            return Ok(Some(("behind", business, detail)));
        }
    }
    Ok(here.filter(|here| !after(&head.version, here)).map(|here| {
        if after(here, &head.version) {
            let detail = format!(
                "The shop has version {here} of this business already; an earlier one cannot follow it"
            );
            ("older", business, detail)
        } else {
            let detail = format!(
                "The shop has version {here} of this business with other content; a changed business needs a higher version"
            );
            ("version", business, detail)
        }
    }))
}

pub(super) fn untold(key: &str, main: &str) -> (&'static str, String, String) {
    let detail = format!("{key} has no name in {main}, the main language of this shop");
    ("language", main.to_owned(), detail)
}

/// What the business needs and this shop does not have.
async fn requirements(
    h: &RequestContext,
    (tx, live, stage): (&mut Tx<'_>, &str, &str),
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
    let mut run: BTreeSet<String> = active_manifests(tx, live)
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
        for (id, version) in sharing::lacking(&mut *tx, h, stage, asked).await? {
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

/// The kind of an input that names who gets a share of the money.
const PARTNER: &str = "partner";

/// The value this shop would most likely state: the one its own input of the same name and kind has.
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

fn shown(
    h: &RequestContext,
    (found, standing): (&Checked, &Standing),
    (inputs, plan): (&Inputs, &Plan),
    shop: &Value,
) -> Value {
    let head = &found.package.head;
    let asked = head.inputs.iter().map(|(name, kind)| {
        let settled = inputs.settled.get(name).cloned();
        let known = settled.is_some();
        // A value of the shop is shown to whoever may read its inputs, a partner to whoever may read the model.
        let suggested = settled.or_else(|| suggested(shop, name, kind));
        let place = if kind == PARTNER { "model" } else { "input" };
        let suggested = suggested.filter(|_| can_read(h, &format!("{place}:{name}")));
        json!({
            "name": name, "kind": kind, "used": found.used.get(name), "suggested": suggested, "settled": known,
        })
    });
    let against = standing.against.iter().chain(&plan.against);
    let against = against
        .map(|(reason, name, detail)| json!({"reason": reason, "name": name, "detail": detail}));
    let mut counts: BTreeMap<Became, usize> = BTreeMap::new();
    for step in &plan.steps {
        *counts.entry(step.state).or_default() += 1;
    }
    let settings = &standing.settings;
    json!({
        "digest": found.signature.digest,
        "publisher": head.publisher, "name": head.name, "version": head.version, "keyId": found.signature.key_id,
        "card": head.card, "software": head.software,
        "mainLocale": head.main_locale, "languages": head.languages, "currency": head.currency,
        "requires": head.requires, "sells": head.sells,
        "inputs": asked.collect::<Vec<_>>(),
        "shares": found.shares,
        "units": plan.steps,
        "asks": plan.asks,
        "against": against.collect::<Vec<_>>(),
        "replayed": standing.replayed,
        "upgrade": {
            "from": standing.base.as_ref().map(|base| &base.origin.version),
            "to": head.version,
            "digest": plan.digest,
            "counts": counts,
        },
        // What a reader needs beside the values of this shop.
        "shop": {
            "mainLocale": settings.main_locale,
            "currency": settings.currencies.base_currency,
            "languages": standing.locales.ids,
        },
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    files: Files,
    /// Values of this shop for the inputs, as far as a person stated them.
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    /// The side a person chose at each place both sides changed.
    #[serde(default)]
    decisions: Decisions,
    /// Units that stay as they are in this shop.
    #[serde(default)]
    keep: BTreeSet<String>,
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
    let live = place(a, h, environment).await?;
    let asked: Asked = understood(asked)?;
    let found = checked(&asked.files, &process_config::get().publishers)?;
    scoped(Scope::System, async {
        let mut tx = a.core.db.begin().await?;
        let shop = snapshot(&Releases(a), &mut tx, environment).await?;
        let place = Place {
            tx: &mut tx,
            live: &live,
            stage: environment,
        };
        let standing = standing(h, place, &found, &shop).await?;
        let inputs = standing.inputs(&found, &shop, &asked.inputs)?;
        let said = Said {
            decisions: &asked.decisions,
            keep: &asked.keep,
        };
        let meeting = (&found, &standing, &inputs);
        let plan = upgrade::plan(a, h, &mut tx, meeting, &shop, said).await?;
        tx.rollback().await?;
        Ok(shown(h, (&found, &standing), (&inputs, &plan), &shop))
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
    tx: &mut Tx<'_>,
    (stage, settings): (&str, &Settings),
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
    own_values::chosen_in(tx, (stage, settings), kinds, values).await
}

#[cfg(test)]
mod tests {
    //! What a person has to agree to before it arrives.
    use super::*;

    fn prices(key: &str, kind: Kind, value: &Value) -> Vec<(String, Value)> {
        let found = release(kind, value, &[], &Own::default());
        let asks = asks(key, kind, value, &found).unwrap().into_iter();
        asks.filter(|ask| ask.kind == "price")
            .map(|ask| (ask.pointer, ask.value))
            .collect()
    }

    #[test]
    fn the_programs_of_an_app_are_prices_to_approve() {
        let furniture = include_str!("../../extensions/apps/furniture-configurator/manifest.json");
        let mut app: Value = serde_json::from_str(furniture).unwrap();
        app["commerceHooks"] = json!({"source": "AGFzbQ0AAQA=", "hooks": ["cart"], "records": [], "program": {"language": "rust", "source": "fn price() {}"}});
        let source = app.pointer("/configuration/wasmSource").cloned();
        let found = prices("app:furniture", Kind::App, &app);
        let of = |place: &str| {
            found
                .iter()
                .find(|(at, _)| at == place)
                .map(|(_, v)| v.clone())
        };
        assert!(
            source.is_some() && of("/configuration/wasmSource") == source,
            "{found:?}"
        );
        assert_eq!(
            of("/commerceHooks/program/source"),
            Some(json!("fn price() {}"))
        );
        assert_eq!(
            of("/commerceHooks/source"),
            Some(json!(digest(&json!("AGFzbQ0AAQA="))))
        );
    }

    #[test]
    fn what_a_model_charges_without_an_offer_that_states_it_is_a_price_to_approve() {
        let model = json!({"root": {"id": "day", "version": "1.0.0"}, "definitions": [{"id": "day", "version": "1.0.0", "parameters": {
            "deposit": {"valueType": "money", "required": false, "default": 900}, "seats": {"valueType": "integer", "required": true, "default": null},
        }}]});
        let place = "/definitions/0/parameters/deposit/default".to_owned();
        assert_eq!(
            prices("model:day@1.0.0", Kind::Model, &model),
            [(place, json!(900))]
        );
    }
}
