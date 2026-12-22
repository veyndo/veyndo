//! A proposal meets its document as it is now: what both sides changed waits for a person, everything else is
//! merged. The answer names every such place with both values; decisions count for the version they were made on.
use super::{Conflict, Shape, merge};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The side a person chose at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The value of the current document stays.
    Mine,
    /// The value of the proposal replaces it.
    Ai,
}

/// The decisions of a person on one document: a side per conflict pointer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decided {
    /// The revision the person looked at; a later one is decided again.
    pub revision: i64,
    pub decisions: BTreeMap<String, Side>,
}

/// Decisions on every document of one proposal, by the key the server gave the document.
pub type Decisions = BTreeMap<String, Decided>;

/// What a proposal started from and what it wants.
#[derive(Clone, Copy, Debug)]
pub struct Started<'a> {
    pub base: &'a Value,
    pub proposed: &'a Value,
}

/// One document of a proposal merged into its current version.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Met {
    /// Names the document within its proposal; decisions come back under this key.
    pub key: String,
    /// The document kind of the identity table.
    pub kind: &'static str,
    pub id: String,
    /// The current revision, which decisions have to name.
    pub revision: i64,
    /// The revision the proposal started from.
    pub started: i64,
    /// The merged document; left out of a refusal.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub document: Value,
    pub conflicts: Vec<Conflict>,
    /// Parts a person protected which the proposal wanted to change.
    pub protected: Vec<String>,
    /// Whether a place still waits for a person.
    pub open: bool,
}

/// Merges a proposal into the current document. A decision counts only for a place the merge reports now and
/// only when it was made on this revision.
pub fn meet(
    shape: &Shape,
    started: Started<'_>,
    current: &Value,
    revision: i64,
    decided: Option<&Decided>,
    valid: impl Fn(&Value) -> bool,
) -> (Value, Vec<Conflict>, bool) {
    let none = BTreeMap::new();
    let decisions = decided
        .filter(|d| d.revision == revision)
        .map_or(&none, |d| &d.decisions);
    let accept: BTreeSet<String> = decisions
        .iter()
        .filter(|(_, side)| **side == Side::Ai)
        .map(|(pointer, _)| pointer.clone())
        .collect();
    let merged = merge(
        shape,
        started.base,
        current,
        started.proposed,
        &accept,
        valid,
    );
    let open = merged
        .conflicts
        .iter()
        .any(|c| !decisions.contains_key(&c.pointer));
    (merged.document, merged.conflicts, open)
}

#[cfg(test)]
mod tests {
    use super::super::DocumentKind;
    use super::*;
    use serde_json::json;

    fn page(text: &str, more: &str) -> Value {
        json!({"content":{"blocks":[{"id":"hero","kind":"hero","text":{"en-GB":text}},{"id":"more","kind":"text","text":{"en-GB":more}}]}})
    }
    fn met(decided: Option<Decided>) -> (Value, Vec<Conflict>, bool) {
        let (base, proposed, current) = (page("A", "B"), page("AI", "B2"), page("Me", "B"));
        let started = Started {
            base: &base,
            proposed: &proposed,
        };
        let shape = DocumentKind::Page.shape();
        meet(shape, started, &current, 7, decided.as_ref(), |_| true)
    }

    #[test]
    fn a_place_both_sides_changed_waits_until_a_person_chose_on_this_revision() {
        let pointer = "/content/blocks/hero/text/en-GB";
        let (document, conflicts, open) = met(None);
        assert!(open);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].pointer, pointer);
        assert_eq!(document, page("Me", "B2"));
        let decide = |revision, side| {
            Some(Decided {
                revision,
                decisions: BTreeMap::from([(pointer.to_string(), side)]),
            })
        };
        let (document, _, open) = met(decide(7, Side::Mine));
        assert_eq!((document, open), (page("Me", "B2"), false));
        let (document, _, open) = met(decide(7, Side::Ai));
        assert_eq!((document, open), (page("AI", "B2"), false));
        // The document moved on after the person looked: nothing is decided for them.
        let (document, _, open) = met(decide(6, Side::Ai));
        assert_eq!((document, open), (page("Me", "B2"), true));
    }

    #[test]
    fn decisions_have_two_sides_and_name_their_revision() {
        let read = |v: Value| serde_json::from_value::<Decisions>(v);
        assert!(read(json!({"page":{"revision":3,"decisions":{"/slug":"mine"}}})).is_ok());
        assert!(read(json!({"page":{"decisions":{"/slug":"mine"}}})).is_err());
        assert!(read(json!({"page":{"revision":3,"decisions":{"/slug":"both"}}})).is_err());
    }
}
