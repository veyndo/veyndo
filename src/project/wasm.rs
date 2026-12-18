//! Operator-pinned, pure WIT calculations. The existing bounded runtime owns compilation,
//! fuel, host imports and the WIT ABI. No project request can name a path or supply code.
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;
use veyndo_apps::{
    component_runtime::{CartSnapshot, Kind, Money, Snapshot},
    sandbox::Sandbox,
};
use veyndo_host::{
    Catalog, Check,
    registry::{CapabilitySpec, ModuleRelease, Registry},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Component {
    provider: String,
    publisher: String,
    id: String,
    version: String,
    artifact_digest: String,
    source: String,
    #[serde(default)]
    tasks: Vec<veyndo_host::tasks::TaskSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    minor: i64,
    currency: String,
    scale: u8,
    input: String,
}

fn register(catalog: &mut Catalog, registry: &mut Registry, spec: Component) -> Check<()> {
    if spec.artifact_digest != ModuleRelease::artifact_digest(spec.source.as_bytes()) {
        return Err(format!("{}: WIT artifact digest mismatch", spec.provider));
    }
    if spec.publisher == "embedded" || !spec.id.starts_with(&format!("{}.", spec.publisher)) {
        return Err(format!("{}: incompatible publisher namespace", spec.id));
    }
    let sandbox = Sandbox::new(&spec.source)?;
    sandbox.validate_component_abi()?;
    let minor = json!({"type":"integer"});
    let scale = json!({"type":"integer","minimum":0,"maximum":3});
    let currency = json!({"type":"string","pattern":"^[A-Z]{3}$"});
    let input = json!({"minor":minor,"currency":currency,"scale":scale,
                        "input":{"type":"string","maxLength":8192}});
    let output = json!({"minor":minor,"currency":currency,"scale":scale,
        "accepted":{"type":"boolean"},"reasonCode":{"type":"string","maxLength":100}});
    let release = ModuleRelease {
        publisher: spec.publisher,
        provider: spec.provider,
        artifact_digest: spec.artifact_digest,
        capability: CapabilitySpec {
            id: spec.id,
            version: spec.version,
            description: "Evaluate a read-only veyndo:commerce/hooks@1.0.0 price calculation"
                .into(),
            input_schema: json!({"type":"object","properties":input,
                "required":["minor","currency","scale","input"],"additionalProperties":false}),
            output_schema: json!({"type":"object","properties":output,
                "required":["minor","currency","scale","accepted","reasonCode"],"additionalProperties":false}),
            units: Default::default(),
            consumes: Default::default(),
            tasks: spec.tasks,
        },
    };
    registry.register_release(catalog, release, spec.source.as_bytes(), || Ok(()),
        move |_, v: Input| -> Check<Value> {
            // Only caller-owned values are visible. This result cannot become a binding
            // checkout adjustment: authoritative prices use the existing app hook path.
            let snapshot = Snapshot {
                cart: CartSnapshot {
                    items: vec![],
                    subtotal: Money { minor: v.minor, currency: v.currency, scale: v.scale },
                },
                products: Default::default(),
                records: Default::default(),
            };
            let result = sandbox.evaluate(snapshot, Kind::Price, &v.input)?;
            Ok(json!({"minor":result.adjustment.minor,"currency":result.adjustment.currency,
                "scale":result.adjustment.scale,"accepted":result.accepted,"reasonCode":result.reason_code}))
        })
}

pub(super) fn load(catalog: &mut Catalog, registry: &mut Registry) -> Check<()> {
    let Some(path) = std::env::var_os("VEYNDO_WIT_PROVIDERS_FILE") else {
        return Ok(());
    };
    const LIMIT: u64 = 1_048_576;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("WIT provider file exceeds 1 MiB".into());
    }
    let entries: Vec<Component> = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if entries.len() > 32 {
        return Err("too many WIT providers".into());
    }
    for entry in entries {
        register(catalog, registry, entry)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Catalog, Component, ModuleRelease, Registry, register};
    use serde_json::json;
    use veyndo_host::plan;

    const SOURCE: &str = include_str!("../../extensions/sdk/wit/snapshot-price.component.wat");

    fn component(source: &str) -> Component {
        Component {
            publisher: "lab".into(),
            provider: "lab.calculator".into(),
            id: "lab.rate".into(),
            version: "1.2.0".into(),
            source: source.into(),
            artifact_digest: ModuleRelease::artifact_digest(source.as_bytes()),
            tasks: vec![],
        }
    }

    #[test]
    fn bounded_component_is_selected_by_lock_and_executes_with_caller_data_only() {
        let mut catalog = Catalog::new();
        let mut registry = Registry::default();
        for source in [
            "(module)",
            "(module (import \"env\" \"network\" (func)))",
            "(component (core module $m (table 100000000 funcref)) (core instance (instantiate $m)))",
        ] {
            assert!(register(&mut catalog, &mut registry, component(source)).is_err());
        }
        let mut stale = component(SOURCE);
        stale.source.push(' ');
        assert!(register(&mut catalog, &mut registry, stale).is_err());
        assert!(catalog.is_empty());
        register(&mut catalog, &mut registry, component(SOURCE)).unwrap();
        let install = |capabilities| {
            let spec =
                serde_json::from_value(json!({"format":1,"capabilities":capabilities})).unwrap();
            registry
                .install(&catalog, plan::freeze(&catalog, spec).unwrap())
                .unwrap()
        };
        let request = json!({"minor":25000,"currency":"EUR","scale":2,"input":"{}"});
        assert!(
            install(json!([]))
                .call("lab.rate", request.clone())
                .is_err()
        );
        let installed = install(json!([{"id":"lab.rate","version":"^1"}]));
        assert_eq!(
            installed.call("lab.rate", request.clone()).unwrap()["minor"],
            250
        );
        let mut denied = request.clone();
        denied["tenant"] = json!("foreign");
        assert!(installed.call("lab.rate", denied).is_err());
        let mut large = request;
        large["input"] = json!("x".repeat(8193));
        assert!(installed.call("lab.rate", large).is_err());
    }
}
