//! A package meets the shop it arrives in. The version the shop took over before is what both sides started from: what only
//! the publisher changed is taken, what only this shop changed stays, and a place both changed waits for a person. A price,
//! a tax and a term always wait. Where the shop took no version over before, each unit it has already is one such place.
use super::inputs::Inputs;
use super::leaving::carried;
use super::review::{Against, Ask, Checked, Standing, asks, refused, untold};
use super::units::{self, Locales, PAGES};
use super::{Tx, origin::Base, pages};
use crate::foundation::App;
use crate::glass_ops_quality::Verifier;
use crate::modular_commerce::{release_units, sharing};
use crate::staging::Releases;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::view;
use veyndo_core::document_merge::{
    Conflict, Decided, Decisions, DocumentKind, Kind as Touched, Met, Side,
};
use veyndo_core::document_release::{Kind, Own, child, input, release};
use veyndo_core::{RequestContext, Result, bad, hash};
use veyndo_host::business_package::{Head, Needed};
use veyndo_host::plan::canonical;
use veyndo_marketing::service::configuration_writes;
use veyndo_shop::types::settings::{BusinessModelRef, Settings};
use veyndo_studio::domain::staging_access::{can_read, can_read_unit};
use veyndo_studio::service::catalog_import;
use veyndo_studio::service::staging::{How, Outcome, Sides, place};

/// Starts the key of the one choice about what the shop sells as a model.
pub(super) const SELLS: &str = "sells:";
/// A published version of a model, a price rule or an app never changes, so only that of this shop can stay.
const SAME_NUMBER: &str = "sameNumber";

/// What a person said about the parts of a package the shop has already.
#[derive(Clone, Copy)]
pub(super) struct Said<'a> {
    pub decisions: &'a Decisions,
    /// Units that stay as they are in this shop.
    pub keep: &'a BTreeSet<String>,
}
impl<'a> Said<'a> {
    fn on(&self, key: &str) -> Option<&'a Decided> {
        self.decisions.get(key)
    }
    /// The side chosen for a unit that is one place.
    fn whole(&self, key: &str) -> Option<Side> {
        let decided = self.on(key).filter(|decided| decided.revision == 0)?;
        decided.decisions.get("").copied()
    }
}

/// What becomes of a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum State {
    /// A place waits for a person.
    Waits,
    /// This installation cannot take it.
    Refused,
    New,
    /// Only the publisher changed it.
    Taken,
    /// Parts of both sides.
    Merged,
    /// Only this shop changed it, or a person kept it.
    Kept,
    Same,
    /// The publisher left it out; it stays in this shop.
    Dropped,
    /// This shop deleted it and the publisher left it as it was.
    Gone,
}

#[derive(Serialize)]
pub(super) struct Step {
    pub key: String,
    kind: Option<Kind>,
    title: Option<Value>,
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge: Option<Met>,
    /// Units that arrive and speak of a model that still waits.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    mentions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<Value>,
    /// The caller may not read what this shop has here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// Everything an import does, decided and not yet written.
pub(super) struct Plan {
    pub steps: Vec<Step>,
    /// What a person still agrees to.
    pub asks: Vec<Ask>,
    pub against: Vec<Against>,
    /// The units of the sandbox that are other ones then.
    pub units: Map<String, Value>,
    /// Flows, which a person switches on.
    pub off: Vec<String>,
    /// Stands for the shop, the package and what a person said about them.
    pub digest: String,
    /// Whether anything the shop has already meets the package.
    pub meets: bool,
}
impl Plan {
    pub(super) fn waiting(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter().filter(|step| step.state == State::Waits)
    }

    /// The pages made with Glass that wait in this shop for a build, with what keeps it from building them.
    pub(super) fn pages(&self) -> impl Iterator<Item = Value> {
        let arrives = |step: &&Step| [State::New, State::Taken].contains(&step.state);
        let steps = self.steps.iter().filter(arrives);
        let pages = steps.filter(|step| step.kind == Some(Kind::Surface));
        pages.map(|step| json!({"key": step.key, "reason": step.reason}))
    }
}

/// One version of the business as this shop would have it.
struct Version<'a> {
    head: &'a Head,
    /// The documents in the languages of the shop, with their inputs open.
    heard: BTreeMap<&'a str, Value>,
    /// The units a release writes, and the settings that put the models on sale.
    units: Value,
    /// The keys of the units each model of the package consists of.
    parts: BTreeMap<&'a str, Vec<String>>,
}

/// The shop and the package while they meet.
struct Meeting<'a> {
    host: Releases<'a>,
    h: &'a RequestContext,
    found: &'a Checked,
    standing: &'a Standing,
    inputs: &'a Inputs,
    all: &'a Value,
    shop: &'a Map<String, Value>,
    said: Said<'a>,
    own: Own,
    /// The units that belong to the choice about a model, each with the key of that choice.
    chosen: BTreeMap<String, String>,
    plan: Plan,
}

/// Decides every unit of a package.
pub(super) async fn plan(
    a: &App,
    h: &RequestContext,
    tx: &mut Tx<'_>,
    (found, standing, inputs): (&Checked, &Standing, &Inputs),
    all: &Value,
    said: Said<'_>,
) -> Result<Plan> {
    let shop = all.as_object().ok_or_else(|| bad("Invalid snapshot"))?;
    let head = &found.package.head;
    let mut meeting = Meeting {
        host: Releases(a),
        h,
        found,
        standing,
        inputs,
        all,
        shop,
        said,
        own: carrying(&found.package.units),
        chosen: BTreeMap::new(),
        plan: Plan {
            steps: Vec::new(),
            asks: Vec::new(),
            against: Vec::new(),
            units: Map::new(),
            off: Vec::new(),
            digest: String::new(),
            meets: false,
        },
    };
    let new = meeting.version(head, &found.package.units)?;
    // A version this shop could not take over today is none both sides started from.
    let base = standing.base.as_ref().map(|base| {
        let readable = base.units.iter().filter(|(key, value)| {
            units::kind(key) != Some(Kind::Model) || meeting.model_units(key, value).is_ok()
        });
        meeting.version(&base.head, readable)
    });
    let base = base.transpose()?;
    let named = meeting.sell(&new, base.as_ref())?;
    for key in found.package.units.keys() {
        if !meeting.chosen.contains_key(key) {
            meeting.unit(key, &new, base.as_ref())?;
        }
    }
    meeting.dropped(&new, base.as_ref());
    meeting.sound(tx, &new).await?;
    meeting.taken_names();
    meeting.asks(standing.base.as_ref())?;
    meeting.mentions();
    let mut plan = meeting.plan;
    if let Some(settings) = shop
        .get("settings")
        .and_then(|settings| on_sale(settings, &named))
    {
        plan.units.insert("settings".into(), settings);
    }
    let arriving = inputs.arriving(plan.units.values());
    plan.units.extend(arriving);
    plan.units
        .retain(|key, unit| shop.get(key.as_str()) != Some(&*unit));
    if let Some(unknown) = said
        .keep
        .iter()
        .chain(said.decisions.keys())
        .find(|key| !plan.steps.iter().any(|step| step.key == **key))
    {
        return Err(bad(format!("{unknown} is no part of this package")));
    }
    plan.meets = plan
        .steps
        .iter()
        .any(|step| ![State::New, State::Same, State::Refused].contains(&step.state));
    plan.digest = digest(found, standing, &new, base.as_ref(), (shop, said));
    plan.steps
        .sort_by(|a, b| (a.state, &a.key).cmp(&(b.state, &b.key)));
    Ok(plan)
}

fn carrying(units: &BTreeMap<String, Value>) -> Own {
    let units = units.iter().map(|(key, value)| (key.as_str(), value));
    Own {
        carried: carried(units),
        ..Own::default()
    }
}

/// What the approval of an import is bound to: both signed versions, what the shop has where they concern it, and what a
/// person said.
fn digest(
    found: &Checked,
    standing: &Standing,
    new: &Version<'_>,
    base: Option<&Version<'_>>,
    (shop, said): (&Map<String, Value>, Said<'_>),
) -> String {
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Sale {
        active_business_models: Value,
    }
    let versions = [Some(new), base].into_iter().flatten();
    let keys = versions.filter_map(|version| version.units.as_object());
    let keys: BTreeSet<&String> = keys.flat_map(Map::keys).collect();
    let offers = shop.keys().filter(|key| key.starts_with("offer:"));
    let own: BTreeMap<&String, Option<String>> = keys
        .into_iter()
        .chain(offers)
        .filter(|key| *key != "settings")
        .map(|key| (key, shop.get(key).map(|unit| hash(&canonical(unit)))))
        .collect();
    let sale = shop
        .get("settings")
        .map(view::<Sale>)
        .unwrap_or_default()
        .active_business_models;
    hash(&canonical(&json!({
        "from": standing.base.as_ref().map(|base| &base.origin.digest),
        "to": found.signature.digest,
        "own": own,
        "sale": sale,
        "decisions": said.decisions,
        "keep": said.keep,
    })))
}

/// The settings of the sandbox with these models on sale.
fn on_sale(settings: &Value, sells: &[&Needed]) -> Option<Value> {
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

/// A unit as it would arrive, with everything a package leaves out as this shop has it: the category and the pictures of a
/// product, whether a flow runs, the contract of an app the package states none for in this version. An editor may keep the texts of the main language a second time; then they are kept so.
fn settled(kind: Kind, mut unit: Value, own: &Value, own_words: &Own, locales: &Locales) -> Value {
    let document = units::document(kind, own, locales);
    let mut stays = release(kind, &document, &[], own_words).stays;
    if [Kind::Flow, Kind::App].contains(&kind) {
        stays.push("/active".into());
    }
    if kind == Kind::App && numbered(&unit) == numbered(own) && unit.get("contract").is_none() {
        stays.push("/contract".into());
    }
    for pointer in stays {
        let Some(value) = own.pointer(&pointer) else {
            continue;
        };
        let Some((parent, name)) = pointer.rsplit_once('/') else {
            continue;
        };
        let name = name.replace("~1", "/").replace("~0", "~");
        if let Some(parent) = unit.pointer_mut(parent).and_then(Value::as_object_mut) {
            parent.insert(name, value.clone());
        }
    }
    if kind == Kind::Product
        && let Some((main, _)) = locales.ids.iter().find(|(_, of)| **of == locales.main)
    {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Texts {
            translations: Vec<Text>,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Text {
            language_id: String,
        }
        let has = |unit: &Value| {
            let texts = view::<Texts>(unit).translations;
            texts.iter().any(|text| text.language_id == *main)
        };
        if has(own) && !has(&unit) {
            let of = |name: &str| unit.get(name).cloned().unwrap_or_default();
            let text =
                json!({"language_id": main, "name": of("name"), "description": of("description")});
            if let Some(texts) = unit.get_mut("translations").and_then(Value::as_array_mut) {
                texts.push(text);
                texts.sort_by_key(|text| view::<Text>(text).language_id);
            }
        }
    }
    unit
}

/// The version of an app as the shop holds it.
fn numbered(unit: &Value) -> Option<&str> {
    unit.pointer("/manifest/version").and_then(Value::as_str)
}

/// Whether this shop published another content under the number that arrives. A version of an app without a contract may
/// still get one, as with an installation.
fn renumbered(kind: Kind, own: &Value, new: &Value) -> bool {
    let of = |unit: &Value, name: &str| unit.get(name).cloned();
    match kind {
        Kind::PriceRule => of(own, "digest") != of(new, "digest"),
        Kind::App => {
            let contract = of(own, "contract");
            numbered(own) == numbered(new)
                && (of(own, "manifest") != of(new, "manifest")
                    || contract.is_some() && contract != of(new, "contract"))
        }
        _ => false,
    }
}

/// Whether this shop has a unit as the package states it. In the place of an input it has a value or an input of its
/// own, the same one everywhere, and fields that never leave a shop say nothing here.
fn alike(kind: Kind, stated: &Value, there: &Value, own: &Own) -> bool {
    fn met<'a>(
        (stated, there): (&'a Value, &Value),
        pointer: &str,
        stays: &[String],
        known: &mut BTreeMap<&'a str, String>,
    ) -> bool {
        match (stated, there) {
            (Value::String(text), Value::String(value)) => match input(text) {
                Some((_, name)) => known.entry(name).or_insert_with(|| value.clone()) == value,
                None => text == value,
            },
            (Value::Array(stated), Value::Array(there)) => {
                let mut items = stated.iter().zip(there).enumerate();
                stated.len() == there.len()
                    && items
                        .all(|(at, pair)| met(pair, &child(pointer, &at.to_string()), stays, known))
            }
            (Value::Object(stated), Value::Object(there)) => {
                let here = |name: &String| !stays.contains(&child(pointer, name));
                stated.len() == there.keys().filter(|name| here(name)).count()
                    && stated.iter().all(|(name, item)| {
                        there.get(name).is_some_and(|there| {
                            met((item, there), &child(pointer, name), stays, known)
                        })
                    })
            }
            (stated, there) => stated == there,
        }
    }
    let stays = release(kind, there, &[], own).stays;
    met((stated, there), "", &stays, &mut BTreeMap::new())
}

/// A place a person decides as a whole, with what both sides say.
fn whole(key: &str, id: &str, (own, new): (Value, Value), side: Option<Side>) -> Met {
    Met {
        key: key.to_owned(),
        kind: DocumentKind::Whole.name(),
        id: id.to_owned(),
        revision: 0,
        started: 0,
        document: Value::Null,
        conflicts: vec![Conflict {
            pointer: String::new(),
            kind: Touched::Changed,
            human: own,
            ai: new,
            accepted: side == Some(Side::Ai),
            terms: true,
        }],
        protected: Vec::new(),
        open: side.is_none(),
    }
}

/// What a document calls itself.
fn title(document: &Value) -> Option<Value> {
    let names = ["name", "title", "slug"].iter();
    let mut names = names.filter_map(|name| document.get(name));
    names.next().filter(|title| !title.is_null()).cloned()
}

fn state(side: Option<Side>) -> State {
    match side {
        None => State::Waits,
        Some(Side::Mine) => State::Kept,
        Some(Side::Ai) => State::Taken,
    }
}

impl<'a> Meeting<'a> {
    /// The units of a model with the partners, pools and products this shop named for its inputs.
    fn model_units(&self, key: &str, document: &Value) -> Result<Vec<(String, Value)>> {
        sharing::release_units(document, &|document| {
            self.inputs.fill(Kind::Model, document)
        })
        .map_err(|error| {
            let name = key.strip_prefix("model:").unwrap_or(key);
            refused(error.0, "model", name, error.1)
        })
    }

    /// The units of one version as this shop would get them.
    fn version(
        &self,
        head: &'a Head,
        signed: impl IntoIterator<Item = (&'a String, &'a Value)>,
    ) -> Result<Version<'a>> {
        let (mut heard, mut parts) = (BTreeMap::new(), BTreeMap::new());
        let mut all = Map::new();
        for (key, value) in signed {
            let Some(kind) = units::kind(key).filter(|kind| *kind != Kind::Surface) else {
                continue;
            };
            if kind == Kind::Model {
                let units = self.model_units(key, value)?;
                let keys = units.iter().map(|(part, _)| part.clone());
                parts.insert(key.as_str(), keys.collect());
                all.extend(units);
                continue;
            }
            let settings = &self.standing.settings;
            let Some(document) = units::heard(kind, value, &head.main_locale, settings) else {
                continue;
            };
            let mut answered = document.clone();
            self.inputs.fill(kind, &mut answered);
            if kind == Kind::Offer && answered != document {
                release_units::state_digest(&mut answered)?;
            }
            all.extend(units::received(
                key,
                kind,
                &answered,
                &self.standing.locales,
            )?);
            heard.insert(key.as_str(), document);
        }
        let sells = head.sells.iter();
        let sells = sells.map(|sold| json!({"id": sold.id, "version": sold.version}));
        let sells: Vec<Value> = sells.collect();
        all.insert("settings".into(), json!({"activeBusinessModels": sells}));
        Ok(Version {
            head,
            heard,
            units: Value::Object(all),
            parts,
        })
    }

    fn step(&mut self, key: &str, state: State) -> &mut Step {
        let title = self.found.package.units.get(key).and_then(title);
        self.plan.steps.push(Step {
            key: key.to_owned(),
            kind: units::kind(key),
            title,
            state,
            reason: None,
            merge: None,
            mentions: Vec::new(),
            before: None,
            after: None,
            hidden: false,
        });
        let last = self.plan.steps.len() - 1;
        &mut self.plan.steps[last]
    }

    fn refuse(&mut self, reason: &'static str, name: &str, detail: String) {
        self.plan.against.push((reason, name.to_owned(), detail));
    }

    fn same_number(&mut self, key: &str) {
        self.refuse(
            SAME_NUMBER,
            key,
            format!(
                "This shop published {key} with other content; a published version never changes"
            ),
        );
    }

    /// Whether this shop published one of these units with other content.
    fn published_otherwise<'k>(
        &self,
        new: &Version<'_>,
        keys: impl IntoIterator<Item = &'k String>,
    ) -> bool {
        keys.into_iter().any(|key| {
            let there = self.shop.get(key);
            there.is_some_and(|there| there.get("digest") != new.units[key].get("digest"))
        })
    }

    /// Takes over what the publisher sells, where this shop does not sell something else. Otherwise the model with its
    /// price rules, its offer and the settings that name it is one choice, which always waits. Returns the models the
    /// settings have to name.
    fn sell(&mut self, new: &Version<'a>, base: Option<&Version<'a>>) -> Result<Vec<&'a Needed>> {
        let mut named = Vec::new();
        for sold in &new.head.sells {
            let there = release_units::choice(&new.units, &sold.id)?;
            let before = base
                .map(|base| release_units::choice(&base.units, &sold.id))
                .transpose()?
                .flatten();
            let own = release_units::choice(self.all, &sold.id)?;
            let known = base.is_some_and(|base| base.head.sells.iter().any(|b| b.id == sold.id));
            let Some(there) = there else {
                if !known {
                    named.push(sold);
                }
                continue;
            };
            let changed = before
                .as_ref()
                .is_none_or(|before| before.value != there.value);
            let differs = own.as_ref().map_or(known, |own| own.value != there.value);
            if !changed || !differs {
                if !known {
                    named.push(sold);
                }
                continue;
            }
            let key = format!("{SELLS}{}", sold.id);
            let rules = there.sold_by.iter();
            let rules = rules.filter(|key| key.starts_with("price-rule:"));
            let parts = new.parts.get(there.model.as_str());
            let parts: Vec<&String> = parts.into_iter().flatten().chain(rules).collect();
            let same_number = self.published_otherwise(new, parts.iter().copied());
            let kept = self.said.keep.contains(&key);
            let side = if kept {
                Some(Side::Mine)
            } else {
                self.said.whole(&key)
            };
            let value = |choice: Option<release_units::Choice>| choice.map(|choice| choice.value);
            let own = value(own).unwrap_or_default();
            let hidden = !can_read(self.h, "settings");
            let met = whole(&key, &sold.id, (own, there.value), side);
            let step = self.step(&key, state(side));
            step.hidden = hidden;
            step.merge = (!hidden && !kept).then_some(met);
            step.reason = same_number.then_some(SAME_NUMBER);
            if side == Some(Side::Ai) {
                if same_number {
                    self.same_number(&there.model);
                }
                for part in parts {
                    let unit = new.units[part].clone();
                    self.plan.units.insert(part.clone(), unit);
                }
                for offer in there.sold_by.iter().filter(|key| key.starts_with("offer:")) {
                    self.offer(offer, new.units[offer].clone())?;
                }
                named.push(sold);
            }
            let units = there.sold_by.into_iter().chain([there.model]);
            self.chosen.extend(units.map(|unit| (unit, key.clone())));
        }
        Ok(named)
    }

    /// An offer this shop has goes on under its next number: a published one never changes.
    fn offer(&mut self, key: &str, offer: Value) -> Result<()> {
        let number = |offer: &Value| offer.get("version").and_then(Value::as_i64);
        let offer = match self.shop.get(key) {
            Some(own) if number(own) >= number(&offer) => release_units::next_offer(&offer, own)?,
            _ => offer,
        };
        self.plan.units.insert(key.to_owned(), offer);
        Ok(())
    }

    /// A model with its parts that the business does not sell itself.
    fn model(&mut self, key: &str, new: &Version<'_>, base: Option<&Version<'_>>) {
        let parts = new.parts.get(key).cloned().unwrap_or_default();
        if self.published_otherwise(new, &parts) {
            let unchanged = base
                .is_some_and(|base| parts.iter().all(|k| base.units.get(k) == new.units.get(k)));
            let kept = unchanged || self.said.keep.contains(key);
            let side = if kept {
                Some(Side::Mine)
            } else {
                self.said.whole(key)
            };
            let own = self.shop.get(key).cloned().unwrap_or_default();
            let met = whole(key, key, (own, new.units[key].clone()), side);
            let hidden = !can_read(self.h, key);
            let step = self.step(key, state(side));
            step.hidden = hidden;
            step.merge = (!hidden && !kept).then_some(met);
            step.reason = Some(SAME_NUMBER);
            if side == Some(Side::Ai) {
                self.same_number(key);
            }
            return;
        }
        let missing: Vec<&String> = parts
            .iter()
            .filter(|part| self.shop.get(*part) != new.units.get(*part))
            .collect();
        for part in &missing {
            let unit = new.units[*part].clone();
            self.plan.units.insert((*part).clone(), unit);
        }
        let state = if missing.is_empty() {
            State::Same
        } else {
            State::New
        };
        self.step(key, state);
    }

    /// A page made with Glass writes no row of the shop: its definition arrives with the origin of the business, and
    /// what is live stays until a person of the shop has it built, measured and put live.
    fn page(&mut self, key: &str) {
        let arrives = self.found.package.units.get(key);
        let before = self.standing.base.as_ref();
        let before = before.and_then(|base| base.units.get(key));
        let state = match before {
            _ if self.said.keep.contains(key) => State::Kept,
            None => State::New,
            before if before == arrives => State::Same,
            Some(_) => State::Taken,
        };
        self.step(key, state).reason = (!Verifier::configured()).then_some(pages::BUILD_HOST);
    }

    fn unit(&mut self, key: &str, new: &Version<'a>, base: Option<&Version<'a>>) -> Result<()> {
        let kind = units::kind(key).ok_or_else(|| bad(format!("Unknown unit {key}")))?;
        if kind == Kind::Surface {
            self.page(key);
            return Ok(());
        }
        if kind == Kind::Model {
            self.model(key, new, base);
            return Ok(());
        }
        let Some(heard) = new.heard.get(key) else {
            let (reason, name, detail) = untold(key, &self.standing.settings.main_locale);
            if self.standing.speaks {
                self.refuse(reason, &name, detail);
            }
            self.step(key, State::Refused);
            return Ok(());
        };
        if self.said.keep.contains(key) {
            self.step(key, State::Kept);
            return Ok(());
        }
        let locales = &self.standing.locales;
        let own = self.shop.get(key);
        let document = own.map(|own| units::document(kind, own, locales));
        let like = |stated: &Value| {
            let there = document.as_ref();
            there.is_some_and(|there| alike(kind, stated, there, &self.own))
        };
        if like(heard) {
            self.step(key, State::Same);
            return Ok(());
        }
        let settle = |unit: &Value| match own {
            Some(own) => settled(kind, unit.clone(), own, &self.own, locales),
            None => unit.clone(),
        };
        let mut to = settle(&new.units[key]);
        let before = base.and_then(|base| base.units.get(key)).map(settle);
        let unchanged = before.as_ref() == Some(&to);
        // What the writers of this shop made of the earlier version is no change of a person.
        let mut from = before;
        if let Some(own) = own
            && let Some(base) = base.and_then(|base| base.heard.get(key))
            && like(base)
        {
            from = Some(own.clone());
            if unchanged {
                to = own.clone();
            }
        }
        // What was published under a number never changes, so another content of it is a question whoever changed it.
        let same_number = !unchanged && own.is_some_and(|own| renumbered(kind, own, &to));
        if same_number {
            from = None;
        }
        let sides = Sides {
            base: from.as_ref(),
            new: Some(&to),
            own,
        };
        let how = How {
            decided: self.said.on(key),
            terms_wait: true,
            packages: Some(self.all),
        };
        let met = place(&self.host, key, sides, how);
        let state = match met.outcome {
            Outcome::Same => State::Same,
            Outcome::Taken => State::Taken,
            Outcome::Kept => State::Kept,
            Outcome::Merged => State::Merged,
            Outcome::Waits => State::Waits,
            Outcome::New => State::New,
            Outcome::Gone => State::Gone,
        };
        let changes = [State::New, State::Taken, State::Merged].contains(&state);
        let result = met.result.filter(|_| changes);
        let hidden = own.is_some() && !can_read_unit(self.h, key, self.all)?;
        let shown = !hidden && state != State::New;
        // While a part waits, what the shop has says for example in which currency its price is.
        let before = own
            .filter(|_| shown && (changes || state == State::Waits))
            .cloned();
        let after = result.clone().filter(|_| shown);
        let step = self.step(key, state);
        step.hidden = hidden;
        step.reason = same_number.then_some(SAME_NUMBER);
        (step.before, step.after) = (before, after);
        step.merge = met.met.filter(|met| !hidden && !met.conflicts.is_empty());
        if let Some(met) = &mut step.merge {
            met.document = Value::Null;
        }
        let Some(result) = result else {
            return Ok(());
        };
        if same_number {
            self.same_number(key);
        }
        if kind == Kind::Flow && state == State::New {
            self.plan.off.push(key.to_owned());
        }
        if kind == Kind::Offer {
            return self.offer(key, result);
        }
        self.plan.units.insert(key.to_owned(), result);
        Ok(())
    }

    /// Names what the publisher no longer has in the business. An earlier version of a model it still sells is not left out.
    fn dropped(&mut self, new: &Version<'_>, base: Option<&Version<'_>>) {
        let Some(base) = base else {
            return;
        };
        let mut earlier = BTreeSet::new();
        for sold in &new.head.sells {
            if let Ok(Some(choice)) = release_units::choice(&base.units, &sold.id) {
                earlier.insert(choice.model);
                earlier.extend(choice.sold_by);
            }
        }
        for unit in &base.head.units {
            let key = &unit.key;
            if !self.found.package.units.contains_key(key)
                && !earlier.contains(key)
                && self.shop.contains_key(key)
            {
                let title = base.heard.get(key.as_str()).and_then(title);
                self.step(key, State::Dropped).title = title;
            }
        }
    }

    /// Whether a person could save in this shop what would be written.
    async fn sound(&mut self, tx: &mut Tx<'_>, new: &Version<'_>) -> Result<()> {
        // In another language or currency nothing fits, which is said already.
        if !self.standing.fits {
            return Ok(());
        }
        let mut wrong = Vec::new();
        for (key, unit) in &self.plan.units {
            let Some(kind) = units::kind(key) else {
                continue;
            };
            let arrives = !self.shop.contains_key(key);
            let document = match new.heard.get(key.as_str()).filter(|_| arrives) {
                Some(heard) => heard.clone(),
                None => units::document(kind, unit, &self.standing.locales),
            };
            if let Err(error) = sound(tx, kind, &document, &self.standing.settings).await? {
                wrong.push((key.clone(), format!("{key}: {}", error.1)));
            }
        }
        for (key, detail) in wrong {
            self.refuse("invalid", &key, detail);
        }
        Ok(())
    }

    /// Refuses a product number or the address of a page that another one has then.
    fn taken_names(&mut self) {
        let mut taken: BTreeMap<(&'static str, String), String> = BTreeMap::new();
        let kept = self.shop.iter();
        let kept = kept.filter(|(key, _)| !self.plan.units.contains_key(*key));
        for (key, unit) in kept {
            if let Some((_, name)) = unique(key, unit) {
                taken.insert(name, key.clone());
            }
        }
        let mut twice = Vec::new();
        for (key, unit) in &self.plan.units {
            if let Some((shown, name)) = unique(key, unit)
                && let Some(other) = taken.insert(name.clone(), key.clone())
            {
                twice.push((name.0, shown, format!("{key} would take it from {other}")));
            }
        }
        for (reason, name, detail) in twice {
            let what = if reason == "number" {
                "product number"
            } else {
                "address"
            };
            self.refuse(
                reason,
                &name,
                format!("The {what} {name} is in use here: {detail}"),
            );
        }
    }

    /// What this shop agreed to with an earlier version of the business and still has. A part it left out of that version, or
    /// has something of its own in the place of, was never agreed to as the publisher states it. A page leaves no unit here,
    /// and a build takes it as a whole, so another definition of it is agreed to as a whole.
    fn agreed(&self, base: Option<&Base>) -> Result<BTreeSet<String>> {
        let mut agreed = BTreeSet::new();
        for (key, value) in base.into_iter().flat_map(|base| &base.units) {
            let Some((kind, own)) = units::kind(key).zip(self.shop.get(key)) else {
                continue;
            };
            let stated = asks(
                key,
                kind,
                value,
                &release(kind, value, &[], &Own::default()),
            )?;
            // A published version of a model never changes, and the shop holds it in another form than a package.
            let here = (kind != Kind::Model).then(|| {
                let document = units::document(kind, own, &self.standing.locales);
                let found = release(kind, &document, &[], &self.own);
                // What nobody can read here says nothing about what was agreed to.
                asks(key, kind, &document, &found).unwrap_or_default()
            });
            let has = |ask: &Ask| {
                here.as_ref().is_none_or(|here| {
                    here.iter()
                        .any(|own| (own.kind, &own.value) == (ask.kind, &ask.value))
                })
            };
            agreed.extend(stated.into_iter().filter(has).map(|ask| ask.id));
        }
        Ok(agreed)
    }

    /// Keeps of everything a person agrees to in the package what this shop did not agree to before and would get now. A
    /// price that waits for a choice between two values is agreed to with that choice.
    fn asks(&mut self, base: Option<&Base>) -> Result<()> {
        let agreed = self.agreed(base)?;
        let steps: BTreeMap<&str, &Step> = self
            .plan
            .steps
            .iter()
            .map(|step| (step.key.as_str(), step))
            .collect();
        let mut open = Vec::new();
        for ask in &self.found.asks {
            let unit = self.chosen.get(&ask.unit).unwrap_or(&ask.unit);
            if !agreed.contains(&ask.id)
                && let Some(step) = steps.get(unit.as_str())
                && self.still_asked(ask, step)?
            {
                open.push(ask.clone());
            }
        }
        self.plan.asks = open;
        Ok(())
    }

    fn still_asked(&self, ask: &Ask, step: &Step) -> Result<bool> {
        fn holds(within: &Value, value: &Value) -> bool {
            within == value
                || match within {
                    Value::Array(items) => items.iter().any(|item| holds(item, value)),
                    Value::Object(fields) => fields.values().any(|item| holds(item, value)),
                    _ => false,
                }
        }
        let places = step.merge.iter().flat_map(|met| &met.conflicts);
        let mut terms = places.filter(|place| place.terms);
        if ask.kind == "price" && terms.any(|place| holds(&place.ai, &ask.value)) {
            return Ok(false);
        }
        if step.key != ask.unit {
            return Ok(step.state != State::Kept);
        }
        match step.state {
            State::New | State::Waits | State::Refused => Ok(true),
            State::Taken | State::Merged => {
                let unit = self.plan.units.get(&ask.unit);
                let Some((kind, unit)) = units::kind(&ask.unit).zip(unit) else {
                    return Ok(true);
                };
                let document = units::document(kind, unit, &self.standing.locales);
                let found = release(kind, &document, &[], &self.own);
                let arriving = asks(&ask.unit, kind, &document, &found)?;
                Ok(arriving
                    .iter()
                    .any(|found| (found.kind, &found.value) == (ask.kind, &ask.value)))
            }
            State::Kept | State::Same | State::Dropped | State::Gone => Ok(false),
        }
    }

    /// Names for each model that waits the parts that arrive and speak of it: they may tell of terms nobody chose yet.
    fn mentions(&mut self) {
        let mut found = Vec::new();
        for (at, step) in self.plan.steps.iter().enumerate() {
            let Some(model) = step.key.strip_prefix(SELLS) else {
                continue;
            };
            if step.state != State::Waits {
                continue;
            }
            let units = self.plan.units.iter().filter(|(key, unit)| {
                let mut speaks = false;
                let told = ["flow:", "appdata:", "promotion:", "rule:"];
                if told.iter().any(|kind| key.starts_with(kind)) {
                    units::texts(unit, "", &mut |_, text| speaks |= text == model);
                }
                speaks
            });
            let units: Vec<String> = units.map(|(key, _)| key.clone()).collect();
            found.push((at, units));
        }
        for (at, units) in found {
            self.plan.steps[at].mentions = units;
        }
    }
}

/// What only one unit of a shop may have: the number of a product, the address of a page in its channel. With the name a
/// person knows it by.
fn unique(key: &str, unit: &Value) -> Option<(String, (&'static str, String))> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Page {
        channel: String,
        slug: String,
    }
    if key.starts_with("product:") {
        let number = unit.get("product_number")?.as_str()?.to_owned();
        return Some((number.clone(), ("number", number)));
    }
    key.strip_prefix("appdata:")
        .and_then(|key| key.strip_prefix(PAGES))
        .filter(|key| key.starts_with(":pages:"))?;
    let page: Page = view(unit);
    let place = format!("{}/{}", page.channel, page.slug);
    (!page.slug.is_empty()).then_some((page.slug, ("slug", place)))
}

/// Whether a person could save this in the shop. The owners of products, rules and promotions answer as they do for
/// their editors; the writers of a release check every other kind themselves.
async fn sound(
    tx: &mut Tx<'_>,
    kind: Kind,
    value: &Value,
    settings: &Settings,
) -> Result<Result<()>> {
    let shape = match kind {
        Kind::Product => {
            let checked = catalog_import::check(settings, &units::edited(value, settings));
            return Ok(checked.map(|_| ()));
        }
        Kind::Rule => "rules",
        Kind::Promotion => "promotions",
        _ => return Ok(Ok(())),
    };
    let found = configuration_writes::shape(&mut **tx, shape, value, settings.languages()).await;
    match found {
        Err(error) if error.0.is_server_error() => Err(error),
        found => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_the_same_whatever_the_shop_put_in_the_place_of_an_input() {
        let flow = |to: &str, copy: &str| {
            json!({"name": {"en": "Bell"}, "event": "order.placed", "action": "pipeline", "pipeline": {"entry": "a", "nodes": [
                {"kind": "action", "id": "a", "action": "note", "config": {"instruction": to}},
                {"kind": "action", "id": "b", "action": "note", "config": {"instruction": copy}},
            ]}})
        };
        let stated = flow("input:mail:office", "input:mail:office");
        let same =
            |stated: &Value, there: &Value| alike(Kind::Flow, stated, there, &Own::default());
        let mut there = flow("input:mail:office_2", "input:mail:office_2");
        there["active"] = json!(true);
        assert!(same(&stated, &there));
        // One name never stands for two values, and what is no input has to be the same.
        assert!(!same(
            &stated,
            &flow("input:mail:office_2", "input:mail:other")
        ));
        assert!(!same(
            &flow("office@example.test", "input:mail:office"),
            &there
        ));
        there["event"] = json!("order.paid");
        assert!(!same(&stated, &there));
    }

    #[test]
    fn a_model_is_put_on_sale_beside_the_others_and_named_once() {
        let sold = |id: &str, version: &str| Needed {
            id: id.into(),
            version: version.into(),
            digest: None,
        };
        let settings = json!({"activeBusinessModels": [{"id": "rental", "version": "1.0.0"}]});
        let (day, next) = (sold("day", "1.0.0"), sold("day", "2.0.0"));
        let first = on_sale(&settings, &[&day]).unwrap();
        let second = on_sale(&first, &[&next]).unwrap();
        let named = |settings: &Value| settings["activeBusinessModels"].clone();
        let rental = json!({"id": "rental", "version": "1.0.0"});
        assert_eq!(
            named(&first),
            json!([rental, {"id": "day", "version": "1.0.0"}])
        );
        assert_eq!(
            named(&second),
            json!([rental, {"id": "day", "version": "2.0.0"}])
        );
        assert_eq!(on_sale(&second, &[&next]), None);
    }

    #[test]
    fn an_app_keeps_the_contract_of_the_version_the_shop_has() {
        let locales = Locales {
            main: "de".into(),
            ids: BTreeMap::new(),
        };
        let own = json!({"manifest": {"id": "notes", "version": "1.0.0"}, "active": false, "contract": {"version": "1.0.0"}});
        let arrives = |version: &str| json!({"manifest": {"id": "notes", "version": version}, "active": true});
        let settle =
            |version| settled(Kind::App, arrives(version), &own, &Own::default(), &locales);
        assert_eq!(settle("1.0.0"), own);
        assert_eq!(
            settle("1.1.0"),
            json!({"manifest": {"id": "notes", "version": "1.1.0"}, "active": false})
        );
        // One that is stated arrives as it is stated, so that it can be seen to be another one.
        let mut stated = arrives("1.0.0");
        stated["contract"] = json!({"version": "1.0.0", "provides": []});
        let settled = settled(Kind::App, stated.clone(), &own, &Own::default(), &locales);
        assert_eq!(settled["contract"], stated["contract"]);
        assert!(renumbered(Kind::App, &own, &settled));
        assert!(!renumbered(Kind::App, &own, &own));
        assert!(!renumbered(Kind::App, &own, &arrives("1.1.0")));
        assert!(!renumbered(Kind::App, &arrives("1.0.0"), &settled));
    }

    #[test]
    fn what_a_package_leaves_out_stays_as_the_shop_has_it() {
        let locales = Locales {
            main: "de".into(),
            ids: [("1".into(), "de".into()), ("2".into(), "en".into())].into(),
        };
        let text =
            |id: &str, name: &str| json!({"language_id": id, "name": name, "description": ""});
        let own = json!({"id": "bike", "name": "Rad", "description": "", "category": "sport", "media": ["a"], "extra": {"demo": true},
            "created_at": "2026-01-01", "translations": [text("1", "Rad"), text("2", "Bike")]});
        let arrives = json!({"id": "bike", "name": "Fahrrad", "description": "", "category": "", "media": [], "extra": {},
            "translations": [text("2", "Bike")]});
        let settled = settled(Kind::Product, arrives, &own, &Own::default(), &locales);
        assert_eq!(
            settled,
            json!({"id": "bike", "name": "Fahrrad", "description": "", "category": "sport", "media": ["a"], "extra": {"demo": true},
                "created_at": "2026-01-01", "translations": [text("1", "Fahrrad"), text("2", "Bike")]})
        );
    }
}
