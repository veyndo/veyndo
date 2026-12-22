//! Three-way merge of an app definition: what the last machine-written version left (base), what the model
//! read (input) and answered (ai), and what the person has now (human). A person's value always stays;
//! every place where the model wanted something else becomes a conflict the reviewer decides.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

/// How list members are recognised across versions; the Studio review reads the same file.
#[derive(Deserialize)]
struct Identity {
    identity: HashMap<String, Vec<String>>,
    ordered: HashSet<String>,
    whole: HashSet<String>,
}

static IDENTITY: LazyLock<Identity> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../fixtures/app-manifest-identity.json"
    ))
    .expect("bundled app manifest identity")
});

/// What happened at a place both sides touched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conflict {
    /// Names list members by their identity, not by position: `/views/main/blocks/title/title/de`.
    pub pointer: String,
    pub kind: Kind,
    pub human: Value,
    pub ai: Value,
    /// The reviewer chose the model's value here.
    pub accepted: bool,
}

/// The three documents a proposal rests on. Without a known base everything present is the person's.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proposal {
    #[serde(default)]
    pub base: Option<Value>,
    pub input: Value,
    pub output: Value,
}

/// A merged definition and the places that need a decision.
pub struct Merged {
    pub manifest: Value,
    pub conflicts: Vec<Conflict>,
}

impl Proposal {
    /// Merges the model's change into what the person has now. `accept` holds the pointers the reviewer gave to
    /// the model; `keep_removed` also keeps members the model dropped that no person had touched.
    pub fn merge(&self, human: &Value, accept: &BTreeSet<String>, keep_removed: bool) -> Merged {
        let mut merger = Merger {
            accept,
            keep_removed,
            conflicts: Vec::new(),
            path: Vec::new(),
        };
        let manifest = merger
            .node(
                Member::part(""),
                &Sides {
                    base: self.base.as_ref(),
                    input: Some(&self.input),
                    human: Some(human),
                    ai: Some(&self.output),
                },
            )
            .unwrap_or(Value::Null);
        Merged {
            manifest,
            conflicts: merger.conflicts,
        }
    }

    /// What the next proposal has to regard as machine-written: the previous base plus only the model's own
    /// changes. A person's value that the model merely repeated stays the person's.
    pub fn next_base(&self) -> Option<Value> {
        advance(
            Member::part(""),
            self.base.as_ref(),
            Some(&self.input),
            Some(&self.output),
        )
    }
}

/// The places where a person's definition differs from the machine-written base.
pub fn person_changes(base: &Value, human: &Value) -> Vec<String> {
    fn walk(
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
                        Member::part(key),
                        before.get(key),
                        after.get(key),
                        path,
                        out,
                    );
                    path.pop();
                }
                return;
            }
            if let (Some(before), Some(after)) = (rows(member.name, b), rows(member.name, h)) {
                let keys: Vec<_> = after
                    .keys
                    .iter()
                    .chain(before.keys.iter().filter(|k| after.get(k).is_none()))
                    .collect();
                let reported = out.len();
                for key in keys {
                    path.push(key.clone());
                    walk(member.element(), before.get(key), after.get(key), path, out);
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
        Member::part(""),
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
    whole: bool,
}
impl<'a> Member<'a> {
    fn part(name: &'a str) -> Self {
        Member {
            name,
            whole: IDENTITY.whole.contains(name) && !IDENTITY.identity.contains_key(name),
        }
    }
    /// An element of the list `self`; it has no list name of its own.
    fn element(self) -> Member<'static> {
        Member {
            name: "",
            whole: IDENTITY.whole.contains(self.name),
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

/// A list whose members have unique identities, in document order.
struct Rows<'a> {
    keys: Vec<String>,
    by_key: HashMap<String, (usize, &'a Value)>,
}
impl<'a> Rows<'a> {
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.by_key.get(key).map(|(_, value)| *value)
    }
    fn rank(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).map(|(rank, _)| *rank)
    }
    /// Whether `x` stands before `y`, when the list has both.
    fn before(&self, x: &str, y: &str) -> Option<bool> {
        Some(self.rank(x)? < self.rank(y)?)
    }
}

/// Reads a list as identified rows: plain strings, or objects with the identity declared for this member.
fn rows<'a>(name: &str, value: &'a Value) -> Option<Rows<'a>> {
    let list = value.as_array()?;
    let identity = IDENTITY.identity.get(name);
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

/// The rows of one side of a merge, when it has the list at all.
fn known<'a>(member: Member<'_>, side: Option<&'a Value>) -> Option<Rows<'a>> {
    rows(member.name, side?)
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
        let person = s.human != s.base || s.human != s.input;
        if !person && !self.keep_removed {
            return s.ai.cloned();
        }
        if let (Some(human), Some(ai)) = (s.human, s.ai) {
            if let (false, Some(human), Some(ai)) =
                (member.whole, human.as_object(), ai.as_object())
            {
                return Some(self.object(s, human, ai));
            }
            if let (Some(human), Some(ai)) = (rows(member.name, human), rows(member.name, ai)) {
                return Some(self.list(member, s, &human, &ai));
            }
        }
        if !person && s.ai.is_some() {
            return s.ai.cloned();
        }
        let kind = match (s.human, s.ai) {
            (_, None) => Kind::Removed,
            (None, _) => Kind::Restored,
            _ => Kind::Changed,
        };
        if self.decide(kind, s.human, s.ai) {
            s.ai.cloned()
        } else {
            s.human.cloned()
        }
    }

    /// Records a conflict at the current path and answers whether the reviewer gave it to the model.
    fn decide(&mut self, kind: Kind, human: Option<&Value>, ai: Option<&Value>) -> bool {
        let pointer = pointer(&self.path);
        let accepted = self.accept.contains(&pointer);
        self.conflicts.push(Conflict {
            pointer,
            kind,
            human: human.cloned().unwrap_or(Value::Null),
            ai: ai.cloned().unwrap_or(Value::Null),
            accepted,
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
        for key in human
            .keys()
            .chain(ai.keys().filter(|k| !human.contains_key(*k)))
        {
            self.path.push(key.clone());
            if let Some(value) = self.node(Member::part(key), &s.field(key)) {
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
        let (base, input) = (known(member, s.base), known(member, s.input));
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
            if let Some(value) = self.node(member.element(), &sides) {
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
            || IDENTITY.ordered.contains(member.name)
                && self.decide(Kind::Order, Some(&named(&mine)), Some(&named(&theirs)));
        if theirs_wins {
            weave(theirs, &mine)
        } else {
            weave(mine, &theirs)
        }
    }
}

/// `base` plus the difference between `input` and `ai`.
fn advance(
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
            if let Some(value) = advance(Member::part(key), s.base, s.input, s.ai) {
                out.insert(key.clone(), value);
            }
        }
        return Some(Value::Object(out));
    }
    let Some(theirs) = rows(member.name, ai) else {
        return Some(ai.clone());
    };

    let (before, read) = (known(member, base), known(member, input));
    let earlier: Vec<String> = before.as_ref().map(|r| r.keys.clone()).unwrap_or_default();
    let mut values = HashMap::new();
    for key in theirs.keys.iter().chain(&earlier) {
        let (b, i) = (at(&before, key), at(&read, key));
        let next = advance(member.element(), b, i, theirs.get(key));
        if let Some(value) = next {
            values.insert(key.clone(), identified(member.name, value, theirs.get(key)));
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

/// A member the model changed only in part keeps the names that identify it in the list.
fn identified(name: &str, mut value: Value, source: Option<&Value>) -> Value {
    if let (Some(fields), Some(source), Some(identity)) = (
        value.as_object_mut(),
        source.and_then(Value::as_object),
        IDENTITY.identity.get(name),
    ) {
        for part in identity {
            if let Some(key) = source.get(part) {
                fields.insert(part.clone(), key.clone());
            }
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{Kind, Proposal, person_changes};
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    /// What the model wrote first, as the Studio stored it.
    fn machine() -> Value {
        json!({"id":"app","name":{"en":"Care","de":"Pflege"},"permissions":["data.read"],
            "entities":[{"name":"guides","label":{"en":"Guides"},"fields":[
                {"name":"title","label":{"en":"Title"},"kind":"string"},{"name":"body","label":{"en":"Body"},"kind":"string"}]}],
            "views":[{"id":"main","layout":"form","blocks":[
                {"id":"intro","kind":"text","title":{"en":"Intro","de":"Einleitung"},"text":{"en":"Hello"}},
                {"id":"list","kind":"table","title":{"en":"List"},"geometry":{"x":0,"y":0,"w":6,"h":6}},
                {"id":"form","kind":"form","title":{"en":"Form"},"geometry":{"x":6,"y":0,"w":6,"h":6}}]}],
            "surfaces":[{"id":"main","location":"admin.navigation","label":{"en":"Care"},"actions":["list_guides"]}]})
    }
    /// The same app after a person renamed, moved, reordered and added things.
    fn edited() -> Value {
        let mut m = machine();
        m["views"][0]["blocks"][0]["title"]["de"] = json!("Willkommen");
        m["views"][0]["blocks"][1]["geometry"] = json!({"x":2,"y":4,"w":8,"h":6});
        m["entities"][0]["fields"][0]["label"]["en"] = json!("Headline");
        m["views"].as_array_mut().unwrap().push(
            json!({"id":"help","layout":"stack","blocks":[{"id":"note","kind":"text","title":{"en":"Help"}}]}),
        );
        m
    }
    fn proposal(base: Option<Value>, input: &Value, output: Value) -> Proposal {
        Proposal {
            base,
            input: input.clone(),
            output,
        }
    }
    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }
    fn pointers(conflicts: &[super::Conflict]) -> Vec<(&str, Kind)> {
        conflicts
            .iter()
            .map(|c| (c.pointer.as_str(), c.kind))
            .collect()
    }

    #[test]
    fn a_replaced_view_list_keeps_every_part_a_person_changed() {
        let human = edited();
        // The model answers from its own earlier version: the person's label, position and view are gone.
        let mut output = machine();
        output["views"][0]["blocks"][0]["title"] = json!({"en":"Welcome","de":"Einleitung"});
        output["views"][0]["blocks"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"hint","kind":"text","title":{"en":"Hint"}}));
        let merged = proposal(Some(machine()), &human, output).merge(&human, &none(), false);
        let blocks = &merged.manifest["views"][0]["blocks"];
        // The person's German title and position stay, the model's English title and new block arrive.
        assert_eq!(
            blocks[0]["title"],
            json!({"en":"Welcome","de":"Willkommen"})
        );
        assert_eq!(
            blocks[1]["geometry"],
            human["views"][0]["blocks"][1]["geometry"]
        );
        assert_eq!(blocks[3]["id"], "hint");
        assert_eq!(merged.manifest["views"][1], human["views"][1]);
        assert_eq!(merged.manifest["entities"], human["entities"]);
        assert_eq!(
            pointers(&merged.conflicts),
            [
                ("/entities/guides/fields/title/label/en", Kind::Changed),
                ("/views/main/blocks/intro/title/de", Kind::Changed),
                ("/views/main/blocks/list/geometry", Kind::Changed),
                ("/views/help", Kind::Removed),
            ]
        );
        assert_eq!(merged.conflicts[2].human, json!({"x":2,"y":4,"w":8,"h":6}));
        assert_eq!(merged.conflicts[2].ai, json!({"x":0,"y":0,"w":6,"h":6}));
    }

    #[test]
    fn the_reviewer_can_give_single_places_to_the_model() {
        let human = edited();
        let accept = ["/views/help", "/views/main/blocks/list/geometry"]
            .map(String::from)
            .into();
        let merged = proposal(Some(machine()), &human, machine()).merge(&human, &accept, false);
        assert_eq!(merged.manifest["views"].as_array().unwrap().len(), 1);
        assert_eq!(
            merged.manifest["views"][0]["blocks"][1]["geometry"],
            json!({"x":0,"y":0,"w":6,"h":6})
        );
        assert_eq!(
            merged.manifest["views"][0]["blocks"][0]["title"]["de"],
            "Willkommen"
        );
        assert_eq!(merged.conflicts.iter().filter(|c| c.accepted).count(), 2);
    }

    #[test]
    fn person_ownership_survives_a_second_and_third_iteration() {
        let human = edited();
        let mut output = human.clone();
        output["views"][0]["blocks"][0]["text"]["en"] = json!("Hello again");
        let first = proposal(Some(machine()), &human, output);
        let accepted = first.merge(&human, &none(), false);
        assert!(accepted.conflicts.is_empty());
        // The stored version now contains the person's work. Taking it as the base would hand it to the model.
        let base = first.next_base().unwrap();
        assert_ne!(base, accepted.manifest);
        let compose = proposal(Some(base), &accepted.manifest, machine());
        let second = compose.merge(&accepted.manifest, &none(), false);
        assert_eq!(second.manifest["views"][1], human["views"][1]);
        assert_eq!(
            second.manifest["views"][0]["blocks"][0]["title"]["de"],
            "Willkommen"
        );
        assert_eq!(
            second.manifest["views"][0]["blocks"][0]["text"]["en"],
            "Hello"
        );
        let third = proposal(compose.next_base(), &second.manifest, machine()).merge(
            &second.manifest,
            &none(),
            false,
        );
        assert_eq!(third.manifest["views"], second.manifest["views"]);
        assert_eq!(third.manifest["entities"], human["entities"]);
    }

    #[test]
    fn deletions_stay_deleted_and_unknown_provenance_belongs_to_the_person() {
        let mut human = machine();
        human["views"][0]["blocks"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        let merged = proposal(Some(machine()), &human, machine()).merge(&human, &none(), false);
        assert_eq!(merged.manifest, human);
        assert_eq!(
            pointers(&merged.conflicts),
            [("/views/main/blocks/intro", Kind::Restored)]
        );
        // No earlier version is known: additions arrive, replacements ask.
        let mut output = machine();
        output["name"]["en"] = json!("Renamed");
        output["settings"] = json!([{"key":"region"}]);
        let first = proposal(None, &human, output);
        let merged = first.merge(&human, &none(), false);
        assert_eq!(merged.manifest["name"]["en"], "Care");
        assert_eq!(merged.manifest["settings"][0]["key"], "region");
        assert_eq!(
            merged.manifest["views"][0]["blocks"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(pointers(&merged.conflicts), [("/name/en", Kind::Changed)]);
        // Only what the model wrote is machine-written afterwards.
        let base = first.next_base().unwrap();
        assert_eq!(base["settings"][0]["key"], "region");
        assert_eq!(base["views"][0]["blocks"][0]["id"], "intro");
        assert_eq!(base["views"][0]["blocks"].as_array().unwrap().len(), 1);
        assert!(base.get("entities").is_none());
    }

    #[test]
    fn order_is_the_persons_only_where_a_person_chose_it() {
        let turn = |m: &Value, from: usize, to: usize| {
            let mut m = m.clone();
            let blocks = m["views"][0]["blocks"].as_array_mut().unwrap();
            let block = blocks.remove(from);
            blocks.insert(to, block);
            m
        };
        let ids = |m: &Value| -> Vec<String> {
            m["views"][0]["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b["id"].as_str().unwrap().into())
                .collect()
        };
        // Untouched order: the model may change it.
        let merged = proposal(Some(machine()), &machine(), turn(&machine(), 2, 0)).merge(
            &machine(),
            &none(),
            false,
        );
        assert_eq!(ids(&merged.manifest), ["form", "intro", "list"]);
        assert!(merged.conflicts.is_empty());
        // The person moved the form up; the model wants the list first.
        let human = turn(&machine(), 2, 0);
        let change = proposal(Some(machine()), &human, turn(&human, 2, 0));
        let merged = change.merge(&human, &none(), false);
        assert_eq!(ids(&merged.manifest), ["form", "intro", "list"]);
        assert_eq!(
            pointers(&merged.conflicts),
            [("/views/main/blocks", Kind::Order)]
        );
        let accept = ["/views/main/blocks".to_string()].into();
        assert_eq!(
            ids(&change.merge(&human, &accept, false).manifest),
            ["list", "form", "intro"]
        );
    }

    #[test]
    fn a_later_edit_merges_the_same_proposal_again() {
        let input = machine();
        let mut output = machine();
        output["views"][0]["blocks"][0]["title"]["en"] = json!("Model title");
        output["views"][0]["blocks"][1]["title"]["en"] = json!("Model list");
        let stale = proposal(Some(machine()), &input, output);
        let mut now = input.clone();
        now["views"][0]["blocks"][0]["title"]["en"] = json!("Typed meanwhile");
        now["views"][0]["blocks"][2]["title"]["en"] = json!("Typed form");
        let merged = stale.merge(&now, &none(), false);
        let title = |n: usize| merged.manifest["views"][0]["blocks"][n]["title"]["en"].clone();
        assert_eq!(
            [title(0), title(1), title(2)],
            ["Typed meanwhile", "Model list", "Typed form"]
        );
        assert_eq!(
            pointers(&merged.conflicts),
            [("/views/main/blocks/intro/title/en", Kind::Changed)]
        );
    }

    #[test]
    fn the_cautious_merge_reports_every_removal() {
        let mut output = machine();
        output["views"] = json!([]);
        let change = proposal(Some(machine()), &machine(), output);
        assert_eq!(
            change.merge(&machine(), &none(), false).manifest["views"],
            json!([])
        );
        let merged = change.merge(&machine(), &none(), true);
        assert_eq!(merged.manifest, machine());
        assert_eq!(
            pointers(&merged.conflicts),
            [("/views/main", Kind::Removed)]
        );
    }

    #[test]
    fn untouched_sides_pass_through_for_every_bundled_app() {
        let apps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions/apps");
        let mut seen = 0;
        for entry in std::fs::read_dir(apps).unwrap() {
            let Ok(text) = std::fs::read_to_string(entry.unwrap().path().join("manifest.json"))
            else {
                continue;
            };
            let app: Value = serde_json::from_str(&text).unwrap();
            let mut other = app.clone();
            other["name"] = json!({"en":"Other"});
            for list in ["views", "entities", "actions", "surfaces"] {
                if let Some(rows) = other.get_mut(list).and_then(Value::as_array_mut) {
                    rows.reverse();
                }
            }
            // The model changed nothing: the person's version is the result, whatever the base.
            for base in [None, Some(app.clone()), Some(json!({}))] {
                let merged = proposal(base, &app, app.clone()).merge(&other, &none(), false);
                assert_eq!(merged.manifest, other, "{}", app["id"]);
                assert!(merged.conflicts.is_empty());
            }
            // The person changed nothing: the model's version is the result and becomes the next base.
            let change = proposal(Some(app.clone()), &app, other.clone());
            let merged = change.merge(&app, &none(), false);
            assert_eq!(merged.manifest, other, "{}", app["id"]);
            assert!(merged.conflicts.is_empty() && person_changes(&app, &app).is_empty());
            assert_eq!(change.next_base().unwrap(), other, "{}", app["id"]);
            seen += 1;
        }
        assert!(seen > 30, "{seen}");
    }

    #[test]
    fn the_places_a_person_changed_are_named_for_the_model() {
        assert_eq!(
            person_changes(&machine(), &edited()),
            [
                "/entities/guides/fields/title/label/en",
                "/views/main/blocks/intro/title/de",
                "/views/main/blocks/list/geometry",
                "/views/help",
            ]
        );
    }
}
