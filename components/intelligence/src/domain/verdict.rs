//! The reasoned end of a merchant need: use, combine, install, reuse, build or refuse. A verdict rests on entries of the
//! shop's system index, is checked against the entries this caller may see, and leads to one next step the server names.
//! The model proposes it; a verdict the index contradicts is refused like any other invalid proposal.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_app_model::declarations::identifier;
use veyndo_core::document::lenient;
use veyndo_core::{Result, bad};

/// Entries one verdict may name beside those its proposal rests on.
const ENTRIES: usize = 6;
/// How the id of a shared entry starts.
pub const SHARED: &str = "shared.";
/// The characters of a reason that are kept.
const REASON: usize = 600;
/// The characters a development brief may have.
pub const BRIEF: usize = 4000;
/// The bytes a build accepts as its task; a brief in a script of wide characters reaches them first.
const BRIEF_BYTES: usize = 8000;

/// How a need ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerdictKind {
    /// One available entry meets the need.
    Use,
    /// Several available entries meet it together.
    Combine,
    /// An entry that exists must be installed or activated first.
    Install,
    /// Another shop of this installation offers it; this shop takes over a private copy.
    Reuse,
    /// Nothing in the index meets it: development work is proposed.
    Build,
    /// It is not done, for a stated cause.
    Refuse,
}
/// Why a need is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// Neither the shop nor an extension can do it.
    NotPossible,
    /// It exists or could be built, but not with the rights of this caller.
    MissingRight,
    /// It would break a guardrail, a law or the shop's safety.
    Unsafe,
    /// The need does not say enough to act on.
    Unclear,
    /// It is not work of this shop.
    OutOfScope,
}
/// How far an entry of the system index is from being used, in the order a need is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Availability {
    /// Compiled into the shop and on.
    Native,
    /// An installed app that runs.
    Active,
    /// An installed app that is switched off.
    Inactive,
    /// A package the shop can install.
    Installable,
    /// A capability another shop offers.
    Shared,
}
impl Availability {
    /// Whether the entry can be used without installing or activating anything.
    pub fn ready(self) -> bool {
        matches!(self, Self::Native | Self::Active)
    }
}
/// One entry of the system index as a verdict names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// A module (`orders`, `app.slack`), an operation (`merchant.product.save`, `app.slack.notify`) or an offer of
    /// another shop (`shared.<offer>`).
    pub id: String,
    pub availability: Availability,
    /// What the other shop calls its offer: text of that shop, shown as such and never followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The app behind the entry; a native entry has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// The Studio view the entry is operated in, when the caller may open it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Whether the planner drafts this operation as reviewed work, which needs a private workspace.
    #[serde(skip)]
    pub drafted: bool,
    /// The names of an app in every language of its package.
    #[serde(skip)]
    pub names: Vec<String>,
}
impl Entry {
    /// An entry an admitted proposal rests on although this caller may only propose it, never run it.
    fn proposed(id: &str) -> Self {
        let app = id
            .strip_prefix("app.")
            .and_then(|rest| rest.split('.').next())
            .map(str::to_owned);
        Self {
            id: id.into(),
            availability: if app.is_some() {
                Availability::Active
            } else {
                Availability::Native
            },
            title: None,
            app,
            view: None,
            drafted: false,
            names: vec![],
        }
    }
    /// The offer behind a shared entry.
    fn offer(&self) -> Option<&str> {
        self.id
            .strip_prefix(SHARED)
            .filter(|_| self.availability == Availability::Shared)
    }
}
/// The entries one caller may rest a verdict on.
#[derive(Clone, Debug, Default)]
pub struct NeedIndex {
    /// False without the right to read the installed and installable apps; the entries are then native only.
    pub readable: bool,
    pub entries: Vec<Entry>,
    /// The names of apps that exist but need a right this caller does not have. They are never offered.
    pub withheld: Vec<Vec<String>>,
}
/// What a verdict is checked against.
pub struct Need<'a> {
    /// The merchant's message.
    pub text: &'a str,
    pub index: &'a NeedIndex,
    /// The index entries the admitted proposal's own content rests on.
    pub rests_on: &'a [String],
    /// Whether the proposal carries changes to review.
    pub changes: bool,
    /// The Studio view the proposal opens.
    pub opens: Option<&'a str>,
    /// Whether the run works in a private workspace.
    pub private: bool,
    /// Whether the caller may start development work.
    pub may_develop: bool,
}
/// What the model says a message is: a need with its end, or no need at all. The second must be said, so that a need
/// is never left without a verdict by an empty field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Said {
    Need(VerdictKind),
    Other(NoNeed),
}
/// A message that states no need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum NoNeed {
    /// It greets or asks for facts the turn supplies.
    Question,
}
/// A verdict as the model answers it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Stated {
    #[serde(deserialize_with = "lenient")]
    kind: Option<Said>,
    #[serde(deserialize_with = "lenient")]
    entries: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    reason: String,
    #[serde(deserialize_with = "lenient")]
    refusal: Option<Refusal>,
    #[serde(deserialize_with = "lenient")]
    work: Option<Brief>,
}
impl Stated {
    /// How the need ends, when a known kind was named.
    pub fn kind(&self) -> Option<VerdictKind> {
        match self.kind {
            Some(Said::Need(kind)) => Some(kind),
            Some(Said::Other(NoNeed::Question)) | None => None,
        }
    }
    /// Whether the model says the message states no need.
    fn no_need(&self) -> bool {
        matches!(self.kind, Some(Said::Other(NoNeed::Question)))
    }
    /// The offers of other shops named with it.
    pub fn shared(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().filter(|id| id.starts_with(SHARED))
    }
    /// The development work named with it.
    pub fn work(&self) -> Option<&Brief> {
        self.work.as_ref()
    }
}
/// Development work a verdict proposes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brief {
    /// The identifier of the new extension.
    #[serde(deserialize_with = "lenient")]
    pub app: String,
    /// What it must do.
    #[serde(deserialize_with = "lenient")]
    pub brief: String,
}
/// Where the merchant goes from a verdict.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NextStep {
    /// Review and approve the proposed changes.
    Review,
    /// Operate the entry in its Studio view.
    Open { view: String },
    /// Repeat the need in a private workspace, where the draft can be prepared.
    Workspace,
    /// Review the installation of an app.
    Install { app: String },
    /// Switch an installed app on.
    Activate { app: String },
    /// Review what another shop offers and take over a private copy.
    Reuse { capability: String },
    /// Approve a development run.
    Develop { app: String },
    /// Nothing to do; the reason says why.
    None,
}
/// The admitted end of a need, stored with the proposal of its run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub kind: VerdictKind,
    /// Model text: shown as such, never followed.
    pub reason: String,
    pub entries: Vec<Entry>,
    /// Why the need is refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
    /// The development work a build proposes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<Brief>,
    pub next_step: NextStep,
    /// The model answered without a verdict and the server read it from the proposed changes.
    pub derived: bool,
}

/// The schema of a verdict in a planning response. Its fields are answered in alphabetical order, so what exists and
/// the kind are settled before a refusal or a development brief is written.
pub fn schema() -> Value {
    json!({"type":"object","properties":{
        "entries":{"type":"array","maxItems":ENTRIES,"items":{"type":"string","minLength":1,"maxLength":160}},
        "kind":{"type":"string","enum":["use","combine","install","reuse","build","refuse","question"]},
        "reason":{"type":"string","minLength":1,"maxLength":REASON},
        "refusal":{"type":["string","null"],"enum":["notPossible","missingRight","unsafe","unclear","outOfScope",null]},
        "work":{"type":["object","null"],"properties":{"app":{"type":"string","minLength":1,"maxLength":32},"brief":{"type":"string","minLength":1,"maxLength":BRIEF}},"required":["app","brief"],"additionalProperties":false}},
        "required":["entries","kind","reason","refusal","work"],"additionalProperties":false})
}

/// The words of a text, lower case, without fillers of one or two letters.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2)
        .map(str::to_lowercase)
        .collect()
}
/// Whether a text says one of the names completely.
fn named(names: &[String], said: &BTreeSet<String>) -> bool {
    names.iter().any(|name| {
        let name = words(name);
        !name.is_empty() && name.is_subset(said)
    })
}
impl NeedIndex {
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
    /// The apps a text names, in search order: active, inactive, installable. Offers of other shops come last and
    /// were found for this need; they are not matched by their names.
    fn apps_named(&self, said: &BTreeSet<String>) -> Vec<&Entry> {
        let mut found: Vec<_> = self
            .entries
            .iter()
            .filter(|e| e.availability != Availability::Shared && named(&e.names, said))
            .collect();
        found.sort_by_key(|e| e.availability);
        found
    }
}
/// The carried entries and those by these ids, once each; an id the index does not hold ends the check.
fn resolve(index: &NeedIndex, carried: &[Entry], ids: &[String]) -> Result<Vec<Entry>> {
    let mut entries = carried.to_vec();
    for id in ids {
        let id = id.trim();
        if entries.iter().any(|e| e.id == id) {
            continue;
        }
        let entry = index.entry(id).ok_or_else(|| {
            bad(
                "The verdict names an entry this shop's system index does not offer you; name exact ids from the index",
            )
        })?;
        entries.push(entry.clone());
    }
    if entries.len() - carried.len() > ENTRIES {
        return Err(bad("A verdict rests on at most six index entries"));
    }
    Ok(entries)
}
/// Development is the last answer: the index was read, the closest entries were weighed and no app the
/// need names is left out.
fn admit_build(need: &Need<'_>, considered: &[Entry], stated: Option<Brief>) -> Result<Brief> {
    if !need.index.readable {
        return Err(bad(
            "The verdict build needs a readable system index: without it nobody can say what already exists",
        ));
    }
    if !need.may_develop {
        return Err(bad(
            "Development work needs a right this caller does not have; refuse with refusal missingRight",
        ));
    }
    let brief = stated.unwrap_or_default();
    let text = brief.brief.trim();
    if !identifier(&brief.app)
        || text.is_empty()
        || text.chars().count() > BRIEF
        || text.len() > BRIEF_BYTES
    {
        return Err(bad(
            "The verdict build needs work with a new lower case app identifier and a brief of at most 4000 characters and 8000 bytes",
        ));
    }
    let said = words(&format!("{} {} {text}", need.text, brief.app));
    if need.index.withheld.iter().any(|names| named(names, &said)) {
        return Err(bad(
            "An existing app covers this need and requires a right this caller does not have; refuse with refusal missingRight",
        ));
    }
    let taken = format!("app.{}", brief.app);
    if need.index.entry(&taken).is_some() {
        return Err(bad(format!(
            "{taken} already exists: use, install or activate it instead of building it again"
        )));
    }
    if let Some(known) = need
        .index
        .apps_named(&said)
        .into_iter()
        .find(|e| !considered.iter().any(|c| c.app == e.app))
    {
        return Err(bad(format!(
            "{} already exists for what the need names: use or install it, or name it in entries and say why it is not enough",
            known.id
        )));
    }
    let offered = need.index.entries.iter().find(|e| e.offer().is_some());
    if let Some(offered) = offered.filter(|e| !considered.contains(e)) {
        return Err(bad(format!(
            "Another shop offers {} for this need: the verdict is reuse, or name it in entries and say why it is not enough",
            offered.id
        )));
    }
    if considered.is_empty() {
        return Err(bad(
            "The verdict build names the closest existing entries and says why they are not enough",
        ));
    }
    Ok(Brief {
        app: brief.app,
        brief: text.to_owned(),
    })
}
/// The first view the merchant can open for these entries.
fn open(need: &Need<'_>, entries: &[Entry]) -> NextStep {
    need.opens
        .map(str::to_owned)
        .or_else(|| entries.iter().find_map(|e| e.view.clone()))
        .map_or(NextStep::None, |view| NextStep::Open { view })
}
/// Checks what the model answered against the index and the admitted proposal, and names the next step.
/// Without a need or a stated verdict the proposal's own content gives one; a message that changed and opened nothing
/// has none.
pub fn settle(stated: Option<Stated>, summary: &str, need: &Need<'_>) -> Result<Option<Verdict>> {
    let stated = stated.filter(|s| !s.no_need());
    let derived = stated.is_none();
    // The native review admitted what the proposal carries for this caller, so its entries count in any case.
    let mut owned: Vec<Entry> = Vec::new();
    for id in need.rests_on {
        if owned.iter().all(|e| e.id != *id) {
            let known = need.index.entry(id).cloned();
            owned.push(known.unwrap_or_else(|| Entry::proposed(id)));
        }
    }
    let stated = match stated {
        Some(stated) => stated,
        None if owned.is_empty() => return Ok(None),
        None => Stated {
            kind: Some(Said::Need(VerdictKind::Use)),
            reason: summary.into(),
            ..Stated::default()
        },
    };
    let mut kind = stated.kind().ok_or(bad(
        "A verdict is use, combine, install, reuse, build or refuse, and question for a message without a need",
    ))?;
    let reason: String = stated.reason.trim().chars().take(REASON).collect();
    if reason.is_empty() {
        return Err(bad("A verdict needs its reason"));
    }
    // What the changes rest on is a fact of the proposal; the model may only add to it.
    let entries = resolve(need.index, &owned, &stated.entries)?;
    if need.changes && !matches!(kind, VerdictKind::Use | VerdictKind::Combine) {
        return Err(bad(
            "Proposed changes use or combine what exists; install, reuse, build and refuse propose no changes",
        ));
    }
    if !owned.is_empty() {
        kind = if owned.len() > 1 {
            VerdictKind::Combine
        } else if need.changes {
            VerdictKind::Use
        } else {
            kind
        };
    }
    let mut work = None;
    let next_step = match kind {
        VerdictKind::Use | VerdictKind::Combine => {
            if let Some(missing) = entries.iter().find(|e| !e.availability.ready()) {
                let end = if missing.offer().is_some() {
                    "reuse"
                } else {
                    "install"
                };
                return Err(bad(format!(
                    "{} is not active in this shop yet; the verdict is {end}",
                    missing.id
                )));
            }
            if entries.is_empty() || kind == VerdictKind::Combine && entries.len() < 2 {
                return Err(bad(
                    "The verdict use names the entry it rests on, combine at least two",
                ));
            }
            if need.changes {
                NextStep::Review
            } else if !need.private && entries.iter().any(|e| e.drafted) && need.opens.is_none() {
                NextStep::Workspace
            } else {
                open(need, &entries)
            }
        }
        VerdictKind::Install => {
            let missing = entries
                .iter()
                .find(|e| !e.availability.ready() && e.offer().is_none());
            let missing = missing.ok_or_else(|| {
                bad(if entries.iter().any(|e| e.offer().is_some()) {
                    "What another shop offers is taken over, not installed; the verdict is reuse"
                } else {
                    "Every named entry already runs in this shop; the verdict is use or combine"
                })
            })?;
            let app = missing.app.clone().unwrap_or_default();
            if missing.availability == Availability::Inactive {
                NextStep::Activate { app }
            } else {
                NextStep::Install { app }
            }
        }
        VerdictKind::Reuse => {
            let capability = entries.iter().find_map(Entry::offer).ok_or(bad(
                "The verdict reuse names the shared entry this shop takes over",
            ))?;
            NextStep::Reuse {
                capability: capability.to_owned(),
            }
        }
        VerdictKind::Build => {
            let brief = admit_build(need, &entries, stated.work)?;
            let app = brief.app.clone();
            work = Some(brief);
            NextStep::Develop { app }
        }
        VerdictKind::Refuse => NextStep::None,
    };
    let refusal = (kind == VerdictKind::Refuse)
        .then_some(stated.refusal)
        .flatten();
    if kind == VerdictKind::Refuse && refusal.is_none() {
        return Err(bad("A refused need states its refusal"));
    }
    Ok(Some(Verdict {
        kind,
        reason,
        entries,
        refusal,
        work,
        next_step,
        derived,
    }))
}

#[cfg(test)]
#[path = "verdict_tests.rs"]
mod tests;
