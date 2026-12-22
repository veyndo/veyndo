//! Deterministic HATEOAS ActionSpace compiler replacing hardcoded task fallbacks across HTTP, SDK, CLI, and MCP.
use crate::Check;
use crate::profile::BusinessModelProfile;
use crate::tasks::{ActionBinding, SurfaceChannel, TaskSpec};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "kernel")]
use veyndo_kernel::binding::{Agreement, Amendment, ModelLock, OfferVersion};
#[cfg(feature = "kernel")]
use veyndo_kernel::effects::{MeterReading, OutboxEffect};
#[cfg(feature = "kernel")]
use veyndo_kernel::eis::{
    ActionSpaceReport, EvaluatorSummary, compute_action_space, port_mcp_tool_name,
};
#[cfg(feature = "kernel")]
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode};
#[cfg(feature = "kernel")]
use veyndo_kernel::principal::Mandate;
#[cfg(feature = "kernel")]
use veyndo_kernel::traits::{KernelRegistry, PortRuntimeKind, ProjectLock};

/// Data-driven capability -> EIS affordance binding metadata (zero model names).
struct CapabilityActionBinding {
    action_id: Option<&'static str>,
    eis_verb: &'static str,
    permission: &'static str,
    from_states: &'static [&'static str],
    to_state: &'static str,
    confirm: bool,
}

struct CapabilityActionRule {
    prefix: &'static str,
    pattern: &'static str,
    task_id: Option<&'static str>,
    title_en: &'static str,
    title_de: &'static str,
    title_es: &'static str,
    title_fr: &'static str,
    states: &'static [&'static str],
    bindings: &'static [CapabilityActionBinding],
}

const CAPABILITY_RULES: &[CapabilityActionRule] = &[
    CapabilityActionRule {
        prefix: "catalog.",
        pattern: "discovery",
        task_id: None,
        title_en: "Browse offerings",
        title_de: "Angebote entdecken",
        title_es: "Explorar ofertas",
        title_fr: "Découvrir les offres",
        states: &["discovered", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "discover_offers",
            permission: "",
            from_states: &["discovered"],
            to_state: "completed",
            confirm: false,
        }],
    },
    CapabilityActionRule {
        prefix: "pricing.allocate",
        pattern: "allocation",
        task_id: None,
        title_en: "Reserve capacity window",
        title_de: "Kapazitätsfenster reservieren",
        title_es: "Reservar ventana de capacidad",
        title_fr: "Réserver un créneau de capacité",
        states: &["held", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "reserve_allocation",
            permission: "orders.write",
            from_states: &["held"],
            to_state: "completed",
            confirm: false,
        }],
    },
    CapabilityActionRule {
        prefix: "pricing.",
        pattern: "valuation",
        task_id: None,
        title_en: "Request authoritative quote",
        title_de: "Verbindliches Angebot berechnen",
        title_es: "Solicitar cotización autorizada",
        title_fr: "Demander un devis officiel",
        states: &["quoted", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "request_quote",
            permission: "orders.read",
            from_states: &["quoted"],
            to_state: "completed",
            confirm: false,
        }],
    },
    CapabilityActionRule {
        prefix: "payments.",
        pattern: "settlement",
        task_id: Some("payments.settle_balance"),
        title_en: "Commit agreement & settle",
        title_de: "Vereinbarung binden & verbuchen",
        title_es: "Confirmar acuerdo y liquidar",
        title_fr: "Engager l'accord et comptabiliser",
        states: &["open", "authorized", "settled"],
        bindings: &[
            CapabilityActionBinding {
                action_id: Some("authorize_payment"),
                eis_verb: "request_quote",
                permission: "",
                from_states: &["open"],
                to_state: "authorized",
                confirm: false,
            },
            CapabilityActionBinding {
                action_id: Some("capture_payment"),
                eis_verb: "commit_agreement",
                permission: "payments.manage",
                from_states: &["open", "authorized"],
                to_state: "settled",
                confirm: false,
            },
        ],
    },
    CapabilityActionRule {
        prefix: "procurement.",
        pattern: "approval",
        task_id: None,
        title_en: "Approve mandate threshold",
        title_de: "Mandats-Freigabe erteilen",
        title_es: "Aprobar umbral de mandato",
        title_fr: "Approuver le seuil du mandat",
        states: &["pending_approval", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "approve_mandate_action",
            permission: "b2b.manage",
            from_states: &["pending_approval"],
            to_state: "completed",
            confirm: true,
        }],
    },
    CapabilityActionRule {
        prefix: "orders.",
        pattern: "fulfillment",
        task_id: None,
        title_en: "Attest obligation fulfillment",
        title_de: "Verpflichtung nachweisen",
        title_es: "Atestiguar cumplimiento de obligación",
        title_fr: "Attester l'exécution de l'obligation",
        states: &["ready", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "submit_attestation",
            permission: "orders.write",
            from_states: &["ready"],
            to_state: "completed",
            confirm: true,
        }],
    },
    CapabilityActionRule {
        prefix: "metering.",
        pattern: "metering",
        task_id: None,
        title_en: "Close metered billing period",
        title_de: "Verbrauchsperiode abschließen",
        title_es: "Cerrar período de medición",
        title_fr: "Clôturer la période de facturation",
        states: &["open", "completed"],
        bindings: &[CapabilityActionBinding {
            action_id: None,
            eis_verb: "close_billing_period",
            permission: "orders.write",
            from_states: &["open"],
            to_state: "completed",
            confirm: true,
        }],
    },
];

/// Cross-channel projection bundle emitted deterministically for HTTP, SDK, CLI, and MCP.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelProjectionBundle {
    pub profile_id: String,
    pub project_lock_digest: String,
    pub model_lock_digest: String,
    pub actions: Vec<Value>,
    pub mcp_tools: Vec<Value>,
    pub sdk_operations: Vec<String>,
    pub cli_commands: Vec<String>,
}

fn localized_title(
    en: &str,
    de: &str,
    es: &str,
    fr: &str,
) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([
        ("en".into(), BTreeMap::from([("title".into(), en.into())])),
        ("de".into(), BTreeMap::from([("title".into(), de.into())])),
        ("es".into(), BTreeMap::from([("title".into(), es.into())])),
        ("fr".into(), BTreeMap::from([("title".into(), fr.into())])),
    ])
}

/// Derive a deterministic TaskSpec cleanly from any capability via ActionSpace rules (including unknown capabilities).
pub fn task_spec_for_capability(cap: &str) -> TaskSpec {
    let channels = vec![
        SurfaceChannel::Agent,
        SurfaceChannel::Storefront,
        SurfaceChannel::Admin,
        SurfaceChannel::Embed,
    ];
    let matched = CAPABILITY_RULES.iter().find(|r| cap.starts_with(r.prefix));
    let (pattern, task_id, title, states, actions) = match matched {
        Some(rule) => (
            rule.pattern.to_string(),
            rule.task_id.map(str::to_string),
            localized_title(rule.title_en, rule.title_de, rule.title_es, rule.title_fr),
            rule.states
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>(),
            rule.bindings
                .iter()
                .map(|b| ActionBinding {
                    id: b
                        .action_id
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("eis.{}", b.eis_verb)),
                    operation: format!("commerce.eis.{}", b.eis_verb),
                    label_key: "title".into(),
                    required_permissions: if b.permission.is_empty() {
                        vec![]
                    } else {
                        vec![b.permission.to_string()]
                    },
                    from_states: b.from_states.iter().map(|s| (*s).to_string()).collect(),
                    to_state: b.to_state.to_string(),
                    requires_approval: b.confirm,
                })
                .collect::<Vec<_>>(),
        ),
        None => {
            let label = cap.replace('.', " ");
            (
                "dynamic".to_string(),
                None,
                localized_title(&label, &label, &label, &label),
                vec!["ready".into(), "completed".into()],
                vec![ActionBinding {
                    id: "eis.inspect_action_space".into(),
                    operation: "commerce.eis.inspect_action_space".into(),
                    label_key: "title".into(),
                    required_permissions: vec![],
                    from_states: vec!["ready".into()],
                    to_state: "completed".into(),
                    requires_approval: false,
                }],
            )
        }
    };
    let module_name = cap.split('.').next().unwrap_or("kernel").to_string();
    let initial_state = states.first().cloned().unwrap_or_else(|| "ready".into());
    TaskSpec {
        id: task_id.unwrap_or_else(|| format!("task.eis.{}", cap.replace('.', "_"))),
        version: "1.0.0".into(),
        module: module_name,
        goal_key: "title".into(),
        channels,
        roles: vec!["merchant".into(), "agent".into(), "customer".into()],
        states,
        initial_state,
        pattern,
        data_schema: json!({
            "type": "object",
            "properties": {
                "tenant": { "type": "string" },
                "principalId": { "type": "string" }
            }
        }),
        actions,
        locales: title,
    }
}

/// Prefer a registered machine-readable CapabilityContract over prefix rules when resolving a capability's TaskSpec.
pub fn task_spec_for_capability_with_registry(
    cap: &str,
    provider_id: Option<&str>,
    registry: &crate::capability_contract::CapabilityRegistry,
) -> Check<TaskSpec> {
    if let Some(contract) = provider_id
        .and_then(|p| registry.get(cap, p))
        .or_else(|| registry.providers_for(cap).first())
    {
        return contract.to_task_spec();
    }
    Ok(task_spec_for_capability(cap))
}

fn commitment_task_spec(c: &crate::profile::CommitmentSpec, channel: SurfaceChannel) -> TaskSpec {
    let (pattern, en, de, es, fr) = match c.commitment.as_str() {
        "deliver" => (
            "fulfillment",
            "Deliver committed item",
            "Zugesagte Lieferung erfüllen",
            "Entregar artículo comprometido",
            "Livrer l'article engagé",
        ),
        "loan_and_return" => (
            "allocation",
            "Loan and return asset",
            "Objekt überlassen und zurücknehmen",
            "Prestar y devolver activo",
            "Prêter et restituer l'actif",
        ),
        "reserve_window" => (
            "allocation",
            "Reserve capacity window",
            "Kapazitätszeitfenster reservieren",
            "Reservar ventana de capacidad",
            "Réserver un créneau de capacité",
        ),
        "grant_access" => (
            "entitlement",
            "Grant access entitlement",
            "Zugangsrecht bereitstellen",
            "Conceder derecho de acceso",
            "Accorder le droit d'accès",
        ),
        "provide_service" => (
            "process",
            "Deliver service milestone",
            "Dienstleistungsmeilenstein erbringen",
            "Entregar hito de servicio",
            "Livrer le jalon de service",
        ),
        "meter_usage" => (
            "metering",
            "Record and rate usage",
            "Verbrauch erfassen und abrechnen",
            "Registrar y tarificar consumo",
            "Enregistrer et tarifer l'usage",
        ),
        "split_settlement" => (
            "settlement",
            "Settle multi-party split",
            "Erlösaufteilung abrechnen",
            "Liquidar reparto multiparte",
            "Régler la répartition multipartite",
        ),
        _ => (
            "valuation",
            "Negotiate and accept quote",
            "Angebot verhandeln und annehmen",
            "Negociar y aceptar presupuesto",
            "Négocier et accepter le devis",
        ),
    };
    let (chan_tag, operation, requires_approval) = match channel {
        SurfaceChannel::Storefront => {
            let op = match c.commitment.as_str() {
                "reserve_window" | "loan_and_return" => "commerce.eis.reserve_allocation",
                "quote_agreement" => "commerce.eis.request_quote",
                _ => "commerce.eis.commit_agreement",
            };
            ("storefront", op, false)
        }
        SurfaceChannel::Admin => {
            let op = match c.charge.as_str() {
                "usage" | "recurring" => "commerce.eis.close_billing_period",
                _ => "commerce.eis.submit_attestation",
            };
            ("admin", op, true)
        }
        SurfaceChannel::Agent => {
            let op = match c.commitment.as_str() {
                "meter_usage" => "commerce.eis.record_meter_reading",
                "split_settlement" => "commerce.eis.approve_mandate_action",
                _ => "commerce.eis.inspect_action_space",
            };
            ("agent", op, c.commitment == "split_settlement")
        }
        SurfaceChannel::Embed => {
            let op = match c.commitment.as_str() {
                "reserve_window" | "loan_and_return" => "commerce.eis.reserve_allocation",
                _ => "commerce.eis.discover_offers",
            };
            ("embed", op, false)
        }
    };
    let suffix = c
        .period
        .as_deref()
        .map(|p| format!(".{p}"))
        .unwrap_or_default();
    TaskSpec {
        id: format!(
            "task.commitment.{}.{}.{chan_tag}{suffix}",
            c.commitment, c.charge
        ),
        version: "1.0.0".into(),
        module: "commitment".into(),
        goal_key: "title".into(),
        channels: vec![channel],
        roles: vec!["merchant".into(), "agent".into(), "customer".into()],
        states: vec!["planned".into(), "active".into(), "settled".into()],
        initial_state: "planned".into(),
        pattern: pattern.into(),
        data_schema: json!({
            "type": "object",
            "properties": {
                "lineId": { "type": "string" },
                "commitment": { "type": "string" },
                "charge": { "type": "string" },
                "resourceType": { "type": "string" }
            }
        }),
        actions: vec![ActionBinding {
            id: format!("{}.{}.{}", c.commitment, c.charge, chan_tag),
            operation: operation.into(),
            label_key: "title".into(),
            required_permissions: vec![],
            from_states: vec!["planned".into(), "active".into()],
            to_state: "settled".into(),
            requires_approval,
        }],
        locales: localized_title(en, de, es, fr),
    }
}

/// Compile every capability and explicit commitment of any declarative BusinessModelProfile into channel-specific TaskSpecs.
pub fn task_specs_for_profile(
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
) -> Check<Vec<TaskSpec>> {
    profile.validate()?;
    let cap_ids: BTreeSet<&str> = profile.capabilities.iter().map(|c| c.id.as_str()).collect();
    let mut specs = Vec::new();
    let mut seen_ids = BTreeSet::new();
    for cap in cap_ids {
        let spec = task_spec_for_capability(cap);
        if spec.channels.contains(&channel) && seen_ids.insert(spec.id.clone()) {
            spec.validate()?;
            specs.push(spec);
        }
    }
    for commitment in &profile.commitments {
        let spec = commitment_task_spec(commitment, channel);
        if seen_ids.insert(spec.id.clone()) {
            spec.validate()?;
            specs.push(spec);
        }
    }
    Ok(specs)
}

/// Compile unified cross-channel projections (HTTP, SDK, CLI, MCP) from a KernelRegistry + ProjectLock + ModelLock.
#[cfg(feature = "kernel")]
#[allow(clippy::too_many_arguments)]
pub fn compile_channel_projections(
    tenant: &str,
    principal_id: &str,
    registry: &KernelRegistry,
    project_lock: &ProjectLock,
    model_lock: &ModelLock,
    offers: &[OfferVersion],
    agreement: Option<&Agreement>,
    obligations: &[(String, ObligationNode)],
    edges: &[ObligationEdge],
    amendments: &[Amendment],
    meter_readings: &[MeterReading],
    outbox_effects: &[OutboxEffect],
    mandates: &[Mandate],
) -> (ActionSpaceReport, ChannelProjectionBundle) {
    let evaluators: Vec<EvaluatorSummary> = registry
        .valuations_for(tenant)
        .into_iter()
        .map(|meta| EvaluatorSummary {
            mcp_tool_name: port_mcp_tool_name(&meta.port_id, &meta.version),
            id: format!("{}@{}", meta.port_id, meta.version),
            port_id: meta.port_id.clone(),
            version: meta.version.clone(),
            runtime_kind: match meta.runtime_kind {
                PortRuntimeKind::NativeRust => "rust".into(),
                PortRuntimeKind::WasmComponent => "wasm".into(),
            },
            artifact_digest: meta.digest.clone(),
            unit_schema: json!({
                "type": "object",
                "properties": {
                    "unitMinor": { "type": "integer" },
                    "quantity": { "type": "integer", "minimum": 0 },
                    "usageUnits": { "type": "integer", "minimum": 0 },
                    "taxBps": { "type": "integer", "minimum": 0 },
                    "currency": { "type": "string", "minLength": 3, "maxLength": 3 }
                }
            }),
            status: "active".into(),
        })
        .collect();

    let report = compute_action_space(
        tenant,
        principal_id,
        project_lock,
        std::slice::from_ref(model_lock),
        offers,
        &[],
        &evaluators,
        agreement,
        obligations,
        edges,
        amendments,
        meter_readings,
        outbox_effects,
        mandates,
    );

    let actions: Vec<Value> = report
        .actions
        .iter()
        .map(|a| serde_json::to_value(a).unwrap_or_default())
        .collect();
    let sdk_operations: Vec<String> = report
        .actions
        .iter()
        .map(|a| a.mcp_tool_name.clone())
        .collect();
    let cli_commands: Vec<String> = report
        .actions
        .iter()
        .map(|a| format!("veyndo eis exec {}", a.verb))
        .collect();

    let bundle = ChannelProjectionBundle {
        profile_id: model_lock.model_id.clone(),
        project_lock_digest: project_lock.lock_digest.clone(),
        model_lock_digest: model_lock.digest.clone(),
        actions,
        mcp_tools: report.mcp_tools.clone(),
        sdk_operations,
        cli_commands,
    };

    (report, bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::BusinessModelProfile;

    #[cfg(feature = "kernel")]
    #[test]
    fn unknown_wasm_plugin_projects_identically_to_action_space_and_mcp() {
        use std::sync::Arc;
        use veyndo_kernel::binding::ModelDefinition;
        use veyndo_kernel::principal::Mandate;
        use veyndo_kernel::traits::KernelRegistry;
        use veyndo_kernel::wasm::{WasmResourceBudget, WasmValuationPort};

        let mut reg = KernelRegistry::new();
        let wasm_wat = veyndo_kernel::wasm::LINEAR_EVALUATOR_WAT;
        let port = Arc::new(
            WasmValuationPort::from_wat(
                "holdout.dynamic.wasm",
                "1.2.3",
                wasm_wat,
                WasmResourceBudget::default(),
            )
            .unwrap(),
        );
        reg.register_shop_valuation("t", port).unwrap();

        let pl = ProjectLock {
            project_id: "test-dyn".into(),
            modules: BTreeMap::new(),
            capabilities: vec!["holdout.dynamic".into()],
            lock_digest: "1".repeat(64),
        };
        let ml = ModelLock {
            id: "dyn@1.0.0".into(),
            model_id: "dyn".into(),
            version: "1.0.0".into(),
            digest: "2".repeat(64),
            project_lock_digest: "1".repeat(64),
            definition: ModelDefinition {
                model_id: "dyn".into(),
                version: "1.0.0".into(),
                required_capabilities: vec!["holdout.dynamic".into()],
                parameters: BTreeMap::new(),
                obligations: vec![],
                edges: vec![],
            },
        };
        let mandate = Mandate {
            tenant: "t".into(),
            id: "m".into(),
            principal_id: "actor".into(),
            role: "operator".into(),
            allowed_actions: BTreeSet::from(["*".into()]),
            delegated_from: None,
            approval_threshold_minor: None,
            budget_ceiling_minor: None,
            budget_unit: None,
            spent_minor: 0,
            expires_at_epoch_secs: None,
            active: true,
            revision: 1,
        };
        let (report, bundle) = compile_channel_projections(
            "t",
            "actor",
            &reg,
            &pl,
            &ml,
            &[],
            None,
            &[],
            &[],
            &[],
            &[],
            &[],
            &[mandate],
        );
        assert!(
            report
                .actions
                .iter()
                .any(|a| a.mcp_tool_name == "eis.port.holdout_dynamic_wasm_1_2_3")
        );
        assert!(
            bundle
                .mcp_tools
                .iter()
                .any(|t| t["name"] == "eis.port.holdout_dynamic_wasm_1_2_3")
        );
        assert!(
            bundle
                .sdk_operations
                .contains(&"eis.port.holdout_dynamic_wasm_1_2_3".to_string())
        );
    }

    #[test]
    fn action_space_handles_unknown_capabilities_without_hardcoded_list() {
        let p = BusinessModelProfile::from_json(
            r#"{"id":"x","version":"1.0.0","title":"X","capabilities":[{"id":"vendor.milestone","version":"^1.0"}]}"#,
        )
        .unwrap();
        let specs = task_specs_for_profile(&p, SurfaceChannel::Agent).unwrap();
        assert_eq!(specs.len(), 1);
        assert_eq!(
            specs[0].actions[0].operation,
            "commerce.eis.inspect_action_space"
        );
    }
}
