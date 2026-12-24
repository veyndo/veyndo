//! What leaves a shop when it offers a document to the other shops of this installation or packs its business for another
//! one. Only fields on the written list leave; every value among them is looked at, and whatever could name a person, a
//! credential or a record of the shop waits for a decision of the owner or becomes a named input. A place that is open
//! stops the publication.
use crate::localized::valid_locale_key;
use crate::value_traces::{self, Trace};
use list::{Class, LISTS, Lists, Node, Place};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
mod list;

/// A document of a shop names an input like this, and each shop keeps a value of its own for it.
const INPUT: &str = "input:";
/// Records every shop has under these ids, so they name no particular shop.
const EVERY_SHOP: [(&str, &str); 4] = [
    ("salesChannel", "default"),
    ("salesChannel", "*"),
    ("customerGroup", "consumer"),
    ("customerGroup", "business"),
];
/// A label above this length is a text.
const LABEL: usize = 160;
/// Characters of a value a finding shows.
const EXCERPT: usize = 120;

/// What a named input for a web address or an asset is called.
pub const ADDRESS: &str = "address";

/// The kinds of documents that can leave a shop, and the card it writes for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    App,
    Flow,
    Model,
    Offer,
    Pool,
    PriceRule,
    Rule,
    Promotion,
    Product,
    Page,
    Surface,
    Card,
}
impl Kind {
    pub const ALL: [Self; 12] = [
        Self::App,
        Self::Flow,
        Self::Model,
        Self::Offer,
        Self::Pool,
        Self::PriceRule,
        Self::Rule,
        Self::Promotion,
        Self::Product,
        Self::Page,
        Self::Surface,
        Self::Card,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Flow => "flow",
            Self::Model => "model",
            Self::Offer => "offer",
            Self::Pool => "pool",
            Self::PriceRule => "priceRule",
            Self::Rule => "rule",
            Self::Promotion => "promotion",
            Self::Product => "product",
            Self::Page => "page",
            Self::Surface => "surface",
            Self::Card => "card",
        }
    }
    /// Whether a value can become a named input inside the document. An app keeps what belongs to a shop in its
    /// declared settings and secrets, and its reviews hold for the unchanged definition only. A page is built from
    /// its sources as they are.
    fn has_inputs(self) -> bool {
        !matches!(self, Self::App | Self::Card | Self::Surface)
    }
}

/// Why a place is held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The written list does not name this field.
    UnknownField,
    /// The text has the shape of a credential.
    Secret,
    /// The value belongs to this shop only.
    ShopValue,
    FreeText,
    Terms,
    WebAddress,
    MailAddress,
    PhoneNumber,
    AccountNumber,
    /// A long value nobody typed.
    RandomValue,
    /// The name of a customer, a company or a member of the team.
    Person,
    /// The number or id of a record of the shop.
    OwnRecord,
    /// The shop itself: its id or one of its addresses.
    ShopName,
    /// A compiled program without its text.
    Unreadable,
}
impl Reason {
    /// Whether the owner may let the value leave as it is.
    pub fn releasable(self) -> bool {
        !matches!(self, Self::UnknownField | Self::Secret | Self::ShopValue)
    }
}
impl From<Trace> for Reason {
    fn from(trace: Trace) -> Self {
        match trace {
            Trace::Secret => Self::Secret,
            Trace::Mail => Self::MailAddress,
            Trace::Phone => Self::PhoneNumber,
            Trace::Account => Self::AccountNumber,
            Trace::Web => Self::WebAddress,
            Trace::Random => Self::RandomValue,
        }
    }
}

/// What the owner decided about one place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "as",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Choice {
    Release,
    /// The value stays here; whoever takes the document over states their own under this name.
    Input {
        name: String,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decision {
    pub pointer: String,
    pub reason: Reason,
    pub choice: Choice,
}

/// One place that needs the owner.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub pointer: String,
    pub reason: Reason,
    /// The start of the value, for the owner only. A credential is never repeated.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub excerpt: String,
    /// Whether the value may leave as it is.
    pub releasable: bool,
    /// The kind of input the value can become.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
}

/// One field that leaves, with the value the others will read.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaving {
    pub pointer: String,
    pub class: &'static str,
    #[serde(serialize_with = "without_credentials")]
    pub value: Value,
}
/// A value for the eyes of its owner: a text with a credential in it is left out, wherever it stands.
fn without_credentials<S: Serializer>(value: &Value, to: S) -> Result<S::Ok, S::Error> {
    fn shown(value: &Value) -> Value {
        match value {
            Value::String(text) if credential(text) => Value::Null,
            Value::Array(items) => items.iter().map(shown).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, item)| (key.clone(), shown(item)))
                .collect(),
            _ => value.clone(),
        }
    }
    shown(value).serialize(to)
}
fn credential(text: &str) -> bool {
    value_traces::secrets(text).next().is_some()
}

/// What the shop itself knows about its people, records and names. The host fills it for the words of the document.
#[derive(Clone, Debug, Default)]
pub struct Own {
    /// Names of customers, companies and members, in the form `words` gives them.
    pub names: HashSet<String>,
    /// Ids and numbers of records by what they are.
    pub records: HashMap<String, String>,
    /// The values this shop has for the inputs a document names already.
    pub inputs: HashMap<String, String>,
    /// The id, the name and the host names of the shop, in lower case.
    pub shop: Vec<String>,
    /// Ids and numbers of records that leave together with the document, by kind. They name nothing else.
    pub carried: HashMap<String, HashSet<String>>,
    /// The name of the input a value becomes without a decision, by kind and value.
    pub assigned: HashMap<(String, String), String>,
}
impl Own {
    fn carries(&self, kind: &str, id: &str) -> bool {
        self.carried.get(kind).is_some_and(|ids| ids.contains(id))
    }
}

/// The document as it would leave, everything in it, and everything that holds it back.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    #[serde(skip)]
    pub document: Value,
    pub leaving: Vec<Leaving>,
    /// Fields that never leave by their class.
    pub stays: Vec<String>,
    pub findings: Vec<Finding>,
    /// The inputs whoever takes the document over fills in, with their kind.
    pub inputs: BTreeMap<String, String>,
    /// Values that can become an input and have neither a name nor a decision, by kind and value.
    #[serde(skip)]
    pub unnamed: BTreeSet<(String, String)>,
    /// What the document said in the place of each input: a value of this shop, or the input it named already.
    #[serde(skip)]
    pub meaning: BTreeMap<String, String>,
}
impl Release {
    /// The places without a decision that lets the document leave.
    pub fn open(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|finding| finding.choice.is_none())
    }
    /// The languages every translated text of the document has; `None` when it holds no translated text.
    pub fn languages(&self) -> Option<Vec<String>> {
        let texts: Vec<&Map<String, Value>> = self
            .leaving
            .iter()
            .filter(|field| ["label", "text"].contains(&field.class))
            .filter_map(|field| field.value.as_object())
            .filter(|texts| !texts.is_empty())
            .collect();
        let mut known: Vec<String> = texts.iter().flat_map(|t| t.keys().cloned()).collect();
        known.sort();
        known.dedup();
        known.retain(|locale| {
            texts.iter().all(|texts| {
                let of = |key: &str| texts.get(key).and_then(Value::as_str);
                of(locale)
                    .or_else(|| of(base(locale)))
                    .is_some_and(|text| !text.trim().is_empty())
            })
        });
        (!texts.is_empty()).then_some(known)
    }
    /// The words other shops can search for: names and released texts, never programs or sample values.
    pub fn sentences(&self) -> Vec<String> {
        let mut found = vec![];
        for field in &self.leaving {
            if ["label", "text"].contains(&field.class) {
                strings(&field.value, &mut |text| {
                    found.push(text.trim().to_owned());
                });
            }
        }
        found.retain(|text| !text.is_empty());
        found.sort();
        found.dedup();
        found
    }
}

fn base(locale: &str) -> &str {
    locale.split('-').next().unwrap_or(locale)
}
/// Whether a shop with this main language reads every text of a document that has these languages.
pub fn serves(languages: Option<&[String]>, main: &str) -> bool {
    languages.is_none_or(|known| known.iter().any(|l| l == main || l == base(main)))
}

fn strings<'a>(value: &'a Value, visit: &mut impl FnMut(&'a str)) {
    match value {
        Value::String(text) => visit(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, visit)),
        Value::Object(fields) => fields.values().for_each(|item| strings(item, visit)),
        _ => {}
    }
}

/// Every text of a value and every name of its fields: both leave, and both can name somebody.
fn names_and_strings<'a>(value: &'a Value, visit: &mut impl FnMut(&'a str)) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| names_and_strings(item, visit)),
        Value::Object(fields) => {
            for (name, item) in fields {
                visit(name);
                names_and_strings(item, visit);
            }
        }
        _ => strings(value, visit),
    }
}

/// The words of a text in lower case; an underscore separates words like a space does.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '\'' | '’'))
        .map(|word| word.trim_matches(['-', '\'', '’']).to_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}
/// Runs of up to five words, as names of people and companies are written.
fn runs(text: &str) -> Vec<String> {
    const LONGEST: usize = 5;
    let words = words(text);
    (0..words.len())
        .flat_map(|from| (1..=LONGEST).map(move |length| (from, from + length)))
        .filter_map(|(from, to)| words.get(from..to))
        .map(|run| run.join(" "))
        .filter(|run| run.chars().count() >= 4)
        .collect()
}
/// A name in the forms the runs of a text can have: as it is, and with the last word first as lists of people have it.
pub fn name_keys(name: &str) -> [String; 2] {
    let mut words = words(name);
    let written = words.join(" ");
    if let Some(last) = words.pop() {
        words.insert(0, last);
    }
    [written, words.join(" ")]
}
/// The parts of a text that can be an id or a number of a record: a whole short value, or a token no word looks like.
fn identifiers(text: &str) -> Vec<String> {
    let whole = text.trim();
    let mut found: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.'))
        .map(|token| token.trim_matches(['.', '-', '_']))
        .filter(|token| (4..=100).contains(&token.len()))
        .filter(|token| token.contains(|c: char| c.is_ascii_digit() || matches!(c, '-' | '_')))
        .map(str::to_owned)
        .collect();
    if (3..=100).contains(&whole.len()) && !whole.contains(char::is_whitespace) {
        found.push(whole.to_owned());
    }
    found
}

/// Whether a text names something as a word of its own.
fn mentions(text: &str, name: &str) -> bool {
    let text = text.to_lowercase();
    let apart = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(name).any(|(at, found)| {
        apart(text[..at].chars().next_back()) && apart(text[at + found.len()..].chars().next())
    })
}

/// Everything in a document the host has to look up in its own records before it can be judged.
#[derive(Clone, Debug, Default)]
pub struct Lookup {
    pub names: BTreeSet<String>,
    pub records: BTreeSet<String>,
}
impl Lookup {
    pub fn of(documents: &[&Value]) -> Self {
        let mut lookup = Self::default();
        for document in documents {
            names_and_strings(document, &mut |text| {
                // A compiled component is no text; its program is looked at instead.
                if !compiled(text) {
                    lookup.names.extend(runs(text));
                    lookup.records.extend(identifiers(text));
                }
            });
        }
        lookup
    }
}

/// A text in the characters the name of an input has.
fn slug(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => '_',
        })
        .collect()
}
/// Whether the name of an input tells the value it has in this shop. A name made from an id does: `group_gold` for the
/// group `gold`, also when a long id was cut.
pub fn tells(name: &str, value: &str) -> bool {
    const CUT: usize = 12;
    let (name, value) = (slug(name), slug(value));
    let rest = name.split_once('_').map_or("", |(_, rest)| rest);
    !value.is_empty() && (name.contains(&value) || rest.len() >= CUT && value.starts_with(rest))
}
/// The input a text stands for: its kind and its name.
pub fn input(text: &str) -> Option<(&str, &str)> {
    text.strip_prefix(INPUT)?
        .split_once(':')
        .filter(|(kind, name)| {
            let word = |text: &str| {
                !text.is_empty()
                    && text.len() <= 32
                    && text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            };
            word(kind) && word(name)
        })
}
/// Whether a source is a compiled binary rather than a text somebody can read.
fn compiled(text: &str) -> bool {
    text.starts_with("AGFzb")
}
/// A name, a number or a known word: nothing a person wrote as a sentence.
fn plain(text: &str) -> bool {
    text.len() <= 40
        && text.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.' | b'-')
        })
        || input(text).is_some()
        || text.strip_prefix("{{").is_some_and(|rest| {
            rest.strip_suffix("}}")
                .is_some_and(|path| plain(path.trim()))
        })
}

struct Walk<'a> {
    kind: Kind,
    own: &'a Own,
    decisions: HashMap<(&'a str, Reason), &'a Choice>,
    /// `meaning` in it says what each input stands for. One name never covers two values.
    out: Release,
}
impl Walk<'_> {
    /// An input the document names already, under a name that says nothing about this shop. Any other name has to be
    /// chosen anew.
    fn named(&mut self, pointer: &str, text: &str, kind: &str, name: &str) -> Option<String> {
        let own = self.own.inputs.get(name);
        let telling = own.is_some_and(|value| {
            !EVERY_SHOP.contains(&(kind, value.as_str())) && tells(name, value)
        }) || runs(name).iter().any(|run| self.own.names.contains(run))
            || self
                .own
                .shop
                .iter()
                .any(|shop| slug(name).contains(&slug(shop)));
        let free = self.out.meaning.get(name).is_none_or(|known| known == text);
        // The other shop reads the document without the values of this one, so a decision counts by itself.
        let decided = self.decisions.contains_key(&(pointer, Reason::ShopValue));
        if !telling && free && !decided {
            self.out.meaning.insert(name.to_owned(), text.to_owned());
            self.out.inputs.insert(name.to_owned(), kind.to_owned());
            return Some(text.to_owned());
        }
        self.stands_for(pointer, text, kind)
    }

    /// Holds a value of this shop until the owner names the input that leaves in its place.
    fn stands_for(&mut self, pointer: &str, value: &str, kind: &str) -> Option<String> {
        self.replaced(pointer, Reason::ShopValue, value, kind)
    }

    /// Holds a value for a reason and gives the input that leaves in its place, if it becomes one.
    fn replaced(
        &mut self,
        pointer: &str,
        reason: Reason,
        value: &str,
        kind: &str,
    ) -> Option<String> {
        self.hold(pointer, reason, value, Some(kind));
        let mut held = self.out.findings.iter();
        let decided = held.find(|f| f.pointer == pointer && f.reason == reason)?;
        match decided.choice.as_ref()? {
            Choice::Input { name } => Some(format!("{INPUT}{kind}:{name}")),
            Choice::Release => None,
        }
    }

    /// The value with the names the owner gave its inputs.
    fn renamed(&mut self, pointer: &str, value: &Value) -> Value {
        match value {
            Value::String(text) => input(text)
                .and_then(|(kind, name)| self.named(pointer, text, kind, name))
                .map_or_else(|| value.clone(), Value::String),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(at, item)| self.renamed(&child(pointer, &at.to_string()), item))
                .collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, item)| (key.clone(), self.renamed(&child(pointer, key), item)))
                .collect(),
            _ => value.clone(),
        }
    }

    /// Adds a finding once per place and reason; a decision the reason does not allow counts as none.
    fn hold(&mut self, pointer: &str, reason: Reason, value: &str, input: Option<&str>) {
        let known = |f: &Finding| f.pointer == pointer && f.reason == reason;
        if self.out.findings.iter().any(known) {
            return;
        }
        let input = input.filter(|_| self.kind.has_inputs()).map(str::to_owned);
        let choice = self
            .decisions
            .get(&(pointer, reason))
            .copied()
            .filter(|choice| match choice {
                Choice::Release => reason.releasable(),
                Choice::Input { name } => {
                    let taken = self.out.inputs.get(name);
                    let same = self
                        .out
                        .meaning
                        .get(name)
                        .is_none_or(|known| known == value);
                    input.as_ref().is_some_and(|kind| {
                        self::input(&format!("{INPUT}{kind}:{name}")).is_some()
                            && taken.is_none_or(|other| other == kind)
                            && same
                    })
                }
            })
            .cloned();
        // A value that leaves in a package needs no decision to become an input; the package names it.
        let choice = choice.or_else(|| {
            let key = (input.clone()?, value.to_owned());
            let name = self.own.assigned.get(&key).cloned();
            if name.is_none() {
                self.out.unnamed.insert(key);
            }
            name.map(|name| Choice::Input { name })
        });
        if let (Some(Choice::Input { name }), Some(kind)) = (&choice, &input) {
            self.out.meaning.insert(name.clone(), value.to_owned());
            self.out.inputs.insert(name.clone(), kind.clone());
        }
        // Another reason at the same place must not repeat the credential either.
        let excerpt = if reason == Reason::Secret || credential(value) {
            String::new()
        } else {
            value.chars().take(EXCERPT).collect()
        };
        self.out.findings.push(Finding {
            pointer: pointer.to_owned(),
            reason,
            excerpt,
            releasable: reason.releasable(),
            input,
            choice,
        });
    }

    /// Looks at one text. `prose` is what people write; the parts of a definition are only checked for what can never
    /// be one of them.
    fn read(&mut self, pointer: &str, text: &str, prose: bool) {
        if input(text).is_some() {
            return;
        }
        let carried = |id: &str| self.own.carried.values().any(|ids| ids.contains(id));
        for trace in value_traces::traces(text, prose) {
            // The id of a record that leaves as well is as random as any other and names nothing here.
            if trace != Trace::Random || !carried(text) {
                self.hold(pointer, trace.into(), text, None);
            }
        }
        if runs(text).iter().any(|run| self.own.names.contains(run)) {
            self.hold(pointer, Reason::Person, text, None);
        }
        let telling =
            |id: &str| prose || id.len() >= 8 && id.contains(|c: char| c.is_ascii_digit());
        let record = |id: &String| telling(id) && self.own.records.contains_key(id) && !carried(id);
        if identifiers(text).iter().any(record) {
            self.hold(pointer, Reason::OwnRecord, text, None);
        }
        if self.own.shop.iter().any(|name| mentions(text, name)) {
            self.hold(pointer, Reason::ShopName, text, None);
        }
    }

    fn read_all(&mut self, pointer: &str, value: &Value, prose: bool) {
        match value {
            Value::String(text) => self.read(pointer, text, prose),
            Value::Array(items) => {
                for (at, item) in items.iter().enumerate() {
                    self.read_all(&child(pointer, &at.to_string()), item, prose);
                }
            }
            Value::Object(fields) => {
                for (key, item) in fields {
                    let pointer = child(pointer, key);
                    self.read(&pointer, key, false);
                    self.read_all(&pointer, item, prose);
                }
            }
            _ => {}
        }
    }

    fn unknown(&mut self, pointer: &str) -> Option<Value> {
        self.hold(pointer, Reason::UnknownField, "", None);
        None
    }

    /// A value of one shop: only the name of an input leaves in its place.
    fn record(&mut self, pointer: &str, value: &Value, kind: &str) -> Option<Value> {
        Some(match value {
            Value::String(text)
                if text.is_empty()
                    || EVERY_SHOP.contains(&(kind, text))
                    || self.own.carries(kind, text) =>
            {
                value.clone()
            }
            Value::String(text) => {
                let left = match input(text) {
                    Some((kind, name)) => self.named(pointer, text, kind, name),
                    None => self.stands_for(pointer, text, kind),
                };
                left?.into()
            }
            Value::Array(items) => items
                .iter()
                .enumerate()
                .filter_map(|(at, item)| self.record(&child(pointer, &at.to_string()), item, kind))
                .collect(),
            Value::Object(_) => return self.unknown(pointer),
            _ => value.clone(),
        })
    }

    fn leaf(
        &mut self,
        class: &Class,
        pointer: &str,
        value: &Value,
        around: Option<&Map<String, Value>>,
    ) -> Option<Value> {
        // An input in the place of a text is no text.
        let own = |text: &str| !text.trim().is_empty() && input(text).is_none();
        let written = |value: &Value| {
            let mut any = false;
            strings(value, &mut |text| any |= own(text));
            any
        };
        let excerpt = || {
            let mut first = "";
            strings(value, &mut |text| {
                if first.is_empty() && own(text) {
                    first = text;
                }
            });
            first
        };
        match class {
            Class::Stays => {
                self.out.stays.push(pointer.to_owned());
                return None;
            }
            Class::Record(kind) => {
                let value = self.record(pointer, value, kind)?;
                self.leaves(pointer, class, &value);
                return Some(value);
            }
            Class::Fixed => {
                if nested(value) {
                    return self.unknown(pointer);
                }
                self.read_all(pointer, value, false);
            }
            Class::Label | Class::Text | Class::Code => {
                if !languages(value) {
                    return self.unknown(pointer);
                }
                let mut longest = 0;
                strings(value, &mut |text| {
                    longest = longest.max(text.chars().count())
                });
                if *class != Class::Label && written(value) || longest > LABEL {
                    self.hold(pointer, Reason::FreeText, excerpt(), None);
                }
                self.read_all(pointer, value, true);
            }
            Class::Component => match value.as_str() {
                Some(source) if compiled(source) => {
                    // What nobody can read is released with the text it was compiled from.
                    if around
                        .and_then(|o| o.get("program"))
                        .is_none_or(Value::is_null)
                    {
                        self.hold(pointer, Reason::Unreadable, "", None);
                    }
                }
                _ => return self.leaf(&Class::Code, pointer, value, around),
            },
            Class::Data => {
                let mut free = false;
                strings(value, &mut |text| free |= !plain(text));
                if free {
                    self.hold(pointer, Reason::FreeText, excerpt(), None);
                }
                self.read_all(pointer, value, true);
            }
            Class::Terms if !value.is_null() => {
                self.hold(pointer, Reason::Terms, &value.to_string(), None);
                self.read_all(pointer, value, true);
            }
            Class::Address if written(value) => {
                let text = value.as_str().unwrap_or_else(excerpt);
                if let Some(input) = self.replaced(pointer, Reason::WebAddress, text, ADDRESS) {
                    let value = Value::String(input);
                    self.leaves(pointer, class, &value);
                    return Some(value);
                }
                // The decision about an address says nothing about a credential or a person in it.
                self.read_all(pointer, value, false);
            }
            Class::Terms | Class::Address => {}
        }
        let value = self.renamed(pointer, value);
        self.leaves(pointer, class, &value);
        Some(value)
    }

    fn leaves(&mut self, pointer: &str, class: &Class, value: &Value) {
        self.out.leaving.push(Leaving {
            pointer: pointer.to_owned(),
            class: class.name(),
            value: value.clone(),
        });
    }

    fn walk(
        &mut self,
        node: &Node,
        pointer: &str,
        value: &Value,
        around: Option<&Map<String, Value>>,
    ) -> Option<Value> {
        match (LISTS.place(node), value) {
            (Some(Place::Leaf(class)), _) => self.leaf(&class, pointer, value, around),
            // Nothing, or a flag in the place of the parts it switches off, gives nothing away.
            (Some(Place::List(_) | Place::Members(_)), Value::Null | Value::Bool(_)) => {
                self.leaf(&Class::Fixed, pointer, value, around)
            }
            (Some(Place::List(item)), Value::Array(items)) => Some(
                items
                    .iter()
                    .enumerate()
                    .filter_map(|(at, entry)| {
                        self.walk(item, &child(pointer, &at.to_string()), entry, None)
                    })
                    .collect(),
            ),
            (Some(Place::Members(members)), Value::Object(object)) => {
                let mut kept = Map::new();
                for (name, member) in object {
                    let pointer = child(pointer, name);
                    let Some(listed) = Lists::member(members, object, name) else {
                        self.unknown(&pointer);
                        continue;
                    };
                    if !members.contains_key(name) {
                        self.read(&pointer, name, false);
                    }
                    if let Some(value) = self.walk(listed, &pointer, member, Some(object)) {
                        kept.insert(name.clone(), value);
                    }
                }
                Some(Value::Object(kept))
            }
            _ => self.unknown(pointer),
        }
    }
}

/// The pointer of a member.
pub fn child(pointer: &str, name: &str) -> String {
    format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"))
}
/// Whether a value has parts with names of their own.
fn nested(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => items.iter().any(nested),
        _ => false,
    }
}
/// A text, a list of texts, or one text per language.
fn languages(value: &Value) -> bool {
    match value {
        Value::Null | Value::String(_) => true,
        Value::Array(items) => items.iter().all(Value::is_string),
        Value::Object(texts) => texts
            .iter()
            .all(|(key, text)| valid_locale_key(key) && (text.is_string() || text.is_null())),
        _ => false,
    }
}

/// Projects a document onto the written list of its kind and says what still holds it back.
pub fn release(kind: Kind, document: &Value, decisions: &[Decision], own: &Own) -> Release {
    let mut walk = Walk {
        kind,
        own,
        decisions: decisions
            .iter()
            .map(|d| ((d.pointer.as_str(), d.reason), &d.choice))
            .collect(),
        out: Release::default(),
    };
    let document = walk.walk(LISTS.of(kind), "", document, None);
    walk.out.document = document.unwrap_or_default();
    walk.out
        .findings
        .sort_by(|a, b| (a.reason, &a.pointer).cmp(&(b.reason, &b.pointer)));
    walk.out
}

/// Puts the values of the shop that takes a document over in the places of its inputs, and names those without one.
pub fn fill(document: &mut Value, values: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut missing = BTreeSet::new();
    match document {
        Value::String(text) => {
            if let Some((_, name)) = input(text) {
                match values.get(name) {
                    Some(value) => *text = value.clone(),
                    None => {
                        missing.insert(name.to_owned());
                    }
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                missing.extend(fill(item, values));
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                missing.extend(fill(item, values));
            }
        }
        _ => {}
    }
    missing
}

#[cfg(test)]
#[path = "document_release/release_tests.rs"]
mod tests;
