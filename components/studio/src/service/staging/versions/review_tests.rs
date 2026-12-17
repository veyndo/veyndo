//! Exercise the same proposals and digest checks used by both HTTP paths.
use super::{Baseline, Fork, Value, json, reconcile};

const KEY: &str = "product:espresso";
fn product() -> Value {
    json!({"id":"espresso","price_decimal":18.5,"name":"Coffee","description":"House roast",
        "translations":[{"language_id":"de","name":"Kaffee"},{"language_id":"en","name":"Coffee"}]})
}
fn baseline(key: &str, value: &Value) -> Baseline {
    Baseline {
        stage: json!({key:value}),
        live: json!({key:value}),
        ..Default::default()
    }
}
fn fork<'a>(base: &'a Baseline, actual: &'a Value) -> Fork<'a> {
    Fork {
        live_id: "live",
        stage_id: "draft",
        base,
        actual,
    }
}
#[test]
fn multiple_releases_keep_the_live_price_and_independent_locales() {
    let mut base = baseline(KEY, &product());
    let mut stage = product();
    let mut live = base.live.clone();
    live[KEY]["price_decimal"] = json!(21);
    live[KEY]["translations"][0]["name"] = json!("Espresso Bohnen");
    stage["translations"][1]["name"] = json!("Espresso beans");
    let branch = fork(&base, &live);
    let change = branch.change(KEY, &stage).unwrap();
    assert_eq!(change.strategy, "merge");
    assert_eq!(change.delta.staged_parts, ["translations/en"]);
    assert_eq!(change.delta.live_parts, ["definition", "translations/de"]);
    let result = branch.selected(KEY, &stage, None, &change.digest).unwrap();
    assert_eq!(result["price_decimal"], 21);
    assert_eq!(result["translations"][0]["name"], "Espresso Bohnen");
    assert_eq!(result["translations"][1]["name"], "Espresso beans");
    base.record(KEY, Some(stage.clone()), Some(result)).unwrap();
    base.remember("r1", KEY, live.get(KEY)).unwrap();
    let branch = fork(&base, &base.live);
    assert!(branch.change(KEY, &stage).is_none());
    stage["description"] = json!("Single origin");
    assert_eq!(
        branch.change(KEY, &stage).unwrap().after["price_decimal"],
        21
    );
    stage["active"] = json!(false);
    assert!(branch.change(KEY, &stage).unwrap().conflict);
}

#[test]
fn reject_colliding_prices_and_bind_review_to_both_branches() {
    let base = baseline(KEY, &product());
    let mut live = base.live.clone();
    let mut stage = product();
    stage["price_decimal"] = json!(23);
    let original = fork(&base, &live).change(KEY, &stage).unwrap();
    let other = Fork {
        stage_id: "other",
        ..fork(&base, &live)
    };
    assert!(other.selected(KEY, &stage, None, &original.digest).is_err());
    let other = Fork {
        live_id: "other",
        ..fork(&base, &live)
    };
    assert!(other.selected(KEY, &stage, None, &original.digest).is_err());
    live[KEY]["name"] = json!("New");
    assert!(
        fork(&base, &live)
            .selected(KEY, &stage, None, &original.digest)
            .is_err()
    );
    live[KEY]["price_decimal"] = json!(29);
    let change = fork(&base, &live).change(KEY, &stage).unwrap();
    assert_eq!(change.delta.conflicts, ["definition"]);
    assert!(change.admit("").is_err());
}
#[test]
fn undo_reverses_only_published_copy_and_checks_intervening_edits() {
    let before = product();
    let mut stage = before.clone();
    stage["name"] = json!("Espresso");
    stage["price_decimal"] = json!(22);
    let mut base = baseline(KEY, &stage);
    base.remember("r1", KEY, Some(&before)).unwrap();
    let base: Baseline = serde_json::from_value(json!(base)).unwrap();
    assert!(
        !base.rest["presentation"]
            .to_string()
            .contains("price_decimal")
    );
    let mut live = base.live.clone();
    live[KEY]["price_decimal"] = json!(27);
    live[KEY]["description"] = json!("New roast");
    let branch = fork(&base, &live);
    let change = branch.revert(KEY, &stage).unwrap();
    assert!(!change.conflict);
    for id in [None, Some("other")] {
        assert!(branch.selected(KEY, &stage, id, &change.digest).is_err());
    }
    let result = branch
        .selected(KEY, &stage, Some("r1"), &change.digest)
        .unwrap();
    assert_eq!(result["name"], "Coffee");
    assert_eq!(result["description"], "New roast");
    assert_eq!(result["price_decimal"], 27);
    live[KEY]["name"] = json!("Another merchant");
    assert!(fork(&base, &live).revert(KEY, &stage).unwrap().conflict);
}

#[test]
fn exposure_and_policy_units_are_atomic_and_never_reversible() {
    for key in [
        "app:a",
        "appdata:a:b:c",
        "settings",
        "document:a",
        "order-workflow",
        "b2b-unit:a",
    ] {
        let mut base = baseline(key, &json!({"active":false}));
        let stage = json!({"active":true});
        let live = json!({key:{"secret":"never echo this"}});
        let review = fork(&base, &live).change(key, &stage).unwrap();
        assert!(review.conflict);
        assert!(!json!(review).to_string().contains("never echo"));
        base.remember("r2", key, live.get(key)).unwrap();
        assert!(fork(&base, &live).revert(key, &stage).is_none());
    }
}
#[test]
fn independent_presentation_and_workflow_changes_preserve_atomic_blocks() {
    let base = json!({"mode":"b","headline":"Welcome","headlineLocale":"en"});
    let stage = json!({"mode":"b","headline":"Hallo","headlineLocale":"de"});
    let live = json!({"mode":"a","headline":"Welcome","headlineLocale":"en"});
    let (result, delta) = reconcile("experience", [&base, &base, &stage, &live]).unwrap();
    assert!(delta.conflicts.is_empty());
    assert_eq!(
        result,
        json!({"mode":"a","headline":"Hallo","headlineLocale":"de"})
    );
    let base = json!({"name":"A","actions":[1]});
    let stage = json!({"name":"B","actions":[1]});
    let live = json!({"name":"A","actions":[2]});
    let (result, delta) = reconcile("flow:a", [&base, &base, &stage, &live]).unwrap();
    assert!(delta.conflicts.is_empty());
    assert_eq!(result, json!({"name":"B","actions":[2]}));
}
#[test]
fn exhaustive_three_way_comparison_of_copy_fields() {
    for a in 0..3 {
        for s in 0..3 {
            for l in 0..3 {
                let v = |name| json!({"name":name,"translations":[]});
                let (merged, delta) = reconcile(KEY, [&v(a), &v(a), &v(s), &v(l)]).unwrap();
                let conflict = s != a && l != a && s != l;
                assert_eq!(!delta.conflicts.is_empty(), conflict);
                if !conflict {
                    assert_eq!(merged["name"], if a == s { l } else { s });
                }
            }
        }
    }
}
