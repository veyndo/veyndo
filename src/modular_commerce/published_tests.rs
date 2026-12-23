//! Stored models keep the parts they were published with, and only what another shop can import leaves the shop.
use super::{admit_handover, portable, published_definitions, registry_of};
use crate::modular_commerce::order_store::StoredModelDefinition;
use serde_json::{Value, json};

fn part(id: &str, version: &str, capability: &str) -> Value {
    json!({"id": id, "version": version, "parameters": {}, "exports": [],
           "entries": [{"kind": "capability", "entryId": "main", "capability": capability, "version": "^1.0.0"}]})
}

fn whole(id: &str, part: &str, range: &str) -> Value {
    json!({"id": id, "version": "1.0.0", "parameters": {}, "exports": [],
           "entries": [{"kind": "sub_model", "instanceId": "part", "modelId": part, "version": range, "bindings": {}}]})
}

/// A row as an earlier release wrote it: the range the merchant sent and the digest of the root model.
fn row(definition: Value, published_at: i64) -> StoredModelDefinition {
    StoredModelDefinition {
        model_id: definition["id"].as_str().unwrap().into(),
        version: definition["version"].as_str().unwrap().into(),
        compiled_digest: "root".into(),
        definition,
        published_at,
    }
}

fn capability(rows: &[StoredModelDefinition], model: &str) -> String {
    let registry = registry_of(&published_definitions(rows).unwrap()).unwrap();
    let compiled = registry.compile(model, "*").unwrap();
    compiled.entries.values().next().unwrap().capability.clone()
}

#[test]
fn a_part_released_later_never_enters_a_published_model() {
    let mut rows = vec![
        row(part("access", "1.0.0", "orders.fulfilment"), 10),
        row(whole("inner", "access", "^1.0.0"), 10),
        row(whole("offer", "inner", "^1.0.0"), 10),
    ];
    assert_eq!(capability(&rows, "offer"), "orders.fulfilment");
    rows.push(row(part("access", "1.1.0", "payments.settlement"), 20));
    assert_eq!(capability(&rows, "offer"), "orders.fulfilment");
    // A model published afterwards means the latest part that existed then.
    rows.push(row(whole("later", "access", "^1.0.0"), 30));
    rows.push(row(part("access", "1.2.0", "catalog.resources"), 40));
    assert_eq!(capability(&rows, "later"), "payments.settlement");
    // The part of the same publication counts even when a higher version was there before.
    rows.push(row(part("access", "1.0.5", "pricing.quote"), 50));
    rows.push(row(whole("together", "access", "^1.0.0"), 50));
    assert_eq!(capability(&rows, "together"), "pricing.quote");
}

#[test]
fn what_stands_under_the_version_of_a_built_in_model_stays_in_the_shop() {
    let rows = [
        row(part("rental", "1.0.0", "orders.fulfilment"), 10),
        row(whole("inner", "rental", "^1.0.0"), 10),
        row(whole("offer", "inner", "^1.0.0"), 10),
        row(part("rental", "1.0.1", "orders.fulfilment"), 20),
        row(part("own", "1.0.0", "orders.fulfilment"), 20),
    ];
    let (kept, omitted) = portable(published_definitions(&rows).unwrap());
    let kept: Vec<_> = kept
        .iter()
        .map(|d| format!("{}@{}", d.id, d.version))
        .collect();
    assert_eq!(kept, ["rental@1.0.1", "own@1.0.0"]);
    assert_eq!(
        omitted.keys().collect::<Vec<_>>(),
        ["inner@1.0.0", "offer@1.0.0", "rental@1.0.0"]
    );
    assert!(admit_handover(&omitted, "own@1.0.0").is_ok());
    let refused = |name: &str| admit_handover(&omitted, name).unwrap_err().1;
    assert!(refused("rental@1.0.0").contains("uses the version of a built-in model"));
    assert!(refused("offer@1.0.0").contains("contains inner@1.0.0"));
}

#[test]
fn a_composition_whose_relations_exclude_each_other_stays_in_the_shop() {
    let composed = |id: &str, kinds: &[&str]| {
        let relations: Vec<Value> = (kinds.iter())
            .map(|kind| json!({"kind": kind, "from": "goods", "to": "lesson"}))
            .collect();
        json!({"id": id, "version": "1.0.0", "parameters": {}, "entries": [], "exports": [],
               "values": {"composedOf": {"goods": {}, "lesson": {}}, "relations": relations}})
    };
    let rows = [
        row(composed("ordered", &["depends_on"]), 10),
        row(composed("excluded", &["parallel", "depends_on"]), 10),
    ];
    let (kept, omitted) = portable(published_definitions(&rows).unwrap());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id, "ordered");
    let refused = admit_handover(&omitted, "excluded@1.0.0").unwrap_err().1;
    assert!(
        refused.contains("parallel conflicts with the dependency goods -> lesson"),
        "{refused}"
    );
}
