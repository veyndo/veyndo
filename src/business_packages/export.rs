//! The shop that packs its business: a preview that names every field that leaves, everything that waits for a decision
//! and everything that stays, and the files once nothing is open. Nothing is stored; the same business gives the same files.
use super::leaving::{self, Decided};
use super::origin::{self, Base};
use super::selection::{self, Business, Wish};
use super::{Tx, pages, understood, units};
use crate::auth::permit;
use crate::commerce;
use crate::foundation::App;
use crate::sharing::own_values;
use crate::staging::{Releases, live, snapshot};
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::document::view;
use veyndo_core::document_release::{
    Choice, Decision, Finding, Kind, Leaving, Own, Reason, Release, release, serves,
};
use veyndo_core::localized::valid_locale_key;
use veyndo_core::{Error, RequestContext, Result, bad};
use veyndo_host::business_package::{
    Files, Head, Package, SIGNATURE, Signature, UNITS, named, signature_file,
};
use veyndo_studio::domain::staging_access as access;
use veyndo_studio::ports::ReleaseHost;

/// What the owner packs and decided. A business that came in a package states its publisher and name; everything else is
/// then what that package says until the owner states something else.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Packing {
    publisher: String,
    name: String,
    #[serde(default)]
    version: Option<String>,
    /// Title, description and licence, the texts by language.
    #[serde(default)]
    card: Option<Value>,
    /// Units that go along although nothing in the business needs them.
    #[serde(default)]
    with: Vec<String>,
    #[serde(default)]
    without: Vec<String>,
    /// Reasons that are released for the whole business: `terms` and `freeText`.
    #[serde(default)]
    together: BTreeSet<Reason>,
    /// The decisions about single places, by unit.
    #[serde(default)]
    decisions: BTreeMap<String, Vec<Decision>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Exporting {
    business: Packing,
    /// The digest of the preview the owner looked at.
    digest: String,
    approve: bool,
}

/// One unit of a preview.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    key: String,
    kind: Kind,
    digest: String,
    /// `new`, `changed` or `same` against the package this business came in.
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<&'static str>,
    needed_by: BTreeSet<String>,
    /// Places that never leave.
    stays: Vec<String>,
    /// Every field of the contract an app leaves with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    contract: Vec<Leaving>,
    findings: Vec<Finding>,
    /// What another shop can read as its name.
    title: Value,
}

/// Where the fields of the contract of an app stand.
const CONTRACT: &str = "/contract/";
/// The name decisions about the words of the card are stated under.
pub(super) const CARD: &str = "card";

struct Packed {
    package: Package,
    signature: Option<Signature>,
    business: Business,
    shown: Vec<Shown>,
    open: usize,
    inputs: Vec<Value>,
}

fn first<'a>(values: &'a Value, names: &[&str]) -> Option<&'a Value> {
    names
        .iter()
        .find_map(|name| values.get(name))
        .filter(|value| !value.is_null())
}

fn untitled() -> Error {
    Error::validation(
        &refusal("title", ""),
        "A business needs a title in its main language and a license".into(),
    )
}

/// The words of the card. The owner writes them for whoever gets the business, so a long text needs no decision.
pub(super) fn card(
    stated: &Value,
    decided: &[Decision],
    own: &Own,
    main: &str,
) -> Result<(Value, Release)> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Card {
        title: BTreeMap<String, String>,
        #[serde(default)]
        description: BTreeMap<String, String>,
        license: String,
    }
    let read: Card = serde_json::from_value(stated.clone()).map_err(|_| untitled())?;
    let texts = read.title.iter().chain(&read.description);
    let own_title = [Some(main), main.split('-').next()]
        .into_iter()
        .flatten()
        .filter_map(|locale| read.title.get(locale))
        .any(|title| !title.trim().is_empty());
    if !own_title
        || read.license.trim().is_empty()
        || !texts.clone().all(|(locale, _)| valid_locale_key(locale))
    {
        return Err(untitled());
    }
    let mut decisions = decided.to_vec();
    let found = release(Kind::Card, stated, &decisions, own);
    let long = found
        .open()
        .filter(|place| place.reason == Reason::FreeText);
    decisions.extend(long.map(|place| Decision {
        pointer: place.pointer.clone(),
        reason: place.reason,
        choice: Choice::Release,
    }));
    let released = release(Kind::Card, stated, &decisions, own);
    Ok((released.document.clone(), released))
}

/// The languages every unit has all of its translated texts in. The main language of the shop counts: the business runs in
/// it here, whatever a text without a translation is written in.
fn languages(main: &str, found: &BTreeMap<String, Release>) -> Vec<String> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Translated {
        description: String,
        translations: Vec<Text>,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Text {
        locale: String,
        name: Option<String>,
        description: Option<String>,
    }
    let says = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.trim().is_empty());
    let mut all: Option<Vec<String>> = None;
    for (key, release) in found {
        let known = if key.starts_with("product:") {
            let product: Translated = view(&release.document);
            let told = product.translations.iter().filter(|text| {
                says(&text.name)
                    && (product.description.trim().is_empty() || says(&text.description))
            });
            Some(told.map(|text| text.locale.clone()).collect())
        } else {
            release.languages()
        };
        all = match (all, known) {
            // One unit says `de` where another one says `de-DE`.
            (Some(all), Some(known)) => {
                let shared = all.iter().filter(|l| serves(Some(&known), l));
                let more = known.iter().filter(|l| serves(Some(&all), l));
                Some(shared.chain(more).cloned().collect())
            }
            (all, known) => all.or(known),
        };
    }
    let mut all: BTreeSet<String> = all.unwrap_or_default().into_iter().collect();
    all.insert(main.to_owned());
    all.into_iter().collect()
}

/// Whether the business has a name, and as much in it as one package holds.
fn packable(asked: &Packing, version: &str, business: &Business) -> Result<()> {
    if !named(&asked.publisher, &asked.name, version) {
        return Err(Error::validation(
            &refusal("identity", ""),
            "State publisher and name in small letters, digits, - and _, and a version such as 1.0.0".into(),
        ));
    }
    if business.units.is_empty() && business.sells.is_empty() {
        return Err(Error::conflict_at(
            &refusal("empty", ""),
            "This shop has no business to pack yet: it sells no model and has no app, flow or rule of its own".into(),
        ));
    }
    if business.units.len() > UNITS {
        return Err(Error::validation(
            &refusal("size", &business.units.len().to_string()),
            format!(
                "A package holds at most {UNITS} units and this business has {}",
                business.units.len()
            ),
        ));
    }
    Ok(())
}

/// Every unit of the package as a person looks at it, compared with the state its publisher signed.
fn shown(
    found: BTreeMap<String, Release>,
    package: &Package,
    business: &Business,
    signed: Option<&BTreeMap<String, Value>>,
) -> Vec<Shown> {
    let digests: BTreeMap<&str, &str> = package
        .head
        .units
        .iter()
        .map(|unit| (unit.key.as_str(), unit.digest.as_str()))
        .collect();
    let units = found.into_iter().map(|(key, release)| {
        let unit = &business.units[&key];
        let digest = digests.get(key.as_str()).copied().unwrap_or_default();
        // A product states every amount once more as a rounded number, which says nothing new about what stays.
        let repeated = |field: &String| {
            let exact = format!("{field}_decimal");
            unit.value.pointer(&exact).is_some()
        };
        let stays = release.stays.into_iter().filter(|field| !repeated(field));
        let contract = release.leaving.into_iter();
        let contract =
            contract.filter(|field| unit.kind == Kind::App && field.pointer.starts_with(CONTRACT));
        let title = first(&release.document, &["name", "title", "brandName", "slug"]);
        Shown {
            change: signed.map(|signed| match signed.get(&key) {
                None => "new",
                Some(before) if *before == release.document => "same",
                Some(_) => "changed",
            }),
            title: title.cloned().unwrap_or_default(),
            kind: unit.kind,
            needed_by: unit.needed_by.clone(),
            digest: digest.to_owned(),
            stays: stays.collect(),
            contract: contract.collect(),
            findings: release.findings,
            key,
        }
    });
    units.collect()
}

/// Reads the business of the shop and gives the package it would be.
async fn pack(a: &App, h: &RequestContext, asked: &Packing) -> Result<Packed> {
    permit(h, "environments.manage")?;
    let t = live(a, h).await?;
    let (mut business, base) = scoped(Scope::System, read(a, &t, asked)).await?;
    let version = asked
        .version
        .clone()
        .or_else(|| Some(base.as_ref()?.head.version.clone()));
    let version = version.unwrap_or_default();
    packable(asked, &version, &business)?;
    let keys: Vec<String> = business.units.keys().cloned().collect();
    access::permit(h, &keys)?;
    let settings = commerce::config(a, &t).await?.0;
    let main = base
        .as_ref()
        .map_or(&settings.main_locale, |base| &base.head.main_locale);
    let signed = base.as_ref().map(|base| &base.units);
    // A business that came in another language goes back in the one its publisher wrote it in.
    for (key, unit) in &mut business.units {
        let before = signed.and_then(|units| units.get(key));
        unit.value =
            units::told(unit.kind, &unit.value, before, main, &settings).ok_or_else(|| {
                Error::conflict_at(
                    &refusal("language", main),
                    format!("{key} has no name in {main}, the main language of this business"),
                )
            })?;
    }
    let documents: Vec<&Value> = business.units.values().map(|unit| &unit.value).collect();
    let mut own = own_values::of(a, &t, &documents).await?;
    let decided = Decided {
        units: &asked.decisions,
        together: &asked.together,
    };
    let unknown = |key: &&String| *key != CARD && !business.units.contains_key(*key);
    if let Some(unknown) = asked.decisions.keys().find(unknown) {
        return Err(Error::validation(
            "/decisions",
            format!("{unknown} is no unit of this business"),
        ));
    }
    let mut found = leaving::all(&business, signed, &decided, &mut own)?;
    let digests = leaving::state_digests(&mut found)?;
    for sold in &mut business.sells {
        let unit = format!("model:{}@{}", sold.id, sold.version);
        if let Some(digest) = digests.get(&unit) {
            sold.digest = Some(digest.clone());
        }
    }
    let stated = asked
        .card
        .as_ref()
        .or(base.as_ref().map(|base| &base.head.card));
    let stated = stated.ok_or_else(untitled)?;
    let decided = asked.decisions.get(CARD).map_or(&[][..], Vec::as_slice);
    let (card, about) = card(stated, decided, &own, main)?;
    let mut open = about.open().count();
    let mut inputs: BTreeMap<String, String> = BTreeMap::new();
    let mut used: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (key, release) in &found {
        open += release.open().count();
        inputs.extend(release.inputs.clone());
        units::texts(&release.document, "", &mut |pointer, text| {
            if let Some((_, name)) = veyndo_core::document_release::input(text) {
                used.entry(name.to_owned())
                    .or_default()
                    .push(json!({"unit": key, "pointer": pointer}));
            }
        });
    }
    let languages = languages(main, &found);
    let documents: BTreeMap<String, Value> = found
        .iter()
        .map(|(key, release)| (key.clone(), release.document.clone()))
        .collect();
    let head = Head {
        format: 0,
        publisher: asked.publisher.clone(),
        name: asked.name.clone(),
        version,
        card,
        software: Releases(a).software(),
        main_locale: main.clone(),
        languages,
        currency: settings.currencies.base_currency.clone(),
        requires: std::mem::take(&mut business.requires),
        sells: std::mem::take(&mut business.sells),
        inputs: inputs.clone(),
        units: vec![],
    };
    let package = Package::new(head, documents).ok_or_else(|| bad("Invalid unit of a package"))?;
    let (package, signature) = again(package, base.as_ref());
    let shown = shown(found, &package, &business, signed);
    let inputs = inputs
        .into_iter()
        .map(|(name, kind)| json!({"name": name, "kind": kind, "used": used.remove(&name)}));
    Ok(Packed {
        inputs: inputs.collect(),
        package,
        signature,
        business,
        shown,
        open,
    })
}

async fn read(a: &App, t: &str, asked: &Packing) -> Result<(Business, Option<Base>)> {
    let mut tx: Tx<'_> = a.core.db.begin().await?;
    let shop = snapshot(&Releases(a), &mut tx, t).await?;
    let base = origin::of(&mut tx, t, &asked.publisher, &asked.name).await?;
    let pages = pages::made(a, &mut tx, t).await?;
    let wish = Wish {
        with: &asked.with,
        without: &asked.without,
    };
    let business = selection::collect(&mut tx, t, (&shop, pages), base.as_ref(), &wish).await?;
    // Reading takes the locks of a release and changes nothing.
    tx.rollback().await?;
    Ok((business, base))
}

/// The package the publisher signed, when the business still is the same. Which release of the platform packed it says
/// nothing about the business.
fn again(package: Package, base: Option<&Base>) -> (Package, Option<Signature>) {
    let Some(base) = base else {
        return (package, None);
    };
    let same = Head {
        software: base.head.software.clone(),
        requires: base.head.requires.clone(),
        languages: base.head.languages.clone(),
        ..package.head.clone()
    } == base.head;
    let signature = serde_json::from_value(base.origin.signature.clone()).ok();
    if !same || signature.is_none() {
        return (package, None);
    }
    let head = base.head.clone();
    let units = package.units;
    (Package { head, units }, signature)
}

fn preview(packed: &Packed) -> Value {
    let head = &packed.package.head;
    json!({
        "digest": packed.package.digest(),
        "publisher": head.publisher, "name": head.name, "version": head.version, "card": head.card,
        "mainLocale": head.main_locale, "languages": head.languages, "currency": head.currency,
        "requires": head.requires, "sells": head.sells,
        "inputs": packed.inputs,
        "units": packed.shown,
        "left": packed.business.left, "gone": packed.business.gone,
        "open": packed.open,
        // The files are the ones the publisher signed, so the signature still holds.
        "signed": packed.signature.is_some(),
    })
}

/// Refuses to give files away while something is open, and names the first place.
fn closed(packed: &Packed) -> Result<()> {
    if packed.open == 0 {
        return Ok(());
    }
    let mut places = packed.shown.iter().flat_map(|unit| {
        let open = unit.findings.iter().filter(|found| found.choice.is_none());
        open.map(move |found| (&unit.key, found))
    });
    // A field no list names comes before what a person can decide.
    let place = places
        .clone()
        .find(|(_, found)| !found.releasable)
        .or_else(|| places.next());
    let (at, detail) = match place {
        None => (
            refusal("card", ""),
            "The title or the description of the business holds something that must not leave"
                .to_owned(),
        ),
        Some((unit, found)) => {
            let reason = json!(found.reason);
            let reason = reason.as_str().unwrap_or_default();
            let place = format!("{unit}#{}", found.pointer);
            let detail = match found.reason {
                Reason::UnknownField => format!(
                    "{place}: no list releases this field, so the business cannot leave with it"
                ),
                Reason::Secret => {
                    format!("{place} holds a credential; take it out of the shop first")
                }
                _ => format!("{place} waits for a decision ({reason})"),
            };
            (refusal(reason, &place), detail)
        }
    };
    Err(Error::conflict_at(
        &at,
        format!("{detail}. {} places are open", packed.open),
    ))
}

/// Where a refusal states its reason and what it concerns.
pub(super) fn refusal(reason: &str, name: &str) -> String {
    let name = name.replace('~', "~0").replace('/', "~1");
    format!("/package/{reason}/{name}")
}

fn files(packed: &Packed) -> Files {
    let mut files = packed.package.files();
    if let Some(signature) = &packed.signature {
        files.insert(SIGNATURE.into(), signature_file(signature));
    }
    files
}

pub(super) async fn preview_of(a: &App, h: &RequestContext, asked: Value) -> Result<Value> {
    let asked: Packing = understood(asked)?;
    Ok(preview(&pack(a, h, &asked).await?))
}

pub(super) async fn export_of(a: &App, h: &RequestContext, asked: Value) -> Result<Value> {
    let asked: Exporting = understood(asked)?;
    if !asked.approve {
        return Err(Error::conflict_at(
            &refusal("preview", ""),
            "Look at the preview and approve what leaves".into(),
        ));
    }
    let packed = pack(a, h, &asked.business).await?;
    if packed.package.digest() != asked.digest {
        return Err(Error::conflict_at(
            &refusal("preview", ""),
            "The business changed since the preview; look at it again".to_owned(),
        ));
    }
    closed(&packed)?;
    let mut answer = preview(&packed);
    if let Some(fields) = answer.as_object_mut() {
        fields.retain(|name, _| {
            ["digest", "publisher", "name", "version", "signed"].contains(&name.as_str())
        });
        fields.insert("files".into(), json!(files(&packed)));
    }
    Ok(answer)
}

/// `GET /api/business-packages`: the businesses this shop took over, the publishers whose packages it accepts and the
/// languages the words about a business are written in.
pub(super) async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = live(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    let known = origin::all(&mut tx, &t).await?;
    tx.commit().await?;
    let known: Vec<Value> = known
        .into_iter()
        .map(|origin| json!({"publisher": origin.publisher, "name": origin.name, "version": origin.version, "digest": origin.digest}))
        .collect();
    let keys: Map<String, Value> = view(&veyndo_core::process_config::get().publishers);
    let publishers: Vec<&String> = keys.keys().collect();
    let settings = commerce::config(&a, &t).await?.0;
    Ok(Json(json!({
        "businesses": known, "publishers": publishers,
        "mainLocale": settings.main_locale, "locales": settings.locales,
    })))
}
pub(super) async fn preview_http(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(preview_of(&a, &h, asked).await?))
}
pub(super) async fn export_http(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(export_of(&a, &h, asked).await?))
}
