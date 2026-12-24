//! The merge of an app definition: the shared three-way merge with the table of an app Manifest. A person's
//! value always stays; every place where the model wanted something else becomes a conflict the reviewer decides.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_core::document_merge::{self as shared, DocumentKind, ThreeWay};
pub use veyndo_core::document_merge::{Conflict, Kind};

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
    fn sides(&self) -> ThreeWay<'_> {
        ThreeWay {
            base: self.base.as_ref(),
            input: &self.input,
            output: &self.output,
        }
    }

    /// Merges the model's change into what the person has now. `accept` holds the pointers the reviewer gave to
    /// the model; `keep_removed` also keeps members the model dropped that no person had touched.
    pub fn merge(&self, human: &Value, accept: &BTreeSet<String>, keep_removed: bool) -> Merged {
        let merged = self
            .sides()
            .merge(DocumentKind::App.shape(), human, accept, keep_removed);
        Merged {
            manifest: merged.document,
            conflicts: merged.conflicts,
        }
    }

    /// What the next proposal has to regard as machine-written: the previous base plus only the model's own
    /// changes. A person's value that the model merely repeated stays the person's.
    pub fn next_base(&self) -> Option<Value> {
        self.sides().next_base(DocumentKind::App.shape())
    }
}

/// The places where a person's definition differs from the machine-written base.
pub fn person_changes(base: &Value, human: &Value) -> Vec<String> {
    shared::person_changes(DocumentKind::App.shape(), base, human)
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
