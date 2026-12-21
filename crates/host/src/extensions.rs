//! Public extension contracts for app-contributed resources, decision hooks, external adapters and event continuations (E01–E04).
use crate::Check;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// E01: App-contributed business resource with its own schema, actions and allowed roles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtensionResourceSpec {
    pub app_id: String,
    pub resource: String,
    pub version: String,
    pub schema: Value,
    pub actions: Vec<String>,
    pub roles: Vec<String>,
}

/// E02: Execution runtime form verified when a decision hook is installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookRuntime {
    WasmPure,
    RuleExpression,
    RemoteAllowlisted,
}

/// E02: Pluggable decision hook that can influence pricing, eligibility or approval with explicit provenance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHookSpec {
    pub hook_id: String,
    pub app_id: String,
    pub point: String,
    pub runtime: HookRuntime,
    pub version: String,
}

/// E02: Recorded provenance and effect of running a decision hook.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionHookRecord {
    pub hook_id: String,
    pub app_id: String,
    pub version: String,
    pub effect: String,
    pub admitted: bool,
}

/// E03: Replaceable external adapter contract with explicit runtime egress allowlist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExternalAdapterContract {
    pub adapter_id: String,
    pub capability: String,
    pub provider_ref: String,
    pub allowed_hosts: Vec<String>,
    pub timeout_ms: u32,
}

impl ExternalAdapterContract {
    pub fn validate(&self) -> Check<()> {
        if self.adapter_id.trim().is_empty()
            || self.capability.trim().is_empty()
            || self.provider_ref.trim().is_empty()
            || self.timeout_ms == 0
            || self.timeout_ms > 30_000
        {
            return Err("invalid external adapter contract".into());
        }
        if self.allowed_hosts.is_empty()
            || self
                .allowed_hosts
                .iter()
                .any(|h| h.trim().is_empty() || h.contains('*'))
        {
            return Err("external adapter requires explicit non-wildcard host allowlist".into());
        }
        Ok(())
    }

    pub fn permits_host(&self, host: &str) -> bool {
        self.allowed_hosts.iter().any(|h| h == host)
    }
}

/// E04: Event-driven continuation spanning multiple runtimes and providers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventContinuation {
    pub correlation_id: String,
    pub current_state: String,
    pub waiting_on_provider: Option<String>,
    pub allowed_next: Vec<String>,
    pub completed: bool,
}

/// Runtime registry validating and exposing installed app resources, decision hooks, adapters and continuations (E01–E04).
#[derive(Default)]
pub struct ExtensionRegistry {
    supported_runtimes: BTreeSet<String>,
    resources: BTreeMap<String, ExtensionResourceSpec>,
    hooks: BTreeMap<String, DecisionHookSpec>,
    adapters: BTreeMap<String, ExternalAdapterContract>,
    continuations: BTreeMap<String, EventContinuation>,
}

impl ExtensionRegistry {
    pub fn with_default_runtimes() -> Self {
        let mut s = Self::default();
        s.supported_runtimes.insert("wasm_pure".into());
        s.supported_runtimes.insert("rule_expression".into());
        s
    }

    pub fn register_resource(&mut self, spec: ExtensionResourceSpec) -> Check<()> {
        if spec.app_id.trim().is_empty()
            || spec.resource.trim().is_empty()
            || spec.actions.is_empty()
            || spec.roles.is_empty()
        {
            return Err("extension resource requires app_id, resource, actions and roles".into());
        }
        let key = format!("{}.{}", spec.app_id, spec.resource);
        if self.resources.contains_key(&key) {
            return Err(format!("duplicate extension resource {key}"));
        }
        self.resources.insert(key, spec);
        Ok(())
    }

    pub fn register_hook(&mut self, hook: DecisionHookSpec) -> Check<()> {
        let rt = match hook.runtime {
            HookRuntime::WasmPure => "wasm_pure",
            HookRuntime::RuleExpression => "rule_expression",
            HookRuntime::RemoteAllowlisted => "remote_allowlisted",
        };
        if !self.supported_runtimes.contains(rt) {
            return Err(format!(
                "decision hook {} requires unsupported runtime {rt}",
                hook.hook_id
            ));
        }
        if self.hooks.contains_key(&hook.hook_id) {
            return Err(format!("duplicate decision hook {}", hook.hook_id));
        }
        self.hooks.insert(hook.hook_id.clone(), hook);
        Ok(())
    }

    pub fn register_adapter(&mut self, adapter: ExternalAdapterContract) -> Check<()> {
        adapter.validate()?;
        self.adapters.insert(adapter.adapter_id.clone(), adapter);
        Ok(())
    }

    pub fn upsert_continuation(&mut self, cont: EventContinuation) -> Check<()> {
        if cont.correlation_id.trim().is_empty() {
            return Err("continuation requires correlation_id".into());
        }
        self.continuations.insert(cont.correlation_id.clone(), cont);
        Ok(())
    }

    pub fn public_resources(&self) -> Vec<&ExtensionResourceSpec> {
        self.resources.values().collect()
    }

    pub fn hooks_for_point(&self, point: &str) -> Vec<&DecisionHookSpec> {
        self.hooks.values().filter(|h| h.point == point).collect()
    }

    pub fn adapter(&self, id: &str) -> Option<&ExternalAdapterContract> {
        self.adapters.get(id)
    }

    pub fn continuation(&self, correlation_id: &str) -> Option<&EventContinuation> {
        self.continuations.get(correlation_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extensions_register_resources_verify_hook_runtime_gate_egress_and_track_continuations() {
        let mut reg = ExtensionRegistry::with_default_runtimes();
        reg.register_resource(ExtensionResourceSpec {
            app_id: "fleet".into(),
            resource: "handover_protocol".into(),
            version: "1.0.0".into(),
            schema: json!({"type": "object", "required": ["vehicleId", "mileageKm"]}),
            actions: vec!["record_handover".into(), "record_return".into()],
            roles: vec!["fleet_operator".into(), "customer".into()],
        })
        .unwrap();
        assert_eq!(reg.public_resources().len(), 1);

        reg.register_hook(DecisionHookSpec {
            hook_id: "fleet.deposit_rule".into(),
            app_id: "fleet".into(),
            point: "checkout.eligibility".into(),
            runtime: HookRuntime::WasmPure,
            version: "1.0.0".into(),
        })
        .unwrap();
        assert_eq!(reg.hooks_for_point("checkout.eligibility").len(), 1);

        // Unsupported runtime is rejected at install time (E02).
        assert!(
            reg.register_hook(DecisionHookSpec {
                hook_id: "remote.hook".into(),
                app_id: "ext".into(),
                point: "pricing.quote".into(),
                runtime: HookRuntime::RemoteAllowlisted,
                version: "1.0.0".into(),
            })
            .is_err()
        );

        // External adapter rejects wildcards and allows exact host (E03).
        assert!(
            reg.register_adapter(ExternalAdapterContract {
                adapter_id: "bad".into(),
                capability: "metering.ingest".into(),
                provider_ref: "iot-cloud".into(),
                allowed_hosts: vec!["*.example.com".into()],
                timeout_ms: 2000,
            })
            .is_err()
        );
        reg.register_adapter(ExternalAdapterContract {
            adapter_id: "meter-gw".into(),
            capability: "metering.ingest".into(),
            provider_ref: "iot-cloud".into(),
            allowed_hosts: vec!["telemetry.example.com".into()],
            timeout_ms: 2000,
        })
        .unwrap();
        assert!(
            reg.adapter("meter-gw")
                .unwrap()
                .permits_host("telemetry.example.com")
        );
        assert!(
            !reg.adapter("meter-gw")
                .unwrap()
                .permits_host("evil.example.com")
        );

        // Event continuation tracks multi-provider state & allowed next steps (E04).
        reg.upsert_continuation(EventContinuation {
            correlation_id: "corr-42".into(),
            current_state: "awaiting_device_return".into(),
            waiting_on_provider: Some("fleet".into()),
            allowed_next: vec![
                "rentals.complete_return".into(),
                "rentals.claim_damage".into(),
            ],
            completed: false,
        })
        .unwrap();
        assert_eq!(reg.continuation("corr-42").unwrap().allowed_next.len(), 2);
    }
}
