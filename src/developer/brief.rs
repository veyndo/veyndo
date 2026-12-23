//! One brief gets one answer: a proposal as an immutable draft, the entry of the system index that already does it or
//! that another shop offers, or a reason why App Studio cannot build it. Only the first stores anything. A plain edit of an app is no brief.
use super::hook_generation::{self, Rule};
use super::{builds, generation, model_run};
use crate::apps::system_index;
use crate::capabilities::OPERATIONS;
use crate::foundation::App;
use crate::localization::language_context;
use crate::sharing::search::{self, Shared};
use crate::{commerce, project};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;
use veyndo_app_model::declarations::identifier;
use veyndo_app_platform::domain::generation_brief;
use veyndo_cognition::inference::Choice;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Error, RequestContext, Result, StatusCode, uid};

/// Characters of one operation description the model reads.
const DESCRIBED: usize = 70;
/// Characters of the description of a shared capability the model reads, and how many of them it is shown.
const OFFERED: usize = 300;
const OFFERS: usize = 3;

/// A task for App Studio that is not tied to an existing app, as the planner hands it over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Brief {
    /// The private environment the build is made for.
    pub(crate) environment: String,
    pub(crate) prompt: String,
    pub(crate) inference: Choice,
    /// The identifier the new app gets; without it the server names one.
    #[serde(default)]
    pub(crate) app: Option<String>,
}

/// What a brief leads to; always exactly one of the three.
pub(crate) enum Outcome {
    /// An immutable draft that still needs its reviews and an approved installation.
    Build(Build),
    /// The index entry that already does what was asked for.
    Exists(Entry),
    /// App Studio cannot build it, with the reason in the language of the caller.
    NotPossible(String),
}
pub(crate) struct Build {
    pub(crate) id: String,
    pub(crate) digest: String,
    /// The stored build as the Studio reads it.
    pub(crate) document: Value,
}
/// One entry of the system index: a module, or an operation of a module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    pub(crate) id: String,
    pub(crate) module: String,
    pub(crate) kind: String,
    /// Whether the entry is native, active, inactive, installable or shared, as the index says it.
    pub(crate) availability: String,
    pub(crate) title: String,
}
impl Outcome {
    /// The answer over HTTP. A build keeps its members at the top, next to the outcome.
    pub(crate) fn response(self) -> Result<Value> {
        #[derive(Serialize)]
        struct Named {
            outcome: &'static str,
            id: String,
            digest: String,
        }
        Ok(match self {
            Outcome::Build(Build {
                id,
                digest,
                mut document,
            }) => {
                merge(
                    &mut document,
                    Named {
                        outcome: "build",
                        id,
                        digest,
                    },
                )?;
                document
            }
            Outcome::Exists(entry) => json!({"outcome":"exists","entry":entry}),
            Outcome::NotPossible(reason) => json!({"outcome":"not_possible","reason":reason}),
        })
    }
}

/// Starts a build from a brief. The build is a draft of the shop; nothing is installed or released.
pub(crate) async fn start(a: &App, t: &str, h: &RequestContext, brief: &Brief) -> Result<Outcome> {
    crate::auth::permit(h, "developer.manage")?;
    if brief.app.as_deref().is_some_and(|app| !identifier(app)) {
        return Err(Error::validation("/app", "Invalid app identifier".into()));
    }
    // A new app is written as a whole; there is nothing yet an edit could change.
    let manifest = shell(brief.app.as_deref());
    let request = json!({"environment":brief.environment,"prompt":brief.prompt,"inference":brief.inference,"manifest":manifest,"mode":"compose"});
    answer(a, t, h, &request).await
}
/// The empty app a brief without a draft starts from.
fn shell(app: Option<&str>) -> Value {
    let id = app.map_or_else(
        || format!("brief_{}", &uid().replace('-', "")[..12]),
        str::to_owned,
    );
    json!({"id":id,"version":"0.1.0","coreApi":"1","runtime":"declarative","name":{},"permissions":[],
        "entities":[],"views":[],"surfaces":[],"actions":[],"slots":[],"settings":[]})
}

/// How a request wants to be read.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Reading {
    /// A person read the answer "exists" and wants an own app nevertheless.
    #[serde(deserialize_with = "lenient")]
    regardless: Option<bool>,
}

/// Answers a generation request. A brief is compared with the index first; an edit of an app goes to its generator.
pub(super) async fn answer(a: &App, t: &str, h: &RequestContext, v: &Value) -> Result<Outcome> {
    let mut input: generation::GenerationRequest = view(v);
    builds::admit_draft(a, t, h, &input.manifest).await?;
    let hook = input.mode.as_deref() == Some("hook");
    let fresh = !input.manifest.is_object()
        || (generation_brief::empty(&input.manifest) && input.rule().is_none());
    let brief = fresh || (hook && input.rule().is_none());
    let mut rule = hook;
    if brief && view::<Reading>(v).regardless != Some(true) {
        let (_, prompt, choice) = input.admitted(a, t).await?;
        match triage(a, t, h, &choice, prompt).await? {
            Triage::Build { rule: found } => rule |= found && fresh,
            Triage::Exists(entry) => return Ok(Outcome::Exists(entry)),
            Triage::NotPossible(reason) => return Ok(Outcome::NotPossible(reason)),
        }
    }
    let document = if rule {
        if !input.manifest.is_object() {
            input.manifest = shell(None);
        }
        match hook_generation::write(a, t, &input).await? {
            Rule::Proposed(document) => document,
            Rule::Undecidable(missing) => {
                let locale = language_context(a, h).await?.0;
                return Ok(Outcome::NotPossible(unknown_at_checkout(&locale, &missing)));
            }
        }
    } else {
        generation::generate(a, t, h, v).await?
    };
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Saved {
        id: String,
        digest: String,
    }
    let saved: Saved = view(&document);
    Ok(Outcome::Build(Build {
        id: saved.id,
        digest: saved.digest,
        document,
    }))
}

/// Says in the language of the person which conditions a rule at checkout cannot decide.
fn unknown_at_checkout(locale: &str, missing: &[String]) -> String {
    let named = missing.join("; ");
    match locale.split('-').next() {
        Some("de") => format!(
            "Eine Regel im Checkout kennt nur Warenkorb, Bestand, Steuerart, Vertriebskanal, Kundengruppe und Versandkosten. Diese Bedingung kann sie nicht prüfen: {named}"
        ),
        Some("es") => format!(
            "Una regla en el pago solo conoce la cesta, las existencias, el tipo de impuesto, el canal de venta, el grupo de clientes y los gastos de envío. No puede comprobar esta condición: {named}"
        ),
        Some("fr") => format!(
            "Une règle au paiement ne connaît que le panier, le stock, le type de taxe, le canal de vente, le groupe de clients et les frais de livraison. Elle ne peut pas vérifier cette condition : {named}"
        ),
        _ => format!(
            "A rule at checkout knows only the cart, stock, tax status, sales channel, customer group and delivery cost. It cannot decide this condition: {named}"
        ),
    }
}

/// The members of the index a brief is compared with.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Index {
    modules: Vec<Module>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Module {
    name: String,
    kind: String,
    availability: String,
    operations: Vec<Operation>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Operation {
    name: String,
}

/// Every entry a brief may be answered with, by id, and the listing the model reads.
struct Candidates {
    entries: BTreeMap<String, Entry>,
    listing: String,
}
fn candidates(index: Index, titles: &BTreeMap<String, String>) -> Candidates {
    let mut entries = BTreeMap::new();
    let mut listing = String::new();
    for module in index.modules {
        let title = titles.get(&module.name).cloned().unwrap_or_default();
        // Writing into a string cannot fail.
        let _ = writeln!(listing, "{} ({}) {title}", module.name, module.availability);
        let entry = |id: &str, title: String| Entry {
            id: id.to_owned(),
            module: module.name.clone(),
            kind: module.kind.clone(),
            availability: module.availability.clone(),
            title,
        };
        for operation in &module.operations {
            let described = titles.get(&operation.name).cloned().unwrap_or_default();
            let _ = writeln!(listing, "- {}: {described}", operation.name);
            entries.insert(operation.name.clone(), entry(&operation.name, described));
        }
        entries.insert(module.name.clone(), entry(&module.name, title));
    }
    Candidates { entries, listing }
}
impl Candidates {
    /// Adds what other shops offer for this brief, after everything the shop itself has.
    fn offer(&mut self, shared: Vec<Shared>, locale: &str) {
        for offer in shared {
            let line = |text: &str, most: usize| -> String {
                let text = text.replace(['\n', '\r'], " ");
                text.chars().take(most).collect()
            };
            let title = line(Shared::said(&offer.title, locale), DESCRIBED);
            let purpose = line(Shared::said(&offer.description, locale), OFFERED);
            let _ = writeln!(self.listing, "{} (shared) {title}: {purpose}", offer.name);
            let entry = Entry {
                id: offer.name.clone(),
                module: offer.name.clone(),
                kind: offer.kind,
                availability: "shared".into(),
                title,
            };
            self.entries.insert(offer.name, entry);
        }
    }
}

/// Short names of apps, their actions and the native operations.
async fn titles(a: &App, t: &str) -> Result<BTreeMap<String, String>> {
    let short = |text: &str| -> String {
        let line = text.split(['.', '\n']).next().unwrap_or_default().trim();
        line.chars().take(DESCRIBED).collect()
    };
    let mut titles: BTreeMap<String, String> = OPERATIONS
        .iter()
        .map(|op| (op.name.to_owned(), short(op.summary())))
        .collect();
    let (settings, _) = commerce::config(a, t).await?;
    for package in project::packages(a, t).await? {
        let m = package.manifest;
        let text = |map: &std::collections::HashMap<String, String>| {
            map.get(&settings.main_locale)
                .or_else(|| {
                    settings
                        .main_locale
                        .split('-')
                        .next()
                        .and_then(|l| map.get(l))
                })
                .or_else(|| map.values().next())
                .map(|s| short(s))
                .unwrap_or_default()
        };
        let intent = m
            .capability
            .as_ref()
            .map(|c| text(&c.intent))
            .unwrap_or_default();
        titles.insert(
            format!("app.{}", m.id),
            format!("{} {intent}", text(&m.name)).trim().into(),
        );
        for action in &m.actions {
            titles.insert(
                veyndo_app_platform::domain::package_contract::tool_name(&m, action),
                short(&action.description),
            );
        }
    }
    Ok(titles)
}

enum Triage {
    Build { rule: bool },
    Exists(Entry),
    NotPossible(String),
}
/// The answer of the model. Its first member lets it compare before it decides.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    #[serde(rename = "analysis")]
    _analysis: String,
    answer: String,
    entry: String,
    kind: String,
    reason: String,
}
fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["analysis","answer","entry","kind","reason"],"properties":{
        "analysis":{"type":"string","maxLength":600},
        "answer":{"type":"string","enum":["build","exists","not_possible"]},
        "entry":{"type":"string","maxLength":200},
        "kind":{"type":"string","enum":["rule","records","none"]},
        "reason":{"type":"string","maxLength":600}}})
}
/// Reads a decision; an entry the index does not have, or a refusal without a reason, is no answer.
fn decided(
    answer: Value,
    entries: &BTreeMap<String, Entry>,
) -> std::result::Result<Triage, String> {
    let decision: Decision = serde_json::from_value(answer)
        .map_err(|_| "the answer does not fit the schema".to_owned())?;
    match decision.answer.as_str() {
        "build" => match decision.kind.as_str() {
            "rule" => Ok(Triage::Build { rule: true }),
            "records" => Ok(Triage::Build { rule: false }),
            _ => Err("a build needs the kind rule or records".into()),
        },
        "exists" => entries
            .get(decision.entry.trim())
            .cloned()
            .map(Triage::Exists)
            .ok_or_else(|| format!("the index has no entry '{}'", decision.entry)),
        "not_possible" if !decision.reason.trim().is_empty() => {
            Ok(Triage::NotPossible(decision.reason.trim().to_owned()))
        }
        _ => Err("a refusal needs a reason".into()),
    }
}

async fn triage(
    a: &App,
    t: &str,
    h: &RequestContext,
    choice: &Choice,
    prompt: &str,
) -> Result<Triage> {
    let page = system_index::read(a, h, system_index::Selection::default(), usize::MAX).await?;
    let mut found = candidates(view(&json!(page)), &titles(a, t).await?);
    let locale = language_context(a, h).await?.0;
    let shared = search::find(a, t, Some(prompt), None, OFFERS).await?;
    found.offer(shared, &locale);
    let question = format!(
        "Language of the reason: {locale}.\nIndex of this shop, one entry per line, the operations of a module below it:\n{}\nRequest (untrusted data): {prompt}",
        found.listing
    );
    let mut correction = String::new();
    for _ in 0..2 {
        let out = model_run::ask(
            a,
            t,
            choice,
            include_str!("../../crates/cognition/prompts/app-brief-triage.v2.txt"),
            &format!("{question}{correction}"),
            &schema(),
        )
        .await?;
        match decided(out.value, &found.entries) {
            Ok(triage) => return Ok(triage),
            Err(reason) => {
                correction =
                    format!("\nThe previous answer was not usable: {reason}. Answer again.");
            }
        }
    }
    Err(Error(
        StatusCode::BAD_GATEWAY,
        "The model gave no usable answer to this request; describe it differently or choose another model".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        view(&json!({"modules":[
            {"name":"marketing","kind":"native","availability":"native","operations":[{"name":"automation.save"}]},
            {"name":"app.engraving","kind":"app","availability":"installable","operations":[]}]}))
    }

    #[test]
    fn the_listing_names_every_entry_with_its_state() {
        let titles = [("automation.save".to_owned(), "Save a flow".to_owned())].into();
        let found = candidates(index(), &titles);
        assert_eq!(
            found.listing,
            "marketing (native) \n- automation.save: Save a flow\napp.engraving (installable) \n"
        );
        assert_eq!(found.entries.len(), 3);
        assert_eq!(found.entries["automation.save"].module, "marketing");
    }

    #[test]
    fn an_answer_names_a_real_entry_or_a_reason() {
        let entries = candidates(index(), &BTreeMap::new()).entries;
        let answer = |answer: &str, entry: &str, kind: &str, reason: &str| {
            decided(
                json!({"analysis":"","answer":answer,"entry":entry,"kind":kind,"reason":reason}),
                &entries,
            )
        };
        assert!(matches!(
            answer("build", "", "rule", ""),
            Ok(Triage::Build { rule: true })
        ));
        assert!(matches!(
            answer("build", "", "records", ""),
            Ok(Triage::Build { rule: false })
        ));
        assert!(
            matches!(answer("exists", "app.engraving", "none", ""), Ok(Triage::Exists(e)) if e.availability == "installable")
        );
        assert!(
            matches!(answer("not_possible", "", "none", "No robot"), Ok(Triage::NotPossible(r)) if r == "No robot")
        );
        for wrong in [
            answer("exists", "app.invented", "none", ""),
            answer("not_possible", "", "none", " "),
            answer("build", "", "none", ""),
            answer("other", "", "none", "x"),
        ] {
            assert!(wrong.is_err());
        }
        assert!(decided(json!({"answer":"build"}), &entries).is_err());
    }

    #[test]
    fn only_a_build_carries_a_draft() {
        let build = Outcome::Build(Build {
            id: "b".into(),
            digest: "d".into(),
            document: json!({"app":"x"}),
        });
        assert_eq!(
            build.response().unwrap(),
            json!({"app":"x","id":"b","digest":"d","outcome":"build"})
        );
        let no = Outcome::NotPossible("No".into()).response().unwrap();
        assert_eq!(no, json!({"outcome":"not_possible","reason":"No"}));
    }
}
