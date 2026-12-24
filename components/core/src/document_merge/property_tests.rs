//! Properties of the shared merge on generated pages and arbitrary documents: a change only one side made
//! arrives, a conflict appears exactly where both sides changed the same place, separate proposals may come in
//! any order and merging again changes nothing.
use super::{Decided, DocumentKind, Kind, Merged, Side, Started, ThreeWay, meet};
use proptest::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

const BLOCKS: [&str; 4] = ["hero", "usp", "story", "legal"];
/// The places of one section and of the page around the sections.
const PARTS: [&str; 5] = [
    "/text/en",
    "/text/de",
    "/image",
    "/style/base/padding",
    "/link/target",
];
const PAGE: [&str; 5] = [
    "/title/en",
    "/title/de",
    "/theme/accent",
    "/theme/radius",
    "/theme/chrome/announcement/de",
];

/// Who changed a place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Who {
    Nobody,
    Human,
    Ai,
    /// Both wrote the same.
    Same,
    /// Both wrote something else.
    Both,
}
fn who() -> impl Strategy<Value = Who> {
    prop::sample::select(vec![
        Who::Nobody,
        Who::Nobody,
        Who::Human,
        Who::Ai,
        Who::Same,
        Who::Both,
    ])
}
/// Who removed a section.
fn removal() -> impl Strategy<Value = Who> {
    prop::sample::select(vec![
        Who::Nobody,
        Who::Nobody,
        Who::Human,
        Who::Ai,
        Who::Same,
    ])
}

/// One generated history of a page: who changed each place, who removed which section and where each side
/// added its own section.
#[derive(Clone, Debug)]
struct Edits {
    parts: Vec<Who>,
    page: Vec<Who>,
    removed: Vec<Who>,
    human_adds: Option<usize>,
    ai_adds: Option<usize>,
}
fn edits() -> impl Strategy<Value = Edits> {
    (
        prop::collection::vec(who(), BLOCKS.len() * PARTS.len()),
        prop::collection::vec(who(), PAGE.len()),
        prop::collection::vec(removal(), BLOCKS.len()),
        prop::option::of(0..BLOCKS.len()),
        prop::option::of(0..BLOCKS.len()),
    )
        .prop_map(|(parts, page, removed, human_adds, ai_adds)| Edits {
            parts,
            page,
            removed,
            human_adds,
            ai_adds,
        })
}

fn base() -> Value {
    let blocks: Vec<Value> = BLOCKS
        .iter()
        .map(|id| {
            json!({"id":id,"kind":"text","text":{"en":"base","de":"base"},"image":"base",
                "style":{"base":{"padding":"base"}},"link":{"kind":"page","target":"base"}})
        })
        .collect();
    json!({"slug":"home","title":{"en":"base","de":"base"},"content":{"blocks":blocks},
        "theme":{"accent":"base","radius":"base","chrome":{"announcement":{"de":"base"}}}})
}
fn blocks(page: &mut Value) -> &mut Vec<Value> {
    page.pointer_mut("/content/blocks")
        .and_then(Value::as_array_mut)
        .expect("page sections")
}
fn set(value: &mut Value, pointer: &str, text: &str) {
    *value.pointer_mut(pointer).expect(pointer) = json!(text);
}
/// The page one side has after its share of the edits.
fn side(edits: &Edits, human: bool) -> Value {
    let mut page = base();
    let wrote = |who: Who| match who {
        Who::Nobody => None,
        Who::Same => Some("same"),
        Who::Both => Some(if human { "human" } else { "ai" }),
        Who::Human => human.then_some("human"),
        Who::Ai => (!human).then_some("ai"),
    };
    for (n, who) in edits.parts.iter().enumerate() {
        if let Some(text) = wrote(*who) {
            let block = &mut blocks(&mut page)[n / PARTS.len()];
            set(block, PARTS[n % PARTS.len()], text);
        }
    }
    for (place, who) in PAGE.iter().zip(&edits.page) {
        if let Some(text) = wrote(*who) {
            set(&mut page, place, text);
        }
    }
    let (added, name) = if human {
        (edits.human_adds, "by_person")
    } else {
        (edits.ai_adds, "by_ai")
    };
    if let Some(at) = added {
        blocks(&mut page).insert(at + 1, json!({"id":name,"kind":"text","text":{"en":name}}));
    }
    let gone = |id: &Value| {
        BLOCKS.iter().zip(&edits.removed).any(|(name, who)| {
            id == name && (*who == Who::Same || *who == if human { Who::Human } else { Who::Ai })
        })
    };
    blocks(&mut page).retain(|block| !gone(&block["id"]));
    page
}

/// What the rules of the merge say about one history: the conflicts and the value at every place.
struct Expected {
    conflicts: BTreeSet<String>,
    values: Vec<(String, Option<String>)>,
}
fn expected(edits: &Edits) -> Expected {
    let mut conflicts = BTreeSet::new();
    let mut values = vec![];
    let value = |who: Who| match who {
        Who::Nobody => "base",
        Who::Same => "same",
        Who::Ai => "ai",
        Who::Human | Who::Both => "human",
    };
    for (place, who) in PAGE.iter().zip(&edits.page) {
        values.push((place.to_string(), Some(value(*who).into())));
        if *who == Who::Both {
            conflicts.insert(place.to_string());
        }
    }
    for (b, name) in BLOCKS.iter().enumerate() {
        let own = &edits.parts[b * PARTS.len()..(b + 1) * PARTS.len()];
        let touched = |who: Who| own.iter().any(|w| [who, Who::Same, Who::Both].contains(w));
        let block = format!("/content/blocks/{name}");
        let kept = match edits.removed[b] {
            Who::Human => {
                if touched(Who::Ai) {
                    conflicts.insert(block.clone());
                }
                false
            }
            Who::Ai => {
                if touched(Who::Human) {
                    conflicts.insert(block.clone());
                }
                touched(Who::Human)
            }
            Who::Same => false,
            _ => true,
        };
        for (part, who) in PARTS.iter().zip(own) {
            let pointer = format!("{block}{part}");
            if !kept {
                values.push((pointer, None));
                continue;
            }
            if edits.removed[b] == Who::Ai {
                // The section stays as the person left it.
                let text = if *who == Who::Ai { "base" } else { value(*who) };
                values.push((pointer, Some(text.into())));
                continue;
            }
            if *who == Who::Both {
                conflicts.insert(pointer.clone());
            }
            values.push((pointer, Some(value(*who).into())));
        }
    }
    Expected { conflicts, values }
}

/// Reads a place by the identity of its section, as the conflict pointers name it.
fn read(page: &Value, pointer: &str) -> Option<String> {
    let Some(rest) = pointer.strip_prefix("/content/blocks/") else {
        return page.pointer(pointer)?.as_str().map(str::to_string);
    };
    let (id, part) = rest.split_once('/')?;
    let block = page
        .pointer("/content/blocks")?
        .as_array()?
        .iter()
        .find(|block| block["id"] == id)?;
    block
        .pointer(&format!("/{part}"))?
        .as_str()
        .map(str::to_string)
}
fn merge(base: &Value, human: &Value, ai: &Value, accept: &BTreeSet<String>) -> Merged {
    ThreeWay {
        base: Some(base),
        input: base,
        output: ai,
    }
    .merge(DocumentKind::Page.shape(), human, accept, false)
}
fn plain(base: &Value, human: &Value, ai: &Value) -> Merged {
    merge(base, human, ai, &BTreeSet::new())
}
fn pointers(merged: &Merged) -> BTreeSet<String> {
    merged.conflicts.iter().map(|c| c.pointer.clone()).collect()
}

/// The page after one section moved into a column.
fn moved(mut page: Value, section: Option<usize>) -> Value {
    let list = blocks(&mut page);
    let at = section.and_then(|n| list.iter().position(|block| block["id"] == BLOCKS[n]));
    if let Some(at) = at {
        let section = list.remove(at);
        list.push(json!({"id":"pair","kind":"columns","cells":[{"id":"left","blocks":[section]}]}));
    }
    page
}
/// What a page has to be for its owner: at most five sections, each of them once.
fn works(page: &Value) -> bool {
    let Some(list) = page.pointer("/content/blocks").and_then(Value::as_array) else {
        return false;
    };
    let inner = |block: &Value| block["cells"][0]["blocks"].as_array().cloned();
    let all: Vec<Value> = list
        .iter()
        .chain(&list.iter().filter_map(inner).flatten().collect::<Vec<_>>())
        .map(|block| block["id"].clone())
        .collect();
    let names: BTreeSet<String> = all.iter().map(Value::to_string).collect();
    names.len() == all.len() && list.len() <= 5
}

/// Documents of any form over the names the tables know, so that lists, whole members and terms all occur.
fn document() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        (0_i64..3).prop_map(Value::from),
        (0_u8..3).prop_map(|n| json!(f64::from(n))),
        prop::sample::select(vec!["a", "b", "c"]).prop_map(Value::from),
    ];
    leaf.prop_recursive(4, 40, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
            prop::collection::vec(
                (
                    prop::sample::select(vec![
                        "content",
                        "blocks",
                        "id",
                        "kind",
                        "text",
                        "price",
                        "currency",
                        "navigation",
                        "target",
                        "brand",
                        "products",
                    ]),
                    inner
                ),
                0..5
            )
            .prop_map(|fields| Value::Object(
                fields
                    .into_iter()
                    .map(|(name, value)| (name.to_string(), value))
                    .collect::<Map<_, _>>()
            )),
        ]
    })
}

/// A price as four members of which each side may change any; the numbers also differ only in form.
fn price() -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec![json!(10), json!(10.0), json!("10.00"), json!(12)]),
        prop::sample::select(vec!["EUR", "USD"]),
        prop::sample::select(vec![json!(19), json!(19.0), json!(7)]),
        prop::sample::select(vec!["A", "B"]),
    )
        .prop_map(|(amount, currency, tax, label)| {
            json!({"unitPrice":amount,"currency":currency,"taxRate":tax,"label":label})
        })
}
fn terms(value: &Value) -> [&Value; 3] {
    [&value["unitPrice"], &value["currency"], &value["taxRate"]]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn a_conflict_appears_exactly_where_both_sides_changed_a_place_and_nothing_else_is_lost(edits in edits()) {
        let (human, ai) = (side(&edits, true), side(&edits, false));
        let merged = plain(&base(), &human, &ai);
        let expected = expected(&edits);
        prop_assert_eq!(pointers(&merged), expected.conflicts);
        for (place, value) in &expected.values {
            prop_assert_eq!(&read(&merged.document, place), value, "{}", place);
        }
        // Both sides' own sections arrive once.
        for (name, added) in [("by_person", edits.human_adds), ("by_ai", edits.ai_adds)] {
            let count = blocks(&mut merged.document.clone()).iter().filter(|b| b["id"] == name).count();
            prop_assert_eq!(count, usize::from(added.is_some()));
        }
    }

    #[test]
    fn merging_again_changes_nothing_and_the_same_work_on_both_sides_never_conflicts(edits in edits()) {
        let (human, ai) = (side(&edits, true), side(&edits, false));
        let once = plain(&base(), &human, &ai);
        let twice = plain(&base(), &once.document, &ai);
        prop_assert_eq!(&twice.document, &once.document);
        prop_assert_eq!(pointers(&twice), pointers(&once));
        let settled = plain(&base(), &once.document, &once.document);
        prop_assert_eq!(settled.document, once.document);
        prop_assert!(settled.conflicts.is_empty());
    }

    #[test]
    fn every_conflict_given_to_the_model_takes_its_value_and_only_there(edits in edits()) {
        let (human, ai) = (side(&edits, true), side(&edits, false));
        let kept = plain(&base(), &human, &ai);
        let accept = pointers(&kept);
        let given = merge(&base(), &human, &ai, &accept);
        prop_assert!(given.conflicts.iter().all(|c| c.accepted));
        prop_assert_eq!(given.open().count(), 0);
        for (place, value) in expected(&edits).values {
            let block = place.split('/').take(4).collect::<Vec<_>>().join("/");
            let from_ai = accept.contains(&place) || accept.contains(&block);
            let now = read(&given.document, &place);
            prop_assert_eq!(now, if from_ai { read(&ai, &place) } else { value }, "{}", place);
        }
    }

    /// Whatever a person answers, a few questions settle the page: it works, and nothing is asked twice.
    #[test]
    fn every_review_ends_with_a_page_that_works(
        edits in edits(),
        person in prop::option::of(0..BLOCKS.len()),
        model in prop::option::of(0..BLOCKS.len()),
        answers in prop::collection::vec(any::<bool>(), 1..12),
    ) {
        let (human, ai) = (moved(side(&edits, true), person), moved(side(&edits, false), model));
        let base = base();
        let started = Started { base: &base, proposed: &ai };
        let mut decided = Decided { revision: 1, ..Decided::default() };
        let mut asked = BTreeSet::new();
        let page = loop {
            let (page, conflicts, open) = meet(DocumentKind::Page.shape(), started, &human, 1, Some(&decided), works);
            if !open {
                break page;
            }
            let places: Vec<String> = conflicts.into_iter().map(|c| c.pointer).collect();
            prop_assert!(asked.insert(places.clone()) && asked.len() < 4, "{:?}", asked);
            // The review sends a side for the places it shows and forgets all others.
            decided.decisions = places
                .into_iter()
                .zip(answers.iter().cycle())
                .map(|(place, ai)| (place, if *ai { Side::Ai } else { Side::Mine }))
                .collect();
        };
        prop_assert!(works(&page), "{}", page);
    }

    /// Two proposals for the same page that touch separate places may be applied in either order.
    #[test]
    fn separate_proposals_give_the_same_page_in_any_order(edits in edits(), person in who()) {
        // Each changed place belongs to one of the two proposals; the person's heading belongs to neither.
        let mut edits = edits;
        for who in edits.parts.iter_mut().chain(&mut edits.page).chain(&mut edits.removed) {
            if matches!(who, Who::Both | Who::Same) {
                *who = Who::Nobody;
            }
        }
        for b in 0..BLOCKS.len() {
            let own = &mut edits.parts[b * PARTS.len()..(b + 1) * PARTS.len()];
            if edits.removed[b] != Who::Nobody {
                own.fill(Who::Nobody);
            }
        }
        if edits.human_adds == edits.ai_adds {
            edits.ai_adds = None;
        }
        let (first, second) = (side(&edits, true), side(&edits, false));
        let mut human = base();
        if person != Who::Nobody {
            set(&mut human, "/theme/chrome/announcement/de", "typed");
        }
        edits.page[4] = Who::Nobody;
        let (mut first, mut second) = (first, second);
        for page in [&mut first, &mut second] {
            set(page, "/theme/chrome/announcement/de", "base");
        }
        let apply = |x: &Value, y: &Value| {
            let once = plain(&base(), &human, x);
            let twice = plain(&base(), &once.document, y);
            (twice.document, once.conflicts.len() + twice.conflicts.len())
        };
        let (one, other) = (apply(&first, &second), apply(&second, &first));
        prop_assert_eq!(one.1 + other.1, 0);
        let sorted = |page: &Value| {
            let mut page = page.clone();
            blocks(&mut page).sort_by_key(|b| b["id"].to_string());
            page
        };
        prop_assert_eq!(sorted(&one.0), sorted(&other.0));
        // Sections both proposals left where they were keep their order; each new one follows its neighbour.
        let kept = |page: &Value| {
            blocks(&mut page.clone())
                .iter()
                .map(|b| b["id"].to_string())
                .filter(|id| !id.contains("by_"))
                .collect::<Vec<_>>()
        };
        prop_assert_eq!(kept(&one.0), kept(&other.0));
        prop_assert_eq!(read(&one.0, "/theme/chrome/announcement/de"), read(&human, "/theme/chrome/announcement/de"));
    }

    #[test]
    fn a_price_is_taken_from_one_side_whole_or_a_person_decides(base in price(), human in price(), ai in price()) {
        let sides = ThreeWay { base: Some(&base), input: &base, output: &ai };
        for shape in [DocumentKind::Record, DocumentKind::App, DocumentKind::Flow].map(DocumentKind::shape) {
            let merged = sides.merge(shape, &human, &BTreeSet::new(), false);
            let (person, model) = (terms(&human) != terms(&base), terms(&ai) != terms(&base));
            let now = terms(&merged.document);
            if person && model {
                prop_assert_eq!(now, terms(&human));
                // Every model value that is not already the person's is shown, also when only its form differs.
                let open = ["unitPrice", "currency", "taxRate"]
                    .into_iter()
                    .filter(|name| ai[*name] != base[*name] && ai[*name] != human[*name])
                    .map(|name| format!("/{name}"))
                    .collect::<BTreeSet<_>>();
                let found = merged.conflicts.iter().filter(|c| c.terms).map(|c| c.pointer.clone()).collect::<BTreeSet<_>>();
                prop_assert_eq!(found, open);
            } else {
                prop_assert_eq!(now, terms(if model { &ai } else { &human }));
                prop_assert!(merged.conflicts.iter().all(|c| !c.terms));
            }
            // What is no term stays an ordinary place.
            let label = merged.conflicts.iter().any(|c| c.pointer == "/label");
            prop_assert_eq!(label, human["label"] != base["label"] && ai["label"] != base["label"] && human["label"] != ai["label"]);
        }
    }

    /// With terms waiting, no price moves without a decision, and everything that is no term arrives as without it.
    #[test]
    fn a_price_of_the_other_side_waits_and_the_rest_arrives(base in price(), human in price(), ai in price()) {
        let sides = ThreeWay { base: Some(&base), input: &base, output: &ai };
        let shape = DocumentKind::Record.shape();
        let quick = sides.merge(shape, &human, &BTreeSet::new(), false);
        let shape = shape.with_terms_waiting();
        let merged = sides.merge(&shape, &human, &BTreeSet::new(), false);
        prop_assert_eq!(terms(&merged.document), terms(&human));
        prop_assert_eq!(&merged.document["label"], &quick.document["label"]);
        let open = ["unitPrice", "currency", "taxRate"]
            .into_iter()
            .filter(|name| ai[*name] != base[*name] && ai[*name] != human[*name])
            .map(|name| format!("/{name}"))
            .collect::<BTreeSet<_>>();
        let found = merged.conflicts.iter().filter(|c| c.terms).map(|c| c.pointer.clone()).collect::<BTreeSet<_>>();
        prop_assert_eq!(&found, &open);
        // Given all of them, the document is what the other side wrote there.
        let given = sides.merge(&shape, &human, &open, false);
        for name in ["unitPrice", "currency", "taxRate"] {
            let taken = open.contains(&format!("/{name}"));
            prop_assert_eq!(&given.document[name], if taken { &ai[name] } else { &human[name] });
        }
    }

    /// Whatever the documents look like, a merge in which terms wait never takes a document that holds another term.
    #[test]
    fn a_term_in_any_document_waits(base in document(), other in document()) {
        for kind in [DocumentKind::Page, DocumentKind::App, DocumentKind::Record] {
            let shape = kind.shape().with_terms_waiting();
            let sides = ThreeWay { base: Some(&base), input: &base, output: &other };
            let merged = sides.merge(&shape, &base, &BTreeSet::new(), false);
            if shape.holds_term(&base) || shape.holds_term(&other) {
                prop_assert!(merged.conflicts.iter().all(|c| c.terms));
            } else {
                prop_assert_eq!(&merged.document, &other);
            }
            if merged.conflicts.is_empty() {
                prop_assert_eq!(&merged.document, &other);
            }
        }
    }

    /// Whatever the documents look like: an untouched side takes the other, and merging again is stable.
    #[test]
    fn any_document_passes_through_when_one_side_changed_nothing(base in document(), other in document()) {
        for kind in [DocumentKind::Page, DocumentKind::App, DocumentKind::Flow, DocumentKind::Record] {
            let merge = |human: &Value, ai: &Value| {
                ThreeWay { base: Some(&base), input: &base, output: ai }
                    .merge(kind.shape(), human, &BTreeSet::new(), false)
            };
            for merged in [merge(&base, &other), merge(&other, &base), merge(&other, &other)] {
                prop_assert_eq!(&merged.document, &other);
                prop_assert!(merged.conflicts.is_empty());
            }
        }
    }

    #[test]
    fn any_merged_document_is_a_fixed_point(base in document(), human in document(), ai in document()) {
        for kind in [DocumentKind::Page, DocumentKind::App, DocumentKind::Record] {
            let merge = |human: &Value| {
                ThreeWay { base: Some(&base), input: &base, output: &ai }
                    .merge(kind.shape(), human, &BTreeSet::new(), false)
            };
            let once = merge(&human);
            let twice = merge(&once.document);
            prop_assert_eq!(&twice.document, &once.document);
            // A conflict names two values; a member one side left out stands beside an explicit null as null.
            for conflict in &once.conflicts {
                prop_assert!(conflict.kind == Kind::Order || conflict.human != conflict.ai || conflict.ai.is_null());
            }
        }
    }
}
