//! Versioned capability selection, resolved provider and review contracts shared by the host and CLI.
use super::{Catalog, Check};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn text() -> Value {
    json!({"type":"string","minLength":1,"maxLength":160})
}
fn strings() -> Value {
    json!({"type":"array","items":{"type":"string"}})
}
fn digest() -> Value {
    json!({"type":"string","minLength":64,"maxLength":64})
}
fn map(value: Value) -> Value {
    json!({"type":"object","additionalProperties":value})
}

fn record(fields: Value) -> Value {
    let names = fields
        .as_object()
        .expect("record fields")
        .keys()
        .collect::<Vec<_>>();
    json!({"type":"object","properties":fields,"required":names,"additionalProperties":false})
}

fn requirement() -> Value {
    json!({"type":"object","properties":{"id":text(),"version":text(),"provider":text()},
           "required":["id","version"],"additionalProperties":false})
}

fn spec() -> Value {
    record(json!({"format":{"type":"integer","enum":[1]},
        "capabilities":{"type":"array","minItems":1,"maxItems":64,"items":requirement()}}))
}

pub(crate) fn input_schema() -> Value {
    json!({"type":"object","properties":{"desired":spec(),"previous":spec(),"expectedLockSha256":digest()},
        "required":["desired"],"additionalProperties":false})
}

fn provider() -> Value {
    let port =
        record(json!({"provider":text(),"version":text(),"action":text(),"schemaHash":digest()}));
    let package = record(
        json!({"digest":text(),"contractDigest":{"type":["string","null"]},
        "permissions":strings(),"ports":map(port)}),
    );
    json!({"type":"object","properties":{"capability":text(),"version":text(),"contractHash":digest(),"sourceHash":digest(),
        "bound":map(json!({"type":"string","enum":["required","optional","host","projection"]})),
        "migrationDigests":map(digest()),"package":package},"required":["capability","version","contractHash","sourceHash","bound"],"additionalProperties":false})
}

fn contributions() -> Value {
    record(json!({
        "modules":strings(),"migrationFiles":strings(),"tables":strings(),
        "operations":strings(),"permissionRequirements":strings(),"approvalRequired":strings(),
        "routes":strings(),"studio":strings(),"surfaces":strings(),"eventContracts":strings(),
        "packagePermissions":strings(),"packageMigrations":strings()
    }))
}

pub(crate) fn output_schema() -> Value {
    let lock = record(json!({"format":{"type":"integer","enum":[1]},
        "source":{"type":"string","enum":["compiled-native-catalog","compiled-native-and-active-packages"]},
        "roots":strings(),"order":strings(),"providers":map(provider()),"selected":contributions()}));
    let resolution = record(
        json!({"mode":{"type":"string","enum":["workspace-preview-only"]},
        "lock":lock,"lockSha256":digest(),"added":contributions(),"removed":contributions(),
        "changedProviders":strings(),"missingPrerequisites":map(strings()),"missingOutputSchemas":strings()}),
    );
    record(json!({"resolution":resolution,
        "currentAdmission":record(json!({"admitted":strings(),"denied":strings()})),
        "runtimeReadiness":record(json!({
            "registeredNative":strings(),"activePackages":strings(),"externalChecksRequired":strings(),
            "providerHealth":{"type":"string","enum":["notProbed"]}
        })),
        "installationPerformed":{"type":"boolean","enum":[false]}}))
}

/// Exact versions are the implementations shipped in this build. Selection can request a compatible range.
pub(super) fn catalog(modules: &Catalog) -> Check<String> {
    let entries: BTreeMap<_, _> = modules
        .iter()
        .map(|(owner, m)| {
            let bindings: BTreeMap<_, _> = m
                .bindings
                .iter()
                .map(|(name, kind)| {
                    let other = &modules[name];
                    (
                        &other.id,
                        json!({"provider":name,"version":other.version,"kind":kind}),
                    )
                })
                .collect();
            let select = json!({"id":m.id,"provider":owner,"version":format!("={}",m.version)});
            (
                &m.id,
                json!({"provider":owner,"version":m.version,"select":select,"dependencies":bindings,
            "operations":m.operations,"events":m.events,"surfaces":m.surfaces,"studio":m.studio,
            "checks":m.tests,"ports":m.ports,"contractHash":m.contract_hash,"sourceHash":m.source_hash}),
            )
        })
        .collect();
    let value = json!({"format":1,"resolve":super::RESOLVE,"requestSchema":input_schema(),
        "resultSchema":output_schema(),"capabilities":entries,"nativeOperations":crate::capabilities::export()});
    serde_json::to_string(&value).map_err(|e| e.to_string())
}
