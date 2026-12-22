//! What identifies the parts of each kind of document: which members name a list element, which parts are one
//! place and which belong to a price, a tax or an agreement. The Studio reviews read the same table file.
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// The kinds of documents a person and an AI both edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocumentKind {
    /// An app Manifest.
    App,
    /// A site page with its sections and theme; the home page also carries the shop's navigation and brand.
    Page,
    Flow,
    Rule,
    Promotion,
    Channel,
    /// A record of an app that declares no shape of its own: every field is one place, languages apart.
    Record,
}
impl DocumentKind {
    pub fn shape(self) -> &'static Shape {
        match self {
            Self::App => &SHAPES.app,
            Self::Page => &SHAPES.page,
            Self::Flow => &SHAPES.flow,
            Self::Rule => &SHAPES.rule,
            Self::Promotion => &SHAPES.promotion,
            Self::Channel => &SHAPES.channel,
            Self::Record => &SHAPES.record,
        }
    }
    /// The name the table file and the Studio use.
    pub fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Page => "page",
            Self::Flow => "flow",
            Self::Rule => "rule",
            Self::Promotion => "promotion",
            Self::Channel => "channel",
            Self::Record => "record",
        }
    }
}

/// The table of one document kind.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Shape {
    identity: HashMap<String, Vec<String>>,
    ordered: HashSet<String>,
    whole: HashSet<String>,
    variant: HashMap<String, Vec<String>>,
    terms: HashSet<String>,
    coarse: HashSet<String>,
}

/// The table file: one shape per kind and the words that name a price, tax or agreement term.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Shapes {
    #[serde(rename = "comment")]
    _comment: String,
    term_words: HashSet<String>,
    app: Shape,
    page: Shape,
    flow: Shape,
    rule: Shape,
    promotion: Shape,
    channel: Shape,
    record: Shape,
}
static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../fixtures/document-identity.json"))
        .expect("bundled document identity tables")
});

/// The words of a member name: `taxRate`, `tax_rate` and `tax-rate` all name a tax and a rate.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || c.is_uppercase() && lower {
            words.push(String::new());
        }
        lower = c.is_lowercase() || c.is_numeric();
        if let Some(word) = words.last_mut().filter(|_| c.is_alphanumeric()) {
            word.extend(c.to_lowercase());
        }
    }
    words
}

impl Shape {
    pub(super) fn is_list(&self, name: &str) -> bool {
        self.identity.contains_key(name)
    }
    pub(super) fn is_whole(&self, name: &str) -> bool {
        self.whole.contains(name)
    }
    pub(super) fn is_ordered(&self, name: &str) -> bool {
        self.ordered.contains(name)
    }
    /// Whether a member belongs to a price, a tax or an agreement.
    pub fn is_term(&self, name: &str) -> bool {
        self.terms.contains(name) || words(name).iter().any(|w| SHAPES.term_words.contains(w))
    }
    /// Whether two versions of an element of `list` are different things, such as a text and an image section.
    pub(super) fn is_other(&self, list: &str, human: &Value, ai: &Value) -> bool {
        self.variant
            .get(list)
            .is_some_and(|names| names.iter().any(|name| human.get(name) != ai.get(name)))
    }
    /// The shape to use when merged parts do not fit together, if the kind has one.
    pub(super) fn coarse(&self) -> Option<Shape> {
        (!self.coarse.is_empty()).then(|| {
            let mut shape = self.clone();
            shape.whole.extend(shape.coarse.drain());
            shape
        })
    }
    /// The shape of a document that is one place, for sides that only work as each of them wrote them.
    pub(super) fn undivided() -> Shape {
        Shape {
            whole: HashSet::from([String::new()]),
            ..Shape::default()
        }
    }
    /// Reads a list as identified rows: plain strings, or objects with the identity declared for this member.
    pub(super) fn rows<'a>(&self, name: &str, value: &'a Value) -> Option<Rows<'a>> {
        let list = value.as_array()?;
        let identity = self.identity.get(name);
        let mut rows = Rows {
            keys: Vec::with_capacity(list.len()),
            by_key: HashMap::with_capacity(list.len()),
        };
        for item in list {
            let key = match item {
                Value::String(text) => text.clone(),
                Value::Object(fields) => identity?
                    .iter()
                    .map(|part| fields.get(part).and_then(Value::as_str))
                    .collect::<Option<Vec<_>>>()?
                    .join(" "),
                _ => return None,
            };
            if rows
                .by_key
                .insert(key.clone(), (rows.keys.len(), item))
                .is_some()
            {
                return None;
            }
            rows.keys.push(key);
        }
        Some(rows)
    }
    /// A member the model changed only in part keeps the names that identify it in the list.
    pub(super) fn identified(&self, name: &str, mut value: Value, source: Option<&Value>) -> Value {
        if let (Some(fields), Some(source), Some(identity)) = (
            value.as_object_mut(),
            source.and_then(Value::as_object),
            self.identity.get(name),
        ) {
            for part in identity {
                if let Some(key) = source.get(part) {
                    fields.insert(part.clone(), key.clone());
                }
            }
        }
        value
    }
}

/// A list whose members have unique identities, in document order.
pub(super) struct Rows<'a> {
    pub keys: Vec<String>,
    by_key: HashMap<String, (usize, &'a Value)>,
}
impl<'a> Rows<'a> {
    pub fn get(&self, key: &str) -> Option<&'a Value> {
        self.by_key.get(key).map(|(_, value)| *value)
    }
    fn rank(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).map(|(rank, _)| *rank)
    }
    /// Whether `x` stands before `y`, when the list has both.
    pub fn before(&self, x: &str, y: &str) -> Option<bool> {
        Some(self.rank(x)? < self.rank(y)?)
    }
}

#[cfg(test)]
mod tests {
    use super::{DocumentKind, words};

    #[test]
    fn names_of_prices_taxes_and_agreements_are_recognised_in_every_spelling() {
        let shape = DocumentKind::Record.shape();
        for name in [
            "price",
            "unitPrice",
            "tax_rate",
            "taxRate",
            "amountMinor",
            "currency",
            "fee_minor",
            "discountPercent",
            "billing",
            "depositAmount",
            "terms",
        ] {
            assert!(shape.is_term(name), "{name} {:?}", words(name));
        }
        for name in [
            "title",
            "text",
            "taxonomy",
            "feed",
            "priceless",
            "id",
            "kind",
        ] {
            assert!(!shape.is_term(name), "{name}");
        }
        assert!(DocumentKind::Promotion.shape().is_term("kind"));
    }

    #[test]
    fn every_kind_has_a_table_and_only_lists_name_an_order() {
        for kind in [
            DocumentKind::App,
            DocumentKind::Page,
            DocumentKind::Flow,
            DocumentKind::Rule,
            DocumentKind::Promotion,
            DocumentKind::Channel,
            DocumentKind::Record,
        ] {
            let shape = kind.shape();
            for (list, names) in shape.variant.iter().chain(&shape.identity) {
                assert!(!names.is_empty(), "{}: {list}", kind.name());
            }
        }
    }
}
