//! Eight kinds of lifecycle relations between composed models, the harness that compiles every combination of the profiles, and a simulated migration over three model generations.
use crate::Check;
use crate::agreement::{AgreementBinding, AgreementLedger};
use crate::composition::{
    CompiledModel, ModelDefinition, ModelEntry, ModelRegistry, ParameterSpec,
};
use crate::profile::BusinessModelProfile;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The 12 existing repository base profiles loaded declaratively for combinatorial testing (no new models added).
pub const BASE_PROFILE_JSONS: [&str; 12] = [
    include_str!("../profiles/b2b-contract.json"),
    include_str!("../profiles/booking-capacity.json"),
    include_str!("../profiles/combined-messdienst.json"),
    include_str!("../profiles/digital-access.json"),
    include_str!("../profiles/marketplace.json"),
    include_str!("../profiles/membership-access.json"),
    include_str!("../profiles/negotiated-deal.json"),
    include_str!("../profiles/physical-goods.json"),
    include_str!("../profiles/rental.json"),
    include_str!("../profiles/services.json"),
    include_str!("../profiles/subscription.json"),
    include_str!("../profiles/usage-billing.json"),
];

/// K1: All 8 declarative lifecycle relations expressible between composed sub-model instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    DependsOn,
    Parallel,
    Alternative,
    Conditional,
    SharedResource,
    SharedSettlement,
    CompensatesWith,
    TemporalCoupling,
}

impl RelationKind {
    pub const ALL: [Self; 8] = [
        Self::DependsOn,
        Self::Parallel,
        Self::Alternative,
        Self::Conditional,
        Self::SharedResource,
        Self::SharedSettlement,
        Self::CompensatesWith,
        Self::TemporalCoupling,
    ];

    /// Whether `to` waits for `from`. The waves of a schedule and the search for contradictions both ask here.
    const fn orders(self) -> bool {
        matches!(self, Self::DependsOn)
    }
}

/// Effect of reversing `from` on `to` when a `CompensatesWith` relation is triggered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompensationPolicy {
    Cascade,
    Terminate,
    Keep,
}

/// Reference point used by `TemporalCoupling` offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalAnchor {
    AfterStart,
    AfterCompletion,
    BeforeEnd,
}

/// One declarative relation linking two composed sub-model instances across their lifecycle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRelation {
    pub kind: RelationKind,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settlement_group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation_policy: Option<CompensationPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal_anchor: Option<TemporalAnchor>,
}

/// Planned execution schedule derived from a validated `RelationGraph`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleSchedule {
    /// Topological execution waves; entries inside the same wave may execute in parallel.
    pub waves: Vec<Vec<String>>,
    /// Instances skipped because a `Conditional` guard was false.
    pub skipped: Vec<String>,
    /// Named capacity pools shared by two or more active instances.
    pub shared_resources: BTreeMap<String, Vec<String>>,
    /// Combined ledger billing groups.
    pub settlement_groups: BTreeMap<String, Vec<String>>,
    /// Relative start offsets derived from `TemporalCoupling` edges.
    pub temporal_offsets_secs: BTreeMap<String, i64>,
}

/// Outcome of reversing one root instance across transitive `CompensatesWith` relations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReversalPlan {
    pub root: String,
    pub cascade_reverse: BTreeSet<String>,
    pub terminate: BTreeSet<String>,
    pub keep_active: BTreeSet<String>,
}

impl ReversalPlan {
    /// Whether every instance has exactly one outcome and the cancelled one is reversed.
    pub fn partitions(&self, instances: &BTreeSet<String>) -> bool {
        let groups = [&self.cascade_reverse, &self.terminate, &self.keep_active];
        self.cascade_reverse.contains(&self.root)
            && groups.iter().map(|g| g.len()).sum::<usize>() == instances.len()
            && instances
                .iter()
                .all(|i| groups.iter().filter(|g| g.contains(i)).count() == 1)
    }
}

/// K1: Validated graph of formal lifecycle relations across composed sub-model instances.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationGraph {
    pub instances: BTreeSet<String>,
    pub relations: Vec<ModelRelation>,
}

impl RelationGraph {
    /// Rejects unknown endpoints, invalid self-loops, missing required fields, contradictory pairs, and ordering cycles.
    pub fn validate(&self) -> Check<()> {
        for rel in &self.relations {
            if !self.instances.contains(&rel.from) || !self.instances.contains(&rel.to) {
                return Err(format!(
                    "relation {:?} references unknown instance '{}' or '{}'",
                    rel.kind, rel.from, rel.to
                ));
            }
            if rel.from == rel.to {
                return Err(format!(
                    "self-referential relation {:?} on '{}'",
                    rel.kind, rel.from
                ));
            }
            validate_relation_payload(rel)?;
        }
        check_contradictions(&self.relations)?;
        let _ = topo_waves(&self.instances, &self.relations, &BTreeSet::new())?;
        check_parallel(&self.relations)
    }

    /// Compute execution waves, shared resources, combined settlement groups, and temporal offsets.
    pub fn schedule(&self, active_conditions: &BTreeSet<String>) -> Check<LifecycleSchedule> {
        self.validate()?;
        let mut skipped = BTreeSet::new();
        for rel in &self.relations {
            if rel.kind == RelationKind::Conditional
                && let Some(cond) = rel.condition.as_deref()
                && !active_conditions.contains(cond)
            {
                skipped.insert(rel.to.clone());
            }
        }
        let active: BTreeSet<String> = self
            .instances
            .iter()
            .filter(|i| !skipped.contains(*i))
            .cloned()
            .collect();
        let waves = topo_waves(&active, &self.relations, &skipped)?;
        let mut shared_resources: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut settlement_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut temporal_offsets_secs: BTreeMap<String, i64> = BTreeMap::new();
        for rel in &self.relations {
            if skipped.contains(&rel.from) || skipped.contains(&rel.to) {
                continue;
            }
            match rel.kind {
                RelationKind::SharedResource => {
                    if let Some(key) = &rel.resource_key {
                        let pool = shared_resources.entry(key.clone()).or_default();
                        for member in [&rel.from, &rel.to] {
                            if !pool.contains(member) {
                                pool.push(member.clone());
                            }
                        }
                    }
                }
                RelationKind::SharedSettlement => {
                    if let Some(group) = &rel.settlement_group {
                        let members = settlement_groups.entry(group.clone()).or_default();
                        for member in [&rel.from, &rel.to] {
                            if !members.contains(member) {
                                members.push(member.clone());
                            }
                        }
                    }
                }
                RelationKind::TemporalCoupling => {
                    if let Some(offset) = rel.offset_secs {
                        let base = temporal_offsets_secs.get(&rel.from).copied().unwrap_or(0);
                        temporal_offsets_secs.insert(rel.to.clone(), base.saturating_add(offset));
                    }
                }
                _ => {}
            }
        }
        Ok(LifecycleSchedule {
            waves,
            skipped: skipped.into_iter().collect(),
            shared_resources,
            settlement_groups,
            temporal_offsets_secs,
        })
    }

    /// Compute transitive reversal effects when `root` is cancelled or returned.
    ///
    /// Every instance lands in exactly one group: what a cascade reaches is reversed, even if another
    /// relation would only end it; what a reversed instance merely ends is terminated; the rest continues.
    pub fn reversal_plan(&self, root: &str) -> Check<ReversalPlan> {
        self.validate()?;
        if !self.instances.contains(root) {
            return Err(format!("unknown instance '{root}'"));
        }
        let affected = |from: &str, policy: CompensationPolicy| {
            self.relations
                .iter()
                .filter(move |r| {
                    r.kind == RelationKind::CompensatesWith
                        && r.from == from
                        && r.compensation_policy == Some(policy)
                })
                .map(|r| r.to.clone())
                .collect::<Vec<_>>()
        };
        let mut cascade_reverse = BTreeSet::from([root.to_string()]);
        let mut open = vec![root.to_string()];
        while let Some(current) = open.pop() {
            for next in affected(&current, CompensationPolicy::Cascade) {
                if cascade_reverse.insert(next.clone()) {
                    open.push(next);
                }
            }
        }
        let terminate: BTreeSet<String> = cascade_reverse
            .iter()
            .flat_map(|reversed| affected(reversed, CompensationPolicy::Terminate))
            .filter(|ended| !cascade_reverse.contains(ended))
            .collect();
        let keep_active = self
            .instances
            .iter()
            .filter(|i| !cascade_reverse.contains(*i) && !terminate.contains(*i))
            .cloned()
            .collect();
        Ok(ReversalPlan {
            root: root.into(),
            cascade_reverse,
            terminate,
            keep_active,
        })
    }
}

fn validate_relation_payload(rel: &ModelRelation) -> Check<()> {
    match rel.kind {
        RelationKind::Conditional => {
            if rel.condition.as_deref().is_none_or(|c| c.trim().is_empty()) {
                return Err(format!(
                    "conditional relation {} -> {} requires condition",
                    rel.from, rel.to
                ));
            }
        }
        RelationKind::SharedResource => {
            if rel
                .resource_key
                .as_deref()
                .is_none_or(|k| k.trim().is_empty())
            {
                return Err(format!(
                    "shared_resource relation {} -> {} requires resourceKey",
                    rel.from, rel.to
                ));
            }
        }
        RelationKind::SharedSettlement => {
            if rel
                .settlement_group
                .as_deref()
                .is_none_or(|g| g.trim().is_empty())
            {
                return Err(format!(
                    "shared_settlement relation {} -> {} requires settlementGroup",
                    rel.from, rel.to
                ));
            }
        }
        RelationKind::CompensatesWith => {
            if rel.compensation_policy.is_none() {
                return Err(format!(
                    "compensates_with relation {} -> {} requires compensationPolicy",
                    rel.from, rel.to
                ));
            }
        }
        RelationKind::TemporalCoupling => {
            if rel.offset_secs.is_none() || rel.temporal_anchor.is_none() {
                return Err(format!(
                    "temporal_coupling relation {} -> {} requires offsetSecs and temporalAnchor",
                    rel.from, rel.to
                ));
            }
        }
        RelationKind::DependsOn | RelationKind::Parallel | RelationKind::Alternative => {}
    }
    Ok(())
}

fn check_contradictions(relations: &[ModelRelation]) -> Check<()> {
    let pair = |a: &str, b: &str| {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    };
    let mut alternatives = BTreeSet::new();
    let mut ordered_or_parallel = BTreeSet::new();
    let mut compensations: BTreeMap<(&str, &str), CompensationPolicy> = BTreeMap::new();
    for rel in relations {
        let p = pair(&rel.from, &rel.to);
        match rel.kind {
            // Reversing one instance has one effect on another; each direction is its own statement.
            RelationKind::CompensatesWith => {
                if let Some(policy) = rel.compensation_policy
                    && let Some(earlier) =
                        compensations.insert((rel.from.as_str(), rel.to.as_str()), policy)
                    && earlier != policy
                {
                    return Err(format!(
                        "contradictory relations on ({}, {}): compensation {earlier:?} conflicts with {policy:?}",
                        rel.from, rel.to
                    ));
                }
            }
            RelationKind::Alternative => {
                if ordered_or_parallel.contains(&p) {
                    return Err(format!(
                        "contradictory relations on ({}, {}): alternative conflicts with ordering/parallel",
                        rel.from, rel.to
                    ));
                }
                alternatives.insert(p);
            }
            RelationKind::DependsOn | RelationKind::Parallel => {
                if alternatives.contains(&p) {
                    return Err(format!(
                        "contradictory relations on ({}, {}): ordering/parallel conflicts with alternative",
                        rel.from, rel.to
                    ));
                }
                ordered_or_parallel.insert(p);
            }
            _ => {}
        }
    }
    Ok(())
}

/// The shortest chain of dependencies that makes `then` wait for `first`, both ends included.
fn waiting_path<'a>(
    follows: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    first: &'a str,
    then: &'a str,
) -> Option<Vec<&'a str>> {
    let mut seen = BTreeSet::from([first]);
    let mut open = VecDeque::from([vec![first]]);
    while let Some(path) = open.pop_front() {
        let last = *path.last()?;
        if last == then {
            return Some(path);
        }
        for &next in follows.get(last).into_iter().flatten() {
            if seen.insert(next) {
                open.push_back([&path[..], &[next]].concat());
            }
        }
    }
    None
}

/// Parts stated as `parallel` do not wait for each other, so no dependency may order them, not even over other parts.
fn check_parallel(relations: &[ModelRelation]) -> Check<()> {
    let mut follows: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for rel in relations.iter().filter(|rel| rel.kind.orders()) {
        follows.entry(&rel.from).or_default().insert(&rel.to);
    }
    for rel in relations {
        if rel.kind != RelationKind::Parallel {
            continue;
        }
        let path = waiting_path(&follows, &rel.from, &rel.to)
            .or_else(|| waiting_path(&follows, &rel.to, &rel.from));
        if let Some(path) = path {
            return Err(format!(
                "contradictory relations on ({}, {}): parallel conflicts with the dependency {}",
                rel.from,
                rel.to,
                path.join(" -> ")
            ));
        }
    }
    Ok(())
}

fn topo_waves(
    nodes: &BTreeSet<String>,
    relations: &[ModelRelation],
    skipped: &BTreeSet<String>,
) -> Check<Vec<Vec<String>>> {
    let mut indegree: BTreeMap<String, usize> = nodes.iter().map(|n| (n.clone(), 0)).collect();
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rel in relations {
        if !rel.kind.orders()
            || skipped.contains(&rel.from)
            || skipped.contains(&rel.to)
            || !nodes.contains(&rel.from)
            || !nodes.contains(&rel.to)
        {
            continue;
        }
        edges
            .entry(rel.from.clone())
            .or_default()
            .push(rel.to.clone());
        *indegree.entry(rel.to.clone()).or_insert(0) += 1;
    }
    let mut waves = Vec::new();
    let mut placed = 0usize;
    let mut remaining = indegree;
    while !remaining.is_empty() {
        let wave: Vec<String> = remaining
            .iter()
            .filter(|(_, deg)| **deg == 0)
            .map(|(n, _)| n.clone())
            .collect();
        if wave.is_empty() {
            let stuck: Vec<String> = remaining.keys().cloned().collect();
            return Err(format!(
                "ordering cycle detected among {}",
                stuck.join(", ")
            ));
        }
        for node in &wave {
            remaining.remove(node);
            placed += 1;
            if let Some(nexts) = edges.get(node) {
                for next in nexts {
                    if let Some(d) = remaining.get_mut(next) {
                        *d = d.saturating_sub(1);
                    }
                }
            }
        }
        waves.push(wave);
    }
    if placed != nodes.len() {
        return Err("incomplete topological schedule".into());
    }
    Ok(waves)
}

/// K2: Summary report from compiling all 4,095 non-empty subsets of the 12 base profiles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubsetMatrixReport {
    pub profile_count: usize,
    pub total_subsets: usize,
    pub compiled_ok: usize,
    pub distinct_digests: usize,
    pub subsets_with_bindings: usize,
    pub rejected_with_conflict: usize,
    pub conflict_counts: BTreeMap<String, usize>,
}

/// K2: Summary report from running lifecycle agreements across all 286 pairs and triples.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleMatrixReport {
    pub total_pairs: usize,
    pub total_triples: usize,
    pub lifecycles_passed: usize,
    /// Combinations whose reversal partitions the instances for every possible root.
    pub reversals_verified: usize,
    /// Single reversals checked, one per instance of every combination.
    pub reversal_roots_verified: usize,
    pub rejected_incompatible: usize,
    pub invariant_violations: usize,
}

/// Load all 12 existing base profiles from `crates/host/profiles/*.json`.
pub fn load_base_profiles() -> Check<Vec<BusinessModelProfile>> {
    BASE_PROFILE_JSONS
        .iter()
        .map(|raw| BusinessModelProfile::from_json(raw))
        .collect()
}

fn infer_param_spec(val: &Value) -> ParameterSpec {
    let value_type = match val {
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() => "integer",
        Value::Number(_) => "number",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Null => "json",
        Value::String(_) => "string",
    };
    ParameterSpec {
        value_type: value_type.into(),
        unit: None,
        required: false,
        default: None,
    }
}

fn compensation_policy_for(profile: &BusinessModelProfile) -> CompensationPolicy {
    let params = profile.runtime_parameters();
    if params.get("multiProviderSplits").and_then(|v| v.as_bool()) == Some(true) {
        return CompensationPolicy::Keep;
    }
    if params.get("fulfilmentMode").and_then(|v| v.as_str()) == Some("loan_and_return")
        || params.get("deliveryMode").and_then(|v| v.as_str()) == Some("milestone_service")
    {
        return CompensationPolicy::Terminate;
    }
    CompensationPolicy::Cascade
}

fn has_capability(profile: &BusinessModelProfile, cap: &str) -> bool {
    profile.capabilities.iter().any(|c| c.id == cap)
}

fn build_semantic_relations(
    ordered: &[String],
    subset: &[&BusinessModelProfile],
) -> Vec<ModelRelation> {
    let mut relations = Vec::new();
    for w in ordered.windows(2) {
        relations.push(ModelRelation {
            kind: RelationKind::SharedSettlement,
            from: w[0].clone(),
            to: w[1].clone(),
            condition: None,
            resource_key: None,
            settlement_group: Some("combined-bill".into()),
            compensation_policy: None,
            offset_secs: None,
            temporal_anchor: None,
        });
    }
    for i in 0..subset.len() {
        for j in (i + 1)..subset.len() {
            let (Some(from), Some(to)) = (ordered.get(i), ordered.get(j)) else {
                continue;
            };
            if has_capability(subset[i], "inventory.reservations")
                && has_capability(subset[j], "inventory.reservations")
            {
                relations.push(ModelRelation {
                    kind: RelationKind::SharedResource,
                    from: from.clone(),
                    to: to.clone(),
                    condition: None,
                    resource_key: Some("shared:inventory.reservations".into()),
                    settlement_group: None,
                    compensation_policy: None,
                    offset_secs: None,
                    temporal_anchor: None,
                });
            }
            if (has_capability(subset[i], "catalog.resources")
                || has_capability(subset[i], "pricing.quote"))
                && has_capability(subset[j], "orders.fulfilment")
            {
                relations.push(ModelRelation {
                    kind: RelationKind::DependsOn,
                    from: from.clone(),
                    to: to.clone(),
                    condition: None,
                    resource_key: None,
                    settlement_group: None,
                    compensation_policy: None,
                    offset_secs: None,
                    temporal_anchor: None,
                });
            }
        }
    }
    for (idx, w) in ordered.windows(2).enumerate() {
        let policy = subset
            .get(idx + 1)
            .map(|p| compensation_policy_for(p))
            .unwrap_or(CompensationPolicy::Cascade);
        relations.push(ModelRelation {
            kind: RelationKind::CompensatesWith,
            from: w[0].clone(),
            to: w[1].clone(),
            condition: None,
            resource_key: None,
            settlement_group: None,
            compensation_policy: Some(policy),
            offset_secs: None,
            temporal_anchor: None,
        });
    }
    relations
}

pub fn compile_subset(subset: &[&BusinessModelProfile]) -> Check<CompiledModel> {
    // Sort canonically by profile id so independent model compositions are order-invariant.
    let mut ordered: Vec<&BusinessModelProfile> = subset.to_vec();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    let mut param_owners: BTreeMap<&str, (&str, &Value)> = BTreeMap::new();
    for p in &ordered {
        for (k, v) in p.runtime_parameters() {
            if let Some((owner, prev)) = param_owners.get(k)
                && prev != &v
            {
                return Err(format!(
                    "parameter_conflict:{k} ({owner}={prev} vs {}={v})",
                    p.id
                ));
            }
            param_owners.insert(k, (p.id.as_str(), v));
        }
    }
    let mut reg = ModelRegistry::default();
    let mut entries = Vec::new();
    let mut exports = Vec::new();
    for p in &ordered {
        let model_entries: Vec<ModelEntry> = p
            .capabilities
            .iter()
            .enumerate()
            .map(|(ci, req)| ModelEntry::Capability {
                entry_id: format!("c{ci}"),
                capability: req.id.clone(),
                version: req.version.clone(),
                unit: None,
            })
            .collect();
        let mut model_params = BTreeMap::new();
        let mut model_values = BTreeMap::new();
        model_params.insert(
            "profileId".into(),
            ParameterSpec {
                value_type: "string".into(),
                unit: None,
                required: true,
                default: None,
            },
        );
        model_values.insert("profileId".into(), Value::String(p.id.clone()));
        if !p.commitments.is_empty() {
            let val = serde_json::to_value(&p.commitments).map_err(|e| e.to_string())?;
            model_params.insert("commitments".into(), infer_param_spec(&val));
            model_values.insert("commitments".into(), val);
        }
        for (k, v) in p.runtime_parameters() {
            model_params.insert(k.to_string(), infer_param_spec(v));
            model_values.insert(k.to_string(), v.clone());
        }
        reg.register(ModelDefinition {
            id: p.id.clone(),
            version: p.version.clone(),
            parameters: model_params,
            values: model_values.clone(),
            entries: model_entries,
            exports: vec![],
        })?;
        let ns = format!("m:{}", p.id);
        entries.push(ModelEntry::SubModel {
            instance_id: ns.clone(),
            model_id: p.id.clone(),
            version: format!("={}", p.version),
            bindings: model_values,
        });
        exports.push(format!("{ns}::c0"));
    }
    reg.register(ModelDefinition {
        id: "composite".into(),
        version: "1.0.0".into(),
        parameters: BTreeMap::new(),
        values: BTreeMap::new(),
        entries,
        exports,
    })?;
    reg.compile("composite", "=1.0.0")
}

/// K2: Compile all 2^N - 1 non-empty subsets of `profiles`, recording explicit conflicts and semantic digest uniqueness.
pub fn evaluate_subset_matrix(profiles: &[BusinessModelProfile]) -> SubsetMatrixReport {
    let total = (1usize << profiles.len()).saturating_sub(1);
    let mut compiled_ok = 0usize;
    let mut rejected = 0usize;
    let mut with_bindings = 0usize;
    let mut digests = BTreeSet::new();
    let mut conflict_counts: BTreeMap<String, usize> = BTreeMap::new();
    for mask in 1..=total {
        let subset: Vec<&BusinessModelProfile> = profiles
            .iter()
            .enumerate()
            .filter_map(|(i, p)| ((mask & (1 << i)) != 0).then_some(p))
            .collect();
        match compile_subset(&subset) {
            Ok(compiled) => {
                compiled_ok += 1;
                digests.insert(compiled.digest);
                if !compiled.parameter_bindings.is_empty() {
                    with_bindings += 1;
                }
            }
            Err(reason) => {
                rejected += 1;
                let code = reason
                    .split(':')
                    .next()
                    .unwrap_or("compile_error")
                    .to_string();
                *conflict_counts.entry(code).or_insert(0) += 1;
            }
        }
    }
    SubsetMatrixReport {
        profile_count: profiles.len(),
        total_subsets: total,
        compiled_ok,
        distinct_digests: digests.len(),
        subsets_with_bindings: with_bindings,
        rejected_with_conflict: rejected,
        conflict_counts,
    }
}

/// K2: Execute semantic relation scheduling, reversal partitioning, and agreement lifecycle checks across all pairs and triples of `profiles`.
pub fn evaluate_pair_and_triple_lifecycles(
    profiles: &[BusinessModelProfile],
) -> LifecycleMatrixReport {
    let mut total_pairs = 0usize;
    let mut total_triples = 0usize;
    let mut passed = 0usize;
    let mut reversals_verified = 0usize;
    let mut reversal_roots_verified = 0usize;
    let mut rejected = 0usize;
    let mut violations = 0usize;
    let mut run_subset = |subset: &[&BusinessModelProfile]| {
        let Ok(compiled) = compile_subset(subset) else {
            rejected += 1;
            return;
        };
        if compiled.parameter_bindings.len() != subset.len() {
            violations += 1;
            return;
        }
        let instances: BTreeSet<String> = compiled.instances.clone();
        let ordered: Vec<String> = instances.iter().cloned().collect();
        let relations = build_semantic_relations(&ordered, subset);
        let graph = RelationGraph {
            instances: instances.clone(),
            relations,
        };
        if graph.schedule(&BTreeSet::new()).is_err() {
            violations += 1;
            return;
        }
        if !ordered.iter().all(|root| {
            graph
                .reversal_plan(root)
                .is_ok_and(|plan| plan.partitions(&instances))
        }) {
            violations += 1;
            return;
        }
        reversal_roots_verified += ordered.len();
        reversals_verified += 1;
        let mut ledger = AgreementLedger::default();
        let providers: BTreeMap<String, String> = subset
            .iter()
            .map(|p| (p.id.clone(), p.version.clone()))
            .collect();
        let open_count = subset.len() as u64;
        if ledger
            .bind(AgreementBinding {
                agreement_id: "agr-matrix".into(),
                model_id: compiled.root_id.clone(),
                model_version: compiled.root_version.clone(),
                compiled_digest: compiled.digest.clone(),
                providers,
                open_obligations: open_count,
            })
            .is_err()
        {
            violations += 1;
            return;
        }
        if ledger
            .can_retire_provider(&subset[0].id, &subset[0].version)
            .is_ok()
        {
            violations += 1;
            return;
        }
        for _ in 0..open_count {
            if ledger.settle_obligation("agr-matrix").is_err() {
                violations += 1;
                return;
            }
        }
        if ledger
            .can_retire_provider(&subset[0].id, &subset[0].version)
            .is_err()
        {
            violations += 1;
            return;
        }
        passed += 1;
    };
    for i in 0..profiles.len() {
        for j in (i + 1)..profiles.len() {
            total_pairs += 1;
            run_subset(&[&profiles[i], &profiles[j]]);
            for k in (j + 1)..profiles.len() {
                total_triples += 1;
                run_subset(&[&profiles[i], &profiles[j], &profiles[k]]);
            }
        }
    }
    LifecycleMatrixReport {
        total_pairs,
        total_triples,
        lifecycles_passed: passed,
        reversals_verified,
        reversal_roots_verified,
        rejected_incompatible: rejected,
        invariant_violations: violations,
    }
}

/// K3: Pre-migration dry-run report quantifying open agreements pinned to superseded model generations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionDryRunReport {
    pub target_model_id: String,
    pub target_version: String,
    pub target_digest: String,
    pub impacted_open_agreements: Vec<String>,
    pub retirable_providers: Vec<String>,
    pub blocked_providers: Vec<String>,
}

/// K3: Simulate introducing a newer model generation without disrupting open agreements pinned to older ones.
pub fn simulate_live_evolution(
    target: &CompiledModel,
    ledger: &AgreementLedger,
    candidates_to_retire: &[(&str, &str)],
) -> EvolutionDryRunReport {
    let mut retirable = Vec::new();
    let mut blocked = Vec::new();
    let mut impacted = BTreeSet::new();
    for (provider, version) in candidates_to_retire {
        match ledger.can_retire_provider(provider, version) {
            Ok(()) => retirable.push(format!("{provider}@{version}")),
            Err(msg) => {
                blocked.push(msg);
                impacted.insert(format!("{provider}@{version}"));
            }
        }
    }
    EvolutionDryRunReport {
        target_model_id: target.root_id.clone(),
        target_version: target.root_version.clone(),
        target_digest: target.digest.clone(),
        impacted_open_agreements: impacted.into_iter().collect(),
        retirable_providers: retirable,
        blocked_providers: blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(kind: RelationKind, from: &str, to: &str) -> ModelRelation {
        ModelRelation {
            kind,
            from: from.into(),
            to: to.into(),
            condition: None,
            resource_key: None,
            settlement_group: None,
            compensation_policy: None,
            offset_secs: None,
            temporal_anchor: None,
        }
    }

    #[test]
    fn k1_heat_pump_lifecycle_exercises_all_eight_relation_kinds() {
        let instances: BTreeSet<String> = [
            "hardware",
            "installation",
            "financing",
            "maintenance",
            "energy_meter",
            "warranty",
            "installer_split",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let mut relations = vec![
            rel(RelationKind::DependsOn, "hardware", "installation"),
            rel(RelationKind::Parallel, "warranty", "energy_meter"),
            rel(RelationKind::Alternative, "financing", "cash_unused"),
        ];
        // Drop unused alt node and test clean 7-node graph + alt rejection separately.
        relations.pop();
        relations.push(ModelRelation {
            kind: RelationKind::Conditional,
            condition: Some("extended_warranty_selected".into()),
            ..rel(RelationKind::Conditional, "hardware", "warranty")
        });
        relations.push(ModelRelation {
            kind: RelationKind::SharedResource,
            resource_key: Some("installer_crew".into()),
            ..rel(RelationKind::SharedResource, "installation", "maintenance")
        });
        relations.push(ModelRelation {
            kind: RelationKind::SharedSettlement,
            settlement_group: Some("monthly_bill".into()),
            ..rel(
                RelationKind::SharedSettlement,
                "maintenance",
                "energy_meter",
            )
        });
        relations.push(ModelRelation {
            kind: RelationKind::CompensatesWith,
            compensation_policy: Some(CompensationPolicy::Cascade),
            ..rel(RelationKind::CompensatesWith, "hardware", "warranty")
        });
        relations.push(ModelRelation {
            kind: RelationKind::CompensatesWith,
            compensation_policy: Some(CompensationPolicy::Terminate),
            ..rel(RelationKind::CompensatesWith, "hardware", "maintenance")
        });
        relations.push(ModelRelation {
            kind: RelationKind::CompensatesWith,
            compensation_policy: Some(CompensationPolicy::Keep),
            ..rel(RelationKind::CompensatesWith, "hardware", "installer_split")
        });
        relations.push(ModelRelation {
            kind: RelationKind::TemporalCoupling,
            offset_secs: Some(86_400),
            temporal_anchor: Some(TemporalAnchor::AfterCompletion),
            ..rel(RelationKind::TemporalCoupling, "installation", "financing")
        });
        let graph = RelationGraph {
            instances,
            relations,
        };
        let sched = graph
            .schedule(&BTreeSet::from(["extended_warranty_selected".into()]))
            .unwrap();
        assert_eq!(sched.shared_resources["installer_crew"].len(), 2);
        assert_eq!(sched.settlement_groups["monthly_bill"].len(), 2);
        assert_eq!(sched.temporal_offsets_secs["financing"], 86_400);
        let rev = graph.reversal_plan("hardware").unwrap();
        assert!(rev.cascade_reverse.contains("warranty"));
        assert!(rev.terminate.contains("maintenance"));
        assert!(rev.keep_active.contains("installer_split"));

        // Contradictory DependsOn + Alternative is rejected.
        let bad = RelationGraph {
            instances: BTreeSet::from(["a".into(), "b".into()]),
            relations: vec![
                rel(RelationKind::DependsOn, "a", "b"),
                rel(RelationKind::Alternative, "a", "b"),
            ],
        };
        assert!(bad.validate().is_err());

        // Ordering cycle is rejected.
        let cyc = RelationGraph {
            instances: BTreeSet::from(["a".into(), "b".into()]),
            relations: vec![
                rel(RelationKind::DependsOn, "a", "b"),
                rel(RelationKind::DependsOn, "b", "a"),
            ],
        };
        assert!(cyc.validate().unwrap_err().contains("cycle"));
    }

    #[test]
    fn parallel_parts_never_wait_for_each_other() {
        let graph = |relations: Vec<ModelRelation>| RelationGraph {
            instances: ["a", "b", "c", "d"].map(String::from).into(),
            relations,
        };
        let (parallel, after) = (RelationKind::Parallel, RelationKind::DependsOn);
        // Both directions of either relation, and either one stated first.
        for (first, then) in [("a", "b"), ("b", "a")] {
            for stated in [("a", "b"), ("b", "a")] {
                let mut relations = vec![
                    rel(parallel, stated.0, stated.1),
                    rel(after, first, then),
                    rel(parallel, "c", "d"),
                ];
                for _ in 0..2 {
                    let refused = graph(relations.clone()).validate().unwrap_err();
                    assert_eq!(
                        refused,
                        format!(
                            "contradictory relations on ({}, {}): parallel conflicts with the dependency {first} -> {then}",
                            stated.0, stated.1
                        )
                    );
                    relations.reverse();
                }
            }
        }
        // The shortest way over other parts is named.
        let over = vec![
            rel(after, "a", "b"),
            rel(after, "b", "c"),
            rel(after, "c", "d"),
            rel(after, "b", "d"),
            rel(parallel, "d", "a"),
        ];
        let refused = graph(over).schedule(&BTreeSet::new()).unwrap_err();
        assert!(refused.ends_with("the dependency a -> b -> d"), "{refused}");
        // Two parts that wait for the same one do not wait for each other.
        let beside = vec![
            rel(after, "a", "b"),
            rel(after, "a", "c"),
            rel(parallel, "b", "c"),
        ];
        let schedule = graph(beside).schedule(&BTreeSet::new()).unwrap();
        assert_eq!(schedule.waves, [vec!["a", "d"], vec!["b", "c"]]);
    }

    #[test]
    fn k2_all_4095_subsets_and_286_pair_triple_lifecycles_run_cleanly() {
        let profiles = load_base_profiles().unwrap();
        assert_eq!(profiles.len(), 12);

        let subset_report = evaluate_subset_matrix(&profiles);
        assert_eq!(subset_report.total_subsets, 4095);
        assert_eq!(subset_report.compiled_ok, 4095);
        assert_eq!(subset_report.distinct_digests, 4095);
        assert_eq!(subset_report.subsets_with_bindings, 4095);
        assert_eq!(subset_report.rejected_with_conflict, 0);

        let single_digests: BTreeSet<String> = profiles
            .iter()
            .map(|p| compile_subset(&[p]).unwrap().digest)
            .collect();
        assert_eq!(single_digests.len(), 12);

        let rental = BusinessModelProfile::from_json(BASE_PROFILE_JSONS[8]).unwrap();
        let mut rental_deliver = rental.clone();
        rental_deliver
            .parameters
            .insert("fulfilmentMode".into(), serde_json::json!("deliver"));
        let c_loan = compile_subset(&[&rental]).unwrap();
        let c_deliver = compile_subset(&[&rental_deliver]).unwrap();
        assert_ne!(c_loan.digest, c_deliver.digest);
        assert_ne!(c_loan.parameter_bindings, c_deliver.parameter_bindings);

        let life = evaluate_pair_and_triple_lifecycles(&profiles);
        assert_eq!(life.total_pairs, 66);
        assert_eq!(life.total_triples, 220);
        assert_eq!(life.invariant_violations, 0);
        assert_eq!(life.lifecycles_passed, 286);
        assert_eq!(life.reversals_verified, 286);
        // Every instance as root: 66 pairs with two and 220 triples with three instances.
        assert_eq!(life.reversal_roots_verified, 66 * 2 + 220 * 3);
        assert_eq!(life.rejected_incompatible, 0);

        // Order invariance: independent compositions yield the exact same digest regardless of argument order.
        let messdienst = BusinessModelProfile::from_json(BASE_PROFILE_JSONS[2]).unwrap();
        assert_eq!(
            compile_subset(&[&rental, &messdienst]).unwrap().digest,
            compile_subset(&[&messdienst, &rental]).unwrap().digest
        );

        // 12/12 distinct single-profile task lists AND channel-specific tasks across all 4 channels.
        let sf_lists: BTreeSet<Vec<String>> = profiles
            .iter()
            .map(|p| {
                crate::resolved_plan::tests::resolve(p)
                    .surface(crate::tasks::SurfaceChannel::Storefront)
                    .tasks
                    .into_iter()
                    .map(|t| t.id)
                    .collect()
            })
            .collect();
        assert_eq!(sf_lists.len(), 12);

        let plan = crate::resolved_plan::tests::resolve(&rental);
        let per_channel: BTreeSet<Vec<String>> = crate::tasks::SurfaceChannel::ALL
            .into_iter()
            .map(|ch| plan.surface(ch).tasks.into_iter().map(|t| t.id).collect())
            .collect();
        assert_eq!(per_channel.len(), 4);
    }

    #[test]
    fn k2_genuine_business_parameter_conflict_still_rejects() {
        let mut a = BusinessModelProfile::from_json(BASE_PROFILE_JSONS[8]).unwrap();
        let mut b = BusinessModelProfile::from_json(BASE_PROFILE_JSONS[1]).unwrap();
        a.parameters
            .insert("derivedFrom".into(), serde_json::json!(["D01"]));
        b.parameters
            .insert("derivedFrom".into(), serde_json::json!(["D99"]));
        // Divergent provenance alone must compile cleanly.
        assert!(compile_subset(&[&a, &b]).is_ok());
        // Divergent runtime business parameters must still fail explicitly.
        b.parameters
            .insert("allocationMode".into(), serde_json::json!("capacity_slot"));
        let err = compile_subset(&[&a, &b]).unwrap_err();
        assert!(
            err.starts_with("parameter_conflict:allocationMode"),
            "{err}"
        );
    }

    #[test]
    fn k3_three_model_generations_coexist_consistently_with_pinned_agreements() {
        let make_gen = |ver: &str, caps: &[&str]| ModelDefinition {
            id: "equipment-offer".into(),
            version: ver.into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: caps
                .iter()
                .enumerate()
                .map(|(i, c)| ModelEntry::Capability {
                    entry_id: format!("c{i}"),
                    capability: (*c).into(),
                    version: "^1.0.0".into(),
                    unit: None,
                })
                .collect(),
            exports: vec!["c0".into()],
        };
        let mut reg = ModelRegistry::default();
        reg.register(make_gen("1.0.0", &["orders.sale"])).unwrap();
        reg.register(make_gen(
            "2.0.0",
            &["orders.sale", "allocation.time_window"],
        ))
        .unwrap();
        reg.register(make_gen(
            "3.0.0",
            &["orders.sale", "allocation.time_window", "metering.usage"],
        ))
        .unwrap();
        let g1 = reg.compile("equipment-offer", "=1.0.0").unwrap();
        let g2 = reg.compile("equipment-offer", "=2.0.0").unwrap();
        let g3 = reg.compile("equipment-offer", "=3.0.0").unwrap();
        assert_ne!(g1.digest, g2.digest);
        assert_ne!(g2.digest, g3.digest);

        let mut ledger = AgreementLedger::default();
        ledger
            .bind(AgreementBinding {
                agreement_id: "agr-gen1".into(),
                model_id: g1.root_id.clone(),
                model_version: g1.root_version.clone(),
                compiled_digest: g1.digest.clone(),
                providers: BTreeMap::from([("equipment-offer".into(), "1.0.0".into())]),
                open_obligations: 1,
            })
            .unwrap();
        ledger
            .bind(AgreementBinding {
                agreement_id: "agr-gen2".into(),
                model_id: g2.root_id.clone(),
                model_version: g2.root_version.clone(),
                compiled_digest: g2.digest.clone(),
                providers: BTreeMap::from([("equipment-offer".into(), "2.0.0".into())]),
                open_obligations: 1,
            })
            .unwrap();
        ledger
            .bind(AgreementBinding {
                agreement_id: "agr-gen3".into(),
                model_id: g3.root_id.clone(),
                model_version: g3.root_version.clone(),
                compiled_digest: g3.digest.clone(),
                providers: BTreeMap::from([("equipment-offer".into(), "3.0.0".into())]),
                open_obligations: 1,
            })
            .unwrap();
        let dry_run = simulate_live_evolution(
            &g3,
            &ledger,
            &[("equipment-offer", "1.0.0"), ("equipment-offer", "2.0.0")],
        );
        assert_eq!(dry_run.blocked_providers.len(), 2);
        assert!(dry_run.retirable_providers.is_empty());

        ledger.settle_obligation("agr-gen1").unwrap();
        let after = simulate_live_evolution(
            &g3,
            &ledger,
            &[("equipment-offer", "1.0.0"), ("equipment-offer", "2.0.0")],
        );
        assert_eq!(after.retirable_providers, vec!["equipment-offer@1.0.0"]);
        assert_eq!(after.blocked_providers.len(), 1);
    }

    fn compensates(from: &str, to: &str, policy: CompensationPolicy) -> ModelRelation {
        ModelRelation {
            compensation_policy: Some(policy),
            ..rel(RelationKind::CompensatesWith, from, to)
        }
    }

    fn names(plan: &BTreeSet<String>) -> Vec<&str> {
        plan.iter().map(String::as_str).collect()
    }

    #[test]
    fn k1_a_cascade_wins_over_an_end_and_contradictory_policies_are_rejected() {
        use CompensationPolicy::{Cascade, Keep, Terminate};
        // The purchase reverses both the device and the plan; the plan alone would only end the device.
        let mut relations = vec![
            compensates("purchase", "device", Cascade),
            compensates("purchase", "plan", Cascade),
            compensates("plan", "device", Terminate),
            compensates("plan", "archive", Terminate),
            compensates("device", "archive", Keep),
        ];
        let instances: BTreeSet<String> = ["archive", "device", "plan", "purchase"]
            .map(String::from)
            .into();
        for _ in 0..relations.len() {
            // The declaration order must not decide the outcome.
            relations.rotate_left(1);
            let graph = RelationGraph {
                instances: instances.clone(),
                relations: relations.clone(),
            };
            let plan = graph.reversal_plan("purchase").unwrap();
            assert_eq!(names(&plan.cascade_reverse), ["device", "plan", "purchase"]);
            assert_eq!(names(&plan.terminate), ["archive"]);
            assert!(plan.keep_active.is_empty());
            let plan = graph.reversal_plan("plan").unwrap();
            assert_eq!(names(&plan.cascade_reverse), ["plan"]);
            assert_eq!(names(&plan.terminate), ["archive", "device"]);
            assert_eq!(names(&plan.keep_active), ["purchase"]);
        }
        let conflicting = |second: ModelRelation| {
            RelationGraph {
                instances: instances.clone(),
                relations: vec![compensates("plan", "device", Cascade), second],
            }
            .validate()
        };
        let refused = conflicting(compensates("plan", "device", Terminate)).unwrap_err();
        assert!(
            refused.contains("Cascade conflicts with Terminate"),
            "{refused}"
        );
        // Repeating a statement, or stating the opposite direction, is no contradiction.
        assert!(conflicting(compensates("plan", "device", Cascade)).is_ok());
        assert!(conflicting(compensates("device", "plan", Terminate)).is_ok());
    }

    /// The expected outcome by definition: transitive closure of the cascades, computed without the planner.
    fn expected_outcome(
        size: usize,
        edges: &BTreeMap<(usize, usize), CompensationPolicy>,
        root: usize,
    ) -> [BTreeSet<String>; 3] {
        let mut reaches = vec![vec![false; size]; size];
        for (node, row) in reaches.iter_mut().enumerate() {
            row[node] = true;
        }
        for (&(from, to), policy) in edges {
            reaches[from][to] |= *policy == CompensationPolicy::Cascade;
        }
        for via in 0..size {
            for from in 0..size {
                for to in 0..size {
                    reaches[from][to] |= reaches[from][via] && reaches[via][to];
                }
            }
        }
        let mut groups = [BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
        for node in 0..size {
            let ended = edges.iter().any(|(&(from, to), policy)| {
                to == node && *policy == CompensationPolicy::Terminate && reaches[root][from]
            });
            let group = if reaches[root][node] {
                0
            } else if ended {
                1
            } else {
                2
            };
            groups[group].insert(format!("n{node}"));
        }
        groups
    }

    #[test]
    fn k1_reversal_partitions_every_generated_acyclic_graph_for_every_root() {
        const POLICIES: [Option<CompensationPolicy>; 4] = [
            None,
            Some(CompensationPolicy::Cascade),
            Some(CompensationPolicy::Terminate),
            Some(CompensationPolicy::Keep),
        ];
        let check = |size: usize, edges: &BTreeMap<(usize, usize), CompensationPolicy>| {
            let graph = RelationGraph {
                instances: (0..size).map(|n| format!("n{n}")).collect(),
                relations: edges
                    .iter()
                    .map(|(&(from, to), policy)| {
                        compensates(&format!("n{from}"), &format!("n{to}"), *policy)
                    })
                    .collect(),
            };
            for root in 0..size {
                let plan = graph.reversal_plan(&format!("n{root}")).unwrap();
                assert!(plan.partitions(&graph.instances), "{edges:?} from {root}");
                assert_eq!(
                    [plan.cascade_reverse, plan.terminate, plan.keep_active],
                    expected_outcome(size, edges, root),
                    "{edges:?} from {root}"
                );
            }
        };
        // Exhaustive: every acyclic graph on four instances, each pair with any policy or none.
        let pairs: Vec<(usize, usize)> = (0..4)
            .flat_map(|from| (from + 1..4).map(move |to| (from, to)))
            .collect();
        let mut graphs = 0;
        for code in 0..4usize.pow(u32::try_from(pairs.len()).unwrap()) {
            let edges = pairs
                .iter()
                .enumerate()
                .filter_map(|(i, pair)| {
                    POLICIES[code / 4usize.pow(u32::try_from(i).unwrap()) % 4].map(|p| (*pair, p))
                })
                .collect();
            check(4, &edges);
            graphs += 1;
        }
        assert_eq!(graphs, 4096);
        // Larger graphs from a fixed sequence, with instance names in no topological order.
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut draw = |limit: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % limit as u64).unwrap()
        };
        for _ in 0..500 {
            let size = 5 + draw(6);
            let mut order: Vec<usize> = (0..size).collect();
            for i in (1..size).rev() {
                order.swap(i, draw(i + 1));
            }
            let mut edges = BTreeMap::new();
            for from in 0..size {
                for to in from + 1..size {
                    if let Some(policy) = POLICIES[draw(POLICIES.len())] {
                        edges.insert((order[from], order[to]), policy);
                    }
                }
            }
            check(size, &edges);
        }
    }

    /// Every value that differs from `value` in exactly one leaf or one list entry.
    fn changed_once(value: &Value) -> Vec<Value> {
        match value {
            Value::Null => vec![Value::Bool(true)],
            Value::Bool(b) => vec![Value::Bool(!b)],
            Value::Number(n) => vec![serde_json::json!(n.as_f64().unwrap_or(0.0) + 1.0)],
            Value::String(s) => vec![Value::String(format!("{s} changed"))],
            Value::Array(items) => {
                let mut all = vec![{
                    let mut longer = items.clone();
                    longer.push(Value::String("added".into()));
                    Value::Array(longer)
                }];
                for (i, item) in items.iter().enumerate() {
                    all.extend(changed_once(item).into_iter().map(|changed| {
                        let mut next = items.clone();
                        next[i] = changed;
                        Value::Array(next)
                    }));
                }
                all
            }
            Value::Object(fields) => fields
                .iter()
                .flat_map(|(key, field)| {
                    changed_once(field).into_iter().map(|changed| {
                        let mut next = fields.clone();
                        next.insert(key.clone(), changed);
                        Value::Object(next)
                    })
                })
                .collect(),
        }
    }

    /// The commitment with each of its fields changed once. A new field must be added here to compile.
    fn changed_commitments(
        line: &crate::profile::CommitmentSpec,
    ) -> Vec<crate::profile::CommitmentSpec> {
        let crate::profile::CommitmentSpec {
            line_id,
            commitment,
            charge,
            period,
            timing,
            resource_type,
            resource_key,
            requires_slot,
            tariff,
        } = line.clone();
        let other = |v: String| format!("{v} changed");
        let toggled = |v: Option<String>| Some(v.map_or("set".to_string(), other));
        let with = |edit: &dyn Fn(&mut crate::profile::CommitmentSpec)| {
            let mut next = line.clone();
            edit(&mut next);
            next
        };
        vec![
            with(&|l| l.line_id = other(line_id.clone())),
            with(&|l| l.commitment = other(commitment.clone())),
            with(&|l| l.charge = other(charge.clone())),
            with(&|l| l.period = toggled(period.clone())),
            with(&|l| l.timing = toggled(timing.clone())),
            with(&|l| l.resource_type = other(resource_type.clone())),
            with(&|l| l.resource_key = toggled(resource_key.clone())),
            with(&|l| l.requires_slot = !requires_slot),
            with(&|l| {
                l.tariff = Some(match &tariff {
                    Some(stated) => serde_json::json!({ "changed": stated }),
                    None => serde_json::json!({ "minorPerUnit": 1 }),
                })
            }),
        ]
    }

    #[test]
    fn k2_every_runtime_parameter_and_commitment_field_reaches_the_compiled_model() {
        let mut profiles = load_base_profiles().unwrap();
        profiles.push(BusinessModelProfile::builtin("dtc-retail").unwrap());
        assert_eq!(profiles.len(), 13);
        // A partner without parameters of its own: the same change must also survive a composition.
        let partner = BusinessModelProfile::builtin("subscription").unwrap();
        assert!(partner.runtime_parameters().is_empty());
        for profile in &profiles {
            let instance = format!("m:{}", profile.id);
            let mut variants: Vec<(String, Value, BusinessModelProfile)> = Vec::new();
            for (key, value) in profile.runtime_parameters() {
                for changed in changed_once(value) {
                    let mut next = profile.clone();
                    next.parameters.insert(key.into(), changed.clone());
                    variants.push((key.into(), changed, next));
                }
            }
            assert!(variants.len() >= profile.runtime_parameters().len());
            assert!(!profile.commitments.is_empty(), "{}", profile.id);
            for (i, line) in profile.commitments.iter().enumerate() {
                for changed in changed_commitments(line) {
                    let mut next = profile.clone();
                    next.commitments[i] = changed;
                    let expected = serde_json::to_value(&next.commitments).unwrap();
                    variants.push(("commitments".into(), expected, next));
                }
            }
            for composed in [false, true] {
                if composed && profile.id == partner.id {
                    continue;
                }
                let compile = |p: &BusinessModelProfile| {
                    let subset: &[&BusinessModelProfile] =
                        if composed { &[p, &partner] } else { &[p] };
                    compile_subset(subset).unwrap()
                };
                let mut digests = BTreeSet::from([compile(profile).digest]);
                for (key, expected, variant) in &variants {
                    let compiled = compile(variant);
                    assert_eq!(
                        compiled.parameter_bindings[&instance].get(key),
                        Some(expected),
                        "{instance} {key}"
                    );
                    assert!(
                        digests.insert(compiled.digest),
                        "{instance} {key}={expected} leaves the digest unchanged"
                    );
                }
            }
        }
    }
}
