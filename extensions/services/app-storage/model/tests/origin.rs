//! Licence expressions, the complete origin statement and its agreement with the signing publisher.
use serde_json::{Value, json};
use veyndo_app_model::manifest::{Manifest, canonical_digest};
use veyndo_app_model::origin::validate;

fn manifest(changes: Value) -> Manifest {
    let mut raw = json!({"id":"fixture_app","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":"Fixture"},"permissions":[]});
    for (key, value) in changes.as_object().unwrap() {
        raw[key] = value.clone();
    }
    serde_json::from_value(raw).unwrap()
}
fn origin() -> Value {
    json!({"publisher":"fixture","name":"Fixture app","version":"1.0.0","digest":"ab".repeat(32)})
}
fn refused(changes: Value) -> String {
    validate(&manifest(changes)).unwrap_err().pointer.unwrap()
}

#[test]
fn licences_are_spdx_expressions() {
    for text in [
        "MIT",
        "Apache-2.0 WITH LLVM-exception",
        "(MIT OR Apache-2.0) AND BSD-3-Clause",
        "GPL-2.0+",
        "LicenseRef-Example-1",
    ] {
        validate(&manifest(json!({"license":text}))).unwrap();
    }
    for text in [
        "",
        "MIT Apache-2.0",
        "MIT AND",
        "OR MIT",
        "(MIT",
        "MIT)",
        "()",
        "https://example.test/licence",
        "<b>MIT</b>",
        &"A".repeat(161),
    ] {
        assert_eq!(refused(json!({"license":text})), "/license", "{text}");
    }
}

#[test]
fn an_origin_names_publisher_name_version_and_digest() {
    validate(&manifest(json!({"origin":origin()}))).unwrap();
    for (key, value) in [
        ("publisher", json!("Not An Id")),
        ("publisher", json!("publisher_too_long")),
        ("name", json!(" ")),
        ("name", json!("x".repeat(81))),
        ("version", json!("latest")),
        ("digest", json!("AB".repeat(32))),
        ("digest", json!("ab")),
    ] {
        let mut stated = origin();
        stated[key] = value;
        assert_eq!(refused(json!({"origin":stated})), format!("/origin/{key}"));
    }
    for key in ["publisher", "name", "version", "digest"] {
        let mut stated = origin();
        stated.as_object_mut().unwrap().remove(key);
        let mut raw = json!(manifest(json!({})));
        raw["origin"] = stated;
        assert!(serde_json::from_value::<Manifest>(raw).is_err(), "{key}");
    }
}

#[test]
fn a_signed_package_states_the_publisher_that_signs_it() {
    let signed = |publisher: &str| {
        let distribution =
            json!({"publisher":publisher,"keyId":"main","channel":"stable","signature":""});
        json!({"distribution":distribution,"origin":origin()})
    };
    validate(&manifest(signed("fixture"))).unwrap();
    assert_eq!(refused(signed("other")), "/origin/publisher");
}

#[test]
fn a_package_without_the_statements_keeps_its_digest() {
    let plain = manifest(json!({}));
    let wire = json!(plain);
    assert!(wire.get("license").is_none() && wire.get("origin").is_none());
    assert_ne!(
        canonical_digest(&plain),
        canonical_digest(&manifest(json!({"license":"MIT"})))
    );
}
