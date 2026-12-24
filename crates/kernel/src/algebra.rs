//! Ring-0 algebraic model compiler: typed units, disjoint submodel graph union, cycle rejection, and full canonical digests.
use crate::binding::{ModelDefinition, ModelLock};
use crate::obligation_dag::{ObligationDag, ObligationEdge, ObligationNode};
use crate::traits::{CompileError, ProjectLock, VersionedPortId, canonical_sha256};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Explicit semantic/economic unit domain enforced at compile time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitKind {
    Money,
    Duration,
    Quantity,
    Percentage,
    ResourceRef,
    PrincipalRole,
}

impl UnitKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Money => "money",
            Self::Duration => "duration",
            Self::Quantity => "quantity",
            Self::Percentage => "percentage",
            Self::ResourceRef => "resource_ref",
            Self::PrincipalRole => "principal_role",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, CompileError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "money" | "eur" | "usd" | "gbp" | "minor_units" => Ok(Self::Money),
            "duration" | "seconds" | "days" | "months" | "calendar_period" => Ok(Self::Duration),
            "quantity" | "count" | "seats" | "units" => Ok(Self::Quantity),
            "percentage" | "bps" | "basis_points" | "ratio" => Ok(Self::Percentage),
            "resource_ref" | "resourceref" | "resource" => Ok(Self::ResourceRef),
            "principal_role" | "principalrole" | "role" => Ok(Self::PrincipalRole),
            other => Err(CompileError(format!("unknown parameter unit '{other}'"))),
        }
    }
}

/// Typed parameter constraint checked fail-closed during `compile_algebraic_model`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlgebraicParameterSpec {
    pub unit: UnitKind,
    #[serde(default = "default_true")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
}

fn default_true() -> bool {
    true
}

impl AlgebraicParameterSpec {
    /// Validate a concrete JSON value against this parameter's declared unit and range.
    pub fn validate_value(
        &self,
        param_name: &str,
        value: &serde_json::Value,
    ) -> Result<(), CompileError> {
        if let Some(obj) = value.as_object()
            && let Some(declared_unit) = obj.get("unit").and_then(|v| v.as_str())
        {
            let parsed = UnitKind::parse(declared_unit)?;
            if parsed != self.unit {
                return Err(CompileError(format!(
                    "unit conflict for '{param_name}': expected '{:?}', got '{:?}' ('{declared_unit}')",
                    self.unit, parsed
                )));
            }
        }
        match self.unit {
            UnitKind::Money => {
                let amt = value
                    .as_i64()
                    .or_else(|| value.get("amountMinor").and_then(|v| v.as_i64()))
                    .ok_or_else(|| CompileError(format!("parameter '{param_name}' expects Money integer or {{amountMinor, currency}}")))?;
                self.check_range(param_name, amt)?;
                if let Some(ref req_cur) = self.currency
                    && let Some(actual_cur) = value.get("currency").and_then(|v| v.as_str())
                    && actual_cur != req_cur
                {
                    return Err(CompileError(format!(
                        "currency unit conflict for '{param_name}': expected '{req_cur}', got '{actual_cur}'"
                    )));
                }
            }
            UnitKind::Duration => {
                let secs = value
                    .as_i64()
                    .or_else(|| value.get("seconds").and_then(|v| v.as_i64()))
                    .ok_or_else(|| CompileError(format!("parameter '{param_name}' expects Duration integer seconds or {{seconds}}")))?;
                self.check_range(param_name, secs)?;
            }
            UnitKind::Quantity => {
                let qty = value
                    .as_i64()
                    .or_else(|| value.get("value").and_then(|v| v.as_i64()))
                    .ok_or_else(|| {
                        CompileError(format!("parameter '{param_name}' expects Quantity integer"))
                    })?;
                self.check_range(param_name, qty)?;
            }
            UnitKind::Percentage => {
                let bps = value
                    .as_i64()
                    .or_else(|| value.get("bps").and_then(|v| v.as_i64()))
                    .ok_or_else(|| {
                        CompileError(format!(
                            "parameter '{param_name}' expects Percentage basis-points integer"
                        ))
                    })?;
                self.check_range(param_name, bps)?;
                if !(0..=10_000).contains(&bps) {
                    return Err(CompileError(format!(
                        "percentage parameter '{param_name}' out of 0..=10000 bps bounds ({bps})"
                    )));
                }
            }
            UnitKind::ResourceRef => {
                let valid_str = value
                    .as_str()
                    .is_some_and(|s| s.split(':').count() >= 3 && !s.trim().is_empty());
                let valid_obj = value
                    .get("owner")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.is_empty())
                    && value
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.is_empty())
                    && value
                        .get("id")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.is_empty());
                if !valid_str && !valid_obj {
                    return Err(CompileError(format!(
                        "parameter '{param_name}' expects ResourceRef ('owner:kind:id' or object)"
                    )));
                }
            }
            UnitKind::PrincipalRole => {
                let ok = value.as_str().is_some_and(|s| !s.trim().is_empty())
                    || value
                        .get("role")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.trim().is_empty());
                if !ok {
                    return Err(CompileError(format!(
                        "parameter '{param_name}' expects non-empty PrincipalRole string"
                    )));
                }
            }
        }
        Ok(())
    }

    fn check_range(&self, param_name: &str, v: i64) -> Result<(), CompileError> {
        if let Some(lo) = self.min
            && v < lo
        {
            return Err(CompileError(format!(
                "parameter '{param_name}'={v} below min {lo}"
            )));
        }
        if let Some(hi) = self.max
            && v > hi
        {
            return Err(CompileError(format!(
                "parameter '{param_name}'={v} above max {hi}"
            )));
        }
        Ok(())
    }
}

/// Child submodel mount binding parameters, unit assertions, and explicit shared nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmodelMount {
    pub instance_id: String,
    pub model_id: String,
    pub version: String,
    #[serde(default)]
    pub bindings: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub expected_units: BTreeMap<String, UnitKind>,
    #[serde(default)]
    pub shared_nodes: BTreeMap<String, String>,
}

/// Recursive algebraic blueprint compiling into an immutable Ring-0 `ModelLock`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlgebraicBlueprint {
    pub model_id: String,
    pub version: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub pinned_ports: BTreeMap<String, VersionedPortId>,
    #[serde(default)]
    pub parameters: BTreeMap<String, AlgebraicParameterSpec>,
    #[serde(default)]
    pub values: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub obligations: Vec<ObligationNode>,
    #[serde(default)]
    pub edges: Vec<ObligationEdge>,
    #[serde(default)]
    pub submodels: Vec<SubmodelMount>,
    #[serde(default)]
    pub cross_edges: Vec<ObligationEdge>,
    #[serde(default)]
    pub exports: Vec<String>,
}

/// Compile a recursive algebraic blueprint graph against a `ProjectLock` into an immutable `ModelLock`.
pub fn compile_algebraic_model(
    root_id: &str,
    root_version: &str,
    blueprints: &[AlgebraicBlueprint],
    project_lock: &ProjectLock,
) -> Result<ModelLock, CompileError> {
    let mut by_key: BTreeMap<(String, String), &AlgebraicBlueprint> = BTreeMap::new();
    for bp in blueprints {
        if bp.model_id.trim().is_empty() || bp.version.trim().is_empty() {
            return Err(CompileError(
                "blueprint model_id and version are required".into(),
            ));
        }
        semver::Version::parse(&bp.version)
            .map_err(|e| CompileError(format!("invalid model version '{}': {e}", bp.version)))?;
        if by_key
            .insert((bp.model_id.clone(), bp.version.clone()), bp)
            .is_some()
        {
            return Err(CompileError(format!(
                "duplicate blueprint '{}@{}'",
                bp.model_id, bp.version
            )));
        }
    }

    let root = by_key
        .get(&(root_id.to_string(), root_version.to_string()))
        .copied()
        .ok_or_else(|| {
            CompileError(format!(
                "root blueprint '{root_id}@{root_version}' not found"
            ))
        })?;

    let mut stack = Vec::new();
    let mut all_caps: BTreeSet<String> = BTreeSet::new();
    let mut all_ports: BTreeMap<String, VersionedPortId> = BTreeMap::new();
    let mut resolved_params: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut resolved_units: BTreeMap<String, UnitKind> = BTreeMap::new();
    let mut all_nodes: Vec<ObligationNode> = Vec::new();
    let mut all_edges: Vec<ObligationEdge> = Vec::new();
    let mut exports_set: BTreeSet<String> = BTreeSet::new();

    expand_blueprint(
        root,
        "",
        &BTreeMap::new(),
        &BTreeMap::new(),
        &by_key,
        project_lock,
        &mut stack,
        &mut all_caps,
        &mut all_ports,
        &mut resolved_params,
        &mut resolved_units,
        &mut all_nodes,
        &mut all_edges,
        &mut exports_set,
    )?;

    // Ensure every node key is deterministic by sorting canonically so digest is order-invariant.
    all_nodes.sort_by(|a, b| a.node_key.cmp(&b.node_key));
    all_edges.sort();

    let dag = ObligationDag::new(all_nodes.clone(), all_edges.clone());
    dag.validate_acyclic()
        .map_err(|e| CompileError(e.to_string()))?;
    crate::terms::check_published(&all_nodes).map_err(|e| CompileError(e.message))?;

    let mut params_with_meta: BTreeMap<String, serde_json::Value> = resolved_params.clone();
    params_with_meta.insert(
        "_units".into(),
        serde_json::to_value(&resolved_units).map_err(|e| CompileError(e.to_string()))?,
    );
    params_with_meta.insert(
        "_pinnedPorts".into(),
        serde_json::to_value(&all_ports).map_err(|e| CompileError(e.to_string()))?,
    );
    params_with_meta.insert(
        "_exports".into(),
        serde_json::to_value(&exports_set).map_err(|e| CompileError(e.to_string()))?,
    );

    let def = ModelDefinition {
        model_id: root.model_id.clone(),
        version: root.version.clone(),
        required_capabilities: all_caps.into_iter().collect(),
        parameters: params_with_meta,
        obligations: all_nodes,
        edges: all_edges,
    };

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct CanonicalPayload<'a> {
        project_lock_digest: &'a str,
        resolved_units: &'a BTreeMap<String, UnitKind>,
        resolved_params: &'a BTreeMap<String, serde_json::Value>,
        pinned_ports: &'a BTreeMap<String, VersionedPortId>,
        exports: &'a BTreeSet<String>,
        def: &'a ModelDefinition,
    }
    let digest = canonical_sha256(&CanonicalPayload {
        project_lock_digest: &project_lock.lock_digest,
        resolved_units: &resolved_units,
        resolved_params: &resolved_params,
        pinned_ports: &all_ports,
        exports: &exports_set,
        def: &def,
    })
    .map_err(CompileError)?;

    Ok(ModelLock {
        id: format!("{}@{}", root.model_id, root.version),
        model_id: root.model_id.clone(),
        version: root.version.clone(),
        project_lock_digest: project_lock.lock_digest.clone(),
        digest,
        definition: def,
    })
}

fn validate_and_resolve_params(
    bp: &AlgebraicBlueprint,
    prefix: &str,
    bound_values: &BTreeMap<String, serde_json::Value>,
    expected_units: &BTreeMap<String, UnitKind>,
    resolved_params: &mut BTreeMap<String, serde_json::Value>,
    resolved_units: &mut BTreeMap<String, UnitKind>,
) -> Result<BTreeSet<String>, CompileError> {
    for (name, expected_u) in expected_units {
        let spec = bp.parameters.get(name).ok_or_else(|| {
            CompileError(format!(
                "unknown unit expectation '{name}' on '{}'",
                bp.model_id
            ))
        })?;
        if spec.unit != *expected_u {
            return Err(CompileError(format!(
                "unit mismatch on '{}.{}': caller expects {:?}, blueprint declares {:?}",
                prefix, name, expected_u, spec.unit
            )));
        }
    }
    for name in bound_values.keys() {
        if !bp.parameters.contains_key(name) {
            return Err(CompileError(format!(
                "unknown parameter binding '{name}' for model '{}'",
                bp.model_id
            )));
        }
    }
    let mut local_param_names = BTreeSet::new();
    for (name, spec) in &bp.parameters {
        let val = bound_values
            .get(name)
            .or_else(|| bp.values.get(name))
            .or(spec.default.as_ref());
        let Some(concrete) = val else {
            if spec.required {
                return Err(CompileError(format!(
                    "missing required parameter '{}' ({:?}) on '{}'",
                    name, spec.unit, bp.model_id
                )));
            }
            continue;
        };
        spec.validate_value(name, concrete)?;
        let scoped_name = qualify(prefix, name);
        resolved_params.insert(scoped_name.clone(), concrete.clone());
        resolved_units.insert(scoped_name, spec.unit);
        local_param_names.insert(name.clone());
    }
    Ok(local_param_names)
}

#[allow(clippy::too_many_arguments)]
fn expand_blueprint(
    bp: &AlgebraicBlueprint,
    prefix: &str,
    bound_values: &BTreeMap<String, serde_json::Value>,
    expected_units: &BTreeMap<String, UnitKind>,
    by_key: &BTreeMap<(String, String), &AlgebraicBlueprint>,
    project_lock: &ProjectLock,
    stack: &mut Vec<String>,
    all_caps: &mut BTreeSet<String>,
    all_ports: &mut BTreeMap<String, VersionedPortId>,
    resolved_params: &mut BTreeMap<String, serde_json::Value>,
    resolved_units: &mut BTreeMap<String, UnitKind>,
    all_nodes: &mut Vec<ObligationNode>,
    all_edges: &mut Vec<ObligationEdge>,
    exports_set: &mut BTreeSet<String>,
) -> Result<(), CompileError> {
    let key = format!("{}@{}", bp.model_id, bp.version);
    if stack.contains(&key) {
        return Err(CompileError(format!(
            "cyclic model composition detected: {} -> {key}",
            stack.join(" -> ")
        )));
    }
    for cap in &bp.required_capabilities {
        if !project_lock.capabilities.contains(cap) {
            return Err(CompileError(format!(
                "model '{}' requires capability '{cap}' missing from ProjectLock",
                bp.model_id
            )));
        }
        all_caps.insert(cap.clone());
    }
    for (alias, port) in &bp.pinned_ports {
        let scoped = qualify(prefix, alias);
        if let Some(prev) = all_ports.get(&scoped)
            && prev.digest != port.digest
        {
            return Err(CompileError(format!(
                "conflicting pinned port digest for '{scoped}'"
            )));
        }
        all_ports.insert(scoped, port.clone());
    }

    let local_param_names = validate_and_resolve_params(
        bp,
        prefix,
        bound_values,
        expected_units,
        resolved_params,
        resolved_units,
    )?;

    stack.push(key);

    // Emit local obligation nodes isolated into instance namespace
    let mut local_nodes = BTreeSet::new();
    for node in &bp.obligations {
        if !local_nodes.insert(node.node_key.clone()) {
            return Err(CompileError(format!(
                "duplicate obligation node_key '{}' in '{}'",
                node.node_key, bp.model_id
            )));
        }
        let mut cloned = node.clone();
        cloned.node_key = qualify(prefix, &node.node_key);
        cloned.validate().map_err(|e| CompileError(e.message))?;
        all_nodes.push(cloned);
    }
    for edge in &bp.edges {
        all_edges.push(ObligationEdge {
            from_node: qualify(prefix, &edge.from_node),
            to_node: qualify(prefix, &edge.to_node),
            edge_kind: edge.edge_kind.clone(),
        });
    }

    // Recursively expand submodels into strictly disjoint instance namespaces
    let mut child_instances = BTreeSet::new();
    let mut child_exports: BTreeSet<String> = BTreeSet::new();
    for mount in &bp.submodels {
        if mount.instance_id.trim().is_empty() {
            return Err(CompileError(
                "submodel instance_id must not be empty".into(),
            ));
        }
        if !child_instances.insert(mount.instance_id.clone()) {
            return Err(CompileError(format!(
                "duplicate submodel instance_id '{}' in '{}'",
                mount.instance_id, bp.model_id
            )));
        }
        let child = by_key
            .get(&(mount.model_id.clone(), mount.version.clone()))
            .copied()
            .ok_or_else(|| {
                CompileError(format!(
                    "submodel '{}@{}' mounted by '{}' not found",
                    mount.model_id, mount.version, bp.model_id
                ))
            })?;
        let child_ns = qualify(prefix, &mount.instance_id);
        let mut sub_exports = BTreeSet::new();
        expand_blueprint(
            child,
            &child_ns,
            &mount.bindings,
            &mount.expected_units,
            by_key,
            project_lock,
            stack,
            all_caps,
            all_ports,
            resolved_params,
            resolved_units,
            all_nodes,
            all_edges,
            &mut sub_exports,
        )?;
        for se in sub_exports {
            child_exports.insert(se.clone());
            exports_set.insert(se);
        }
    }

    // Cross-instance edges within this scope (must target valid local or child nodes)
    let available_qualified: BTreeSet<String> =
        all_nodes.iter().map(|n| n.node_key.clone()).collect();
    for ce in &bp.cross_edges {
        let fq_from = qualify(prefix, &ce.from_node);
        let fq_to = qualify(prefix, &ce.to_node);
        if !available_qualified.contains(&fq_from) || !available_qualified.contains(&fq_to) {
            return Err(CompileError(format!(
                "cross_edge '{fq_from} -> {fq_to}' references unknown obligation node"
            )));
        }
        all_edges.push(ObligationEdge {
            from_node: fq_from,
            to_node: fq_to,
            edge_kind: ce.edge_kind.clone(),
        });
    }

    // Unbound export rejection: every export MUST refer to a bound node, param, or child export!
    for exp in &bp.exports {
        let fq = qualify(prefix, exp);
        let bound_as_node = available_qualified.contains(&fq);
        let bound_as_param = local_param_names.contains(exp);
        let bound_as_child = child_exports.contains(&fq);
        if !bound_as_node && !bound_as_param && !bound_as_child {
            return Err(CompileError(format!(
                "unbound export '{exp}' in model '{}@{}'",
                bp.model_id, bp.version
            )));
        }
        exports_set.insert(fq);
    }

    stack.pop();
    Ok(())
}

fn qualify(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}::{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AlgebraicBlueprint, AlgebraicParameterSpec, SubmodelMount, UnitKind,
        compile_algebraic_model,
    };
    use crate::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
    use crate::traits::{PortRuntimeKind, ProjectSpec, VersionedPortId, resolve_project};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn sample_tier_blueprint() -> AlgebraicBlueprint {
        AlgebraicBlueprint {
            model_id: "device.tier".into(),
            version: "1.0.0".into(),
            required_capabilities: Vec::new(),
            pinned_ports: BTreeMap::from([(
                "tariffs".into(),
                VersionedPortId::new(
                    "eval.wasm",
                    "1.0.0",
                    PortRuntimeKind::WasmComponent,
                    "a".repeat(64),
                )
                .unwrap(),
            )]),
            parameters: BTreeMap::from([
                (
                    "deposit".into(),
                    AlgebraicParameterSpec {
                        unit: UnitKind::Money,
                        required: true,
                        min: Some(100),
                        max: None,
                        currency: Some("EUR".into()),
                        default: None,
                    },
                ),
                (
                    "partner_share".into(),
                    AlgebraicParameterSpec {
                        unit: UnitKind::Percentage,
                        required: true,
                        min: Some(0),
                        max: Some(10_000),
                        currency: None,
                        default: Some(json!(8000)),
                    },
                ),
            ]),
            values: BTreeMap::new(),
            obligations: vec![ObligationNode {
                node_key: "handover".into(),
                debtor_party: "operator".into(),
                creditor_party: "lessee".into(),
                type_uri: "veyndo:attest:handover".into(),
                payload: json!({}),
                state: ObligationState::Pending,
                trigger_kind: "manual".into(),
            }],
            edges: Vec::new(),
            submodels: Vec::new(),
            cross_edges: Vec::new(),
            exports: vec!["handover".into()],
        }
    }

    #[test]
    fn double_submodel_namespaces_and_unit_mismatch_and_unbound_export_guards() {
        let lock = resolve_project(
            ProjectSpec {
                project_id: "alg-test".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap();

        let tier_bp = sample_tier_blueprint();

        let bundle_bp = AlgebraicBlueprint {
            model_id: "fleet.bundle".into(),
            version: "1.0.0".into(),
            required_capabilities: Vec::new(),
            pinned_ports: BTreeMap::new(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            obligations: vec![ObligationNode {
                node_key: "settlement".into(),
                debtor_party: "lessee".into(),
                creditor_party: "operator".into(),
                type_uri: "veyndo:ledger:split".into(),
                payload: json!({}),
                state: ObligationState::Pending,
                trigger_kind: "manual".into(),
            }],
            edges: Vec::new(),
            submodels: vec![
                SubmodelMount {
                    instance_id: "heavy_crane".into(),
                    model_id: "device.tier".into(),
                    version: "1.0.0".into(),
                    bindings: BTreeMap::from([("deposit".into(), json!(50_000))]),
                    expected_units: BTreeMap::from([("deposit".into(), UnitKind::Money)]),
                    shared_nodes: BTreeMap::new(),
                },
                SubmodelMount {
                    instance_id: "light_lift".into(),
                    model_id: "device.tier".into(),
                    version: "1.0.0".into(),
                    bindings: BTreeMap::from([("deposit".into(), json!(12_000))]),
                    expected_units: BTreeMap::from([("deposit".into(), UnitKind::Money)]),
                    shared_nodes: BTreeMap::new(),
                },
            ],
            cross_edges: vec![ObligationEdge {
                from_node: "heavy_crane::handover".into(),
                to_node: "settlement".into(),
                edge_kind: "precondition".into(),
            }],
            exports: vec!["heavy_crane::handover".into(), "settlement".into()],
        };

        let compiled = compile_algebraic_model(
            "fleet.bundle",
            "1.0.0",
            &[tier_bp.clone(), bundle_bp.clone()],
            &lock,
        )
        .expect("compile double submodel composite");
        assert!(
            compiled
                .definition
                .obligations
                .iter()
                .any(|n| n.node_key == "heavy_crane::handover")
        );
        assert!(
            compiled
                .definition
                .obligations
                .iter()
                .any(|n| n.node_key == "light_lift::handover")
        );
        assert_eq!(
            compiled.definition.parameters.get("heavy_crane::deposit"),
            Some(&json!(50_000))
        );
        assert_eq!(
            compiled.definition.parameters.get("light_lift::deposit"),
            Some(&json!(12_000))
        );

        // Unit mismatch MUST fail at compile time
        let mut wrong_unit = bundle_bp.clone();
        wrong_unit.submodels[0]
            .expected_units
            .insert("deposit".into(), UnitKind::Duration);
        assert!(
            compile_algebraic_model(
                "fleet.bundle",
                "1.0.0",
                &[tier_bp.clone(), wrong_unit],
                &lock
            )
            .unwrap_err()
            .0
            .contains("unit mismatch")
        );

        // A trigger nothing acts on MUST fail at compile time, also inside a mounted submodel
        let mut unknown_trigger = tier_bp.clone();
        unknown_trigger.obligations[0].trigger_kind = "whenever".into();
        let refused = compile_algebraic_model(
            "fleet.bundle",
            "1.0.0",
            &[unknown_trigger, bundle_bp.clone()],
            &lock,
        )
        .unwrap_err()
        .0;
        assert!(
            refused.contains("heavy_crane::handover") && refused.contains("'whenever'"),
            "{refused}"
        );
        for known in crate::obligation_dag::TRIGGER_KINDS {
            let mut tier = tier_bp.clone();
            tier.obligations[0].trigger_kind = known.into();
            compile_algebraic_model("fleet.bundle", "1.0.0", &[tier, bundle_bp.clone()], &lock)
                .expect(known);
        }

        // Unbound export MUST fail at compile time
        let mut unbound = bundle_bp;
        unbound.exports.push("nonexistent::node".into());
        assert!(
            compile_algebraic_model("fleet.bundle", "1.0.0", &[tier_bp, unbound], &lock)
                .unwrap_err()
                .0
                .contains("unbound export")
        );
    }
}
