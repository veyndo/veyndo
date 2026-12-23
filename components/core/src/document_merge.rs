//! The one three-way merge of documents a person and an AI both edit: what the document was (base and what the
//! model read), what the model answered and what the person has now. A person's value always stays; every place
//! where the model wanted something else becomes a conflict a person decides. `shape` holds the table per kind.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod proposal;
mod shape;
pub use proposal::{Decided, Decisions, Met, Side, Started, meet};
use shape::Rows;
pub use shape::{DocumentKind, Shape};

/// What happened at a place both sides touched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Both sides wrote a different value.
    Changed,
    /// The model left out something the person wrote.
    Removed,
    /// The model brought back or changed something the person deleted.
    Restored,
    /// Both sides ordered the same members differently.
    Order,
}

/// One place where the person's value was kept against the model, with both values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    /// Names list members by their identity, not by position: `/content/blocks/hero/text/de`. The whole document is
    /// the empty pointer.
    pub pointer: String,
    pub kind: Kind,
    pub human: Value,
    pub ai: Value,
    /// The reviewer chose the model's value here.
    pub accepted: bool,
    /// The place belongs to a price, a tax or an agreement: such a group is never put together from two sides.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub terms: bool,
}

/// A merged document and the places that need a decision.
#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub document: Value,
    pub conflicts: Vec<Conflict>,
}
impl Merged {
    /// The places a person still has to decide: the document holds their own value there.
    pub fn open(&self) -> impl Iterator<Item = &Conflict> {
        self.conflicts.iter().filter(|c| !c.accepted)
    }
    /// Whether the place is one of those both sides changed.
    fn asks(&self, pointer: &str) -> bool {
        self.conflicts.iter().any(|c| c.pointer == pointer)
    }
}

/// Merges a proposal that started from `base` into what a person has now. `decisions` holds the side a person chose
/// per place. `valid` checks a merged document: parts that are valid on their own may not fit together (a flow step
/// nobody reaches any more). Then larger places are asked about: the shape's coarse members, and at last the whole
/// document. A person who answered for a larger place is not asked about its parts again.
pub fn merge(
    shape: &Shape,
    base: &Value,
    human: &Value,
    ai: &Value,
    decisions: &BTreeMap<String, Side>,
    valid: impl Fn(&Value) -> bool,
) -> Merged {
    let sides = ThreeWay {
        base: Some(base),
        input: base,
        output: ai,
    };
    let accept = decisions
        .iter()
        .filter(|(_, side)| **side == Side::Ai)
        .map(|(pointer, _)| pointer.clone())
        .collect();
    let at = |shape: &Shape| sides.merge(shape, human, &accept, false);
    let parts = at(shape);
    let known = decisions.keys().all(|pointer| parts.asks(pointer));
    if known && valid(&parts.document) || !valid(human) {
        return parts;
    }
    let mut levels = vec![parts];
    levels.extend(shape.coarse().map(|coarse| at(&coarse)));
    // Without a proposal that is valid by itself there is nothing to choose; the save names what is wrong with it.
    if valid(ai) {
        levels.push(at(&shape.undivided()));
    }
    let asked = decisions
        .keys()
        .filter_map(|pointer| levels.iter().position(|level| level.asks(pointer)))
        .max()
        .unwrap_or(0);
    let fits = (asked..levels.len()).find(|n| valid(&levels[*n].document));
    levels.swap_remove(fits.unwrap_or(levels.len() - 1))
}

/// The documents a proposal rests on. Without a known base everything present is the person's.
#[derive(Clone, Copy, Debug)]
pub struct ThreeWay<'a> {
    /// What a machine wrote last; everything that differs from it is a person's work.
    pub base: Option<&'a Value>,
    /// What the model read.
    pub input: &'a Value,
    /// What the model answered.
    pub output: &'a Value,
}

impl ThreeWay<'_> {
    /// Merges the model's change into what the person has now. `accept` holds the pointers the reviewer gave to
    /// the model; `keep_removed` also keeps members the model dropped that no person had touched.
    pub fn merge(
        &self,
        shape: &Shape,
        human: &Value,
        accept: &BTreeSet<String>,
        keep_removed: bool,
    ) -> Merged {
        let mut merger = Merger {
            shape,
            accept,
            keep_removed,
            conflicts: Vec::new(),
            path: Vec::new(),
        };
        let document = merger
            .node(
                Member::part(shape, ""),
                &Sides {
                    base: self.base,
                    input: Some(self.input),
                    human: Some(human),
                    ai: Some(self.output),
                },
            )
            .unwrap_or(Value::Null);
        Merged {
            document,
            conflicts: merger.conflicts,
        }
    }

    /// What the next proposal has to regard as machine-written: the previous base plus only the model's own
    /// changes. A person's value that the model merely repeated stays the person's.
    pub fn next_base(&self, shape: &Shape) -> Option<Value> {
        advance(
            shape,
            Member::part(shape, ""),
            self.base,
            Some(self.input),
            Some(self.output),
        )
    }
}

/// The places where a person's definition differs from the machine-written base.
pub fn person_changes(shape: &Shape, base: &Value, human: &Value) -> Vec<String> {
    fn walk(
        shape: &Shape,
        member: Member<'_>,
        b: Option<&Value>,
        h: Option<&Value>,
        path: &mut Vec<String>,
        out: &mut Vec<String>,
    ) {
        if b == h {
            return;
        }
        if let (Some(b), Some(h)) = (b, h) {
            if let (false, Some(before), Some(after)) = (member.whole, b.as_object(), h.as_object())
            {
                for key in after
                    .keys()
                    .chain(before.keys().filter(|k| !after.contains_key(*k)))
                {
                    path.push(key.clone());
                    walk(
                        shape,
                        Member::part(shape, key),
                        before.get(key),
                        after.get(key),
                        path,
                        out,
                    );
                    path.pop();
                }
                return;
            }
            if let (Some(before), Some(after)) =
                (shape.rows(member.name, b), shape.rows(member.name, h))
            {
                let keys: Vec<_> = after
                    .keys
                    .iter()
                    .chain(before.keys.iter().filter(|k| after.get(k).is_none()))
                    .collect();
                let reported = out.len();
                for key in keys {
                    path.push(key.clone());
                    let element = member.element(shape);
                    walk(shape, element, before.get(key), after.get(key), path, out);
                    path.pop();
                }
                if out.len() > reported {
                    return;
                }
            }
        }
        out.push(pointer(path));
    }
    let mut out = Vec::new();
    walk(
        shape,
        Member::part(shape, ""),
        Some(base),
        Some(human),
        &mut Vec::new(),
        &mut out,
    );
    out
}

/// The member a merge step looks at: its name decides how a list is keyed, and `whole` stops the descent.
#[derive(Clone, Copy)]
struct Member<'a> {
    name: &'a str,
    /// The list this member is an element of; its own name otherwise. Names what makes it another thing.
    of: &'a str,
    whole: bool,
    /// Part of a price, a tax or an agreement of which the person changed something.
    contested: bool,
    terms: bool,
}
impl<'a> Member<'a> {
    fn part(shape: &Shape, name: &'a str) -> Self {
        let terms = shape.is_term(name);
        Member {
            name,
            of: name,
            whole: terms || shape.is_whole(name) && !shape.is_list(name),
            contested: false,
            terms,
        }
    }
    /// An element of the list `self`; it has no list name of its own.
    fn element(self, shape: &Shape) -> Member<'a> {
        Member {
            name: "",
            of: self.name,
            whole: shape.is_whole(self.name),
            contested: false,
            terms: self.terms,
        }
    }
}

struct Sides<'a> {
    base: Option<&'a Value>,
    input: Option<&'a Value>,
    human: Option<&'a Value>,
    ai: Option<&'a Value>,
}
impl<'a> Sides<'a> {
    fn field(&self, key: &str) -> Sides<'a> {
        let get = |side: Option<&'a Value>| side.and_then(|v| v.as_object()?.get(key));
        Sides {
            base: get(self.base),
            input: get(self.input),
            human: get(self.human),
            ai: get(self.ai),
        }
    }
}

/// The rows of one side of a merge, when it has the list at all.
fn known<'a>(shape: &Shape, member: Member<'_>, side: Option<&'a Value>) -> Option<Rows<'a>> {
    shape.rows(member.name, side?)
}

/// One member of a side that may lack the whole list.
fn at<'a>(side: &Option<Rows<'a>>, key: &str) -> Option<&'a Value> {
    side.as_ref()?.get(key)
}

fn pointer(path: &[String]) -> String {
    path.iter()
        .map(|part| format!("/{}", part.replace('~', "~0").replace('/', "~1")))
        .collect()
}

/// `primary` plus the members only `secondary` has, each behind its closest predecessor there.
fn weave(primary: Vec<String>, secondary: &[String]) -> Vec<String> {
    let mut out = primary;
    let mut anchor: Option<String> = None;
    for key in secondary {
        if !out.contains(key) {
            let at = anchor
                .as_ref()
                .and_then(|a| out.iter().position(|k| k == a))
                .map_or(0, |i| i + 1);
            out.insert(at, key.clone());
        }
        anchor = Some(key.clone());
    }
    out
}

struct Merger<'a> {
    shape: &'a Shape,
    accept: &'a BTreeSet<String>,
    keep_removed: bool,
    conflicts: Vec<Conflict>,
    path: Vec<String>,
}
impl Merger<'_> {
    /// The merged value at the current path; `None` when the member is absent afterwards.
    fn node(&mut self, member: Member<'_>, s: &Sides<'_>) -> Option<Value> {
        // The model repeated what it was given, or arrived at what the person has: nothing to decide.
        if s.ai == s.input || s.ai == s.human {
            return s.human.cloned();
        }
        let person = member.contested || s.human != s.base || s.human != s.input;
        // What only the other side changed is taken, unless a price, a tax or an agreement in it has to wait.
        let sides = [s.human, s.ai];
        let terms = member.terms
            || self.shape.terms_wait()
                && (sides.into_iter().flatten()).any(|v| self.shape.holds_term(v));
        let waits = !person && terms && self.shape.terms_wait();
        if !person && !waits && !self.keep_removed {
            return s.ai.cloned();
        }
        if let (Some(human), Some(ai)) = (s.human, s.ai) {
            // Two different things are never mixed: a section that became an image keeps no text of the old one.
            let one = member.whole || self.shape.is_other(member.of, human, ai);
            if let (false, Some(human), Some(ai)) = (one, human.as_object(), ai.as_object()) {
                return Some(self.object(s, human, ai));
            }
            let rows = |side| self.shape.rows(member.name, side);
            if let (false, Some(human), Some(ai)) = (member.terms, rows(human), rows(ai)) {
                return Some(self.list(member, s, &human, &ai));
            }
        }
        if !person && !waits && s.ai.is_some() {
            return s.ai.cloned();
        }
        let kind = match (s.human, s.ai) {
            (_, None) => Kind::Removed,
            (None, _) if waits => Kind::Changed,
            (None, _) if s.base.is_some() || !member.contested => Kind::Restored,
            _ => Kind::Changed,
        };
        if self.decide(kind, terms, s.human, s.ai) {
            s.ai.cloned()
        } else {
            s.human.cloned()
        }
    }

    /// Records a conflict at the current path and answers whether the reviewer gave it to the model.
    fn decide(
        &mut self,
        kind: Kind,
        terms: bool,
        human: Option<&Value>,
        ai: Option<&Value>,
    ) -> bool {
        let pointer = pointer(&self.path);
        let accepted = self.accept.contains(&pointer);
        self.conflicts.push(Conflict {
            pointer,
            kind,
            human: human.cloned().unwrap_or(Value::Null),
            ai: ai.cloned().unwrap_or(Value::Null),
            accepted,
            terms,
        });
        accepted
    }

    fn object(
        &mut self,
        s: &Sides<'_>,
        human: &Map<String, Value>,
        ai: &Map<String, Value>,
    ) -> Value {
        let mut out = Map::new();
        let keys = || {
            human
                .keys()
                .chain(ai.keys().filter(|k| !human.contains_key(*k)))
        };
        // Amount, currency and rate of one price belong together: once the person changed one of them, the
        // model's change to another is a decision too.
        let contested = keys().filter(|key| self.shape.is_term(key)).any(|key| {
            let term = s.field(key);
            term.human != term.base || term.human != term.input
        });
        for key in keys() {
            self.path.push(key.clone());
            let mut member = Member::part(self.shape, key);
            member.contested = contested && member.terms;
            if let Some(value) = self.node(member, &s.field(key)) {
                out.insert(key.clone(), value);
            }
            self.path.pop();
        }
        Value::Object(out)
    }

    fn list(
        &mut self,
        member: Member<'_>,
        s: &Sides<'_>,
        human: &Rows<'_>,
        ai: &Rows<'_>,
    ) -> Value {
        let shape = self.shape;
        let (base, input) = (known(shape, member, s.base), known(shape, member, s.input));
        let mut merged = HashMap::new();
        for key in human
            .keys
            .iter()
            .chain(ai.keys.iter().filter(|k| human.get(k).is_none()))
        {
            self.path.push(key.clone());
            let (b, i) = (at(&base, key), at(&input, key));
            let sides = Sides {
                base: b,
                input: i,
                human: human.get(key),
                ai: ai.get(key),
            };
            if let Some(value) = self.node(member.element(shape), &sides) {
                merged.insert(key.clone(), value);
            }
            self.path.pop();
        }
        let order = self.order(member, &merged, (base.as_ref(), input.as_ref()), human, ai);
        Value::Array(order.iter().filter_map(|key| merged.remove(key)).collect())
    }

    /// The order of the merged members. The model may reorder what it wrote; a position a person chose stays.
    fn order(
        &mut self,
        member: Member<'_>,
        merged: &HashMap<String, Value>,
        (base, input): (Option<&Rows<'_>>, Option<&Rows<'_>>),
        human: &Rows<'_>,
        ai: &Rows<'_>,
    ) -> Vec<String> {
        let present = |rows: &Rows<'_>| -> Vec<String> {
            rows.keys
                .iter()
                .filter(|k| merged.contains_key(*k))
                .cloned()
                .collect()
        };
        let (mine, theirs) = (present(human), present(ai));
        let (mut moved, mut person) = (false, false);
        for (n, x) in theirs.iter().enumerate() {
            for y in &theirs[n + 1..] {
                // In the model's order x stands before y. Only pairs it turned around itself count.
                let (Some(i), Some(h)) = (input.and_then(|r| r.before(x, y)), human.before(x, y))
                else {
                    continue;
                };
                if i || h {
                    continue;
                }
                moved = true;
                person |= base.and_then(|r| r.before(x, y)) != Some(false);
            }
        }
        if !moved {
            return weave(mine, &theirs);
        }
        let named = |keys: &[String]| Value::from(keys.to_vec());
        let theirs_wins = !person
            || self.shape.is_ordered(member.name)
                && self.decide(
                    Kind::Order,
                    member.terms,
                    Some(&named(&mine)),
                    Some(&named(&theirs)),
                );
        if theirs_wins {
            weave(theirs, &mine)
        } else {
            weave(mine, &theirs)
        }
    }
}

/// `base` plus the difference between `input` and `ai`.
fn advance(
    shape: &Shape,
    member: Member<'_>,
    base: Option<&Value>,
    input: Option<&Value>,
    ai: Option<&Value>,
) -> Option<Value> {
    if ai == input {
        return base.cloned();
    }
    let ai = ai?;
    if base.is_none() && input.is_none() {
        return Some(ai.clone());
    }
    if let (false, Some(fields)) = (member.whole, ai.as_object()) {
        let sides = Sides {
            base,
            input,
            human: None,
            ai: Some(ai),
        };
        let mut out = Map::new();
        let earlier = base.and_then(Value::as_object);
        let before = |key: &&String| !fields.contains_key(*key);
        for key in fields
            .keys()
            .chain(earlier.into_iter().flat_map(Map::keys).filter(before))
        {
            let s = sides.field(key);
            if let Some(value) = advance(shape, Member::part(shape, key), s.base, s.input, s.ai) {
                out.insert(key.clone(), value);
            }
        }
        return Some(Value::Object(out));
    }
    let Some(theirs) = shape.rows(member.name, ai) else {
        return Some(ai.clone());
    };

    let (before, read) = (known(shape, member, base), known(shape, member, input));
    let earlier: Vec<String> = before.as_ref().map(|r| r.keys.clone()).unwrap_or_default();
    let mut values = HashMap::new();
    for key in theirs.keys.iter().chain(&earlier) {
        let (b, i) = (at(&before, key), at(&read, key));
        let next = advance(shape, member.element(shape), b, i, theirs.get(key));
        if let Some(value) = next {
            values.insert(
                key.clone(),
                shape.identified(member.name, value, theirs.get(key)),
            );
        }
    }
    let kept = |keys: &[String]| -> Vec<String> {
        keys.iter()
            .filter(|k| values.contains_key(*k))
            .cloned()
            .collect()
    };
    let turned = theirs.keys.iter().enumerate().any(|(n, x)| {
        theirs.keys[n + 1..]
            .iter()
            .any(|y| read.as_ref().and_then(|r| r.before(x, y)) == Some(false))
    });
    let order = if turned {
        weave(kept(&theirs.keys), &kept(&earlier))
    } else {
        weave(kept(&earlier), &kept(&theirs.keys))
    };
    Some(Value::Array(
        order.iter().filter_map(|key| values.remove(key)).collect(),
    ))
}

#[cfg(test)]
mod merge_tests;
#[cfg(test)]
mod property_tests;
