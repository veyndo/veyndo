//! The written list of the fields that may leave a shop, one tree per kind of document, read from
//! `fixtures/document-release.json`. A place the tree does not name has no class and stops the publication.
use super::Kind;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// What a field holds, and with that what has to happen before it leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Class {
    /// A part of the definition itself: a name inside the document, a number, a flag or a known word.
    Fixed,
    /// A short name people read.
    Label,
    /// Free text.
    Text,
    /// The text of a program.
    Code,
    /// The compiled result of a program that stands next to it.
    Component,
    /// Values of any form.
    Data,
    /// A price.
    Terms,
    /// A web address or an asset of the shop.
    Address,
    /// Belongs to one shop; the kind names the input it can become.
    Record(String),
    /// Never leaves.
    Stays,
}
impl Class {
    fn read(text: &str) -> Option<Self> {
        Some(match text {
            "fixed" => Self::Fixed,
            "label" => Self::Label,
            "text" => Self::Text,
            "code" => Self::Code,
            "component" => Self::Component,
            "data" => Self::Data,
            "terms" => Self::Terms,
            "address" => Self::Address,
            "stays" => Self::Stays,
            _ => Self::Record(text.strip_prefix("record:")?.to_owned()),
        })
    }
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Label => "label",
            Self::Text => "text",
            Self::Code => "code",
            Self::Component => "component",
            Self::Data => "data",
            Self::Terms => "terms",
            Self::Address => "address",
            Self::Record(_) => "record",
            Self::Stays => "stays",
        }
    }
}

/// One place of the tree as the file writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Node {
    Named(String),
    List(Vec<Node>),
    Members(BTreeMap<String, Node>),
}

/// What the tree says about one value.
pub(super) enum Place<'a> {
    Leaf(Class),
    List(&'a Node),
    Members(&'a BTreeMap<String, Node>),
}

/// The list of one kind of document, with the shapes several places share.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Lists {
    #[serde(rename = "comment")]
    _comment: String,
    shapes: BTreeMap<String, Node>,
    card: Node,
    app: Node,
    flow: Node,
    model: Node,
    offer: Node,
    pool: Node,
    price_rule: Node,
    rule: Node,
    promotion: Node,
    product: Node,
    page: Node,
    surface: Node,
}
pub(super) static LISTS: LazyLock<Lists> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../fixtures/document-release.json"))
        .expect("bundled list of released fields")
});

impl Lists {
    /// The tree of one kind.
    pub(super) fn of(&self, kind: Kind) -> &Node {
        match kind {
            Kind::App => &self.app,
            Kind::Flow => &self.flow,
            Kind::Model => &self.model,
            Kind::Offer => &self.offer,
            Kind::Pool => &self.pool,
            Kind::PriceRule => &self.price_rule,
            Kind::Rule => &self.rule,
            Kind::Promotion => &self.promotion,
            Kind::Product => &self.product,
            Kind::Page => &self.page,
            Kind::Surface => &self.surface,
            Kind::Card => &self.card,
        }
    }
    /// Follows the name of a shape; `None` for a word the list does not define.
    pub(super) fn place<'a>(&'a self, node: &'a Node) -> Option<Place<'a>> {
        match node {
            Node::Named(name) => match name.strip_prefix('@') {
                Some(shape) => self.place(self.shapes.get(shape)?),
                None => Class::read(name).map(Place::Leaf),
            },
            Node::List(item) => item.first().map(Place::List),
            Node::Members(members) => Some(Place::Members(members)),
        }
    }
    /// The entry for a member: by its name, by what the object says it is, or the one for names of any kind. Where names
    /// of any kind may stand, a parameter of a part (`hire::relations`) is what the parameter itself is.
    pub(super) fn member<'a>(
        members: &'a BTreeMap<String, Node>,
        object: &Map<String, Value>,
        name: &str,
    ) -> Option<&'a Node> {
        if name.starts_with('$') {
            return None;
        }
        let by_value = || {
            let Some(Node::Named(tag)) = members.get("$case") else {
                return None;
            };
            let Some(Node::Members(cases)) = members.get("$of") else {
                return None;
            };
            let known = object.get(tag).and_then(Value::as_str);
            let case = known
                .and_then(|value| cases.get(value))
                .or_else(|| members.get("$other"));
            match case {
                Some(Node::Members(more)) => more.get(name),
                _ => None,
            }
        };
        let of_a_part = || {
            let (_, own) = name.rsplit_once("::")?;
            members.contains_key("*").then(|| members.get(own))?
        };
        members
            .get(name)
            .or_else(by_value)
            .or_else(of_a_part)
            .or_else(|| members.get("*"))
    }
}

#[cfg(test)]
mod tests {
    //! Every word of the file is one the reader knows.
    use super::{Kind, LISTS, Node, Place};

    fn known(node: &Node) {
        assert!(LISTS.place(node).is_some(), "{node:?}");
        match node {
            Node::Named(_) => {}
            Node::List(items) => {
                assert_eq!(items.len(), 1, "{node:?}");
                known(&items[0]);
            }
            Node::Members(members) => {
                for (name, member) in members {
                    match name.as_str() {
                        "$case" => assert!(matches!(member, Node::Named(_))),
                        "$of" | "$other" => {
                            let Node::Members(cases) = member else {
                                panic!("{name} lists members")
                            };
                            cases.values().for_each(known);
                        }
                        _ => known(member),
                    }
                }
            }
        }
    }

    #[test]
    fn the_file_uses_only_words_the_reader_knows() {
        for shape in LISTS.shapes.values() {
            known(shape);
        }
        for kind in Kind::ALL {
            let list = LISTS.of(kind);
            known(list);
            assert!(matches!(LISTS.place(list), Some(Place::Members(_))));
        }
    }
}
