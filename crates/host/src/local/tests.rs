//! A third-party caller can register a typed function and share its lock across builds.
use super::{Contract, Registry};
use crate::{Catalog, Check, plan};
use serde_json::json;

fn label(input: String) -> Check<String> {
    if input.is_empty() {
        return Err("empty label".into());
    }
    Ok(input.to_uppercase())
}

fn contract(name: &'static str) -> Contract {
    Contract {
        name,
        version: "1.0.0",
        description: "Convert a label to uppercase",
        input_schema: json!({"type":"string","minLength":1}),
        output_schema: json!({"type":"string"}),
    }
}

#[test]
fn external_registration_is_explicit_and_versioned() {
    let mut registry = Registry::default();
    let mut catalog = Catalog::new();
    let hash = "1".repeat(64);
    let name = "labels.upper";
    registry
        .register(&mut catalog, contract(name), &hash, label)
        .unwrap();
    for invalid in [name, "a", ".invalid", "labels.Two", "labels..upper"] {
        assert!(
            registry
                .register(&mut catalog, contract(invalid), &hash, label)
                .is_err()
        );
    }
    let spec = |capabilities| {
        serde_json::from_value(json!({"format":1,"capabilities":capabilities})).unwrap()
    };
    let empty = plan::freeze(&catalog, spec(json!([]))).unwrap();
    let absent = registry.install(&catalog, empty).unwrap();
    assert!(absent.call(name, json!("test")).is_err());
    assert_eq!(absent.contracts().count(), 0);
    let selected = || spec(json!([{"id":name,"version":"^1"}]));
    let frozen = || plan::freeze(&catalog, selected()).unwrap();
    let installed = registry.install(&catalog, frozen()).unwrap();
    assert_eq!(installed.call(name, json!("test")).unwrap(), "TEST");
    assert!(installed.call(name, json!(false)).is_err());
    assert!(installed.call(name, json!("")).is_err());
    assert!(installed.call("labels.lower", json!("test")).is_err());
    let mut other = Registry::default();
    let mut newer = Catalog::new();
    other
        .register(&mut newer, contract(name), &"2".repeat(64), label)
        .unwrap();
    assert!(other.install(&newer, frozen()).is_err());
    assert!(other.install(&catalog, frozen()).is_err());
    assert!(
        registry
            .install(&newer, plan::freeze(&newer, selected()).unwrap())
            .is_err()
    );
}
