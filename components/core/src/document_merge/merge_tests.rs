//! The merge for each kind of document: what is one place, what a person decides and what stays valid together.
use super::{DocumentKind, Kind, Merged, Side, merge};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn plain(kind: DocumentKind, base: &Value, human: &Value, ai: &Value) -> Merged {
    merge(kind.shape(), base, human, ai, &BTreeMap::new(), |_| true)
}
fn places(merged: &Merged) -> Vec<(&str, Kind)> {
    merged
        .conflicts
        .iter()
        .map(|c| (c.pointer.as_str(), c.kind))
        .collect()
}
/// A copy with single places replaced.
fn with(value: &Value, changes: &[(&str, Value)]) -> Value {
    let mut value = value.clone();
    for (pointer, next) in changes {
        *value.pointer_mut(pointer).expect(pointer) = next.clone();
    }
    value
}

fn home() -> Value {
    json!({"slug":"home","title":{"en":"Home"},"content":{"blocks":[
        {"id":"hero","kind":"image","text":{"en":"Spring","de":"Frühling"},"image":"/media/demo/a.jpg",
            "link":{"kind":"page","target":"sale","label":{"en":"Shop"}}},
        {"id":"pair","kind":"columns","cells":[
            {"id":"left","span":{"base":3},"blocks":[{"id":"story","kind":"text","text":{"en":"Story"}}]},
            {"id":"right","span":{"base":3},"blocks":[]}]},
        {"id":"contact","kind":"form","fields":[{"id":"mail","kind":"email","required":true,"label":{"en":"Mail"}}]}]},
        "theme":{"accent":"#112233","brand":{"colors":{"bg":"#ffffff","text":"#000000"}},
            "chrome":{"navigation":[{"kind":"page","target":"about","label":{"en":"About"}},
                {"kind":"category","target":"lamps","label":{"en":"Lamps"}}]}}})
}

#[test]
fn a_page_merges_sections_columns_forms_navigation_and_theme_by_their_names() {
    let base = home();
    let human = with(
        &base,
        &[
            ("/content/blocks/0/text/en", json!("Our spring")),
            ("/content/blocks/1/cells/0/span/base", json!(4)),
            ("/theme/chrome/navigation/1/label/en", json!("Lights")),
        ],
    );
    let mut ai = with(
        &base,
        &[
            ("/content/blocks/0/text/de", json!("Neu im Frühling")),
            (
                "/content/blocks/1/cells/0/blocks/0/text/en",
                json!("Told anew"),
            ),
            ("/content/blocks/2/fields/0/label/en", json!("Your e-mail")),
            ("/theme/accent", json!("#445566")),
        ],
    );
    ai.pointer_mut("/theme/chrome/navigation")
        .and_then(Value::as_array_mut)
        .unwrap()
        .insert(
            0,
            json!({"kind":"url","target":"/blog","label":{"en":"Blog"}}),
        );
    let merged = plain(DocumentKind::Page, &base, &human, &ai);
    assert_eq!(places(&merged), []);
    let at = |pointer: &str| merged.document.pointer(pointer).unwrap().clone();
    assert_eq!(
        at("/content/blocks/0/text"),
        json!({"en":"Our spring","de":"Neu im Frühling"})
    );
    assert_eq!(at("/content/blocks/1/cells/0/span/base"), 4);
    assert_eq!(
        at("/content/blocks/1/cells/0/blocks/0/text/en"),
        "Told anew"
    );
    assert_eq!(at("/content/blocks/2/fields/0/label/en"), "Your e-mail");
    assert_eq!(at("/theme/accent"), "#445566");
    assert_eq!(at("/theme/chrome/navigation/0/target"), "/blog");
    assert_eq!(at("/theme/chrome/navigation/2/label/en"), "Lights");
}

#[test]
fn a_section_that_became_another_kind_and_a_brand_are_one_place() {
    let base = home();
    let human = with(
        &base,
        &[
            ("/content/blocks/0/text/en", json!("Our spring")),
            ("/content/blocks/0/link/target", json!("new")),
            ("/theme/brand/colors/text", json!("#111111")),
        ],
    );
    let ai = with(
        &base,
        &[
            ("/content/blocks/0/kind", json!("products")),
            ("/theme/brand/colors/bg", json!("#eeeeee")),
        ],
    );
    let merged = plain(DocumentKind::Page, &base, &human, &ai);
    assert_eq!(
        places(&merged),
        [
            ("/content/blocks/hero", Kind::Changed),
            ("/theme/brand", Kind::Changed)
        ]
    );
    assert_eq!(merged.document, human);
    // A button that points elsewhere keeps its label from the same side.
    let link = with(
        &base,
        &[(
            "/content/blocks/0/link",
            json!({"kind":"url","target":"/x","label":{"en":"Go"}}),
        )],
    );
    let merged = plain(DocumentKind::Page, &base, &human, &link);
    assert_eq!(
        places(&merged),
        [("/content/blocks/hero/link", Kind::Changed)]
    );
}

fn flow() -> Value {
    json!({"name":{"en":"Thanks"},"active":true,"event":"order.placed","condition":{"type":"alwaysValid"},
        "action":"pipeline","instruction":{},"locale":"en-GB","pipeline":{"entry":"wait","nodes":[
            {"kind":"delay","id":"wait","seconds":60,"next":"mail"},
            {"kind":"action","id":"mail","action":"email","config":{"subject":{"en":"Thanks"},"text":{"en":"Hello"}},"next":null}]}})
}
/// Whether every step but the first is named by another one, as the flow owner requires it.
fn reachable(flow: &Value) -> bool {
    let pipeline = &flow["pipeline"];
    let nodes = pipeline["nodes"].as_array().unwrap();
    nodes.iter().all(|node| {
        pipeline["entry"] == node["id"] || nodes.iter().any(|other| other["next"] == node["id"])
    })
}

#[test]
fn a_flow_merges_step_by_step_and_never_into_a_graph_with_a_lost_step() {
    let base = flow();
    let human = with(
        &base,
        &[(
            "/pipeline/nodes/1/config/subject/en",
            json!("Thank you so much"),
        )],
    );
    let ai = with(
        &base,
        &[
            ("/pipeline/nodes/0/seconds", json!(3600)),
            ("/pipeline/nodes/1/config/text/en", json!("Dear customer")),
        ],
    );
    let merged = plain(DocumentKind::Flow, &base, &human, &ai);
    assert_eq!(places(&merged), []);
    let nodes = &merged.document["pipeline"]["nodes"];
    assert_eq!(nodes[0]["seconds"], 3600);
    assert_eq!(
        nodes[1]["config"],
        json!({"subject":{"en":"Thank you so much"},"text":{"en":"Dear customer"}})
    );
    // Both put a step behind the delay. Only one of them can follow, so the graph is decided as a whole.
    let insert = |id: &str| {
        let mut flow = with(&base, &[("/pipeline/nodes/0/next", json!(id))]);
        flow["pipeline"]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"action","id":id,"action":"tag","config":{},"next":"mail"}));
        flow
    };
    let (human, ai) = (insert("mine"), insert("theirs"));
    let both = |accept: &[&str]| {
        let accept = accept.iter().map(|p| (p.to_string(), Side::Ai)).collect();
        merge(
            DocumentKind::Flow.shape(),
            &base,
            &human,
            &ai,
            &accept,
            reachable,
        )
    };
    let merged = both(&[]);
    assert_eq!(places(&merged), [("/pipeline", Kind::Changed)]);
    assert_eq!(merged.document, human);
    assert_eq!(both(&["/pipeline"]).document, ai);
}

#[test]
fn a_rule_condition_is_one_place_and_a_campaign_takes_its_price_from_one_side() {
    let base = json!({"name":{"en":"Large cart"},"active":true,
        "condition":{"type":"cartCartAmount","operator":">=","amount":100.0}});
    let human = with(
        &base,
        &[
            ("/name/en", json!("Big cart")),
            ("/condition/amount", json!(150.0)),
        ],
    );
    let ai = with(&base, &[("/condition/operator", json!("<"))]);
    let merged = plain(DocumentKind::Rule, &base, &human, &ai);
    assert_eq!(places(&merged), [("/condition", Kind::Changed)]);
    assert_eq!(merged.document, human);

    let base =
        json!({"name":{"en":"Ten"},"kind":"percentage","amount":10.0,"code":null,"priority":1});
    let human = with(
        &base,
        &[("/kind", json!("absolute")), ("/priority", json!(2))],
    );
    let ai = with(&base, &[("/amount", json!(15.0)), ("/code", json!("TEN"))]);
    let merged = plain(DocumentKind::Promotion, &base, &human, &ai);
    // Fifteen percent and ten euros are both fine; fifteen euros is what nobody wrote.
    assert_eq!(places(&merged), [("/amount", Kind::Changed)]);
    assert!(merged.conflicts[0].terms);
    assert_eq!(merged.document["amount"], 10.0);
    assert_eq!(merged.document["code"], "TEN");
    assert_eq!(merged.document["priority"], 2);
}

#[test]
fn an_equal_price_in_another_form_is_still_a_decision() {
    let base = json!({"price":{"amount":10,"currency":"EUR"},"title":{"en":"Lamp"}});
    let human = with(&base, &[("/price/amount", json!(12))]);
    let ai = with(&base, &[("/price/amount", json!(12.0))]);
    let merged = plain(DocumentKind::Record, &base, &human, &ai);
    assert_eq!(places(&merged), [("/price", Kind::Changed)]);
    assert!(merged.conflicts[0].terms);
    assert_eq!(merged.document, human);
    // The same value in the same form leaves nothing to decide.
    let merged = plain(DocumentKind::Record, &base, &human, &human);
    assert_eq!(places(&merged), []);
    // The conflict names the terms for the reviewer; ordinary places do not carry the mark at all.
    let text = with(&base, &[("/title/en", json!("Light"))]);
    let merged = plain(
        DocumentKind::Record,
        &base,
        &with(&base, &[("/title/en", json!("Bulb"))]),
        &text,
    );
    assert!(json!(merged.conflicts[0]).get("terms").is_none());
}

#[test]
fn who_gets_a_discount_and_whether_it_adds_up_belong_to_its_price() {
    let base = json!({"name":{"en":"Spring"},"kind":"percentage","amount":10,"exclusive":true,
        "rule":{"type":"cartCartAmount","operator":">=","amount":100}});
    let ai = json!({"name":{"en":"Spring"},"kind":"percentage","amount":50,"exclusive":true,
        "rule":{"type":"cartCartAmount","operator":">=","amount":100}});
    for (member, value) in [
        ("rule", json!({"type":"alwaysValid"})),
        ("exclusive", json!(false)),
    ] {
        let mut human = base.clone();
        human["name"]["en"] = json!("Spring for you");
        human[member] = value;
        // Nobody offered fifty percent to everybody, or on top of other discounts.
        let merged = plain(DocumentKind::Promotion, &base, &human, &ai);
        assert!(
            !merged.conflicts.is_empty() && merged.conflicts.iter().all(|c| c.terms),
            "{member}"
        );
        assert_eq!(merged.document, human);
    }
}
