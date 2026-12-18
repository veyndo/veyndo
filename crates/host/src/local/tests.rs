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

use crate::registry::{CapabilitySpec, Context, ModuleRelease, Port};
use std::collections::{BTreeMap, BTreeSet};

const SOURCE: &[u8] = include_bytes!("tests.rs");
const CAP: &str = "observatory.measure";
const PROVIDER: &str = "independent.instrument";

fn release(provider: &str, id: &str) -> ModuleRelease {
    ModuleRelease {
        publisher: "independent".into(),
        provider: provider.into(),
        capability: CapabilitySpec {
            id: id.into(),
            version: "2.3.1".into(),
            description: "Convert a measurement".into(),
            input_schema: json!({"type":"integer"}),
            output_schema: json!({"type":"integer"}),
            units: BTreeSet::new(),
            consumes: BTreeMap::new(),
            tasks: vec![],
        },
        artifact_digest: ModuleRelease::artifact_digest(SOURCE),
    }
}

fn measure(ctx: &Context<'_>, value: i64) -> Check<i64> {
    match ctx.unit {
        Some("km") => Ok(value * 1000),
        Some("m") | None => Ok(value),
        _ => Err("unexpected unit".into()),
    }
}

fn fixture() -> (Registry, Catalog) {
    let mut registry = Registry::default();
    let mut catalog = Catalog::new();
    let mut m = release(PROVIDER, CAP);
    m.capability.units = BTreeSet::from(["km".into(), "m".into()]);
    registry
        .register_release(&mut catalog, m, SOURCE, || Ok(()), measure)
        .unwrap();
    (registry, catalog)
}

fn instance(name: &str, unit: &str) -> serde_json::Value {
    json!({"id":CAP,"version":"^2","provider":PROVIDER,"instance":{"name":name,"unit":unit}})
}

fn spec(entries: serde_json::Value) -> plan::ProjectSpec {
    serde_json::from_value(json!({"format":1,"capabilities":entries})).unwrap()
}

#[test]
fn same_module_two_instances() {
    let (registry, catalog) = fixture();
    let a = instance("near", "m");
    let b = instance("far", "km");
    let freeze = |entries| plan::freeze(&catalog, spec(entries)).unwrap();
    let frozen = freeze(json!([a, b]));
    assert_eq!(plan::digest(&frozen), plan::digest(&freeze(json!([b, a]))));
    assert_ne!(
        plan::digest(&frozen),
        plan::digest(&freeze(json!([a, instance("far", "m")])))
    );
    let mut installed = registry.install(&catalog, frozen).unwrap();
    assert_eq!(
        installed
            .call("near.observatory.measure", json!(5))
            .unwrap(),
        5
    );
    assert_eq!(
        installed.call("far.observatory.measure", json!(5)).unwrap(),
        5000
    );
    assert!(installed.call(CAP, json!(5)).is_err());
    assert_eq!(installed.contracts().count(), 2);
    installed.drain();
    assert!(
        installed
            .call("near.observatory.measure", json!(5))
            .is_err()
    );
    installed.uninstall();
    for invalid in [
        json!([a, a]),
        json!([instance("far", "mph")]),
        json!([instance(PROVIDER, "m")]),
    ] {
        assert!(plan::resolve(&catalog, spec(invalid)).is_err());
    }
}

#[test]
fn provider_collision_rejected() {
    let (mut registry, mut catalog) = fixture();
    let rival = release("competitor", CAP);
    registry
        .register_release(
            &mut catalog,
            rival.clone(),
            SOURCE,
            || Ok(()),
            |_, x: i64| Ok(-x),
        )
        .unwrap();
    assert!(
        registry
            .register_release(&mut catalog, rival, SOURCE, || Ok(()), measure)
            .is_err()
    );
    let conflict = plan::resolve(&catalog, spec(json!([{"id":CAP,"version":"^2"}])));
    assert!(conflict.err().unwrap().contains("ambiguous providers"));
    let selected = spec(json!([{"id":CAP,"version":"^2","provider":"competitor"}]));
    let installed = registry
        .install(&catalog, plan::freeze(&catalog, selected).unwrap())
        .unwrap();
    assert_eq!(installed.call(CAP, json!(5)).unwrap(), -5);
}

fn with_port(optional: bool) -> (Registry, Catalog) {
    let (mut registry, mut catalog) = fixture();
    let mut service = release("survey", "survey.read");
    service.capability.consumes.insert(
        CAP.into(),
        Port {
            version: "^2".into(),
            optional,
            schema_hash: catalog[PROVIDER].operations[CAP].schema_hash.clone(),
        },
    );
    registry
        .register_release(
            &mut catalog,
            service,
            SOURCE,
            || Ok(()),
            |ctx, value: i64| ctx.call(CAP, json!(value)),
        )
        .unwrap();
    (registry, catalog)
}

#[test]
fn new_provider_without_host_patch() {
    let (registry, catalog) = with_port(false);
    let consumer = json!({"id":"survey.read","version":"^2","instance":{"name":"north","bindings":{(CAP):"far"}}});
    let requirements = spec(json!([
        consumer,
        instance("near", "m"),
        instance("far", "km")
    ]));
    let lock = plan::resolve(&catalog, requirements.clone()).unwrap();
    assert_eq!(lock.order, ["far", "near", "north"]);
    let installed = registry
        .install(&catalog, plan::freeze(&catalog, requirements).unwrap())
        .unwrap();
    assert_eq!(installed.call("north.survey.read", json!(6)).unwrap(), 6000);
    assert!(
        installed
            .call("north.survey.read", json!({"value":6,"unit":"m"}))
            .is_err()
    );
    let ambiguous = spec(
        json!([{"id":"survey.read","version":"^2"},instance("near","m"),instance("far","km")]),
    );
    assert!(
        plan::resolve(&catalog, ambiguous)
            .err()
            .unwrap()
            .contains("ambiguous instances")
    );
}

#[test]
fn unknown_capability_rejected() {
    let (_, mut catalog) = with_port(false);
    catalog.remove(PROVIDER);
    let requirement = spec(json!([{"id":"survey.read","version":"^2"}]));
    let error = plan::resolve(&catalog, requirement).err().unwrap();
    assert!(
        error.contains("survey -> observatory.measure: unknown capability"),
        "{error}"
    );
}

#[test]
fn optional_provider_inactive() {
    let (registry, catalog) = with_port(true);
    let request = json!({"id":"survey.read","version":"^2"});
    let lock = plan::resolve(&catalog, spec(json!([request]))).unwrap();
    assert_eq!(lock.order, ["survey"]);
    assert!(!lock.selected.modules.contains(PROVIDER));
    assert!(!lock.selected.operations.contains(CAP));
    let frozen = plan::freeze(&catalog, spec(json!([request, instance("far", "km")]))).unwrap();
    // Even when selected separately, a provider is not implicitly delegated to an optional port.
    let installed = registry.install(&catalog, frozen).unwrap();
    assert!(
        installed
            .call("survey.read", json!(1))
            .unwrap_err()
            .contains("not bound")
    );
}

#[test]
fn manifest_digest_mismatch() {
    let (mut registry, mut catalog) = fixture();
    assert!(
        registry
            .register_release(
                &mut catalog,
                release("other", CAP),
                b"tampered",
                || Ok(()),
                measure
            )
            .is_err()
    );
    let selection = spec(json!([instance("far", "km")]));
    let lock = plan::freeze(&catalog, selection.clone()).unwrap();
    assert!(Registry::default().install(&catalog, lock).is_err());
    let descriptor = catalog.get_mut(PROVIDER).unwrap();
    descriptor
        .release
        .as_mut()
        .unwrap()
        .capability
        .units
        .insert("mph".into());
    assert!(
        plan::resolve(&catalog, selection)
            .err()
            .unwrap()
            .contains("manifest digest mismatch")
    );
}

#[test]
fn installation_does_not_imply_readiness() {
    let (mut registry, mut catalog) = fixture();
    registry
        .register_release(
            &mut catalog,
            release("calibration", "lab.calibrate"),
            SOURCE,
            || Err("calibration unavailable".into()),
            measure,
        )
        .unwrap();
    let lock = plan::freeze(
        &catalog,
        spec(json!([{"id":"lab.calibrate","version":"^2"}])),
    )
    .unwrap();
    let installed = registry.install(&catalog, lock).unwrap();
    assert_eq!(installed.contracts().count(), 1);
    assert!(installed.readiness("lab.calibrate").is_err());
    assert!(installed.call("lab.calibrate", json!(1)).is_err());
}

#[test]
fn an_instance_cannot_shadow_an_uninstalled_operation() {
    let (mut registry, mut catalog) = fixture();
    registry
        .register_release(
            &mut catalog,
            release("admin", "admin.observatory.measure"),
            SOURCE,
            || Ok(()),
            measure,
        )
        .unwrap();
    let selected = spec(json!([instance("admin", "m")]));
    assert!(plan::resolve(&catalog, selected).is_err());
    let selected = spec(json!([instance("public", "m")]));
    registry
        .register_release(
            &mut catalog,
            release("outside", "public.observatory.measure"),
            SOURCE,
            || Ok(()),
            measure,
        )
        .unwrap();
    assert!(
        plan::resolve(&catalog, selected)
            .err()
            .unwrap()
            .contains("shadows")
    );
}

#[test]
fn manifests_cannot_smuggle_privileges_or_change_a_versioned_schema() {
    let (mut registry, mut catalog) = fixture();
    let mut conflicting = release("incompatible", CAP);
    conflicting.capability.output_schema = json!({"type":"string"});
    assert!(
        registry
            .register_release(&mut catalog, conflicting, SOURCE, || Ok(()), measure)
            .is_err()
    );
    assert!(!registry.contains("incompatible"));
    assert!(!catalog.contains_key("incompatible"));
    let request = spec(json!([instance("far", "km")]));
    let frozen = plan::freeze(&catalog, request).unwrap();
    let operation = catalog
        .get_mut(PROVIDER)
        .unwrap()
        .operations
        .get_mut(CAP)
        .unwrap();
    operation.permissions.push("team.manage".into());
    assert!(registry.install(&catalog, frozen).is_err());
}

#[test]
fn cyclic_or_incompatible_bindings_are_refused_before_execution() {
    let mut registry = Registry::default();
    let mut catalog = Catalog::new();
    for (name, id, target) in [
        ("alpha", "lab.primary", "lab.secondary"),
        ("beta", "lab.secondary", "lab.primary"),
    ] {
        let mut m = release(name, id);
        m.capability.consumes.insert(
            target.into(),
            Port {
                version: "^2".into(),
                optional: false,
                schema_hash: m.capability.schema_hash(),
            },
        );
        registry
            .register_release(&mut catalog, m, SOURCE, || Ok(()), measure)
            .unwrap();
    }
    let project = spec(json!([{"id":"lab.primary","version":"^2"}]));
    let cycle = plan::resolve(&catalog, project).err().unwrap();
    assert!(
        cycle.contains("alpha -> beta -> required module cycle through alpha"),
        "{cycle}"
    );
    let (_, catalog) = with_port(true);
    let incompatible = spec(json!([{"id":"survey.read","version":"^2","instance":{
        "name":"measurement","bindings":{(CAP):"measurement"}}}]));
    assert!(
        plan::resolve(&catalog, incompatible)
            .err()
            .unwrap()
            .contains("incompatible")
    );
}
