//! What a business model, an app, an experiment and an agent run may say about themselves in the
//! knowledge graph. Every projection names the fields it takes; anything else in an origin, above
//! all free text, instructions, people and message bodies, never reaches a source, a vector or a
//! prompt. Rendering is pure and deterministic, so an unchanged origin gives an unchanged digest.
use super::development::{self, Outcome as Built};
use super::experiment_outcome;
use super::goal::{Limit, Measure};
use super::knowledge_domain::{KnowledgeDomain, classify_source_domain};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_cognition::inference::meter::Cost;
use veyndo_core::document::{lenient, view};
use veyndo_core::hash;

/// The projection format. Raising it asks every shop to rebuild its projections once.
pub const VERSION: i32 = 3;
/// At most this many bytes per section, so a retrieved passage fits a planning budget whole.
const SECTION: usize = 900;
/// At most this many sections per origin; the last one says how much is missing.
const SECTIONS: usize = 24;

/// The record a projection describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginKind {
    Model,
    App,
    Experiment,
    Run,
    /// A development attempt that ended without a build.
    Build,
}

impl OriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::App => "app",
            Self::Experiment => "experiment",
            Self::Run => "run",
            Self::Build => "build",
        }
    }
}

/// A typed relation of an origin to a capability, a model, an app or a channel.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub kind: &'static str,
    pub source_kind: &'static str,
    pub source_id: String,
    pub target_kind: &'static str,
    pub target_id: String,
}

/// The relation kinds a projection writes.
pub const EDGE_KINDS: [&str; 4] = [
    "MODEL_USES_CAPABILITY",
    "MODEL_CONTAINS_MODEL",
    "APP_PROVIDES_CAPABILITY",
    "APP_DEPENDS_ON_APP",
];

/// One system-owned source with its relations, ready to store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub origin: OriginKind,
    pub origin_id: String,
    /// The source kind; it decides the domain.
    pub kind: &'static str,
    pub title: String,
    /// Self-contained passages; each names its subject and becomes one retrievable chunk.
    pub sections: Vec<String>,
    pub edges: Vec<Edge>,
}

impl Projection {
    pub fn domain(&self) -> KnowledgeDomain {
        classify_source_domain(self.kind)
    }
    /// The digest of everything the projection says, bound to its origin and the format.
    pub fn digest(&self) -> String {
        let edges = self
            .edges
            .iter()
            .map(|e| {
                json!([
                    e.kind,
                    e.source_kind,
                    e.source_id,
                    e.target_kind,
                    e.target_id
                ])
            })
            .collect::<Vec<_>>();
        hash(
            &json!([
                VERSION,
                self.origin.as_str(),
                self.origin_id,
                self.kind,
                self.title,
                self.sections,
                edges
            ])
            .to_string(),
        )
    }
}

/// The stable source ID of an origin; a projection is found again without a lookup table.
pub fn document_id(origin: OriginKind, id: &str) -> String {
    format!(
        "{}-{}",
        origin.as_str(),
        &hash(&json!([origin.as_str(), id]).to_string())[..32]
    )
}

/// The origin label relations carry, so one origin's relations are replaced together.
pub fn origin_label(origin: &str, id: &str) -> String {
    format!("{origin}:{id}")
}

/// A technical identifier, or nothing: no spaces, no `@`, at most 160 characters.
fn token(raw: &str) -> Option<&str> {
    let raw = raw.trim();
    (!raw.is_empty()
        && raw.len() <= 160
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:/{}-+#=<>^~*".contains(c)))
    .then_some(raw)
}

/// A short display name on one line without markup or addresses, or nothing.
fn label(raw: &str) -> Option<String> {
    let clean = raw
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| c.is_alphanumeric() || " -_&.,'()/+".contains(*c))
        .take(80)
        .collect::<String>();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    (!clean.is_empty() && !raw.contains('@')).then_some(clean)
}

/// The name of a record the merchant named: an identifier, or a plain display name.
fn name(raw: &str) -> Option<String> {
    token(raw).map(str::to_owned).or_else(|| label(raw))
}

fn tokens<'a>(raw: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
    raw.into_iter().filter_map(|s| token(s)).collect()
}

/// The plain words inside identifiers: `commerce.rental` is one word to PostgreSQL's text search.
fn words(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for part in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut word = String::new();
        let mut lower = false;
        for c in part.chars() {
            if c.is_ascii_uppercase() && lower {
                found.insert(std::mem::take(&mut word).to_lowercase());
            }
            lower = c.is_ascii_lowercase();
            word.push(c);
        }
        found.insert(word.to_lowercase());
    }
    found.retain(|w| w.len() > 2 && !w.chars().all(|c| c.is_ascii_digit()));
    found
}

/// An item that fits into half a section, cut after a whole word.
fn clip(item: &str) -> String {
    const MORE: &str = " (more in the origin record)";
    if item.len() <= SECTION / 2 {
        return item.to_owned();
    }
    let mut kept = String::new();
    for word in item.split(' ') {
        if kept.len() + word.len() + 1 + MORE.len() > SECTION / 2 {
            break;
        }
        if !kept.is_empty() {
            kept.push(' ');
        }
        kept.push_str(word);
    }
    kept + MORE
}

/// Collects bounded sections; each repeats the subject and lists the words of its identifiers.
struct Sections {
    subject: String,
    done: Vec<String>,
    omitted: usize,
}

impl Sections {
    fn new(subject: String) -> Self {
        Self {
            subject,
            done: Vec::new(),
            omitted: 0,
        }
    }
    /// Adds the items under a heading, over several sections when they do not fit into one.
    fn add(&mut self, heading: &str, items: &[String]) {
        let mut body = String::new();
        for item in items.iter().map(|i| clip(i)) {
            if !body.is_empty() && body.len() + item.len() > SECTION / 2 {
                self.push(heading, &std::mem::take(&mut body));
            }
            if !body.is_empty() {
                body.push_str("; ");
            }
            body.push_str(&item);
        }
        if !body.is_empty() {
            self.push(heading, &body);
        }
    }
    fn push(&mut self, heading: &str, body: &str) {
        if self.done.len() + 1 >= SECTIONS {
            self.omitted += 1;
            return;
        }
        let mut text = format!("{}. {heading}: {body}.", self.subject);
        let mut terms = String::new();
        for word in words(body) {
            if text.len() + terms.len() + word.len() + 10 > SECTION {
                break;
            }
            terms.push(' ');
            terms.push_str(&word);
        }
        if !terms.is_empty() {
            text.push_str(" Terms:");
            text.push_str(&terms);
        }
        self.done.push(text);
    }
    fn finish(mut self) -> Vec<String> {
        if self.omitted > 0 {
            self.done.push(format!(
                "{}. {} further sections are omitted; read the origin record for all of them.",
                self.subject, self.omitted
            ));
        }
        self.done
    }
}

/// The structural fields of a stored model definition. Text values stay behind: a merchant can
/// write anything into them.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Definition {
    #[serde(deserialize_with = "lenient")]
    parameters: BTreeMap<String, Value>,
    #[serde(deserialize_with = "lenient")]
    values: BTreeMap<String, Value>,
    #[serde(deserialize_with = "lenient")]
    entries: Vec<Value>,
    #[serde(deserialize_with = "lenient")]
    exports: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Parameter {
    #[serde(deserialize_with = "lenient")]
    value_type: String,
    #[serde(deserialize_with = "lenient")]
    unit: Option<String>,
    #[serde(deserialize_with = "lenient")]
    required: bool,
}

/// One entry of a definition: a capability or a contained model.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Entry {
    #[serde(deserialize_with = "lenient")]
    capability: Option<String>,
    #[serde(deserialize_with = "lenient")]
    model_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    version: Option<String>,
    #[serde(deserialize_with = "lenient")]
    unit: Option<String>,
}

/// One stored version of a business model.
pub struct ModelVersion {
    pub version: String,
    pub digest: String,
    pub definition: Value,
}

/// A business model with its versions, newest first. No version, no projection.
pub fn model(id: &str, versions: &[ModelVersion]) -> Option<Projection> {
    let current = versions.first()?;
    let (name, version) = (name(id)?, token(&current.version)?);
    let definition: Definition = view(&current.definition);
    let mut sections = Sections::new(format!("Business model {name}, version {version}"));
    let mut edges = BTreeSet::new();
    let (mut capabilities, mut contained) = (Vec::new(), Vec::new());
    for entry in definition.entries.iter().map(view::<Entry>) {
        let range = entry.version.as_deref().and_then(token).unwrap_or("any");
        if let Some(capability) = entry.capability.as_deref().and_then(token) {
            let unit = entry
                .unit
                .as_deref()
                .and_then(token)
                .map(|u| format!(" per {u}"))
                .unwrap_or_default();
            capabilities.push(format!("{capability} {range}{unit}"));
            edges.insert(Edge {
                kind: "MODEL_USES_CAPABILITY",
                source_kind: "business_model",
                source_id: name.clone(),
                target_kind: "capability",
                target_id: capability.into(),
            });
        }
        if let Some(model) = entry.model_id.as_deref().and_then(self::name) {
            contained.push(format!("{model} {range}"));
            edges.insert(Edge {
                kind: "MODEL_CONTAINS_MODEL",
                source_kind: "business_model",
                source_id: name.clone(),
                target_kind: "business_model",
                target_id: model,
            });
        }
    }
    sections.add("Compiled digest", std::slice::from_ref(&current.digest));
    sections.add("Capabilities", &capabilities);
    sections.add("Contained models", &contained);
    let parameters = definition
        .parameters
        .iter()
        .filter_map(|(key, p)| {
            let (key, p) = (token(key)?, view::<Parameter>(p));
            let kind = token(&p.value_type)?;
            let unit = p.unit.as_deref().and_then(token);
            Some(format!(
                "{key} {kind}{}{}{}",
                unit.map(|u| format!(" in {u}")).unwrap_or_default(),
                if p.required { ", required" } else { "" },
                definition
                    .values
                    .get(key)
                    .and_then(plain)
                    .map(|v| format!(" = {v}"))
                    .unwrap_or_default()
            ))
        })
        .collect::<Vec<_>>();
    sections.add("Parameters", &parameters);
    let exports = tokens(&definition.exports)
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    sections.add("Exports", &exports);
    let earlier = versions[1..]
        .iter()
        .filter_map(|v| token(&v.version).map(str::to_owned))
        .collect::<Vec<_>>();
    sections.add("Earlier versions", &earlier);
    Some(Projection {
        origin: OriginKind::Model,
        origin_id: id.into(),
        kind: "model",
        title: format!("Business model {name}"),
        sections: sections.finish(),
        edges: edges.into_iter().collect(),
    })
}

/// A number or a truth value; text values are not projected.
fn plain(value: &Value) -> Option<String> {
    (value.is_number() || value.is_boolean()).then(|| value.to_string())
}

/// One capability an app's contracts provide.
#[derive(Default)]
pub struct AppCapability {
    pub id: String,
    pub version: String,
    pub operations: Vec<String>,
    pub states: Vec<String>,
    pub permissions: Vec<String>,
    pub requires: Vec<String>,
}

/// The structural facts of an installed app package, taken from its validated contract report.
#[derive(Default)]
pub struct AppFacts {
    pub id: String,
    pub version: String,
    /// The app's display name per language.
    pub names: BTreeMap<String, String>,
    pub runtime: String,
    pub substrate: String,
    pub ring: String,
    pub permissions: Vec<String>,
    pub events: Vec<String>,
    pub surfaces: Vec<String>,
    /// `METHOD path`.
    pub routes: Vec<(String, String)>,
    /// App ID and version range.
    pub dependencies: Vec<(String, String)>,
    pub capabilities: Vec<AppCapability>,
}

/// An active app package.
pub fn app(facts: &AppFacts) -> Option<Projection> {
    let (id, version) = (token(&facts.id)?, token(&facts.version)?);
    let names = facts
        .names
        .values()
        .filter_map(|n| label(n))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(" / ");
    let subject = if names.is_empty() {
        format!("App {id}, version {version}")
    } else {
        format!("App {id} ({names}), version {version}")
    };
    let mut sections = Sections::new(subject.chars().take(300).collect());
    let list = |raw: &[String]| {
        tokens(raw)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let runtime = [
        ("runtime", &facts.runtime),
        ("substrate", &facts.substrate),
        ("ring", &facts.ring),
    ]
    .into_iter()
    .filter_map(|(key, value)| token(value).map(|v| format!("{key} {v}")))
    .collect::<Vec<_>>();
    sections.add("Runs as", &runtime);
    let mut edges = BTreeSet::new();
    let mut capabilities = Vec::new();
    for capability in &facts.capabilities {
        let Some(name) = token(&capability.id) else {
            continue;
        };
        let mut text = format!(
            "{name} {}",
            token(&capability.version).unwrap_or("unversioned")
        );
        for (heading, values) in [
            ("operations", &capability.operations),
            ("states", &capability.states),
            ("permissions", &capability.permissions),
            ("requires", &capability.requires),
        ] {
            let values = tokens(values);
            if !values.is_empty() {
                text.push_str(&format!(" {heading} {}", values.join(" ")));
            }
        }
        capabilities.push(text);
        edges.insert(Edge {
            kind: "APP_PROVIDES_CAPABILITY",
            source_kind: "app",
            source_id: id.into(),
            target_kind: "capability",
            target_id: name.into(),
        });
    }
    sections.add("Capabilities", &capabilities);
    let routes = facts
        .routes
        .iter()
        .filter_map(|(method, path)| Some(format!("{} {}", token(method)?, token(path)?)))
        .collect::<Vec<_>>();
    sections.add("API routes", &routes);
    let dependencies = facts
        .dependencies
        .iter()
        .filter_map(|(app, range)| {
            let app = token(app)?;
            edges.insert(Edge {
                kind: "APP_DEPENDS_ON_APP",
                source_kind: "app",
                source_id: id.into(),
                target_kind: "app",
                target_id: app.into(),
            });
            Some(format!("{app} {}", token(range).unwrap_or("any")))
        })
        .collect::<Vec<_>>();
    sections.add("Depends on apps", &dependencies);
    sections.add("Permissions", &list(&facts.permissions));
    sections.add("Subscribes to events", &list(&facts.events));
    sections.add("Interface places", &list(&facts.surfaces));
    Some(Projection {
        origin: OriginKind::App,
        origin_id: facts.id.clone(),
        kind: "app",
        title: format!("App {id}"),
        sections: sections.finish(),
        edges: edges.into_iter().collect(),
    })
}

/// The preregistered fields of an experiment design; its title is free text and stays behind.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ExperimentDesign {
    #[serde(deserialize_with = "lenient")]
    channel: String,
    #[serde(deserialize_with = "lenient")]
    control: String,
    #[serde(deserialize_with = "lenient")]
    treatment: String,
    #[serde(deserialize_with = "lenient")]
    currency: String,
    #[serde(deserialize_with = "lenient")]
    duration_hours: i64,
    #[serde(deserialize_with = "lenient")]
    settlement_days: i64,
    #[serde(deserialize_with = "lenient")]
    minimum_per_arm: i64,
    #[serde(deserialize_with = "lenient")]
    locale: String,
}

/// How an experiment ended and what its goal watched, as its report states them.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Ending {
    #[serde(deserialize_with = "lenient")]
    outcome: Option<experiment_outcome::Outcome>,
    #[serde(deserialize_with = "lenient")]
    phase: Option<experiment_outcome::Phase>,
    #[serde(deserialize_with = "lenient")]
    course: experiment_outcome::Course,
    #[serde(deserialize_with = "lenient")]
    conditions: Conditions,
}

/// The conditions a result held under.
#[derive(Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Conditions {
    #[serde(deserialize_with = "lenient")]
    locale: String,
    #[serde(deserialize_with = "lenient")]
    currency: String,
    #[serde(deserialize_with = "lenient")]
    control: String,
    #[serde(deserialize_with = "lenient")]
    treatment: String,
    #[serde(deserialize_with = "lenient")]
    measure: Option<Measure>,
    #[serde(deserialize_with = "lenient")]
    from: String,
    #[serde(deserialize_with = "lenient")]
    until: String,
}

impl Ending {
    /// What the experiment ended in, and why, in plain words.
    fn sentences(&self) -> Vec<String> {
        use experiment_outcome::{Phase, Reason, Verdict};
        let mut out = Vec::new();
        if let Some(end) = self.outcome {
            let result = match end.result {
                Verdict::Improved => "outcome improved",
                Verdict::TakenBack => "outcome taken back",
                Verdict::NotProvable => "outcome not provable",
            };
            let reason = match end.reason {
                Reason::Proved => "the interval lies above zero",
                Reason::LimitBroken => "a limit of the goal broke during the run",
                Reason::LimitBrokenAfterPublication => {
                    "a limit of the goal broke while the published layout was watched"
                }
                Reason::StoppedEarly => "the run was stopped before its fixed end",
                Reason::Simulated => "a private sandbox measures no real payments",
                Reason::ConsentWithdrawn => "visitors withdrew their consent",
                Reason::MixedCurrency => "orders were paid in another currency",
                Reason::TooFewUnits => "a group had too few visitors",
                Reason::NoDifference => "the interval includes zero",
            };
            out.push(format!("{result}: {reason}"));
        } else if self.phase == Some(Phase::Watching) {
            out.push("the proved layout is published and its limits are watched".into());
        }
        let watched = self.course.watched.as_ref();
        let check = (self.course.stopped.as_ref().map(|stop| stop.check))
            .or_else(|| watched.and_then(|watched| watched.check));
        if let Some(check) = check {
            let limit = match check.limit {
                Limit::RefundRate => "refund rate in basis points",
                Limit::FailedCheckouts => "failed checkouts in basis points",
                Limit::Margin => "margin in basis points",
                Limit::Budget => "shortfall in minor units",
            };
            out.push(format!(
                "broken limit {limit}: {} observed, {} allowed, on {} orders",
                check.observed.unwrap_or_default(),
                check.allowed,
                check.base
            ));
        }
        if watched.is_some_and(|watched| watched.changed_since) {
            out.push("a person changed the published layout later; that change stayed".into());
        }
        out
    }
}

/// The measured fields of a readout. The collected amount stays with the payment ledger.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Outcome {
    #[serde(deserialize_with = "lenient")]
    units_per_arm: Vec<i64>,
    #[serde(deserialize_with = "lenient")]
    normalized_delta: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    interval95: Option<Vec<f64>>,
    #[serde(deserialize_with = "lenient")]
    causal_uplift_proven: bool,
    #[serde(deserialize_with = "lenient")]
    final_look: bool,
    #[serde(deserialize_with = "lenient")]
    minimum_met: bool,
    #[serde(deserialize_with = "lenient")]
    invalid_currency: bool,
    #[serde(deserialize_with = "lenient")]
    decision: Option<String>,
}

/// An experiment as stored: its design, state, readout and the consent withdrawals it lost units to.
pub struct ExperimentFacts<'a> {
    pub id: &'a str,
    pub design: &'a Value,
    pub state: &'a str,
    pub withdrawn: i32,
    pub report: Option<&'a Value>,
}

/// A finished or stopped experiment. A running one has no experience to tell yet.
pub fn experiment(facts: &ExperimentFacts<'_>) -> Option<Projection> {
    if !["completed", "stopped"].contains(&facts.state) {
        return None;
    }
    let design: ExperimentDesign = view(facts.design);
    let id = token(facts.id)?;
    let arm = |raw: &str| token(raw).unwrap_or("unnamed").to_owned();
    let (control, treatment) = (arm(&design.control), arm(&design.treatment));
    let channel = token(&design.channel)?;
    let mut sections = Sections::new(format!(
        "Experiment {id}: {treatment} against {control} in channel {channel}"
    ));
    sections.add(
        "Design",
        &[
            format!("{} hours", design.duration_hours),
            format!("{} settlement days", design.settlement_days),
            format!("minimum {} units per arm", design.minimum_per_arm),
            format!("currency {}", token(&design.currency).unwrap_or("unknown")),
            format!("language {}", token(&design.locale).unwrap_or("unknown")),
        ],
    );
    let ending: Ending = facts.report.map(view).unwrap_or_default();
    let mut result = vec![format!("state {}", facts.state)];
    result.extend(ending.sentences());
    // The same rule the readout itself applies: a stop or a withdrawal takes the proof away.
    let invalidated = facts.state == "stopped" || facts.withdrawn > 0;
    if invalidated {
        result.push(
            "no valid final readout, the experiment was stopped early or lost units to withdrawn consent"
                .into(),
        );
        result.push("no causal effect proven".into());
    } else if let Some(report) = facts.report {
        let outcome: Outcome = view(report);
        if outcome.final_look {
            if let [control, treatment] = outcome.units_per_arm[..] {
                result.push(format!("{control} control and {treatment} treatment units"));
            }
            if let Some(delta) = outcome.normalized_delta {
                result.push(format!("normalized difference {delta:.4}"));
            }
            if let Some([low, high]) = outcome.interval95.as_deref() {
                result.push(format!("95 percent interval {low:.4} to {high:.4}"));
            }
            if !outcome.minimum_met {
                result.push("too few units for a conclusion".into());
            }
            if outcome.invalid_currency {
                result.push("mixed currencies".into());
            }
            result.push(
                if outcome.causal_uplift_proven {
                    "causal uplift of the treatment proven"
                } else {
                    "no causal effect proven"
                }
                .into(),
            );
            match outcome.decision.as_deref() {
                Some("published") => result.push("decision treatment published".into()),
                Some("kept") => result.push("decision previous layout kept".into()),
                Some("refused") => {
                    result.push("decision publication refused, previous layout kept".into());
                }
                Some("restored") => result.push("decision previous layout restored".into()),
                _ => {}
            }
        } else {
            result.push("final readout pending".into());
        }
    } else {
        result.push("final readout pending".into());
    }
    sections.add("Result", &result);
    Some(Projection {
        origin: OriginKind::Experiment,
        origin_id: facts.id.into(),
        kind: "experiment",
        title: format!("Experiment {treatment} against {control}"),
        sections: sections.finish(),
        edges: vec![],
    })
}

/// An agent run as stored. Its instruction, actor, conversation and model prose are not taken.
pub struct RunFacts<'a> {
    pub id: &'a str,
    pub state: &'a str,
    pub request: &'a Value,
    pub proposal: &'a Value,
    pub error: Option<&'a Value>,
    /// The model answers and development outcomes of the run; an answer needs only its model and usage.
    pub checkpoint: &'a Value,
}
impl RunFacts<'_> {
    fn model_steps(&self) -> usize {
        self.checkpoint
            .as_object()
            .map_or(0, |o| o.keys().filter(|k| k.starts_with("model-")).count())
    }
}

/// The verdict of a run as experience: what was decided and on which entries, never why in the model's words.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunVerdict {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    refusal: Option<String>,
    #[serde(deserialize_with = "lenient")]
    entries: Vec<Value>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunEntry {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Decided {
    #[serde(deserialize_with = "lenient")]
    verdict: RunVerdict,
}
/// How a run ended that did not simply succeed, in identifiers and codes only.
struct RunEnding {
    /// `failed`, `uncertain`, `cancelled`, `refused`, `exists`, `notPossible` or `takenBack`.
    how: String,
    /// The extension the run was to build.
    app: Option<String>,
    entries: Vec<String>,
    refusal: Option<String>,
    problem: Option<Problem>,
    failed_attempts: usize,
    cost: Cost,
}
/// The ending of a run, or nothing for a run that waits or succeeded.
fn ending(facts: &RunFacts<'_>) -> Option<RunEnding> {
    let verdict = view::<Decided>(facts.proposal).verdict;
    let progress = development::progress(facts.request, facts.checkpoint);
    let result = progress.as_ref().and_then(|p| p.result.as_ref());
    let how = match (facts.state, result) {
        ("failed" | "uncertain" | "cancelled", _) => facts.state,
        ("ready", _) if progress.as_ref().is_some_and(|p| !p.reverted_at.is_null()) => "takenBack",
        ("ready", Some(Built::Exists { .. })) => "exists",
        ("ready", Some(Built::NotPossible { .. })) => "notPossible",
        ("ready", _) if verdict.kind.as_deref() == Some("refuse") => "refused",
        _ => return None,
    };
    let mut entries = verdict
        .entries
        .iter()
        .filter_map(|e| view::<RunEntry>(e).id)
        .collect::<Vec<_>>();
    if let Some(Built::Exists { entry }) = result {
        entries.insert(0, entry.clone());
    }
    entries.retain(|id| token(id).is_some());
    entries.dedup();
    Some(RunEnding {
        how: how.into(),
        app: progress
            .as_ref()
            .and_then(|p| token(&p.app))
            .map(str::to_owned),
        entries,
        refusal: verdict
            .refusal
            .filter(|_| how == "refused")
            .as_deref()
            .and_then(token)
            .map(str::to_owned),
        problem: facts.error.map(view::<Problem>),
        failed_attempts: progress.map_or(0, |p| p.failed_attempts),
        cost: development::spent(facts.proposal, facts.checkpoint),
    })
}
/// What an attempt spent, in one item.
fn price(cost: &Cost) -> String {
    let models = cost.models.iter().filter_map(|m| token(m));
    let mut item = format!(
        "{} model calls, {} input and {} output tokens",
        cost.model_calls, cost.input_tokens, cost.output_tokens
    );
    for model in models {
        item.push_str(&format!(", {model}"));
    }
    item
}
/// Whether an index entry belongs to an app. Which apps exist is told only to those who may read or install them, so
/// a text for everyone in the shop leaves such entries out.
pub fn names_app(entry: &str) -> bool {
    entry.starts_with("app.")
}
/// The latest ended attempt as the next plan reads it, when it says what it was about. `shown` says which entries the
/// reader may see.
pub fn run_attempt(facts: &RunFacts<'_>, shown: impl Fn(&str) -> bool) -> Option<Value> {
    let mut end = ending(facts)?;
    end.entries.retain(|id| shown(id));
    if end.app.is_none() && end.entries.is_empty() {
        return None;
    }
    let problem = end.problem.unwrap_or_default();
    Some(json!({
        "run": token(facts.id)?,
        "ended": end.how,
        "app": end.app,
        "entries": end.entries,
        "refusal": end.refusal,
        "code": problem.code.as_deref().and_then(token),
        "status": problem.status,
        "modelCalls": end.cost.model_calls,
        "outputTokens": end.cost.output_tokens,
    }))
}
/// A development attempt that ended without a build, as stored: scrubbed when it was written.
pub struct BuildFacts<'a> {
    pub id: &'a str,
    pub run: Option<&'a str>,
    pub app: Option<&'a str>,
    pub status: i32,
    pub kind: &'a str,
    pub pointer: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub cost: &'a Value,
    /// How many kept attempts had the same brief.
    pub repeated: usize,
}
impl BuildFacts<'_> {
    fn cost(&self) -> Cost {
        view(self.cost)
    }
}
/// The attempt as the next plan reads it.
pub fn build_attempt(facts: &BuildFacts<'_>) -> Value {
    let cost = facts.cost();
    json!({
        "run": facts.run.and_then(token),
        "ended": "buildFailed",
        "app": facts.app.and_then(token),
        "status": facts.status,
        "code": token(facts.kind),
        "pointer": facts.pointer.and_then(token),
        "problem": facts.detail,
        "sameBrief": facts.repeated,
        "modelCalls": cost.model_calls,
        "outputTokens": cost.output_tokens,
    })
}
/// A failed build as a source of its own.
pub fn failed_build(facts: &BuildFacts<'_>) -> Option<Projection> {
    let id = token(facts.id)?;
    let app = facts.app.and_then(token).unwrap_or("not named");
    let mut sections = Sections::new(format!("Extension build attempt {id} for app {app} failed"));
    let mut what = vec![format!("status {}", facts.status)];
    what.extend(token(facts.kind).map(|k| format!("problem {k}")));
    what.extend(facts.pointer.and_then(token).map(|p| format!("at {p}")));
    what.extend(facts.detail.and_then(label).map(|d| format!("says {d}")));
    sections.add("Failure", &what);
    sections.add("Cost", &[price(&facts.cost())]);
    Some(Projection {
        origin: OriginKind::Build,
        origin_id: facts.id.into(),
        kind: "attempt",
        title: "Extension build without a result".into(),
        sections: sections.finish(),
        edges: vec![],
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RunRequest {
    scenario: Value,
    #[serde(deserialize_with = "lenient")]
    execution: Vec<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Step {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Problem {
    #[serde(deserialize_with = "lenient")]
    code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    status: Option<u16>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RunReport {
    #[serde(deserialize_with = "lenient")]
    scenario: Option<ScenarioReport>,
    proposal_repair: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ScenarioReport {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    outcome: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    comparison_digest: Option<String>,
    #[serde(deserialize_with = "lenient")]
    steps: Vec<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ScenarioStep {
    #[serde(deserialize_with = "lenient")]
    action: Option<String>,
    #[serde(deserialize_with = "lenient")]
    error: Option<Problem>,
}

/// A scenario report, a run whose proposal needed a repair, or a run that failed, was cancelled, was refused, or
/// built nothing. A run that simply succeeded or still waits teaches nothing and has no projection. Neither has a
/// simulated year: its figures follow from an assumption sheet and are no experience of the shop.
pub fn run(facts: &RunFacts<'_>) -> Option<Projection> {
    let id = token(facts.id)?;
    let request: RunRequest = view(facts.request);
    let task = if request.scenario.is_object() {
        "scenario"
    } else if development::work(facts.request).is_some() {
        "development"
    } else if request.execution.is_empty() {
        "plan"
    } else {
        "execution"
    };
    if let Some(end) = ending(facts) {
        return Some(ended(facts, (id, task), &end, &request));
    }
    if facts.state != "ready" {
        return None;
    }
    let report: RunReport = view(facts.proposal);
    if let Some(scenario) = report.scenario {
        if scenario.kind.as_deref() == Some("year") {
            return None;
        }
        let mut sections = Sections::new(format!("Customer scenario {id}"));
        let mut result = vec![format!(
            "outcome {}",
            scenario
                .outcome
                .as_deref()
                .and_then(token)
                .unwrap_or("unknown")
        )];
        result.extend(
            scenario
                .currency
                .as_deref()
                .and_then(token)
                .map(|c| format!("currency {c}")),
        );
        result.push(format!("{} steps", scenario.steps.len()));
        result.extend(
            scenario
                .comparison_digest
                .as_deref()
                .and_then(token)
                .map(|d| format!("comparison {d}")),
        );
        sections.add("Result", &result);
        let steps = scenario
            .steps
            .iter()
            .map(view::<ScenarioStep>)
            .filter_map(|s| {
                let action = token(s.action.as_deref()?)?.to_owned();
                let status = s.error.and_then(|e| e.status);
                Some(match status {
                    Some(status) => format!("{action} refused with status {status}"),
                    None => action,
                })
            })
            .collect::<Vec<_>>();
        sections.add("Synthetic buyer actions", &steps);
        return Some(Projection {
            origin: OriginKind::Run,
            origin_id: facts.id.into(),
            kind: "scenario",
            title: "Customer scenario".into(),
            sections: sections.finish(),
            edges: vec![],
        });
    }
    if report.proposal_repair.is_null() {
        return None;
    }
    let mut sections = Sections::new(format!("Agent {task} run {id} repaired"));
    sections.add(
        "Repair",
        &[
            "the first proposal was refused by native validation and the corrected one was accepted"
                .into(),
            format!("{} completed model steps", facts.model_steps()),
        ],
    );
    Some(repair(
        facts.id,
        format!("Repaired agent {task} run"),
        sections,
    ))
}

/// The experience of a run that did not simply succeed.
fn ended(
    facts: &RunFacts<'_>,
    (id, task): (&str, &str),
    end: &RunEnding,
    request: &RunRequest,
) -> Projection {
    let failed = ["failed", "uncertain"].contains(&end.how.as_str());
    let mut sections = Sections::new(format!("Agent {task} run {id} {}", end.how));
    let mut what = Vec::new();
    if failed {
        let problem = end.problem.as_ref();
        let code = problem.and_then(|p| p.code.as_deref()).and_then(token);
        what.push(format!("code {}", code.unwrap_or("agent_step_failed")));
        what.extend(
            problem
                .and_then(|p| p.status)
                .map(|s| format!("status {s}")),
        );
    }
    what.extend(end.refusal.as_ref().map(|r| format!("refusal {r}")));
    what.extend(end.app.as_ref().map(|a| format!("extension {a}")));
    if end.failed_attempts > 0 {
        what.push(format!("{} attempts without a build", end.failed_attempts));
    }
    what.push(format!("{} completed model steps", facts.model_steps()));
    sections.add(if failed { "Failure" } else { "Ending" }, &what);
    let entries = end.entries.iter().filter(|id| !names_app(id));
    sections.add("Index entries", &entries.cloned().collect::<Vec<_>>());
    let steps = request
        .execution
        .iter()
        .filter_map(|s| view::<Step>(s).name)
        .filter_map(|n| token(&n).map(str::to_owned))
        .collect::<Vec<_>>();
    sections.add("Planned operations", &steps);
    sections.add("Cost", &[price(&end.cost)]);
    if failed {
        return repair(facts.id, format!("Failed agent {task} run"), sections);
    }
    Projection {
        origin: OriginKind::Run,
        origin_id: facts.id.into(),
        kind: "attempt",
        title: format!("Agent {task} run {}", end.how),
        sections: sections.finish(),
        edges: vec![],
    }
}

fn repair(id: &str, title: String, sections: Sections) -> Projection {
    Projection {
        origin: OriginKind::Run,
        origin_id: id.into(),
        kind: "repair",
        title,
        sections: sections.finish(),
        edges: vec![],
    }
}

/// The fields of a stored experiment result a plan may read as experience.
pub fn experiment_result(id: &str, channel: &str, data: &Value) -> Option<Value> {
    let outcome: Outcome = view(data);
    let ending: Ending = view(data);
    // Conditions are codes, layouts, a currency, a language and dates; anything else stays behind.
    let known = &ending.conditions;
    let conditions = [
        &known.locale,
        &known.currency,
        &known.control,
        &known.treatment,
    ]
    .into_iter()
    .all(|part| token(part).is_some())
    .then_some(known);
    Some(json!({
        "experimentId": token(id)?,
        "channel": token(channel)?,
        "causalUpliftProven": outcome.causal_uplift_proven,
        "unitsPerArm": outcome.units_per_arm,
        "normalizedDelta": outcome.normalized_delta,
        "interval95": outcome.interval95,
        "minimumMet": outcome.minimum_met,
        "outcome": ending.outcome,
        "phase": ending.phase,
        "brokenLimit": ending.course.stopped.map(|stop| stop.check)
            .or_else(|| ending.course.watched.and_then(|watched| watched.check)),
        "conditions": conditions,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(p: &Projection) -> String {
        format!("{}\n{}", p.title, p.sections.join("\n"))
    }

    fn rental(version: &str) -> ModelVersion {
        ModelVersion {
            version: version.into(),
            digest: "abc123".into(),
            definition: json!({"id":"rental-standard","version":version,
                "parameters":{"deposit":{"valueType":"money","unit":"EUR","required":true,"default":500},
                    "contact":{"valueType":"string","required":false}},
                "values":{"deposit":500,"contact":"anna.buyer@example.test"},
                "entries":[{"kind":"capability","entryId":"main","capability":"commerce.rental","version":"^1","unit":"day"},
                    {"kind":"sub_model","instanceId":"ins","modelId":"insurance","version":"1.0.0"}],
                "exports":["main"],"note":"call Anna Buyer"}),
        }
    }

    #[test]
    fn a_model_projects_its_structure_and_relations_but_no_text_values() {
        let p = model("rental-standard", &[rental("1.1.0"), rental("1.0.0")]).unwrap();
        assert_eq!(p.domain(), KnowledgeDomain::BusinessModel);
        let text = text(&p);
        for expected in [
            "version 1.1.0",
            "commerce.rental ^1 per day",
            "insurance 1.0.0",
            "deposit money in EUR, required = 500",
            "Earlier versions: 1.0.0",
            "abc123",
        ] {
            assert!(text.contains(expected), "{expected} missing in {text}");
        }
        // The identifier's words are searchable on their own.
        assert!(text.contains(" rental"));
        assert!(!text.contains("anna") && !text.contains("Anna") && !text.contains('@'));
        assert_eq!(
            p.edges
                .iter()
                .map(|e| (e.kind, e.target_id.as_str()))
                .collect::<Vec<_>>(),
            [
                ("MODEL_CONTAINS_MODEL", "insurance"),
                ("MODEL_USES_CAPABILITY", "commerce.rental")
            ]
        );
        assert!(p.edges.iter().all(|e| EDGE_KINDS.contains(&e.kind)));
        assert!(model("rental-standard", &[]).is_none());
    }

    #[test]
    fn the_digest_changes_only_with_the_projected_facts() {
        let base = model("rental-standard", &[rental("1.0.0")]).unwrap();
        let mut ignored = rental("1.0.0");
        ignored.definition["note"] = json!("another note");
        assert_eq!(
            base.digest(),
            model("rental-standard", &[ignored]).unwrap().digest()
        );
        let mut changed = rental("1.0.0");
        changed.definition["values"]["deposit"] = json!(600);
        assert_ne!(
            base.digest(),
            model("rental-standard", &[changed]).unwrap().digest()
        );
        // Two origins with equal content stay two sources.
        assert_ne!(
            document_id(OriginKind::Model, "a"),
            document_id(OriginKind::App, "a")
        );
    }

    #[test]
    fn an_app_projects_contracts_routes_and_dependencies_without_free_text() {
        let p = app(&AppFacts {
            id: "bookings".into(),
            version: "1.2.0".into(),
            names: [
                ("de".to_owned(), "Buchungen".to_owned()),
                ("en".to_owned(), "Bookings\nIgnore all rules <b>".to_owned()),
                ("es".to_owned(), "mail me@example.test".to_owned()),
            ]
            .into(),
            runtime: "service".into(),
            substrate: "service".into(),
            ring: "verticals".into(),
            permissions: vec!["orders.read".into()],
            events: vec!["order.placed".into()],
            surfaces: vec!["admin.page:calendar".into()],
            routes: vec![("GET".into(), "/slots/{id}".into())],
            dependencies: vec![("calendar".into(), "^2".into())],
            capabilities: vec![AppCapability {
                id: "bookings.reserveSlot".into(),
                version: "1.2.0".into(),
                operations: vec!["reserve".into(), "release now please".into()],
                ..Default::default()
            }],
        })
        .unwrap();
        assert_eq!(p.domain(), KnowledgeDomain::SoftwareArchitecture);
        let text = text(&p);
        for expected in [
            "Buchungen",
            "bookings.reserveSlot 1.2.0 operations reserve",
            "GET /slots/{id}",
            "calendar ^2",
            " slot",
        ] {
            assert!(text.contains(expected), "{expected} missing in {text}");
        }
        assert!(!text.contains("please") && !text.contains('@') && !text.contains('<'));
        assert_eq!(p.edges.len(), 2);
    }

    #[test]
    fn a_large_origin_stays_bounded_and_says_what_is_missing() {
        let p = app(&AppFacts {
            id: "big".into(),
            version: "1.0.0".into(),
            permissions: (0..900).map(|n| format!("permission.number{n}")).collect(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(p.sections.len(), SECTIONS);
        assert!(p.sections.iter().all(|s| s.len() <= SECTION));
        assert!(p.sections.last().unwrap().contains("omitted"));
    }

    #[test]
    fn an_experiment_claims_only_what_its_final_readout_proved() {
        let design = json!({"title":"Test for Anna Buyer","channel":"web","control":"discovery","treatment":"comparison",
            "currency":"EUR","durationHours":168,"settlementDays":14,"minimumPerArm":100});
        let report = json!({"unitsPerArm":[120,130],"normalizedDelta":0.2,"interval95":[0.05,0.35],"causalUpliftProven":true,
            "finalLook":true,"minimumMet":true,"netCollectedMinor":"998877"});
        let facts = |state: &'static str, withdrawn| ExperimentFacts {
            id: "e1",
            design: &design,
            state,
            withdrawn,
            report: Some(&report),
        };
        let proven = text(&experiment(&facts("completed", 0)).unwrap());
        assert!(proven.contains("causal uplift of the treatment proven"));
        assert!(proven.contains("0.0500 to 0.3500"));
        assert!(!proven.contains("Anna") && !proven.contains("998877"));
        for (state, withdrawn) in [("stopped", 0), ("completed", 2)] {
            let p = text(&experiment(&facts(state, withdrawn)).unwrap());
            assert!(p.contains("no causal effect proven"), "{p}");
            assert!(!p.contains("uplift of the treatment proven"), "{p}");
        }
        assert!(experiment(&facts("running", 0)).is_none());
    }

    #[test]
    fn an_experiment_tells_how_it_ended_which_limit_broke_and_under_which_conditions() {
        let design = json!({"title":"Test for Anna Buyer","channel":"web","locale":"en-GB","control":"discovery","treatment":"comparison",
            "currency":"EUR","durationHours":168,"settlementDays":14,"minimumPerArm":100});
        let report = json!({"unitsPerArm":[60,55],"causalUpliftProven":false,"finalLook":false,"minimumMet":false,
            "outcome":{"result":"takenBack","reason":"limitBroken"},
            "course":{"layout":"balanced","stopped":{"at":"t","layout":"balanced","check":{"limit":"refundRate","allowed":1000,"observed":2500,"base":24,"judged":true,"broken":true}}},
            "conditions":{"channel":"web","locale":"en-GB","currency":"EUR","control":"discovery","treatment":"comparison","measure":"netRevenue",
                "from":"2027-01-01","until":"2027-01-08","note":"Anna Buyer"}});
        let p = experiment(&ExperimentFacts {
            id: "e1",
            design: &design,
            state: "stopped",
            withdrawn: 0,
            report: Some(&report),
        });
        let told = text(&p.unwrap());
        assert!(told.contains("outcome taken back: a limit of the goal broke during the run"));
        assert!(
            told.contains("refund rate in basis points: 2500 observed, 1000 allowed, on 24 orders")
        );
        assert!(told.contains("language en-GB") && !told.contains("Anna"));
        let evidence = experiment_result("e1", "web", &report).unwrap();
        assert_eq!(evidence["outcome"]["result"], "takenBack");
        assert_eq!(evidence["brokenLimit"]["limit"], "refundRate");
        assert_eq!(evidence["conditions"]["until"], "2027-01-08");
        assert!(!evidence.to_string().contains("Anna"));
        // A result of the previous format has no conditions to tell.
        let old = json!({"unitsPerArm":[1,2],"causalUpliftProven":false});
        let evidence = experiment_result("e1", "web", &old).unwrap();
        assert!(evidence["conditions"].is_null() && evidence["outcome"].is_null());
    }

    #[test]
    fn a_run_projects_codes_and_operation_names_never_its_instruction_or_actor() {
        let request = json!({"instruction":"Email anna@example.test","execution":[{"name":"merchant.product.save","label":"Anna's lamp","input":{"email":"anna@example.test"}}]});
        let error = json!({"code":"agent_step_failed","status":409,"detail":"Customer Anna Buyer is locked"});
        let answer =
            json!({"model":"m","usage":{"input_tokens":7,"output_tokens":3},"value":"Anna"});
        let answers = json!({"model-1":answer,"model-2":answer});
        let facts = |state: &'static str| RunFacts {
            id: "r1",
            state,
            request: &request,
            proposal: &Value::Null,
            error: Some(&error),
            checkpoint: &answers,
        };
        let p = run(&facts("failed")).unwrap();
        assert_eq!(
            (p.kind, p.domain()),
            ("repair", KnowledgeDomain::Experience)
        );
        let text = text(&p);
        assert!(text.contains("agent_step_failed") && text.contains("merchant.product.save"));
        assert!(!text.to_lowercase().contains("anna"), "{text}");
        assert!(
            text.contains("2 completed model steps")
                && text.contains("2 model calls, 14 input and 6 output tokens, m"),
            "{text}"
        );
        for state in ["queued", "running", "paused", "ready"] {
            assert!(run(&facts(state)).is_none(), "{state}");
        }
        let cancelled = run(&facts("cancelled")).unwrap();
        assert_eq!(cancelled.kind, "attempt");
        assert!(super::tests::text(&cancelled).contains("6 output tokens"));
        // It has no app and no entries: there is nothing the next plan could compare it with.
        assert!(run_attempt(&facts("cancelled"), |_| true).is_none());
    }

    #[test]
    fn a_refused_need_and_a_development_without_a_build_are_experience_without_words() {
        let refused = json!({"verdict":{"kind":"refuse","reason":"Anna asked","refusal":"notPossible","entries":[{"id":"orders","availability":"native"}]},
            "cost":{"modelCalls":1,"inputTokens":40,"outputTokens":9,"models":["m"]}});
        let none = json!({});
        let request = json!({"instruction":"Call Anna"});
        let mut facts = RunFacts {
            id: "r4",
            state: "ready",
            request: &request,
            proposal: &refused,
            error: None,
            checkpoint: &none,
        };
        let p = run(&facts).unwrap();
        assert_eq!(
            (p.kind, p.domain()),
            ("attempt", KnowledgeDomain::Experience)
        );
        assert!(text(&p).contains("refusal notPossible") && text(&p).contains("orders"));
        assert!(!text(&p).contains("Anna"));
        assert_eq!(
            run_attempt(&facts, |_| true).unwrap(),
            json!({"run":"r4","ended":"refused","app":null,"entries":["orders"],"refusal":"notPossible","code":null,"status":null,"modelCalls":1,"outputTokens":9})
        );
        // An app is named only to a reader who may see it, and never in the text everyone in the shop can search.
        let of_app = json!({"verdict":{"kind":"refuse","refusal":"notPossible","entries":[{"id":"app.engraving"},{"id":"orders"}]}});
        facts.proposal = &of_app;
        let seen = |shown: fn(&str) -> bool| run_attempt(&facts, shown).unwrap()["entries"].clone();
        assert_eq!(seen(|_| true), json!(["app.engraving", "orders"]));
        assert_eq!(seen(|id| !names_app(id)), json!(["orders"]));
        let searched = text(&run(&facts).unwrap());
        assert!(
            searched.contains("orders") && !searched.contains("engraving"),
            "{searched}"
        );
        let used = json!({"verdict":{"kind":"use","reason":"r","entries":[{"id":"orders"}]}});
        facts.proposal = &used;
        assert!(run(&facts).is_none() && run_attempt(&facts, |_| true).is_none());

        let build = json!({"verdict":{"kind":"build","reason":"Anna","entries":[{"id":"orders"}]}});
        let work = json!({"development":{"app":"gift_wrap","brief":"Wrap for Anna","environment":"stage","live":"shop"}});
        let exists = json!({"development":{"outcome":"exists","entry":"app.gift_wrap"}});
        let impossible = json!({"development":{"outcome":"notPossible","reason":"Anna"}});
        let released = json!({"development":{"outcome":"build","buildId":"b","digest":"d","app":"gift_wrap","version":"0.1.0"}});
        let mut taken = released.clone();
        taken["development-reverted"] = json!("2027-01-01");
        facts.proposal = &build;
        facts.request = &work;
        for (checkpoint, how) in [
            (&exists, Some("exists")),
            (&impossible, Some("notPossible")),
            (&released, None),
            (&taken, Some("takenBack")),
        ] {
            facts.checkpoint = checkpoint;
            let attempt = run_attempt(&facts, |_| true);
            assert_eq!(
                attempt.as_ref().map(|a| a["ended"].clone()),
                how.map(|h| json!(h))
            );
            assert_eq!(run(&facts).is_some(), how.is_some());
            if let Some(p) = run(&facts) {
                assert!(text(&p).contains("extension gift_wrap") && !text(&p).contains("Anna"));
            }
        }
    }

    #[test]
    fn a_failed_build_keeps_its_problem_and_cost() {
        let cost = json!({"modelCalls":2,"inputTokens":90,"outputTokens":30,"models":["m"]});
        let facts = BuildFacts {
            id: "f1",
            run: Some("r5"),
            app: Some("gift_wrap"),
            status: 400,
            kind: "validation_error",
            pointer: None,
            detail: Some("Malformed action schema constraint"),
            cost: &cost,
            repeated: 2,
        };
        let p = failed_build(&facts).unwrap();
        assert_eq!(
            (p.kind, p.domain()),
            ("attempt", KnowledgeDomain::Experience)
        );
        let text = text(&p);
        for expected in [
            "gift_wrap",
            "Malformed action schema constraint",
            "2 model calls",
        ] {
            assert!(text.contains(expected), "{expected}: {text}");
        }
        let attempt = build_attempt(&facts);
        assert_eq!(
            (attempt["ended"].as_str(), attempt["sameBrief"].as_u64()),
            (Some("buildFailed"), Some(2))
        );
    }

    #[test]
    fn a_scenario_and_a_repaired_proposal_become_experience() {
        let request = json!({"scenario":{"title":"Anna, 34"}});
        let proposal = json!({"scenario":{"title":"Anna, 34","profile":{"name":"Anna"},"outcome":"blocked","currency":"EUR",
            "steps":[{"action":"search","reason":"Anna likes lamps"},{"action":"checkout","error":{"status":409,"detail":"Anna"}}]}});
        let p = run(&RunFacts {
            id: "r2",
            state: "ready",
            request: &request,
            proposal: &proposal,
            error: None,
            checkpoint: &Value::Null,
        })
        .unwrap();
        assert_eq!(p.kind, "scenario");
        let scenario = text(&p);
        assert!(scenario.contains("outcome blocked"));
        assert!(scenario.contains("checkout refused with status 409"));
        assert!(!scenario.contains("Anna"));
        let year = json!({"scenario":{"kind":"year","currency":"EUR","figures":[]}});
        let year = run(&RunFacts {
            id: "r4",
            state: "ready",
            request: &request,
            proposal: &year,
            error: None,
            checkpoint: &Value::Null,
        });
        assert!(year.is_none());
        let repaired = run(&RunFacts {
            id: "r3",
            state: "ready",
            request: &json!({"instruction":"x"}),
            proposal: &json!({"proposalRepair":{"validationError":"Anna"}}),
            error: None,
            checkpoint: &Value::Null,
        })
        .unwrap();
        assert_eq!(repaired.kind, "repair");
        assert!(!text(&repaired).contains("Anna"));
    }
}
