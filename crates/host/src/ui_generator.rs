//! Semantic task contracts (UI1), domain-agnostic interaction library (UI2), full 4-surface app generator (UI3), and manual-preserving incremental adaptation (UI7).
use crate::Check;
use crate::capability_contract::CapabilityContract;
use crate::tasks::{SurfaceChannel, SurfaceRevision};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One semantic input field carrying dependencies, availability source, constraints, and default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticTaskInput {
    pub name: String,
    pub input_type: String,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<Value>,
    #[serde(default)]
    pub constraints: Vec<String>,
}

/// UI1: Enriched semantic description of what a user wants to achieve and decide before executing an action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticTaskContract {
    pub task_id: String,
    pub capability_id: String,
    pub goal: String,
    pub decision_context: Vec<String>,
    pub inputs: Vec<SemanticTaskInput>,
    pub alternatives: Vec<String>,
    pub preview_fields: Vec<String>,
    pub consequences: Vec<String>,
    pub follow_up_states: Vec<String>,
    pub confirmation_required: bool,
    pub primary_operation: String,
    pub permissions: Vec<String>,
    pub channels: Vec<SurfaceChannel>,
    pub recommended_patterns: Vec<String>,
    pub locales: BTreeMap<String, BTreeMap<String, String>>,
}

impl SemanticTaskContract {
    /// Rejects incomplete semantic contracts missing goal, inputs/preview, mandatory locales, or patterns.
    pub fn validate(&self) -> Check<()> {
        if self.task_id.trim().is_empty()
            || self.goal.trim().is_empty()
            || self.primary_operation.trim().is_empty()
        {
            return Err(format!(
                "semantic task '{}' requires taskId, goal and primaryOperation",
                self.task_id
            ));
        }
        if self.channels.is_empty() || self.recommended_patterns.is_empty() {
            return Err(format!(
                "semantic task '{}' requires channels and recommendedPatterns",
                self.task_id
            ));
        }
        for locale in ["en", "de", "es"] {
            if !self.locales.contains_key(locale) {
                return Err(format!(
                    "semantic task '{}' missing required locale '{locale}'",
                    self.task_id
                ));
            }
        }
        let known_inputs: BTreeSet<&str> = self.inputs.iter().map(|i| i.name.as_str()).collect();
        for inp in &self.inputs {
            for dep in &inp.depends_on {
                if !known_inputs.contains(dep.as_str()) {
                    return Err(format!(
                        "semantic task '{}' input '{}' depends on unknown input '{dep}'",
                        self.task_id, inp.name
                    ));
                }
            }
        }
        Ok(())
    }
}

/// UI2: Reusable, business-model-free interaction pattern descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionPattern {
    pub id: &'static str,
    pub category: &'static str,
    pub accessibility_role: &'static str,
    pub mobile_layout: &'static str,
    pub label_en: &'static str,
    pub label_de: &'static str,
    pub label_es: &'static str,
}

/// The domain-agnostic interaction patterns in 12 categories. Each has records of the product to show; a picker for the
/// person in charge is not among them because no record names one.
pub const UNIVERSAL_PATTERNS: &[InteractionPattern] = &[
    pat(
        "search_bar",
        "discover",
        "search",
        "sticky-top",
        "Search",
        "Suche",
        "Buscar",
    ),
    pat(
        "facet_filter",
        "discover",
        "region",
        "bottom-sheet",
        "Filters",
        "Filter",
        "Filtros",
    ),
    pat(
        "card_grid",
        "discover",
        "list",
        "single-column",
        "Collection",
        "Übersicht",
        "Colección",
    ),
    pat(
        "comparison_table",
        "compare",
        "table",
        "swipe-cards",
        "Compare",
        "Vergleichen",
        "Comparar",
    ),
    pat(
        "alternative_picker",
        "compare",
        "radiogroup",
        "stacked-list",
        "Alternatives",
        "Alternativen",
        "Alternativas",
    ),
    pat(
        "diff_summary",
        "compare",
        "region",
        "stacked-diff",
        "Change summary",
        "Änderungen",
        "Resumen de cambios",
    ),
    pat(
        "variant_selector",
        "select",
        "radiogroup",
        "chip-wrap",
        "Variants",
        "Varianten",
        "Variantes",
    ),
    pat(
        "option_configurator",
        "select",
        "form",
        "step-wizard",
        "Configurator",
        "Konfigurator",
        "Configurador",
    ),
    pat(
        "quantity_stepper",
        "select",
        "spinbutton",
        "inline-stepper",
        "Quantity",
        "Menge",
        "Cantidad",
    ),
    pat(
        "availability_calendar",
        "availability",
        "grid",
        "month-scroll",
        "Calendar",
        "Kalender",
        "Calendario",
    ),
    pat(
        "time_slot_picker",
        "availability",
        "listbox",
        "chip-grid",
        "Time slots",
        "Zeitfenster",
        "Franjas horarias",
    ),
    pat(
        "occupancy_schedule",
        "availability",
        "grid",
        "day-agenda",
        "Occupancy",
        "Belegung",
        "Ocupación",
    ),
    pat(
        "price_breakdown",
        "pricing",
        "region",
        "collapsible",
        "Price breakdown",
        "Preisaufschlüsselung",
        "Desglose de precio",
    ),
    pat(
        "tariff_comparison",
        "pricing",
        "table",
        "swipe-cards",
        "Tariff comparison",
        "Tarifvergleich",
        "Comparación de tarifas",
    ),
    pat(
        "discount_preview",
        "pricing",
        "status",
        "inline-banner",
        "Discount preview",
        "Rabattvorschau",
        "Vista previa de descuento",
    ),
    pat(
        "quote_review",
        "agreements",
        "article",
        "single-column",
        "Quote review",
        "Angebotsansicht",
        "Revisión de presupuesto",
    ),
    pat(
        "consent_acceptance",
        "agreements",
        "form",
        "sticky-cta",
        "Agreement consent",
        "Zustimmung",
        "Aceptación",
    ),
    pat(
        "amendment_editor",
        "agreements",
        "form",
        "drawer-full",
        "Amendment",
        "Änderung",
        "Modificación",
    ),
    pat(
        "data_table",
        "admin",
        "table",
        "summary-cards",
        "Records table",
        "Tabelle",
        "Tabla",
    ),
    pat(
        "detail_drawer",
        "admin",
        "dialog",
        "full-sheet",
        "Details",
        "Detailansicht",
        "Detalles",
    ),
    pat(
        "bulk_action_bar",
        "admin",
        "toolbar",
        "bottom-bar",
        "Bulk actions",
        "Massenaktionen",
        "Acciones en lote",
    ),
    pat(
        "kanban_board",
        "planning",
        "region",
        "column-tabs",
        "Board",
        "Kanban",
        "Tablero",
    ),
    pat(
        "lifecycle_timeline",
        "planning",
        "list",
        "vertical-rail",
        "Timeline",
        "Zeitleiste",
        "Línea de tiempo",
    ),
    pat(
        "resource_planner",
        "planning",
        "grid",
        "day-agenda",
        "Resource planner",
        "Ressourcenplanung",
        "Planificador",
    ),
    pat(
        "kpi_stat_strip",
        "analytics",
        "region",
        "two-column",
        "Key metrics",
        "Kennzahlen",
        "Indicadores",
    ),
    pat(
        "trend_chart",
        "analytics",
        "img",
        "full-width",
        "Trend chart",
        "Verlaufsdiagramm",
        "Gráfico",
    ),
    pat(
        "variance_report",
        "analytics",
        "table",
        "summary-cards",
        "Variance report",
        "Abweichungen",
        "Desviaciones",
    ),
    pat(
        "approval_queue",
        "workflows",
        "list",
        "action-cards",
        "Approvals",
        "Freigaben",
        "Aprobaciones",
    ),
    pat(
        "task_checklist",
        "workflows",
        "list",
        "stacked-check",
        "Checklist",
        "Aufgabenliste",
        "Lista de tareas",
    ),
    pat(
        "progress_stepper",
        "workflows",
        "list",
        "compact-bar",
        "Progress",
        "Fortschritt",
        "Progreso",
    ),
    pat(
        "invoice_ledger",
        "billing",
        "table",
        "summary-cards",
        "Invoices",
        "Rechnungen",
        "Facturas",
    ),
    pat(
        "credit_balance",
        "billing",
        "status",
        "card",
        "Balance",
        "Guthaben",
        "Saldo",
    ),
    pat(
        "usage_meter",
        "billing",
        "meter",
        "card",
        "Usage meter",
        "Verbrauch",
        "Consumo",
    ),
    pat(
        "comment_thread",
        "collaboration",
        "feed",
        "full-width",
        "Comments",
        "Kommentare",
        "Comentarios",
    ),
    pat(
        "audit_history",
        "collaboration",
        "list",
        "vertical-rail",
        "History",
        "Historie",
        "Historial",
    ),
];

const fn pat(
    id: &'static str,
    category: &'static str,
    accessibility_role: &'static str,
    mobile_layout: &'static str,
    label_en: &'static str,
    label_de: &'static str,
    label_es: &'static str,
) -> InteractionPattern {
    InteractionPattern {
        id,
        category,
        accessibility_role,
        mobile_layout,
        label_en,
        label_de,
        label_es,
    }
}

/// Look up a pattern from the universal library by ID.
pub fn find_pattern(id: &str) -> Option<&'static InteractionPattern> {
    UNIVERSAL_PATTERNS.iter().find(|p| p.id == id)
}

/// Deterministically select domain-agnostic interaction patterns for a capability contract.
pub fn select_patterns(contract: &CapabilityContract) -> Vec<String> {
    let mut chosen = BTreeSet::new();
    let lower_pattern = contract.ui_requirements.pattern.to_ascii_lowercase();
    let lower_inputs = contract.inputs.to_string().to_ascii_lowercase();
    let lower_outputs = contract.outputs.to_string().to_ascii_lowercase();
    let lower_events = contract.events.join(" ").to_ascii_lowercase();

    if lower_pattern.contains("discover") || lower_inputs.contains("query") {
        chosen.extend(["search_bar", "facet_filter", "card_grid"]);
    }
    if lower_pattern.contains("alloc")
        || lower_inputs.contains("period")
        || lower_inputs.contains("window")
        || lower_inputs.contains("slot")
    {
        chosen.extend([
            "availability_calendar",
            "time_slot_picker",
            "occupancy_schedule",
        ]);
    }
    if lower_pattern.contains("valu")
        || lower_outputs.contains("total")
        || lower_outputs.contains("price")
    {
        chosen.extend(["price_breakdown", "quote_review"]);
    }
    if lower_pattern.contains("meter") || lower_inputs.contains("usage") {
        chosen.extend(["usage_meter", "invoice_ledger", "trend_chart"]);
    }
    if lower_pattern.contains("settle")
        || lower_outputs.contains("invoice")
        || lower_events.contains("settled")
    {
        chosen.extend(["invoice_ledger", "credit_balance", "audit_history"]);
    }
    if contract.transitions.iter().any(|t| t.requires_approval) {
        chosen.extend(["approval_queue", "consent_acceptance"]);
    }
    if lower_inputs.contains("quantity") {
        chosen.insert("quantity_stepper");
    }
    if contract
        .ui_requirements
        .channels
        .contains(&SurfaceChannel::Admin)
    {
        chosen.extend(["data_table", "detail_drawer", "lifecycle_timeline"]);
    }
    if chosen.is_empty() {
        chosen.extend(["option_configurator", "progress_stepper", "audit_history"]);
    }
    chosen.into_iter().map(str::to_string).collect()
}

/// Derive a full `SemanticTaskContract` directly from any `CapabilityContract` (including unknown capabilities).
pub fn derive_semantic_contract(contract: &CapabilityContract) -> Check<SemanticTaskContract> {
    contract.validate()?;
    let props = contract
        .inputs
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let required: BTreeSet<String> = contract
        .inputs
        .get("required")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let input_names: Vec<String> = props.keys().cloned().collect();
    let mut inputs = Vec::new();
    for (name, schema) in &props {
        let input_type = schema
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("string")
            .to_string();
        let depends_on = if (name.contains("period") || name.contains("slot"))
            && input_names.iter().any(|n| n.contains("resource"))
        {
            input_names
                .iter()
                .filter(|n| n.contains("resource"))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        inputs.push(SemanticTaskInput {
            name: name.clone(),
            input_type,
            required: required.contains(name),
            source: Some(format!("{}.options", contract.id)),
            depends_on,
            availability_ref: (name.contains("period") || name.contains("slot"))
                .then(|| format!("{}.capacity", contract.id)),
            default_value: schema.get("default").cloned(),
            constraints: vec![],
        });
    }
    let preview_fields: Vec<String> = contract
        .outputs
        .get("properties")
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let primary = contract
        .transitions
        .first()
        .ok_or_else(|| format!("capability '{}' lacks transitions", contract.id))?;
    let mut consequences = vec![format!("transitions to state '{}'", primary.to_state)];
    if contract.compensation.supported {
        consequences.push(format!(
            "reversible via '{}'",
            contract
                .compensation
                .action
                .as_deref()
                .unwrap_or("compensate")
        ));
    }
    let follow_up_states: Vec<String> = contract
        .states
        .iter()
        .filter(|s| s.as_str() != contract.initial_state)
        .cloned()
        .collect();
    let semantic = SemanticTaskContract {
        task_id: format!("semantic.{}", contract.id),
        capability_id: contract.id.clone(),
        goal: contract.function.clone(),
        decision_context: preview_fields.clone(),
        inputs,
        alternatives: vec!["compare_available_providers".into()],
        preview_fields,
        consequences,
        follow_up_states,
        confirmation_required: contract.transitions.iter().any(|t| t.requires_approval)
            || contract.compensation.supported,
        primary_operation: primary.operation.clone(),
        permissions: contract.permissions.clone(),
        channels: contract.ui_requirements.channels.clone(),
        recommended_patterns: select_patterns(contract),
        locales: contract.ui_requirements.locales.clone(),
    };
    semantic.validate()?;
    Ok(semantic)
}

/// Generated page inside one of the 4 application surfaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedPageSpec {
    pub route: String,
    pub task_id: String,
    pub capability_id: String,
    pub patterns: Vec<String>,
    pub data_source_operation: String,
    pub required_permissions: Vec<String>,
    pub preview_fields: Vec<String>,
    pub confirmation_required: bool,
    pub mobile_layouts: Vec<String>,
    pub analytics_events: Vec<String>,
}

/// Complete specification for one generated application surface (Storefront, Admin, Account/Embed, or Agent).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedSurfaceSpec {
    pub surface: String,
    pub navigation: Vec<String>,
    pub pages: Vec<GeneratedPageSpec>,
    pub error_recovery_keys: Vec<String>,
    pub supported_locales: Vec<String>,
    pub accessibility_checks: Vec<String>,
    pub breakpoints_px: Vec<u16>,
    pub revision: SurfaceRevision,
}

/// UI3: Complete multi-surface application generated solely from capability contracts (0 React edits).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedAppSpec {
    pub app_id: String,
    pub version: String,
    pub storefront: GeneratedSurfaceSpec,
    pub admin: GeneratedSurfaceSpec,
    pub account: GeneratedSurfaceSpec,
    pub agent: GeneratedSurfaceSpec,
    pub spec_digest: String,
}

fn build_surface_spec(
    surface_name: &str,
    prefix: &str,
    tasks: &[SemanticTaskContract],
    channel: SurfaceChannel,
    existing_revision: Option<&SurfaceRevision>,
) -> GeneratedSurfaceSpec {
    let mut pages = Vec::new();
    let mut navigation = Vec::new();
    let mut generated_blocks = BTreeMap::new();
    for task in tasks {
        if !task.channels.contains(&channel) {
            continue;
        }
        let route = format!("{prefix}/{}", task.capability_id.replace('.', "/"));
        let mobile_layouts: Vec<String> = task
            .recommended_patterns
            .iter()
            .filter_map(|id| find_pattern(id).map(|p| format!("{id}:{}", p.mobile_layout)))
            .collect();
        navigation.push(route.clone());
        generated_blocks.insert(
            task.capability_id.clone(),
            format!("patterns=[{}]", task.recommended_patterns.join(",")),
        );
        pages.push(GeneratedPageSpec {
            route,
            task_id: task.task_id.clone(),
            capability_id: task.capability_id.clone(),
            patterns: task.recommended_patterns.clone(),
            data_source_operation: task.primary_operation.clone(),
            required_permissions: task.permissions.clone(),
            preview_fields: task.preview_fields.clone(),
            confirmation_required: task.confirmation_required,
            mobile_layouts,
            analytics_events: vec![
                format!("{}.viewed", task.capability_id),
                format!("{}.completed", task.capability_id),
            ],
        });
    }
    let revision = match existing_revision {
        Some(prev) => prev.regenerate(generated_blocks),
        None => SurfaceRevision {
            revision: 1,
            generated_blocks,
            manual_protected: BTreeMap::new(),
        },
    };
    GeneratedSurfaceSpec {
        surface: surface_name.into(),
        navigation,
        pages,
        error_recovery_keys: vec![
            "errors.validation".into(),
            "errors.conflict_stale_revision".into(),
            "errors.permission_denied".into(),
        ],
        supported_locales: vec!["en".into(), "de".into(), "es".into()],
        accessibility_checks: vec![
            "landmark_structure".into(),
            "keyboard_navigation".into(),
            "focus_order".into(),
            "aria_labels".into(),
        ],
        breakpoints_px: vec![375, 768, 1280, 1536],
        revision,
    }
}

/// UI3: Generate Storefront, Admin, Account/Embed, and Agent specs for any capability contract set.
pub fn generate_full_app(
    app_id: &str,
    version: &str,
    contracts: &[CapabilityContract],
) -> Check<GeneratedAppSpec> {
    let tasks: Vec<SemanticTaskContract> = contracts
        .iter()
        .map(derive_semantic_contract)
        .collect::<Check<Vec<_>>>()?;
    let storefront = build_surface_spec(
        "storefront",
        "/shop",
        &tasks,
        SurfaceChannel::Storefront,
        None,
    );
    let admin = build_surface_spec("admin", "/admin", &tasks, SurfaceChannel::Admin, None);
    let account = build_surface_spec("account", "/account", &tasks, SurfaceChannel::Embed, None);
    let agent = build_surface_spec("agent", "/eis", &tasks, SurfaceChannel::Agent, None);
    let spec_digest =
        crate::plan::digest(&(&app_id, &version, &storefront, &admin, &account, &agent));
    Ok(GeneratedAppSpec {
        app_id: app_id.into(),
        version: version.into(),
        storefront,
        admin,
        account,
        agent,
        spec_digest,
    })
}

/// UI7: Diff report emitted when activating new capabilities on an existing customized application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptedAppReport {
    pub app: GeneratedAppSpec,
    pub added_storefront_routes: Vec<String>,
    pub added_admin_routes: Vec<String>,
    pub added_account_routes: Vec<String>,
    pub added_agent_routes: Vec<String>,
    pub preserved_manual_blocks: usize,
}

/// UI7: Adapt an existing 4-surface app to newly activated capabilities while preserving 100% of manual protected blocks.
pub fn adapt_app_with_capabilities(
    existing: &GeneratedAppSpec,
    all_contracts: &[CapabilityContract],
    next_version: &str,
) -> Check<AdaptedAppReport> {
    let tasks: Vec<SemanticTaskContract> = all_contracts
        .iter()
        .map(derive_semantic_contract)
        .collect::<Check<Vec<_>>>()?;
    let storefront = build_surface_spec(
        "storefront",
        "/shop",
        &tasks,
        SurfaceChannel::Storefront,
        Some(&existing.storefront.revision),
    );
    let admin = build_surface_spec(
        "admin",
        "/admin",
        &tasks,
        SurfaceChannel::Admin,
        Some(&existing.admin.revision),
    );
    let account = build_surface_spec(
        "account",
        "/account",
        &tasks,
        SurfaceChannel::Embed,
        Some(&existing.account.revision),
    );
    let agent = build_surface_spec(
        "agent",
        "/eis",
        &tasks,
        SurfaceChannel::Agent,
        Some(&existing.agent.revision),
    );
    let diff_routes = |old: &GeneratedSurfaceSpec, new: &GeneratedSurfaceSpec| -> Vec<String> {
        let prev: BTreeSet<&str> = old.navigation.iter().map(String::as_str).collect();
        new.navigation
            .iter()
            .filter(|r| !prev.contains(r.as_str()))
            .cloned()
            .collect()
    };
    let preserved = storefront.revision.manual_protected.len()
        + admin.revision.manual_protected.len()
        + account.revision.manual_protected.len()
        + agent.revision.manual_protected.len();
    let spec_digest = crate::plan::digest(&(
        &existing.app_id,
        &next_version,
        &storefront,
        &admin,
        &account,
        &agent,
    ));
    Ok(AdaptedAppReport {
        added_storefront_routes: diff_routes(&existing.storefront, &storefront),
        added_admin_routes: diff_routes(&existing.admin, &admin),
        added_account_routes: diff_routes(&existing.account, &account),
        added_agent_routes: diff_routes(&existing.agent, &agent),
        preserved_manual_blocks: preserved,
        app: GeneratedAppSpec {
            app_id: existing.app_id.clone(),
            version: next_version.into(),
            storefront,
            admin,
            account,
            agent,
            spec_digest,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability_contract::{
        CapabilityTestSuite, CompensationContract, ContractExample, CostModel, RuntimeKind,
        StateTransition, UiRequirements,
    };
    use serde_json::json;

    fn contract(
        id: &str,
        pattern: &str,
        inputs: Value,
        outputs: Value,
        approval: bool,
    ) -> CapabilityContract {
        let locales = BTreeMap::from([
            ("en".into(), BTreeMap::from([("title".into(), id.into())])),
            ("de".into(), BTreeMap::from([("title".into(), id.into())])),
            ("es".into(), BTreeMap::from([("title".into(), id.into())])),
        ]);
        CapabilityContract {
            id: id.into(),
            version: "1.0.0".into(),
            provider_id: "test-provider".into(),
            runtime: RuntimeKind::NativeRust,
            ring: "ring2-transactional".into(),
            function: format!("Operate {id}"),
            eis_verb: None,
            inputs,
            outputs,
            preconditions: vec![],
            states: vec!["open".into(), "confirmed".into()],
            initial_state: "open".into(),
            transitions: vec![StateTransition {
                action: "execute".into(),
                operation: format!("{id}.execute"),
                label_key: "title".into(),
                from_states: vec!["open".into()],
                to_state: "confirmed".into(),
                requires_approval: approval,
            }],
            permissions: vec!["orders.write".into()],
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: vec![
                    SurfaceChannel::Storefront,
                    SurfaceChannel::Admin,
                    SurfaceChannel::Embed,
                    SurfaceChannel::Agent,
                ],
                pattern: pattern.into(),
                required_controls: vec![],
                locales,
            },
            events: vec![format!("{id}.done")],
            compensation: CompensationContract {
                supported: true,
                action: Some("undo".into()),
                from_states: vec!["confirmed".into()],
                to_state: Some("open".into()),
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: "low".into(),
                estimated_latency_ms: 5,
                external_fee_mode: "none".into(),
            },
            tests: CapabilityTestSuite {
                invariants: vec!["idempotent".into()],
                examples: vec![ContractExample {
                    name: "ok".into(),
                    input: json!({}),
                    expected_output: json!({}),
                }],
            },
            implementation: None,
        }
    }

    #[test]
    fn ui1_and_ui2_pattern_library_names_each_pattern_once_and_derives_semantic_dependencies() {
        let ids: BTreeSet<&str> = UNIVERSAL_PATTERNS.iter().map(|p| p.id).collect();
        assert_eq!((ids.len(), UNIVERSAL_PATTERNS.len()), (35, 35));
        let categories: BTreeSet<&str> = UNIVERSAL_PATTERNS.iter().map(|p| p.category).collect();
        assert_eq!(categories.len(), 12);

        let unknown_cap = contract(
            "x.reserve_window",
            "allocation",
            json!({
                "type": "object",
                "required": ["resource", "period", "quantity"],
                "properties": {
                    "resource": { "type": "string" },
                    "period": { "type": "string" },
                    "quantity": { "type": "integer" }
                }
            }),
            json!({
                "type": "object",
                "properties": {
                    "totalPrice": { "type": "integer" },
                    "deposit": { "type": "integer" }
                }
            }),
            true,
        );
        let sem = derive_semantic_contract(&unknown_cap).unwrap();
        let period_in = sem.inputs.iter().find(|i| i.name == "period").unwrap();
        assert_eq!(period_in.depends_on, vec!["resource"]);
        assert!(period_in.availability_ref.is_some());
        assert!(
            sem.recommended_patterns
                .contains(&"availability_calendar".to_string())
        );
        assert!(
            sem.recommended_patterns
                .contains(&"price_breakdown".to_string())
        );
        assert!(
            sem.recommended_patterns
                .contains(&"approval_queue".to_string())
        );
        assert!(
            sem.recommended_patterns
                .contains(&"quantity_stepper".to_string())
        );
    }

    #[test]
    fn ui3_and_ui7_generate_four_surfaces_and_preserve_manual_blocks_on_adaptation() {
        let base_cap = contract(
            "catalog.browse",
            "discovery",
            json!({"type": "object", "properties": {"query": {"type": "string"}}}),
            json!({"type": "object", "properties": {"items": {"type": "array"}}}),
            false,
        );
        let mut app =
            generate_full_app("unseen-merchant", "1.0.0", std::slice::from_ref(&base_cap)).unwrap();
        assert_eq!(app.storefront.pages.len(), 1);
        assert_eq!(app.admin.pages.len(), 1);
        assert_eq!(app.account.pages.len(), 1);
        assert_eq!(app.agent.pages.len(), 1);

        // Protect a manual brand hero block before activating a new capability.
        app.storefront
            .revision
            .manual_protected
            .insert("brand.hero".into(), "<custom-brand-hero />".into());
        let added_cap = contract(
            "allocation.window",
            "allocation",
            json!({"type": "object", "properties": {"resource": {"type": "string"}, "period": {"type": "string"}}}),
            json!({"type": "object", "properties": {"totalPrice": {"type": "integer"}}}),
            true,
        );
        let adapted = adapt_app_with_capabilities(&app, &[base_cap, added_cap], "1.1.0").unwrap();
        assert_eq!(
            adapted.added_storefront_routes,
            vec!["/shop/allocation/window"]
        );
        assert_eq!(adapted.added_admin_routes, vec!["/admin/allocation/window"]);
        assert_eq!(
            adapted.added_account_routes,
            vec!["/account/allocation/window"]
        );
        assert_eq!(adapted.added_agent_routes, vec!["/eis/allocation/window"]);
        assert_eq!(adapted.preserved_manual_blocks, 1);
        assert_eq!(
            adapted.app.storefront.revision.generated_blocks["brand.hero"],
            "<custom-brand-hero />"
        );
        assert_eq!(adapted.app.storefront.revision.revision, 2);
    }
}
