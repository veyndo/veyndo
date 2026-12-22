//! Unified machine-readable capability contracts (M1), swappability checks (M2), and automatic dependency resolution (M3) feeding TaskSpec and ProjectSpec without business-model hardcoding.
use crate::Check;
use crate::module::CompositionRing;
use crate::plan::{self, ProjectSpec, Requirement};
use crate::tasks::{ActionBinding, SurfaceChannel, TaskSpec};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Execution substrate backing a registered capability implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    NativeRust,
    /// Typed data, views and native handlers of a package; the platform runs it, no package code does.
    Declarative,
    WasmComponent,
    ExternalAdapter,
}

/// Opaque pointer to what implements a contract, kept by the owner of the implementation.
///
/// The key names one entry of that owner's binding and the digest pins its content, so a contract
/// can be turned back into its source only while the implementation is unchanged. It never grants
/// a right and takes no part in swap compatibility: another provider binds the same contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImplementationRef {
    pub binding: String,
    pub digest: String,
}

/// SemVer-bounded dependency declared by a capability contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapabilityDependency {
    pub capability_id: String,
    pub version_req: String,
    #[serde(default)]
    pub optional: bool,
}

/// Explicit state transition executed by a capability operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateTransition {
    pub action: String,
    pub operation: String,
    pub label_key: String,
    pub from_states: Vec<String>,
    pub to_state: String,
    #[serde(default)]
    pub requires_approval: bool,
}

/// Declarative UI surface requirements carried directly by the capability contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiRequirements {
    pub channels: Vec<SurfaceChannel>,
    pub pattern: String,
    pub required_controls: Vec<String>,
    pub locales: BTreeMap<String, BTreeMap<String, String>>,
}

/// Reversal and compensation semantics when an agreement or step is undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompensationContract {
    pub supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default)]
    pub from_states: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_state: Option<String>,
    #[serde(default)]
    pub side_effects: Vec<String>,
}

/// Execution and external cost envelope declared for planning and optimization.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CostModel {
    pub compute_class: String,
    pub estimated_latency_ms: u32,
    pub external_fee_mode: String,
}

/// Executable input/output example used to verify swappable implementations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContractExample {
    pub name: String,
    pub input: Value,
    pub expected_output: Value,
}

/// Invariants and executable examples packaged with every capability contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapabilityTestSuite {
    pub invariants: Vec<String>,
    pub examples: Vec<ContractExample>,
}

/// M1: Complete machine-readable contract unifying TaskSpec, EIS verbs, ports, and composition rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapabilityContract {
    pub id: String,
    pub version: String,
    pub provider_id: String,
    pub runtime: RuntimeKind,
    pub ring: String,
    pub function: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eis_verb: Option<String>,
    pub inputs: Value,
    pub outputs: Value,
    pub preconditions: Vec<String>,
    pub states: Vec<String>,
    pub initial_state: String,
    pub transitions: Vec<StateTransition>,
    pub permissions: Vec<String>,
    pub dependencies: Vec<CapabilityDependency>,
    pub ui_requirements: UiRequirements,
    pub events: Vec<String>,
    pub compensation: CompensationContract,
    pub cost_model: CostModel,
    pub tests: CapabilityTestSuite,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation: Option<ImplementationRef>,
}

/// The interface languages every surface of a registered capability must carry.
pub const REQUIRED_LOCALES: [&str; 3] = ["en", "de", "es"];

impl CapabilityContract {
    /// Rejects incomplete contracts, invalid SemVer, unknown states, missing EN/DE/ES locales, or missing tests.
    pub fn validate(&self) -> Check<()> {
        self.validate_structure()?;
        for required_locale in REQUIRED_LOCALES {
            if !self.ui_requirements.locales.contains_key(required_locale) {
                return Err(format!(
                    "capability '{}' missing required UI locale '{required_locale}'",
                    self.id
                ));
            }
        }
        Ok(())
    }

    /// Every rule except the interface languages: a package that lacks one stays visible in an
    /// inventory with that gap named, but it cannot be registered for a surface.
    pub fn validate_structure(&self) -> Check<()> {
        if self.id.trim().is_empty()
            || self.provider_id.trim().is_empty()
            || self.function.trim().is_empty()
        {
            return Err(format!(
                "capability contract '{}' requires id, providerId and function",
                self.id
            ));
        }
        Version::parse(&self.version).map_err(|e| {
            format!(
                "capability '{}' has invalid SemVer '{}': {e}",
                self.id, self.version
            )
        })?;
        if CompositionRing::from_label(&self.ring).is_none() {
            return Err(format!(
                "capability '{}' has unknown composition ring '{}'",
                self.id, self.ring
            ));
        }
        validate_object_schema(&self.id, "inputs", &self.inputs)?;
        validate_object_schema(&self.id, "outputs", &self.outputs)?;
        validate_states_and_transitions(self)?;
        validate_ui_and_tests(self)?;
        for dep in &self.dependencies {
            if dep.capability_id.trim().is_empty() {
                return Err(format!("capability '{}' has empty dependency id", self.id));
            }
            VersionReq::parse(&dep.version_req).map_err(|e| {
                format!(
                    "capability '{}' dependency '{}' has invalid SemVer range '{}': {e}",
                    self.id, dep.capability_id, dep.version_req
                )
            })?;
        }
        Ok(())
    }

    /// Canonical SHA-256 digest binding the full capability contract.
    pub fn digest(&self) -> String {
        plan::digest(self)
    }

    /// Compile a validated TaskSpec straight from this contract without prefix-table fallbacks.
    pub fn to_task_spec(&self) -> Check<TaskSpec> {
        self.validate()?;
        let actions = self
            .transitions
            .iter()
            .map(|t| ActionBinding {
                id: t.action.clone(),
                operation: t.operation.clone(),
                label_key: t.label_key.clone(),
                required_permissions: self.permissions.clone(),
                from_states: t.from_states.clone(),
                to_state: t.to_state.clone(),
                requires_approval: t.requires_approval,
            })
            .collect();
        let spec = TaskSpec {
            id: format!("contract.{}", self.id),
            version: self.version.clone(),
            module: self.id.split('.').next().unwrap_or("core").into(),
            goal_key: "title".into(),
            channels: self.ui_requirements.channels.clone(),
            roles: vec!["merchant".into(), "agent".into(), "customer".into()],
            states: self.states.clone(),
            initial_state: self.initial_state.clone(),
            pattern: self.ui_requirements.pattern.clone(),
            data_schema: self.inputs.clone(),
            actions,
            locales: self.ui_requirements.locales.clone(),
        };
        spec.validate()?;
        Ok(spec)
    }
}

fn validate_object_schema(cap_id: &str, field: &str, schema: &Value) -> Check<()> {
    if schema.get("type").and_then(Value::as_str) != Some("object") {
        return Err(format!(
            "capability '{cap_id}' {field} schema must declare type \"object\""
        ));
    }
    Ok(())
}

fn validate_states_and_transitions(c: &CapabilityContract) -> Check<()> {
    if c.states.is_empty() || c.transitions.is_empty() {
        return Err(format!(
            "capability '{}' requires at least one state and transition",
            c.id
        ));
    }
    let state_set: BTreeSet<&str> = c.states.iter().map(String::as_str).collect();
    if !state_set.contains(c.initial_state.as_str()) {
        return Err(format!(
            "capability '{}' initialState '{}' is not declared in states",
            c.id, c.initial_state
        ));
    }
    for tr in &c.transitions {
        if tr.action.trim().is_empty()
            || tr.operation.trim().is_empty()
            || tr.from_states.is_empty()
        {
            return Err(format!(
                "capability '{}' transition '{}' requires action, operation and fromStates",
                c.id, tr.action
            ));
        }
        if !state_set.contains(tr.to_state.as_str()) {
            return Err(format!(
                "capability '{}' transition '{}' targets unknown state '{}'",
                c.id, tr.action, tr.to_state
            ));
        }
        for from in &tr.from_states {
            if !state_set.contains(from.as_str()) {
                return Err(format!(
                    "capability '{}' transition '{}' references unknown fromState '{from}'",
                    c.id, tr.action
                ));
            }
        }
    }
    if c.compensation.supported {
        let Some(action) = c.compensation.action.as_deref() else {
            return Err(format!(
                "capability '{}' marks compensation supported without an action",
                c.id
            ));
        };
        if action.trim().is_empty() {
            return Err(format!(
                "capability '{}' compensation action is empty",
                c.id
            ));
        }
        if let Some(target) = c.compensation.to_state.as_deref()
            && !state_set.contains(target)
        {
            return Err(format!(
                "capability '{}' compensation targets unknown state '{target}'",
                c.id
            ));
        }
        for from in &c.compensation.from_states {
            if !state_set.contains(from.as_str()) {
                return Err(format!(
                    "capability '{}' compensation references unknown fromState '{from}'",
                    c.id
                ));
            }
        }
    }
    Ok(())
}

fn validate_ui_and_tests(c: &CapabilityContract) -> Check<()> {
    if c.ui_requirements.channels.is_empty() || c.ui_requirements.pattern.trim().is_empty() {
        return Err(format!(
            "capability '{}' requires UI channels and pattern",
            c.id
        ));
    }
    if c.tests.invariants.is_empty() && c.tests.examples.is_empty() {
        return Err(format!(
            "capability '{}' requires at least one invariant or example test",
            c.id
        ));
    }
    if c.cost_model.compute_class.trim().is_empty() {
        return Err(format!(
            "capability '{}' requires costModel.computeClass",
            c.id
        ));
    }
    Ok(())
}

/// What a replacement takes away from the callers, agents and screens that rely on the existing contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwapBreakKind {
    CapabilityChanged,
    CapabilityRemoved,
    VerbChanged,
    InputRequired,
    OutputOptional,
    FieldRemoved,
    TypeChanged,
    UnitChanged,
    ValuesNarrowed,
    ValuesWidened,
    LimitTightened,
    LimitLoosened,
    ExtraInputRefused,
    InitialStateChanged,
    StateRemoved,
    TransitionRemoved,
    TransitionTargetChanged,
    TransitionSourceRemoved,
    ApprovalAdded,
    ApprovalRemoved,
    PermissionAdded,
    PreconditionAdded,
    CompensationRemoved,
    CompensationChanged,
    PatternChanged,
    ChannelRemoved,
}

/// One breaking difference; `subject` is the affected field path, action, state, right or channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapBreak {
    pub kind: SwapBreakKind,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl SwapBreak {
    /// A difference that is fully described by its subject.
    pub fn of(kind: SwapBreakKind, subject: impl Into<String>) -> Self {
        Self {
            kind,
            subject: subject.into(),
            from: None,
            to: None,
        }
    }

    /// A difference between two values of the subject.
    pub fn between(
        kind: SwapBreakKind,
        subject: impl Into<String>,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            subject: subject.into(),
            from: Some(from.into()),
            to: Some(to.into()),
        }
    }
}

impl std::fmt::Display for SwapBreak {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let subject = &self.subject;
        let from = self.from.as_deref().unwrap_or(ANYTHING);
        let to = self.to.as_deref().unwrap_or(ANYTHING);
        match self.kind {
            SwapBreakKind::CapabilityChanged => {
                write!(f, "capability id mismatch: '{from}' vs '{to}'")
            }
            SwapBreakKind::CapabilityRemoved => write!(f, "capability '{subject}' is removed"),
            SwapBreakKind::VerbChanged => write!(f, "EIS verb changed: {from} -> {to}"),
            SwapBreakKind::InputRequired => write!(f, "'{subject}' becomes a required input"),
            SwapBreakKind::OutputOptional => write!(f, "'{subject}' is no longer always returned"),
            SwapBreakKind::FieldRemoved => write!(f, "drops declared field '{subject}'"),
            SwapBreakKind::TypeChanged => {
                write!(f, "'{subject}' type changed: {from} -> {to}")
            }
            SwapBreakKind::UnitChanged => {
                write!(f, "'{subject}' unit changed: {from} -> {to}")
            }
            SwapBreakKind::ValuesNarrowed => {
                write!(f, "'{subject}' accepts fewer values: {from} -> {to}")
            }
            SwapBreakKind::ValuesWidened => {
                write!(f, "'{subject}' returns new values: {from} -> {to}")
            }
            SwapBreakKind::LimitTightened => {
                write!(f, "'{subject}' limit tightened: {from} -> {to}")
            }
            SwapBreakKind::LimitLoosened => {
                write!(f, "'{subject}' limit loosened: {from} -> {to}")
            }
            SwapBreakKind::ExtraInputRefused => {
                write!(f, "'{subject}' no longer accepts undeclared fields")
            }
            SwapBreakKind::InitialStateChanged => {
                write!(f, "initialState changed: '{from}' -> '{to}'")
            }
            SwapBreakKind::StateRemoved => write!(f, "candidate removes state '{subject}'"),
            SwapBreakKind::TransitionRemoved => {
                write!(f, "candidate removes transition action '{subject}'")
            }
            SwapBreakKind::TransitionTargetChanged => write!(
                f,
                "transition '{subject}' target state changed: '{from}' -> '{to}'"
            ),
            SwapBreakKind::TransitionSourceRemoved => {
                write!(f, "transition '{subject}' drops allowed fromState '{from}'")
            }
            SwapBreakKind::ApprovalAdded => {
                write!(f, "transition '{subject}' now requires approval")
            }
            SwapBreakKind::ApprovalRemoved => {
                write!(f, "transition '{subject}' no longer requires approval")
            }
            SwapBreakKind::PermissionAdded => {
                write!(f, "candidate requires extra permission '{subject}'")
            }
            SwapBreakKind::PreconditionAdded => {
                write!(f, "candidate adds precondition '{subject}'")
            }
            SwapBreakKind::CompensationRemoved => {
                write!(f, "candidate removes compensation support")
            }
            SwapBreakKind::CompensationChanged => write!(
                f,
                "candidate alters compensation action, source or target state"
            ),
            SwapBreakKind::PatternChanged => write!(f, "UI pattern changed: '{from}' -> '{to}'"),
            SwapBreakKind::ChannelRemoved => write!(f, "candidate drops UI channel {subject}"),
        }
    }
}

/// M2: Machine-readable compatibility report emitted before swapping two providers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapCompatibilityReport {
    pub compatible: bool,
    pub capability_id: String,
    pub from_provider: String,
    pub to_provider: String,
    /// The breaking differences for software; `breaking_reasons` holds the same list as sentences.
    pub breaks: Vec<SwapBreak>,
    pub breaking_reasons: Vec<String>,
}

/// Shown where a schema declares nothing and therefore allows anything.
const ANYTHING: &str = "*";

/// Whether a schema describes what callers send or what they receive.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Input,
    Output,
}

fn required_fields(schema: &Value) -> BTreeSet<&str> {
    schema
        .get("required")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The declared JSON types; `None` allows every type.
fn declared_types(schema: &Value) -> Option<BTreeSet<&str>> {
    match schema.get("type")? {
        Value::String(kind) => Some(BTreeSet::from([kind.as_str()])),
        Value::Array(kinds) => Some(kinds.iter().filter_map(Value::as_str).collect()),
        _ => None,
    }
}

/// The closed list of values; `None` allows every value of the type.
fn declared_values(schema: &Value) -> Option<Vec<&Value>> {
    schema
        .get("enum")
        .and_then(Value::as_array)
        .map(|values| values.iter().collect())
        .or_else(|| schema.get("const").map(|value| vec![value]))
}

/// What applies to properties without a declaration; `None` refuses them.
fn undeclared_properties(schema: &Value) -> Option<Value> {
    match schema.get("additionalProperties") {
        Some(Value::Bool(false)) => None,
        Some(declared) if declared.is_object() => Some(declared.clone()),
        _ => Some(Value::Object(serde_json::Map::new())),
    }
}

fn listed<'a>(values: impl IntoIterator<Item = &'a Value>) -> String {
    values
        .into_iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
        .collect::<Vec<_>>()
        .join(", ")
}

fn number_below(a: &Value, b: &Value) -> bool {
    match (a.as_i64(), b.as_i64()) {
        (Some(a), Some(b)) => a < b,
        _ => a.as_f64().zip(b.as_f64()).is_none_or(|(a, b)| a < b),
    }
}

/// The limits of `outer` that values allowed by `inner` may violate.
fn violated_limits(inner: &Value, outer: &Value) -> Vec<&'static str> {
    let zero = Value::from(0);
    let mut violated = Vec::new();
    for (key, starts_at_zero) in [
        ("minimum", false),
        ("exclusiveMinimum", false),
        ("minLength", true),
        ("minItems", true),
        ("minProperties", true),
    ] {
        if let Some(limit) = outer.get(key) {
            let given = inner.get(key).or(starts_at_zero.then_some(&zero));
            if given.is_none_or(|given| number_below(given, limit)) {
                violated.push(key);
            }
        }
    }
    for key in [
        "maximum",
        "exclusiveMaximum",
        "maxLength",
        "maxItems",
        "maxProperties",
    ] {
        if let Some(limit) = outer.get(key)
            && inner
                .get(key)
                .is_none_or(|given| number_below(limit, given))
        {
            violated.push(key);
        }
    }
    for key in ["pattern", "format", "multipleOf"] {
        if outer.get(key).is_some() && inner.get(key) != outer.get(key) {
            violated.push(key);
        }
    }
    if outer.get("uniqueItems") == Some(&Value::Bool(true))
        && inner.get("uniqueItems") != Some(&Value::Bool(true))
    {
        violated.push("uniqueItems");
    }
    // Combined schemas are not compared branch by branch; any difference counts as breaking.
    for key in ["$ref", "allOf", "anyOf", "oneOf", "not"] {
        if inner.get(key) != outer.get(key) {
            violated.push(key);
        }
    }
    violated
}

/// Everything callers sent so far must still be accepted, and everything they now receive must
/// have been announced before. Nested objects, maps and list entries follow the same rule.
fn compare_schema(side: Side, path: &str, old: &Value, new: &Value, out: &mut Vec<SwapBreak>) {
    let (inner, outer) = match side {
        Side::Input => (old, new),
        Side::Output => (new, old),
    };
    if old.get("unit") != new.get("unit") {
        let unit = |schema: &Value| schema.get("unit").map_or(ANYTHING.into(), |u| listed([u]));
        out.push(SwapBreak::between(
            SwapBreakKind::UnitChanged,
            path,
            unit(old),
            unit(new),
        ));
    }
    let outer_types = declared_types(outer);
    if let Some(allowed) = &outer_types
        && declared_types(inner).is_none_or(|given| !given.is_subset(allowed))
    {
        let kinds = |schema: &Value| {
            declared_types(schema).map_or(ANYTHING.into(), |kinds| {
                kinds.into_iter().collect::<Vec<_>>().join("|")
            })
        };
        out.push(SwapBreak::between(
            SwapBreakKind::TypeChanged,
            path,
            kinds(old),
            kinds(new),
        ));
        return;
    }
    if let Some(allowed) = declared_values(outer)
        && declared_values(inner).is_none_or(|given| given.iter().any(|v| !allowed.contains(v)))
    {
        let values = |schema: &Value| declared_values(schema).map_or(ANYTHING.into(), listed);
        out.push(SwapBreak::between(
            match side {
                Side::Input => SwapBreakKind::ValuesNarrowed,
                Side::Output => SwapBreakKind::ValuesWidened,
            },
            path,
            values(old),
            values(new),
        ));
    }
    for key in violated_limits(inner, outer) {
        let limit = |schema: &Value| {
            schema.get(key).map_or(format!("{key} {ANYTHING}"), |v| {
                format!("{key} {}", listed([v]))
            })
        };
        out.push(SwapBreak::between(
            match side {
                Side::Input => SwapBreakKind::LimitTightened,
                Side::Output => SwapBreakKind::LimitLoosened,
            },
            path,
            limit(old),
            limit(new),
        ));
    }
    compare_object(side, path, old, new, out);
    if old.get("items").is_some() || new.get("items").is_some() {
        let anything = Value::Object(serde_json::Map::new());
        compare_schema(
            side,
            &format!("{path}[]"),
            old.get("items").unwrap_or(&anything),
            new.get("items").unwrap_or(&anything),
            out,
        );
    }
}

fn compare_object(side: Side, path: &str, old: &Value, new: &Value, out: &mut Vec<SwapBreak>) {
    let empty = serde_json::Map::new();
    let properties = |schema: &Value| -> bool {
        schema.get("properties").is_some()
            || declared_types(schema).is_some_and(|kinds| kinds.contains("object"))
    };
    if !properties(old) && !properties(new) {
        return;
    }
    let old_props = old
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let new_props = new
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    for (field, old_spec) in old_props {
        let field_path = format!("{path}.{field}");
        match new_props.get(field) {
            Some(new_spec) => compare_schema(side, &field_path, old_spec, new_spec, out),
            None => out.push(SwapBreak::of(SwapBreakKind::FieldRemoved, field_path)),
        }
    }
    let (old_required, new_required) = (required_fields(old), required_fields(new));
    match side {
        Side::Input => {
            for field in new_required.difference(&old_required) {
                out.push(SwapBreak::of(
                    SwapBreakKind::InputRequired,
                    format!("{path}.{field}"),
                ));
            }
        }
        Side::Output => {
            for field in old_required.difference(&new_required) {
                // A field that is gone entirely was already reported as removed.
                if new_props.contains_key(*field) || !old_props.contains_key(*field) {
                    out.push(SwapBreak::of(
                        SwapBreakKind::OutputOptional,
                        format!("{path}.{field}"),
                    ));
                }
            }
        }
    }
    match (undeclared_properties(old), undeclared_properties(new)) {
        (Some(old), Some(new)) => compare_schema(side, &format!("{path}.*"), &old, &new, out),
        (Some(_), None) if side == Side::Input => {
            out.push(SwapBreak::of(SwapBreakKind::ExtraInputRefused, path));
        }
        _ => {}
    }
}

/// The breaking differences between two versions of one callable interface.
pub fn interface_breaks(
    (old_input, old_output): (&Value, &Value),
    (new_input, new_output): (&Value, &Value),
) -> Vec<SwapBreak> {
    let mut out = Vec::new();
    compare_schema(Side::Input, "input", old_input, new_input, &mut out);
    compare_schema(Side::Output, "output", old_output, new_output, &mut out);
    out
}

fn transition_breaks(
    existing: &CapabilityContract,
    candidate: &CapabilityContract,
    out: &mut Vec<SwapBreak>,
) {
    let mut add = |found: SwapBreak| {
        if !out.contains(&found) {
            out.push(found);
        }
    };
    if existing.initial_state != candidate.initial_state {
        add(SwapBreak::between(
            SwapBreakKind::InitialStateChanged,
            "initialState",
            &existing.initial_state,
            &candidate.initial_state,
        ));
    }
    for state in &existing.states {
        if !candidate.states.contains(state) {
            add(SwapBreak::of(SwapBreakKind::StateRemoved, state));
        }
    }
    for tr in &existing.transitions {
        // One action may leave several states through separate transitions.
        let same: Vec<&StateTransition> = candidate
            .transitions
            .iter()
            .filter(|t| t.action == tr.action)
            .collect();
        if same.is_empty() {
            add(SwapBreak::of(SwapBreakKind::TransitionRemoved, &tr.action));
            continue;
        }
        for from in &tr.from_states {
            let leaving: Vec<&&StateTransition> = same
                .iter()
                .filter(|t| t.from_states.contains(from))
                .collect();
            let Some(next) = leaving
                .iter()
                .find(|t| t.to_state == tr.to_state)
                .or(leaving.first())
            else {
                add(SwapBreak {
                    from: Some(from.clone()),
                    ..SwapBreak::of(SwapBreakKind::TransitionSourceRemoved, &tr.action)
                });
                continue;
            };
            if next.to_state != tr.to_state {
                add(SwapBreak::between(
                    SwapBreakKind::TransitionTargetChanged,
                    &tr.action,
                    &tr.to_state,
                    &next.to_state,
                ));
            }
            match (tr.requires_approval, next.requires_approval) {
                (false, true) => add(SwapBreak::of(SwapBreakKind::ApprovalAdded, &tr.action)),
                (true, false) => add(SwapBreak::of(SwapBreakKind::ApprovalRemoved, &tr.action)),
                _ => {}
            }
        }
    }
}

fn authority_breaks(
    existing: &CapabilityContract,
    candidate: &CapabilityContract,
    out: &mut Vec<SwapBreak>,
) {
    let added: BTreeSet<&String> = candidate
        .permissions
        .iter()
        .filter(|p| !existing.permissions.contains(p))
        .collect();
    for permission in &added {
        out.push(SwapBreak::of(
            SwapBreakKind::PermissionAdded,
            permission.as_str(),
        ));
    }
    for condition in &candidate.preconditions {
        let reported = condition
            .strip_prefix("permission:")
            .is_some_and(|p| added.iter().any(|a| a.as_str() == p));
        if !reported && !existing.preconditions.contains(condition) {
            out.push(SwapBreak::of(SwapBreakKind::PreconditionAdded, condition));
        }
    }
    let (old, new) = (&existing.compensation, &candidate.compensation);
    if old.supported && !new.supported {
        out.push(SwapBreak::of(
            SwapBreakKind::CompensationRemoved,
            old.action.as_deref().unwrap_or("compensation"),
        ));
    } else if old.supported
        && (old.to_state != new.to_state
            || old.action != new.action
            || old.from_states.iter().any(|s| !new.from_states.contains(s)))
    {
        out.push(SwapBreak::of(
            SwapBreakKind::CompensationChanged,
            old.action.as_deref().unwrap_or("compensation"),
        ));
    }
}

/// Verify that replacing `existing` with `candidate` breaks neither kernel contracts nor generated UIs.
pub fn check_swap_compatibility(
    existing: &CapabilityContract,
    candidate: &CapabilityContract,
) -> SwapCompatibilityReport {
    let mut breaks = Vec::new();
    if existing.id != candidate.id {
        breaks.push(SwapBreak::between(
            SwapBreakKind::CapabilityChanged,
            &existing.id,
            &existing.id,
            &candidate.id,
        ));
    }
    if existing.eis_verb != candidate.eis_verb {
        let verb = |c: &CapabilityContract| c.eis_verb.clone().unwrap_or(ANYTHING.into());
        breaks.push(SwapBreak::between(
            SwapBreakKind::VerbChanged,
            &existing.id,
            verb(existing),
            verb(candidate),
        ));
    }
    breaks.extend(interface_breaks(
        (&existing.inputs, &existing.outputs),
        (&candidate.inputs, &candidate.outputs),
    ));
    transition_breaks(existing, candidate, &mut breaks);
    authority_breaks(existing, candidate, &mut breaks);
    if existing.ui_requirements.pattern != candidate.ui_requirements.pattern {
        breaks.push(SwapBreak::between(
            SwapBreakKind::PatternChanged,
            "pattern",
            &existing.ui_requirements.pattern,
            &candidate.ui_requirements.pattern,
        ));
    }
    for ch in &existing.ui_requirements.channels {
        if !candidate.ui_requirements.channels.contains(ch) {
            breaks.push(SwapBreak::of(
                SwapBreakKind::ChannelRemoved,
                format!("{ch:?}").to_lowercase(),
            ));
        }
    }
    SwapCompatibilityReport {
        compatible: breaks.is_empty(),
        capability_id: existing.id.clone(),
        from_provider: existing.provider_id.clone(),
        to_provider: candidate.provider_id.clone(),
        breaking_reasons: breaks.iter().map(ToString::to_string).collect(),
        breaks,
    }
}

/// A version of something contracts depend on that has no contract of its own: an installed package, or a port of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub provider_id: String,
    pub version: String,
    /// The digest of an installed package. A port has none: it is listed only to say which versions
    /// exist, because a port that fits is already wired to the capability that serves it.
    pub digest: Option<String>,
    pub dependencies: Vec<CapabilityDependency>,
}

/// Multi-provider registry storing validated `CapabilityContract` implementations for swapping and resolution.
#[derive(Default)]
pub struct CapabilityRegistry {
    contracts: BTreeMap<String, Vec<CapabilityContract>>,
    releases: BTreeMap<String, Vec<Release>>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate and register one capability implementation; rejects duplicate `(id, provider, version)`.
    pub fn register(&mut self, contract: CapabilityContract) -> Check<String> {
        contract.validate()?;
        let digest = contract.digest();
        let list = self.contracts.entry(contract.id.clone()).or_default();
        if list
            .iter()
            .any(|c| c.provider_id == contract.provider_id && c.version == contract.version)
        {
            return Err(format!(
                "duplicate capability contract {}@{} from {}",
                contract.id, contract.version, contract.provider_id
            ));
        }
        list.push(contract);
        Ok(digest)
    }

    /// Names a version contracts may depend on although it is no capability itself.
    pub fn register_release(&mut self, id: impl Into<String>, release: Release) {
        self.releases.entry(id.into()).or_default().push(release);
    }

    /// The contract whose transitions run `operation`, so a plan can name the capability behind it.
    pub fn serving(&self, operation: &str) -> Option<&CapabilityContract> {
        self.contracts
            .values()
            .flatten()
            .find(|c| c.transitions.iter().any(|t| t.operation == operation))
    }

    /// All registered implementations for `capability_id`.
    pub fn providers_for(&self, capability_id: &str) -> &[CapabilityContract] {
        self.contracts
            .get(capability_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Iterate over every validated contract stored in the canonical registry (used by AU2 reuse planning).
    pub fn all_contracts(&self) -> Vec<&CapabilityContract> {
        self.contracts
            .values()
            .flat_map(|list| list.iter())
            .collect()
    }

    /// Look up the highest-SemVer release of `provider_id` for `capability_id`.
    pub fn get(&self, capability_id: &str, provider_id: &str) -> Option<&CapabilityContract> {
        self.providers_for(capability_id)
            .iter()
            .filter(|c| c.provider_id == provider_id)
            .max_by(|a, b| {
                Version::parse(&a.version)
                    .unwrap_or_else(|_| Version::new(0, 0, 0))
                    .cmp(&Version::parse(&b.version).unwrap_or_else(|_| Version::new(0, 0, 0)))
            })
    }

    /// Check whether `to_provider` can replace `from_provider` without kernel or UI changes.
    pub fn verify_swap(
        &self,
        capability_id: &str,
        from_provider: &str,
        to_provider: &str,
    ) -> Result<SwapCompatibilityReport, Box<SwapCompatibilityReport>> {
        let missing = |msg: String| {
            Box::new(SwapCompatibilityReport {
                compatible: false,
                capability_id: capability_id.into(),
                from_provider: from_provider.into(),
                to_provider: to_provider.into(),
                breaks: vec![],
                breaking_reasons: vec![msg],
            })
        };
        let Some(existing) = self.get(capability_id, from_provider) else {
            return Err(missing(format!(
                "source provider '{from_provider}' not registered for '{capability_id}'"
            )));
        };
        let Some(candidate) = self.get(capability_id, to_provider) else {
            return Err(missing(format!(
                "target provider '{to_provider}' not registered for '{capability_id}'"
            )));
        };
        let report = check_swap_compatibility(existing, candidate);
        if report.compatible {
            Ok(report)
        } else {
            Err(Box::new(report))
        }
    }
}

/// M3: Structured explanation emitted when automatic dependency resolution cannot produce a valid plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionConflict {
    pub code: String,
    pub capability_id: String,
    pub message: String,
    /// The capability whose declaration asks for this one; a requirement of the model itself has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_by: Option<String>,
}

impl ResolutionConflict {
    pub fn new(code: &str, capability_id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            capability_id: capability_id.into(),
            message: message.into(),
            required_by: None,
        }
    }
}

/// One selected provider pinned inside a resolved capability configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedProvider {
    pub capability_id: String,
    pub version: String,
    pub provider_id: String,
    pub runtime: RuntimeKind,
    pub ring: String,
    pub contract_digest: String,
}

/// M3: Executable, topologically sorted capability plan emitted by automatic dependency resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedCapabilityPlan {
    pub roots: Vec<String>,
    pub order: Vec<String>,
    pub selected: BTreeMap<String, SelectedProvider>,
    /// The installed package versions that selected capabilities depend on.
    pub packages: BTreeMap<String, String>,
    pub optional_skipped: Vec<String>,
    pub project_spec: ProjectSpec,
    pub task_specs: Vec<TaskSpec>,
    pub plan_digest: String,
}

/// The versions of `offered` as `provider@version`, for a reader who has to pick another one.
fn available<'a>(offered: impl Iterator<Item = (&'a String, &'a String)>) -> String {
    offered
        .map(|(provider, version)| format!("{provider}@{version}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Deterministic provider selection respecting `preferred_providers`, highest SemVer, then runtime order.
fn pick_provider<'a>(
    registry: &'a CapabilityRegistry,
    cap_id: &str,
    range: &VersionReq,
    preferred: &BTreeMap<String, String>,
) -> Result<&'a CapabilityContract, ResolutionConflict> {
    let all = registry.providers_for(cap_id);
    let offered = || available(all.iter().map(|c| (&c.provider_id, &c.version)));
    if all.is_empty() {
        return Err(ResolutionConflict::new(
            "missing_capability",
            cap_id,
            format!("no active provider offers capability '{cap_id}'"),
        ));
    }
    let mut matching: Vec<(&CapabilityContract, Version)> = all
        .iter()
        .filter_map(|c| {
            let v = Version::parse(&c.version).ok()?;
            range.matches(&v).then_some((c, v))
        })
        .collect();
    if matching.is_empty() {
        return Err(ResolutionConflict::new(
            "version_conflict",
            cap_id,
            format!(
                "no provider satisfies '{cap_id} {range}'; available: {}",
                offered()
            ),
        ));
    }
    if let Some(pref) = preferred.get(cap_id) {
        matching.retain(|(c, _)| &c.provider_id == pref);
        if matching.is_empty() {
            return Err(ResolutionConflict::new(
                "preferred_provider_unavailable",
                cap_id,
                format!(
                    "preferred provider '{pref}' does not satisfy '{cap_id} {range}'; available: {}",
                    offered()
                ),
            ));
        }
    }
    matching.sort_by(|(ca, va), (cb, vb)| {
        vb.cmp(va)
            .then_with(|| ca.runtime.cmp(&cb.runtime))
            .then_with(|| ca.provider_id.cmp(&cb.provider_id))
    });
    Ok(matching[0].0)
}

/// One walk through the declared dependencies of a set of roots.
struct Resolver<'a> {
    registry: &'a CapabilityRegistry,
    preferred: &'a BTreeMap<String, String>,
    stack: Vec<String>,
    chosen: BTreeMap<String, &'a CapabilityContract>,
    packages: BTreeMap<String, &'a Release>,
    order: Vec<String>,
    conflicts: Vec<ResolutionConflict>,
}

impl<'a> Resolver<'a> {
    fn refuse(&mut self, conflict: ResolutionConflict) {
        self.conflicts.push(ResolutionConflict {
            required_by: self.stack.last().cloned(),
            ..conflict
        });
    }

    /// Whether an earlier choice fits a further range; `None` when nothing was chosen yet.
    fn fits(&self, cap_id: &str, range: &VersionReq) -> Option<Result<(), ResolutionConflict>> {
        let (provider, version) = match (self.chosen.get(cap_id), self.packages.get(cap_id)) {
            (Some(c), _) => (&c.provider_id, &c.version),
            (None, Some(r)) => (&r.provider_id, &r.version),
            (None, None) => return None,
        };
        let matches = Version::parse(version).is_ok_and(|v| range.matches(&v));
        Some(if matches {
            Ok(())
        } else {
            Err(ResolutionConflict::new(
                "version_conflict",
                cap_id,
                format!(
                    "already selected {cap_id}@{version} ({provider}) does not satisfy '{range}'"
                ),
            ))
        })
    }

    /// A dependency on an installed package, or on a port that no active package serves in a fitting version.
    fn release(&mut self, id: &str, range: &VersionReq, releases: &'a [Release]) {
        let found = releases
            .iter()
            .filter(|r| r.digest.is_some())
            .filter_map(|r| Some((Version::parse(&r.version).ok()?, r)))
            .filter(|(version, _)| range.matches(version))
            .max_by(|a, b| a.0.cmp(&b.0));
        let Some((_, release)) = found else {
            let offered = available(releases.iter().map(|r| (&r.provider_id, &r.version)));
            return self.refuse(ResolutionConflict::new(
                "version_conflict",
                id,
                format!("no provider satisfies '{id} {range}'; available: {offered}"),
            ));
        };
        self.stack.push(id.into());
        for dependency in &release.dependencies {
            self.expand(&dependency.capability_id, &dependency.version_req);
        }
        self.stack.pop();
        self.packages.insert(id.into(), release);
    }

    fn expand(&mut self, cap_id: &str, version_req: &str) {
        if self.stack.iter().any(|s| s == cap_id) {
            let path = [self.stack.join(" -> "), cap_id.into()].join(" -> ");
            return self.refuse(ResolutionConflict::new(
                "dependency_cycle",
                cap_id,
                format!("dependency cycle detected: {path}"),
            ));
        }
        let range = match VersionReq::parse(version_req) {
            Ok(range) => range,
            Err(e) => {
                return self.refuse(ResolutionConflict::new(
                    "invalid_version_req",
                    cap_id,
                    format!("invalid SemVer requirement '{version_req}' for '{cap_id}': {e}"),
                ));
            }
        };
        match self.fits(cap_id, &range) {
            Some(Ok(())) => return,
            Some(Err(conflict)) => return self.refuse(conflict),
            None => {}
        }
        let registry = self.registry;
        if registry.providers_for(cap_id).is_empty()
            && let Some(releases) = registry.releases.get(cap_id)
        {
            return self.release(cap_id, &range, releases);
        }
        let contract = match pick_provider(registry, cap_id, &range, self.preferred) {
            Ok(contract) => contract,
            Err(conflict) => return self.refuse(conflict),
        };
        self.stack.push(cap_id.into());
        for dependency in contract.dependencies.iter().filter(|d| !d.optional) {
            self.expand(&dependency.capability_id, &dependency.version_req);
            self.check_ring(contract, &dependency.capability_id);
        }
        self.stack.pop();
        self.chosen.insert(cap_id.into(), contract);
        self.order.push(cap_id.into());
    }

    fn check_ring(&mut self, contract: &CapabilityContract, dependency: &str) {
        let Some(chosen) = self.chosen.get(dependency) else {
            return;
        };
        let rings = (
            CompositionRing::from_label(&contract.ring),
            CompositionRing::from_label(&chosen.ring),
        );
        if let (Some(ring), Some(below)) = rings
            && below > ring
        {
            self.conflicts.push(ResolutionConflict::new(
                "ring_violation",
                &contract.id,
                format!(
                    "{} ({}) may not depend on higher-ring capability {dependency} ({})",
                    contract.id,
                    ring.label(),
                    below.label()
                ),
            ));
        }
    }

    /// An optional dependency never adds a capability. One that another declaration selected has to fit;
    /// the others are named as left out.
    fn optional(&mut self) -> Vec<String> {
        let mut skipped = BTreeSet::new();
        let mut unfit = Vec::new();
        for contract in self.chosen.values() {
            for dependency in contract.dependencies.iter().filter(|d| d.optional) {
                let id = &dependency.capability_id;
                match VersionReq::parse(&dependency.version_req).map(|r| self.fits(id, &r)) {
                    Ok(None) => {
                        skipped.insert(id.clone());
                    }
                    Ok(Some(Err(conflict))) => unfit.push(ResolutionConflict {
                        required_by: Some(contract.id.clone()),
                        ..conflict
                    }),
                    Ok(Some(Ok(()))) | Err(_) => {}
                }
            }
        }
        self.conflicts.append(&mut unfit);
        skipped.into_iter().collect()
    }
}

/// M3: Automatically resolve transitive dependencies, verify ring order, explain conflicts, and emit an executable plan.
pub fn resolve_capabilities(
    registry: &CapabilityRegistry,
    requested: &[(&str, &str)],
    preferred_providers: &BTreeMap<String, String>,
) -> Result<ResolvedCapabilityPlan, Vec<ResolutionConflict>> {
    let mut resolver = Resolver {
        registry,
        preferred: preferred_providers,
        stack: Vec::new(),
        chosen: BTreeMap::new(),
        packages: BTreeMap::new(),
        order: Vec::new(),
        conflicts: Vec::new(),
    };
    for (cap_id, version_req) in requested {
        resolver.expand(cap_id, version_req);
    }
    let optional_skipped = resolver.optional();
    let Resolver {
        chosen,
        packages,
        order,
        conflicts,
        ..
    } = resolver;
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    let packages: BTreeMap<String, String> = packages
        .into_iter()
        .map(|(id, release)| (id, release.version.clone()))
        .collect();
    let mut selected = BTreeMap::new();
    let mut task_specs = Vec::new();
    let mut reqs = Vec::new();
    for cap_id in &order {
        let c = chosen[cap_id];
        selected.insert(
            cap_id.clone(),
            SelectedProvider {
                capability_id: c.id.clone(),
                version: c.version.clone(),
                provider_id: c.provider_id.clone(),
                runtime: c.runtime,
                ring: c.ring.clone(),
                contract_digest: c.digest(),
            },
        );
        reqs.push(Requirement {
            id: c.id.clone(),
            version: format!("={}", c.version),
            provider: Some(c.provider_id.clone()),
        });
        match c.to_task_spec() {
            Ok(spec) => task_specs.push(spec),
            Err(err) => {
                return Err(vec![ResolutionConflict::new(
                    "invalid_task_spec",
                    &c.id,
                    err,
                )]);
            }
        }
    }
    let roots: Vec<String> = requested.iter().map(|(id, _)| (*id).to_string()).collect();
    let digest = plan::digest(&(&roots, &order, &selected, &packages));
    Ok(ResolvedCapabilityPlan {
        roots,
        order,
        selected,
        packages,
        optional_skipped,
        project_spec: ProjectSpec {
            format: 1,
            capabilities: reqs,
        },
        task_specs,
        plan_digest: digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn locales(title: &str) -> BTreeMap<String, BTreeMap<String, String>> {
        BTreeMap::from([
            (
                "en".into(),
                BTreeMap::from([("title".into(), title.into())]),
            ),
            (
                "de".into(),
                BTreeMap::from([("title".into(), title.into())]),
            ),
            (
                "es".into(),
                BTreeMap::from([("title".into(), title.into())]),
            ),
        ])
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_contract(
        id: &str,
        version: &str,
        provider: &str,
        runtime: RuntimeKind,
        ring: &str,
        pattern: &str,
        eis_verb: Option<&str>,
        deps: Vec<CapabilityDependency>,
    ) -> CapabilityContract {
        CapabilityContract {
            id: id.into(),
            version: version.into(),
            provider_id: provider.into(),
            runtime,
            ring: ring.into(),
            function: format!("Execute {id}"),
            eis_verb: eis_verb.map(str::to_string),
            inputs: json!({
                "type": "object",
                "required": ["resourceId", "quantity"],
                "properties": {
                    "resourceId": { "type": "string" },
                    "quantity": { "type": "integer" }
                }
            }),
            outputs: json!({
                "type": "object",
                "required": ["confirmationId", "totalMinor"],
                "properties": {
                    "confirmationId": { "type": "string" },
                    "totalMinor": { "type": "integer" }
                }
            }),
            preconditions: vec!["principal authenticated".into()],
            states: vec!["open".into(), "confirmed".into(), "released".into()],
            initial_state: "open".into(),
            transitions: vec![StateTransition {
                action: "confirm".into(),
                operation: format!("{id}.confirm"),
                label_key: "title".into(),
                from_states: vec!["open".into()],
                to_state: "confirmed".into(),
                requires_approval: false,
            }],
            permissions: vec!["orders.write".into()],
            dependencies: deps,
            ui_requirements: UiRequirements {
                channels: vec![
                    SurfaceChannel::Agent,
                    SurfaceChannel::Storefront,
                    SurfaceChannel::Admin,
                ],
                pattern: pattern.into(),
                required_controls: vec!["selector".into(), "confirm".into()],
                locales: locales(id),
            },
            events: vec![format!("{id}.confirmed")],
            compensation: CompensationContract {
                supported: true,
                action: Some("release".into()),
                from_states: vec!["confirmed".into()],
                to_state: Some("released".into()),
                side_effects: vec!["capacity_restored".into()],
            },
            cost_model: CostModel {
                compute_class: "low".into(),
                estimated_latency_ms: 8,
                external_fee_mode: "none".into(),
            },
            tests: CapabilityTestSuite {
                invariants: vec!["non-negative capacity".into()],
                examples: vec![ContractExample {
                    name: "basic".into(),
                    input: json!({"resourceId": "r1", "quantity": 1}),
                    expected_output: json!({"confirmationId": "c1", "totalMinor": 1000}),
                }],
            },
            implementation: None,
        }
    }

    #[test]
    fn m1_contract_validates_and_rejects_incomplete_specs() {
        let valid = sample_contract(
            "valuation.quote",
            "1.0.0",
            "fixed-rust",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "valuation",
            Some("request_quote"),
            vec![],
        );
        assert!(valid.validate().is_ok());
        assert_eq!(valid.digest().len(), 64);
        assert!(valid.to_task_spec().is_ok());

        let mut bad_locale = valid.clone();
        bad_locale.ui_requirements.locales.remove("es");
        assert!(bad_locale.validate().is_err());

        let mut bad_comp = valid.clone();
        bad_comp.compensation.to_state = Some("missing".into());
        assert!(bad_comp.validate().is_err());

        let mut bad_tests = valid;
        bad_tests.tests.invariants.clear();
        bad_tests.tests.examples.clear();
        assert!(bad_tests.validate().is_err());
    }

    #[test]
    fn m2_five_capability_pairs_swap_cleanly_and_breaking_swap_is_rejected() {
        let pairs = [
            (
                "valuation.quote",
                "fixed-rust",
                RuntimeKind::NativeRust,
                "dynamic-wasm",
                RuntimeKind::WasmComponent,
            ),
            (
                "availability.check",
                "local-stock",
                RuntimeKind::NativeRust,
                "external-erp",
                RuntimeKind::ExternalAdapter,
            ),
            (
                "scheduling.slots",
                "native-slots",
                RuntimeKind::NativeRust,
                "external-calendar",
                RuntimeKind::ExternalAdapter,
            ),
            (
                "valuation.runtime",
                "rust-eval",
                RuntimeKind::NativeRust,
                "wasm-eval",
                RuntimeKind::WasmComponent,
            ),
            (
                "billing.charge",
                "flat-once",
                RuntimeKind::NativeRust,
                "usage-metered",
                RuntimeKind::NativeRust,
            ),
        ];
        let mut reg = CapabilityRegistry::new();
        for (cap, p1, r1, p2, r2) in pairs {
            let c1 = sample_contract(
                cap,
                "1.0.0",
                p1,
                r1,
                "ring1-primitives",
                "valuation",
                Some("request_quote"),
                vec![],
            );
            let c2 = sample_contract(
                cap,
                "1.1.0",
                p2,
                r2,
                "ring1-primitives",
                "valuation",
                Some("request_quote"),
                vec![],
            );
            let spec1 = c1.to_task_spec().unwrap();
            let spec2 = c2.to_task_spec().unwrap();
            assert_eq!(spec1.actions, spec2.actions);
            assert_eq!(spec1.states, spec2.states);
            assert_eq!(spec1.pattern, spec2.pattern);
            reg.register(c1).unwrap();
            reg.register(c2).unwrap();
            let ok = reg.verify_swap(cap, p1, p2).expect("compatible swap");
            assert!(ok.compatible);
        }

        // Breaking swap: extra required input, extra permission, dropped compensation.
        let mut breaking = sample_contract(
            "billing.charge",
            "2.0.0",
            "broken-provider",
            RuntimeKind::ExternalAdapter,
            "ring1-primitives",
            "valuation",
            Some("request_quote"),
            vec![],
        );
        breaking.inputs =
            json!({"type": "object", "required": ["resourceId", "quantity", "meterToken"]});
        breaking.permissions.push("billing.admin".into());
        breaking.compensation.supported = false;
        reg.register(breaking).unwrap();
        let err = reg
            .verify_swap("billing.charge", "flat-once", "broken-provider")
            .expect_err("breaking swap must fail");
        assert!(!err.compatible);
        assert!(
            err.breaking_reasons
                .iter()
                .any(|r| r.contains("meterToken"))
        );
        assert!(
            err.breaking_reasons
                .iter()
                .any(|r| r.contains("billing.admin"))
        );
        assert!(
            err.breaking_reasons
                .iter()
                .any(|r| r.contains("compensation"))
        );
    }

    #[test]
    fn m3_automatic_dependency_resolution_orders_graph() {
        let mut reg = CapabilityRegistry::new();
        reg.register(sample_contract(
            "scheduling.slots",
            "1.2.0",
            "native-slots",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "allocation",
            Some("reserve_allocation"),
            vec![],
        ))
        .unwrap();
        reg.register(sample_contract(
            "availability.check",
            "1.0.0",
            "local-stock",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "allocation",
            None,
            vec![],
        ))
        .unwrap();
        reg.register(sample_contract(
            "availability.check",
            "1.1.0",
            "external-erp",
            RuntimeKind::ExternalAdapter,
            "ring1-primitives",
            "allocation",
            None,
            vec![],
        ))
        .unwrap();
        reg.register(sample_contract(
            "fulfilment.handover",
            "1.0.0",
            "native-handover",
            RuntimeKind::NativeRust,
            "ring2-transactional",
            "fulfillment",
            Some("submit_attestation"),
            vec![CapabilityDependency {
                capability_id: "availability.check".into(),
                version_req: "^1.0".into(),
                optional: false,
            }],
        ))
        .unwrap();
        reg.register(sample_contract(
            "fulfilment.return",
            "1.0.0",
            "native-return",
            RuntimeKind::NativeRust,
            "ring2-transactional",
            "fulfillment",
            Some("submit_attestation"),
            vec![CapabilityDependency {
                capability_id: "scheduling.slots".into(),
                version_req: "^1.0".into(),
                optional: false,
            }],
        ))
        .unwrap();
        reg.register(sample_contract(
            "allocation.loan",
            "1.0.0",
            "native-loan",
            RuntimeKind::NativeRust,
            "ring2-transactional",
            "allocation",
            Some("reserve_allocation"),
            vec![
                CapabilityDependency {
                    capability_id: "scheduling.slots".into(),
                    version_req: "^1.0".into(),
                    optional: false,
                },
                CapabilityDependency {
                    capability_id: "fulfilment.handover".into(),
                    version_req: "^1.0".into(),
                    optional: false,
                },
                CapabilityDependency {
                    capability_id: "fulfilment.return".into(),
                    version_req: "^1.0".into(),
                    optional: false,
                },
                CapabilityDependency {
                    capability_id: "deposit.hold".into(),
                    version_req: "^1.0".into(),
                    optional: true,
                },
            ],
        ))
        .unwrap();

        let prefs = BTreeMap::from([("availability.check".into(), "external-erp".into())]);
        let resolved = resolve_capabilities(&reg, &[("allocation.loan", "^1.0")], &prefs).unwrap();
        assert_eq!(
            resolved.order.last().map(String::as_str),
            Some("allocation.loan")
        );
        assert_eq!(
            resolved.selected["availability.check"].provider_id,
            "external-erp"
        );
        assert_eq!(resolved.optional_skipped, vec!["deposit.hold"]);
        assert_eq!(resolved.project_spec.capabilities.len(), 5);
        assert_eq!(resolved.task_specs.len(), 5);
    }

    #[test]
    fn m3_automatic_dependency_resolution_explains_conflicts() {
        let reg = CapabilityRegistry::new();
        let missing =
            resolve_capabilities(&reg, &[("unknown.cap", "^1.0")], &BTreeMap::new()).unwrap_err();
        assert_eq!(missing[0].code, "missing_capability");

        let mut cyc = CapabilityRegistry::new();
        cyc.register(sample_contract(
            "a.one",
            "1.0.0",
            "p",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "valuation",
            None,
            vec![CapabilityDependency {
                capability_id: "b.two".into(),
                version_req: "^1.0".into(),
                optional: false,
            }],
        ))
        .unwrap();
        cyc.register(sample_contract(
            "b.two",
            "1.0.0",
            "p",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "valuation",
            None,
            vec![CapabilityDependency {
                capability_id: "a.one".into(),
                version_req: "^1.0".into(),
                optional: false,
            }],
        ))
        .unwrap();
        let err = resolve_capabilities(&cyc, &[("a.one", "^1.0")], &BTreeMap::new()).unwrap_err();
        assert_eq!(err[0].code, "dependency_cycle");

        let mut bad_ring = CapabilityRegistry::new();
        bad_ring
            .register(sample_contract(
                "high.ui",
                "1.0.0",
                "p",
                RuntimeKind::NativeRust,
                "ring4-experience",
                "valuation",
                None,
                vec![],
            ))
            .unwrap();
        bad_ring
            .register(sample_contract(
                "low.core",
                "1.0.0",
                "p",
                RuntimeKind::NativeRust,
                "ring0-kernel",
                "valuation",
                None,
                vec![CapabilityDependency {
                    capability_id: "high.ui".into(),
                    version_req: "^1.0".into(),
                    optional: false,
                }],
            ))
            .unwrap();
        let err =
            resolve_capabilities(&bad_ring, &[("low.core", "^1.0")], &BTreeMap::new()).unwrap_err();
        assert_eq!(err[0].code, "ring_violation");
    }

    #[test]
    fn m2_rejects_type_change_and_transition_target_mutation() {
        let base = sample_contract(
            "orders.reserve",
            "1.0.0",
            "native-a",
            RuntimeKind::NativeRust,
            "ring2-transactional",
            "allocation",
            Some("reserve_allocation"),
            vec![],
        );
        let mut bad_type = base.clone();
        bad_type.provider_id = "native-bad-type".into();
        bad_type.inputs = json!({
            "type": "object",
            "properties": {
                "resourceId": {"type": "integer"},
                "quantity": {"type": "integer"}
            },
            "required": ["resourceId", "quantity"]
        });
        let r1 = check_swap_compatibility(&base, &bad_type);
        assert!(!r1.compatible);
        assert!(
            r1.breaking_reasons
                .iter()
                .any(|s| s.contains("type changed"))
        );

        let mut bad_transition = base.clone();
        bad_transition.provider_id = "native-bad-tr".into();
        bad_transition.transitions[0].to_state = bad_transition.initial_state.clone();
        let r2 = check_swap_compatibility(&base, &bad_transition);
        assert!(!r2.compatible);
        assert!(
            r2.breaking_reasons
                .iter()
                .any(|s| s.contains("target state changed"))
        );

        let mut escalated = base.clone();
        escalated.provider_id = "native-escalated".into();
        escalated.transitions[0].requires_approval = true;
        assert!(!check_swap_compatibility(&base, &escalated).compatible);
    }

    fn found(report: &SwapCompatibilityReport) -> Vec<(SwapBreakKind, &str)> {
        report
            .breaks
            .iter()
            .map(|b| (b.kind, b.subject.as_str()))
            .collect()
    }

    /// The breaks of replacing one property schema by another, on the side callers send or receive.
    fn property(side: &str, old: &Value, new: &Value) -> Vec<(SwapBreakKind, String)> {
        let object = |schema: &Value| json!({"type":"object","properties":{"value":schema}});
        let bare = json!({"type":"object"});
        let (old, new) = (object(old), object(new));
        let breaks = if side == "input" {
            interface_breaks((&old, &bare), (&new, &bare))
        } else {
            interface_breaks((&bare, &old), (&bare, &new))
        };
        breaks.into_iter().map(|b| (b.kind, b.subject)).collect()
    }

    #[test]
    fn m2_each_value_rule_breaks_in_one_direction_and_allows_the_other() {
        use SwapBreakKind::{
            LimitLoosened, LimitTightened, TypeChanged, ValuesNarrowed, ValuesWidened,
        };
        let text = json!({"type":"string"});
        // (narrow, wide, break on input when narrowed, break on output when widened, path suffix)
        for (narrow, wide, tightened, loosened) in [
            (
                json!({"type":"string","enum":["a"]}),
                json!({"type":"string","enum":["a","b"]}),
                ValuesNarrowed,
                ValuesWidened,
            ),
            (
                json!({"type":"string","enum":["a"]}),
                text.clone(),
                ValuesNarrowed,
                ValuesWidened,
            ),
            (
                json!({"type":"integer","minimum":1}),
                json!({"type":"integer","minimum":0}),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"integer","minimum":1}),
                json!({"type":"integer"}),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"integer","maximum":9}),
                json!({"type":"integer","maximum":10}),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"string","maxLength":9}),
                text.clone(),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"string","minLength":2}),
                text.clone(),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"string","pattern":"^a"}),
                text.clone(),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"array","items":text,"uniqueItems":true}),
                json!({"type":"array","items":text}),
                LimitTightened,
                LimitLoosened,
            ),
            (
                json!({"type":"string"}),
                json!({"type":["string","null"]}),
                TypeChanged,
                TypeChanged,
            ),
        ] {
            let path = |side: &str| format!("{side}.value");
            assert_eq!(
                property("input", &wide, &narrow),
                [(tightened, path("input"))],
                "{narrow}"
            );
            assert_eq!(property("input", &narrow, &wide), [], "{narrow}");
            assert_eq!(
                property("output", &narrow, &wide),
                [(loosened, path("output"))],
                "{narrow}"
            );
            assert_eq!(property("output", &wide, &narrow), [], "{narrow}");
        }
    }

    #[test]
    fn m2_a_type_or_unit_change_breaks_both_sides_at_any_depth() {
        use SwapBreakKind::{TypeChanged, UnitChanged};
        type Nest = fn(Value) -> Value;
        let wrap: [(&str, Nest); 3] = [
            ("value", |v| v),
            ("value[]", |v| json!({"type":"array","items":v})),
            (
                "value[].amount",
                |v| json!({"type":"array","items":{"type":"object","properties":{"amount":v}}}),
            ),
        ];
        for (path, nested) in wrap {
            for side in ["input", "output"] {
                let kind = |old: Value, new: Value| property(side, &nested(old), &nested(new));
                let at = format!("{side}.{path}");
                assert_eq!(
                    kind(json!({"type":"integer"}), json!({"type":"string"})),
                    [(TypeChanged, at.clone())]
                );
                assert_eq!(
                    kind(
                        json!({"type":"integer","unit":"minor"}),
                        json!({"type":"integer","unit":"major"})
                    ),
                    [(UnitChanged, at.clone())]
                );
                assert_eq!(
                    kind(
                        json!({"type":"integer","unit":"minor"}),
                        json!({"type":"integer"})
                    ),
                    [(UnitChanged, at)]
                );
            }
        }
    }

    #[test]
    fn m2_each_object_rule_holds_inside_nested_objects() {
        use SwapBreakKind::{
            ExtraInputRefused, FieldRemoved, InputRequired, OutputOptional, TypeChanged,
        };
        let text = json!({"type":"string"});
        let object = |fields: &[&str], required: &[&str]| {
            let properties: serde_json::Map<String, Value> = fields
                .iter()
                .map(|f| ((*f).to_string(), text.clone()))
                .collect();
            json!({"type":"object","properties":properties,"required":required})
        };
        let (plain, bound) = (object(&["a", "b"], &[]), object(&["a", "b"], &["a"]));
        let at = |side: &str, field: &str| format!("{side}.value.{field}");
        assert_eq!(
            property("input", &plain, &bound),
            [(InputRequired, at("input", "a"))]
        );
        assert_eq!(property("input", &bound, &plain), []);
        assert_eq!(
            property("output", &bound, &plain),
            [(OutputOptional, at("output", "a"))]
        );
        assert_eq!(property("output", &plain, &bound), []);
        for side in ["input", "output"] {
            assert_eq!(
                property(side, &plain, &object(&["a"], &[])),
                [(FieldRemoved, at(side, "b"))]
            );
            assert_eq!(property(side, &object(&["a"], &[]), &plain), []);
        }
        // Undeclared input that was accepted must stay accepted; a map keeps its value type.
        let closed = json!({"type":"object","additionalProperties":false});
        let open = json!({"type":"object"});
        let map = |kind: &str| json!({"type":"object","additionalProperties":{"type":kind}});
        assert_eq!(
            property("input", &open, &closed),
            [(ExtraInputRefused, "input.value".into())]
        );
        assert_eq!(property("input", &closed, &open), []);
        assert_eq!(property("output", &open, &closed), []);
        assert_eq!(
            property("output", &map("integer"), &map("string")),
            [(TypeChanged, "output.value.*".into())]
        );
        // Combined schemas are opaque: any difference is breaking, equality is not.
        let either = json!({"anyOf":[{"type":"string"},{"type":"integer"}]});
        assert_eq!(property("input", &either, &either), []);
        assert_eq!(property("input", &either, &json!({})).len(), 1);
    }

    #[test]
    fn m2_each_authority_and_state_rule_is_breaking_on_its_own() {
        use SwapBreakKind::{
            ApprovalAdded, ApprovalRemoved, CompensationChanged, CompensationRemoved,
            InitialStateChanged, PermissionAdded, PreconditionAdded, StateRemoved,
            TransitionRemoved, TransitionSourceRemoved, TransitionTargetChanged,
        };
        let mut base = sample_contract(
            "orders.reserve",
            "1.0.0",
            "native-a",
            RuntimeKind::NativeRust,
            "ring2-transactional",
            "allocation",
            Some("reserve_allocation"),
            vec![],
        );
        // One action may leave several states through separate transitions.
        let mut release = base.transitions[0].clone();
        release.action = "release".into();
        release.to_state = "released".into();
        release.requires_approval = true;
        let mut late = release.clone();
        late.from_states = vec!["confirmed".into()];
        base.transitions.extend([release, late]);
        assert!(base.validate().is_ok());
        assert!(check_swap_compatibility(&base, &base).compatible);

        type Mutation = fn(&mut CapabilityContract);
        let cases: [(Mutation, SwapBreakKind, &str); 12] = [
            (
                |c| {
                    for t in &mut c.transitions[1..] {
                        t.requires_approval = false;
                    }
                },
                ApprovalRemoved,
                "release",
            ),
            (
                |c| c.transitions[0].requires_approval = true,
                ApprovalAdded,
                "confirm",
            ),
            (
                |c| c.transitions[2].to_state = "open".into(),
                TransitionTargetChanged,
                "release",
            ),
            (
                |c| {
                    c.transitions.remove(2);
                },
                TransitionSourceRemoved,
                "release",
            ),
            (
                |c| {
                    c.transitions.remove(0);
                },
                TransitionRemoved,
                "confirm",
            ),
            (
                |c| c.initial_state = "confirmed".into(),
                InitialStateChanged,
                "initialState",
            ),
            (
                |c| c.states.retain(|s| s != "released"),
                StateRemoved,
                "released",
            ),
            (
                |c| c.permissions.push("orders.refund".into()),
                PermissionAdded,
                "orders.refund",
            ),
            (
                |c| c.preconditions.push("credit checked".into()),
                PreconditionAdded,
                "credit checked",
            ),
            (
                |c| c.compensation.supported = false,
                CompensationRemoved,
                "release",
            ),
            (
                |c| c.compensation.to_state = Some("open".into()),
                CompensationChanged,
                "release",
            ),
            (
                |c| c.compensation.from_states.clear(),
                CompensationChanged,
                "release",
            ),
        ];
        for (mutate, kind, subject) in cases {
            let mut candidate = base.clone();
            mutate(&mut candidate);
            let report = check_swap_compatibility(&base, &candidate);
            assert!(!report.compatible);
            assert_eq!(found(&report), [(kind, subject)]);
            assert_eq!(report.breaking_reasons, [report.breaks[0].to_string()]);
        }

        // Asking for less, or adding a way forward, is compatible.
        let mut wider = base.clone();
        wider.preconditions.clear();
        wider.permissions.clear();
        wider.states.push("archived".into());
        let mut archive = wider.transitions[0].clone();
        archive.action = "archive".into();
        archive.to_state = "archived".into();
        wider.transitions.push(archive);
        assert!(check_swap_compatibility(&base, &wider).compatible);

        // A permission that also appears as precondition is one difference, not two.
        let mut guarded = base.clone();
        guarded.permissions.push("orders.refund".into());
        guarded
            .preconditions
            .push("permission:orders.refund".into());
        assert_eq!(
            found(&check_swap_compatibility(&base, &guarded)),
            [(PermissionAdded, "orders.refund")]
        );
    }

    #[cfg(feature = "kernel")]
    #[test]
    fn m2_swapping_native_rust_and_wasm_ports_keeps_valuation_and_ui_identical() {
        use crate::registry::HostPortRegistry;
        use veyndo_kernel::valuation::ValuationInput;
        use veyndo_kernel::wasm::{LINEAR_EVALUATOR_WAT, WasmResourceBudget};

        let native_contract = sample_contract(
            "valuation.quote",
            "1.0.0",
            "eval.native",
            RuntimeKind::NativeRust,
            "ring1-primitives",
            "valuation",
            Some("request_quote"),
            vec![],
        );
        let wasm_contract = sample_contract(
            "valuation.quote",
            "1.0.0",
            "eval.wasm",
            RuntimeKind::WasmComponent,
            "ring1-primitives",
            "valuation",
            Some("request_quote"),
            vec![],
        );
        let mut cap_reg = CapabilityRegistry::new();
        cap_reg.register(native_contract.clone()).unwrap();
        cap_reg.register(wasm_contract.clone()).unwrap();
        assert!(
            cap_reg
                .verify_swap("valuation.quote", "eval.native", "eval.wasm")
                .is_ok()
        );
        assert_eq!(
            native_contract.to_task_spec().unwrap(),
            wasm_contract.to_task_spec().unwrap()
        );

        let mut port_reg = HostPortRegistry::new();
        let native = port_reg
            .register_native_linear_valuation("eval.native", "1.0.0")
            .unwrap();
        let wasm = port_reg
            .register_wasm_wat_valuation(
                "shop",
                "eval.wasm",
                "1.0.0",
                LINEAR_EVALUATOR_WAT,
                WasmResourceBudget::default(),
            )
            .unwrap();
        let input = ValuationInput {
            selection_key: "slot".into(),
            unit_minor: 1990,
            quantity: 3,
            usage_units: 0,
            tax_bps: 1900,
            currency: "EUR".into(),
            time_epoch_secs: 1_800_000_000,
            context: BTreeMap::new(),
        };
        assert_eq!(
            port_reg
                .valuation("shop", &native)
                .unwrap()
                .evaluate(input.clone())
                .unwrap()
                .total_minor,
            port_reg
                .valuation("shop", &wasm)
                .unwrap()
                .evaluate(input)
                .unwrap()
                .total_minor,
        );
    }
}
