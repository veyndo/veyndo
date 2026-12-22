//! Autonomous software development lifecycle: goal-to-spec compilation (AU1), semantic reuse planning over `CapabilityRegistry` (AU2), sandboxed WASM/AppService authoring (AU3), independent 5-role QA (AU4), and tenant-isolated knowledge reuse (AU5).
use crate::Check;
use crate::autonomous::{DeveloperRolePolicy, EphemeralProject};
use crate::capability_contract::{CapabilityContract, CapabilityRegistry, RuntimeKind};
use crate::plan;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// One required capability derived from a free-form business goal (AU1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequiredCapabilityIntent {
    pub name: String,
    pub intent: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub stateful: bool,
    #[serde(default)]
    pub requires_platform_change: bool,
}

/// One executable acceptance test attached to an `ExecutableSpec` (AU1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptanceTestSpec {
    pub id: String,
    pub given: String,
    pub when: String,
    pub then: String,
    pub invariant: String,
}

/// AU1: Structured, verifiable specification compiled from a natural-language business request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutableSpec {
    pub spec_id: String,
    pub goal_summary: String,
    pub actors: Vec<String>,
    pub data_entities: Vec<String>,
    pub decisions: Vec<String>,
    pub required_capabilities: Vec<RequiredCapabilityIntent>,
    pub success_metrics: Vec<String>,
    pub approval_gates: Vec<String>,
    pub acceptance_tests: Vec<AcceptanceTestSpec>,
    #[serde(default)]
    pub digest: String,
}

/// AU1: Validate completeness of a goal-derived specification and pin its deterministic SHA-256 digest.
pub fn compile_goal_spec(mut spec: ExecutableSpec) -> Check<ExecutableSpec> {
    if spec.spec_id.trim().is_empty() || spec.goal_summary.trim().is_empty() {
        return Err("executable spec requires specId and goalSummary".into());
    }
    if spec.actors.is_empty()
        || spec.data_entities.is_empty()
        || spec.required_capabilities.is_empty()
    {
        return Err(
            "executable spec requires actors, dataEntities and requiredCapabilities".into(),
        );
    }
    if spec.success_metrics.is_empty() || spec.acceptance_tests.is_empty() {
        return Err("executable spec requires successMetrics and acceptanceTests".into());
    }
    for test in &spec.acceptance_tests {
        if test.id.trim().is_empty()
            || test.given.trim().is_empty()
            || test.when.trim().is_empty()
            || test.then.trim().is_empty()
            || test.invariant.trim().is_empty()
        {
            return Err(format!("acceptance test '{}' is incomplete", test.id));
        }
    }
    spec.digest = String::new();
    spec.digest = plan::digest(&spec);
    Ok(spec)
}

/// AU2: Ordered reuse ladder enforced before authoring any new capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReuseDecisionKind {
    ReuseExisting,
    ComposeExisting,
    ConfigureExisting,
    AuthorNewExtension,
    ProposePlatformChange,
}

/// One ranked match from `CapabilityRegistry` or the cross-tenant `KnowledgeLibrary`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityMatch {
    pub capability_id: String,
    pub provider_id: String,
    pub source: String,
    pub score_bps: u32,
    pub matched_terms: Vec<String>,
}

/// AU2: Explicit reuse-first decision for one required intent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReuseResolution {
    pub requirement: String,
    pub decision: ReuseDecisionKind,
    pub matched: Vec<CapabilityMatch>,
    pub rationale: String,
}

fn canonical_term(token: &str) -> String {
    match token {
        "photo" | "photos" | "picture" | "pictures" | "image" | "images" | "media" => {
            "media_upload".into()
        }
        "upload" | "uploads" | "attach" => "media_upload".into(),
        "customer" | "buyer" | "client" | "user" | "party" | "identity" | "identify" => {
            "party_identity".into()
        }
        "offer" | "quote" | "quotes" | "estimate" | "pricing" | "price" => "valuation_quote".into(),
        "approve" | "approval" | "consent" | "mandate" | "authorize" | "confirm" => {
            "mandate_approval".into()
        }
        "credit" | "voucher" | "refund" | "ledger" | "balance" | "deduct" | "offset" => {
            "ledger_credit".into()
        }
        "assess" | "assessment" | "evaluate" | "evaluation" | "grade" | "appraise" | "inspect"
        | "condition" => "condition_assessment".into(),
        "reserve" | "reservation" | "book" | "booking" | "slot" | "schedule" => "allocation".into(),
        other => other.to_string(),
    }
}

fn semantic_terms(text: &str, extra: &[String]) -> BTreeSet<String> {
    let mut terms = BTreeSet::new();
    for piece in text.split(|c: char| !c.is_alphanumeric()).chain(
        extra
            .iter()
            .flat_map(|s| s.split(|c: char| !c.is_alphanumeric())),
    ) {
        let lowered = piece.trim().to_ascii_lowercase();
        if lowered.len() < 3
            || matches!(
                lowered.as_str(),
                "and" | "for" | "from" | "into" | "that" | "the" | "this" | "with" | "used"
            )
        {
            continue;
        }
        terms.insert(canonical_term(&lowered));
    }
    terms
}

fn overlap_score(
    req_terms: &BTreeSet<String>,
    cand_terms: &BTreeSet<String>,
) -> (u32, Vec<String>) {
    if req_terms.is_empty() {
        return (0, Vec::new());
    }
    let matched: Vec<String> = req_terms.intersection(cand_terms).cloned().collect();
    let score = ((matched.len() as u64) * 10_000 / (req_terms.len() as u64)) as u32;
    (score, matched)
}

/// AU2: Plan reuse-before-authoring strictly along the 5-step ladder using the single `CapabilityRegistry`.
pub fn plan_capability_reuse(
    spec: &ExecutableSpec,
    registry: &CapabilityRegistry,
    knowledge: &KnowledgeLibrary,
) -> Vec<ReuseResolution> {
    let mut out = Vec::new();
    for req in &spec.required_capabilities {
        if req.requires_platform_change {
            out.push(ReuseResolution {
                requirement: req.name.clone(),
                decision: ReuseDecisionKind::ProposePlatformChange,
                matched: Vec::new(),
                rationale: "requirement declares a core platform contract change".into(),
            });
            continue;
        }
        let req_terms = semantic_terms(&format!("{} {}", req.name, req.intent), &req.keywords);
        let mut matches = collect_matches(&req_terms, registry, knowledge);
        matches.sort_by(|a, b| {
            b.score_bps
                .cmp(&a.score_bps)
                .then_with(|| a.capability_id.cmp(&b.capability_id))
        });
        let (decision, rationale) = choose_reuse_decision(&req_terms, &matches);
        out.push(ReuseResolution {
            requirement: req.name.clone(),
            decision,
            matched: matches.into_iter().take(3).collect(),
            rationale,
        });
    }
    out
}

fn collect_matches(
    req_terms: &BTreeSet<String>,
    registry: &CapabilityRegistry,
    knowledge: &KnowledgeLibrary,
) -> Vec<CapabilityMatch> {
    let mut matches = Vec::new();
    for contract in registry.all_contracts() {
        let corpus = format!("{} {} {}", contract.id, contract.function, contract.ring);
        let cand_terms = semantic_terms(&corpus, &contract.events);
        let (score_bps, matched_terms) = overlap_score(req_terms, &cand_terms);
        if score_bps > 0 {
            matches.push(CapabilityMatch {
                capability_id: contract.id.clone(),
                provider_id: contract.provider_id.clone(),
                source: "registry".into(),
                score_bps,
                matched_terms,
            });
        }
    }
    for entry in knowledge.search_reusable(req_terms) {
        let cand_terms: BTreeSet<String> = entry.intent_terms.iter().cloned().collect();
        let (score_bps, matched_terms) = overlap_score(req_terms, &cand_terms);
        if score_bps > 0 {
            matches.push(CapabilityMatch {
                capability_id: entry.capability_id.clone(),
                provider_id: format!("knowledge:{}", entry.entry_id),
                source: "knowledge_library".into(),
                score_bps,
                matched_terms,
            });
        }
    }
    matches
}

fn choose_reuse_decision(
    req_terms: &BTreeSet<String>,
    matches: &[CapabilityMatch],
) -> (ReuseDecisionKind, String) {
    if let Some(best) = matches.first()
        && best.score_bps >= 6_000
    {
        return (
            ReuseDecisionKind::ReuseExisting,
            format!(
                "reuses '{}' from {} ({} bps semantic match)",
                best.capability_id, best.source, best.score_bps
            ),
        );
    }
    let union_covered: BTreeSet<String> = matches
        .iter()
        .take(3)
        .flat_map(|m| m.matched_terms.iter().cloned())
        .collect();
    if matches.len() >= 2
        && !req_terms.is_empty()
        && ((union_covered.len() as u64) * 10_000 / (req_terms.len() as u64)) >= 7_000
    {
        return (
            ReuseDecisionKind::ComposeExisting,
            "composes multiple verified capabilities covering >= 70% of intent terms".into(),
        );
    }
    if let Some(best) = matches.first()
        && best.score_bps >= 3_500
    {
        return (
            ReuseDecisionKind::ConfigureExisting,
            format!(
                "configures '{}' ({} bps match) instead of authoring new code",
                best.capability_id, best.score_bps
            ),
        );
    }
    (
        ReuseDecisionKind::AuthorNewExtension,
        "no existing capability or generalized knowledge entry meets reuse thresholds".into(),
    )
}

/// AU3: Supported execution substrates for autonomously authored extensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionSubstrate {
    WasmComponent,
    AppService,
}

/// AU3: Input bundle supplied by the coding agent inside an isolated ephemeral sandbox.
#[derive(Clone, Debug)]
pub struct ExtensionAuthoringDraft {
    pub module_id: String,
    pub substrate: ExtensionSubstrate,
    pub contract: CapabilityContract,
    pub business_logic_source: String,
    pub persistence_schema_sql: Option<String>,
    pub documentation_md: String,
    pub upgrade_plan: String,
    pub rollback_plan: String,
}

/// AU3: Complete authored extension artifact validated inside a sandbox project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthoredModuleSpec {
    pub module_id: String,
    pub substrate: ExtensionSubstrate,
    pub contract: CapabilityContract,
    pub manifest_json: String,
    pub data_contract_json: String,
    pub business_logic_source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persistence_schema_sql: Option<String>,
    pub permissions: Vec<String>,
    pub agent_operations: Vec<String>,
    pub sample_app_route: String,
    pub documentation_md: String,
    pub upgrade_plan: String,
    pub rollback_plan: String,
    pub project_id: String,
    pub author_id: String,
    #[serde(skip)]
    execution_receipt: Option<String>,
    #[serde(skip_deserializing)]
    pub installed_in_sandbox: bool,
    #[serde(skip_deserializing)]
    pub sandbox_tests_passed: bool,
    pub artifact_digest: String,
}

/// AU3: Validate and package a missing WASM or stateful AppService extension inside an isolated sandbox.
pub fn author_missing_extension(
    project: &EphemeralProject,
    policy: &DeveloperRolePolicy,
    now_epoch_secs: u64,
    draft: ExtensionAuthoringDraft,
) -> Check<AuthoredModuleSpec> {
    if policy.project_id != project.project_id
        || project.environment != "sandbox"
        || policy.agent_id.trim().is_empty()
    {
        return Err("authoring requires the developer's sandbox project".into());
    }
    if project.is_expired(now_epoch_secs) {
        return Err("cannot author extension inside an expired ephemeral project".into());
    }
    if !project.synthetic_data_isolated {
        return Err("autonomous authoring requires isolated synthetic sandbox data".into());
    }
    draft.contract.validate()?;
    if !policy.can_execute_in_sandbox(&draft.contract.permissions) {
        return Err("developer policy denies one or more extension sandbox permissions".into());
    }
    if draft.module_id.trim().is_empty()
        || draft.business_logic_source.trim().is_empty()
        || draft.documentation_md.trim().is_empty()
        || draft.upgrade_plan.trim().is_empty()
        || draft.rollback_plan.trim().is_empty()
    {
        return Err(
            "extension draft requires id, logic, docs, upgradePlan and rollbackPlan".into(),
        );
    }
    match draft.substrate {
        ExtensionSubstrate::WasmComponent => {
            if draft.contract.runtime != RuntimeKind::WasmComponent {
                return Err("wasm_component substrate requires runtime=wasm_component".into());
            }
            if draft.persistence_schema_sql.is_some() {
                return Err("wasm_component extensions cannot declare direct SQL schemas".into());
            }
        }
        ExtensionSubstrate::AppService => {
            let Some(sql) = draft.persistence_schema_sql.as_deref() else {
                return Err("stateful app_service requires persistenceSchemaSql".into());
            };
            if sql.trim().is_empty() {
                return Err("stateful app_service persistenceSchemaSql cannot be empty".into());
            }
        }
    }
    let manifest_json = serde_json::to_string(&json!({
        "moduleId": draft.module_id,
        "capabilityId": draft.contract.id,
        "version": draft.contract.version,
        "substrate": draft.substrate,
        "permissions": draft.contract.permissions,
    }))
    .map_err(|e| e.to_string())?;
    let data_contract_json = serde_json::to_string(&json!({
        "inputs": draft.contract.inputs,
        "outputs": draft.contract.outputs,
        "events": draft.contract.events,
    }))
    .map_err(|e| e.to_string())?;
    let agent_operations: Vec<String> = draft
        .contract
        .transitions
        .iter()
        .map(|t| t.operation.clone())
        .collect();
    let sample_app_route = format!("/extensions/{}", draft.module_id.replace('.', "/"));
    let mut artifact = AuthoredModuleSpec {
        module_id: draft.module_id,
        substrate: draft.substrate,
        permissions: draft.contract.permissions.clone(),
        contract: draft.contract,
        manifest_json,
        data_contract_json,
        business_logic_source: draft.business_logic_source,
        persistence_schema_sql: draft.persistence_schema_sql,
        agent_operations,
        sample_app_route,
        documentation_md: draft.documentation_md,
        upgrade_plan: draft.upgrade_plan,
        rollback_plan: draft.rollback_plan,
        project_id: project.project_id.clone(),
        author_id: policy.agent_id.clone(),
        execution_receipt: None,
        installed_in_sandbox: false,
        sandbox_tests_passed: false,
        artifact_digest: String::new(),
    };
    artifact.artifact_digest = plan::digest(&artifact);
    Ok(artifact)
}

/// Pricing extensions run through the same bounded WIT port as the kernel.
/// The sandbox observes economic outputs independently of module metadata.
#[cfg(feature = "kernel")]
#[derive(Default)]
struct PricingSandbox {
    installed: Option<(String, String, veyndo_kernel::wasm::WasmValuationPort)>,
}

#[cfg(feature = "kernel")]
impl ExtensionSandbox for PricingSandbox {
    fn install(
        &mut self,
        project: &EphemeralProject,
        module: &AuthoredModuleSpec,
    ) -> Check<String> {
        use veyndo_kernel::wasm::{WasmResourceBudget, WasmValuationPort};
        self.installed = None;
        if module.substrate != ExtensionSubstrate::WasmComponent
            || module.contract.runtime != RuntimeKind::WasmComponent
            || module.persistence_schema_sql.is_some()
        {
            return Err("pricing sandbox requires a Wasm component".into());
        }
        let port = WasmValuationPort::from_wat(
            &module.contract.id,
            &module.contract.version,
            &module.business_logic_source,
            WasmResourceBudget::default(),
        )
        .map_err(|e| e.0)?;
        self.installed = Some((
            project.project_id.clone(),
            module.artifact_digest.clone(),
            port,
        ));
        Ok(module.artifact_digest.clone())
    }
    fn execute(
        &mut self,
        project_id: &str,
        digest: &str,
        input: &serde_json::Value,
    ) -> Check<serde_json::Value> {
        use veyndo_kernel::traits::ValuationPort;
        let (_, _, port) = self
            .installed
            .as_ref()
            .filter(|(p, d, _)| p == project_id && d == digest)
            .ok_or("pricing component has not been installed")?;
        let observed = port
            .evaluate(serde_json::from_value(input.clone()).map_err(|e| e.to_string())?)
            .map_err(|e| e.0)?;
        Ok(
            json!({"currency":observed.currency,"totalMinor":observed.total_minor,"taxMinor":observed.tax_minor}),
        )
    }
}

#[cfg(any(test, feature = "kernel"))]
/// Host-owned execution adapter. Implementations install the exact package in
/// the isolated project and return observations, never a caller-provided pass bit.
trait ExtensionSandbox {
    fn install(&mut self, project: &EphemeralProject, module: &AuthoredModuleSpec)
    -> Check<String>;
    fn execute(
        &mut self,
        project_id: &str,
        digest: &str,
        input: &serde_json::Value,
    ) -> Check<serde_json::Value>;
}

impl AuthoredModuleSpec {
    fn content_digest(&self) -> String {
        let mut canonical = self.clone();
        canonical.artifact_digest.clear();
        canonical.installed_in_sandbox = false;
        canonical.sandbox_tests_passed = false;
        plan::digest(&canonical)
    }

    /// Compile, instantiate and test the draft without granting it any live commerce authority.
    #[cfg(feature = "kernel")]
    pub fn test_wasm_pricing(
        &mut self,
        project: &EphemeralProject,
        policy: &DeveloperRolePolicy,
        now: u64,
    ) -> Check<()> {
        self.run_in_sandbox(project, policy, now, &mut PricingSandbox::default())
    }

    #[cfg(any(test, feature = "kernel"))]
    /// The receipt is deliberately local. Deserialized packages need a new run.
    fn run_in_sandbox(
        &mut self,
        project: &EphemeralProject,
        policy: &DeveloperRolePolicy,
        now: u64,
        runner: &mut impl ExtensionSandbox,
    ) -> Check<()> {
        self.execution_receipt = None;
        self.installed_in_sandbox = false;
        self.sandbox_tests_passed = false;
        if project.project_id != self.project_id
            || policy.agent_id != self.author_id
            || policy.project_id != self.project_id
            || project.environment != "sandbox"
            || project.is_expired(now)
            || !project.synthetic_data_isolated
            || !policy.can_execute_in_sandbox(&self.contract.permissions)
            || self.artifact_digest != self.content_digest()
        {
            return Err("unavailable sandbox, stale package or denied permission".into());
        }
        self.contract.validate()?;
        let examples = &self.contract.tests.examples;
        if examples.is_empty() || examples.len() > project.max_operations_per_hour as usize {
            return Err("missing examples or insufficient sandbox budget".into());
        }
        if runner.install(project, self)? != self.artifact_digest {
            return Err("installed artifact differs from draft".into());
        }
        self.installed_in_sandbox = true;
        for example in examples {
            if runner.execute(&self.project_id, &self.artifact_digest, &example.input)?
                != example.expected_output
            {
                return Err(format!("sandbox example failed: {}", example.name));
            }
        }
        self.sandbox_tests_passed = true;
        self.execution_receipt = Some(self.artifact_digest.clone());
        Ok(())
    }
}

/// AU4: Required independent verification roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationRole {
    Architect,
    Developer,
    Tester,
    UxReviewer,
    OperationsReviewer,
}

const ALL_VERIFICATION_ROLES: [VerificationRole; 5] = [
    VerificationRole::Architect,
    VerificationRole::Developer,
    VerificationRole::Tester,
    VerificationRole::UxReviewer,
    VerificationRole::OperationsReviewer,
];

/// AU4: Digest-bound sign-off emitted by one functionally separated verification role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoleSignOff {
    pub role: VerificationRole,
    pub reviewer_id: String,
    pub context_id: String,
    pub artifact_digest: String,
    pub passed: bool,
    #[serde(default)]
    pub findings: Vec<String>,
}

/// AU4: Aggregated independent verification report enforcing no developer self-approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiRoleVerificationReport {
    pub artifact_digest: String,
    pub all_roles_passed: bool,
    pub independent_reviewer_count: usize,
    pub signoffs: Vec<RoleSignOff>,
}

/// AU4: Fail-closed 5-role QA gate rejecting missing roles, stale digests, or self-review by the author.
pub fn verify_multi_role(
    module: &AuthoredModuleSpec,
    signoffs: Vec<RoleSignOff>,
) -> Check<MultiRoleVerificationReport> {
    if module.execution_receipt.as_ref() != Some(&module.artifact_digest)
        || module.content_digest() != module.artifact_digest
        || !module.installed_in_sandbox
        || !module.sandbox_tests_passed
    {
        return Err("run this exact package in the sandbox before review".into());
    }
    let mut by_role: BTreeMap<VerificationRole, &RoleSignOff> = BTreeMap::new();
    for s in &signoffs {
        if s.reviewer_id.trim().is_empty() || s.context_id.trim().is_empty() {
            return Err(format!(
                "role {:?} requires reviewerId and contextId",
                s.role
            ));
        }
        if s.artifact_digest != module.artifact_digest {
            return Err(format!(
                "stale digest on role {:?}: expected {}",
                s.role, module.artifact_digest
            ));
        }
        if by_role.insert(s.role, s).is_some() {
            return Err(format!("duplicate sign-off for role {:?}", s.role));
        }
    }
    for role in ALL_VERIFICATION_ROLES {
        if !by_role.contains_key(&role) {
            return Err(format!("missing required verification role {:?}", role));
        }
    }
    if by_role[&VerificationRole::Developer].reviewer_id != module.author_id {
        return Err("developer must match artifact author".into());
    }
    let mut contexts = BTreeSet::new();
    let mut reviewers = BTreeSet::new();
    for s in &signoffs {
        if !contexts.insert(s.context_id.trim()) || !reviewers.insert(s.reviewer_id.trim()) {
            return Err("reviewers and contexts must be independent across all roles".into());
        }
    }
    let all_roles_passed = signoffs.iter().all(|s| s.passed && s.findings.is_empty());
    let report = MultiRoleVerificationReport {
        artifact_digest: module.artifact_digest.clone(),
        all_roles_passed,
        independent_reviewer_count: contexts.len(),
        signoffs,
    };
    if !all_roles_passed {
        return Err("multi-role verification failed: at least one role reported findings".into());
    }
    Ok(report)
}

/// AU5: Input describing how a verified capability generalizes across tenants and domains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KnowledgeAbstractionInput {
    pub entry_id: String,
    pub domain_abstraction: String,
    pub generalizable_components: Vec<String>,
    pub assumptions: Vec<String>,
    pub lessons_learned: Vec<String>,
    pub compatible_models: Vec<String>,
}

/// AU5: Tenant-isolated, secret-free reusable capability record learned from a verified extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeEntry {
    pub entry_id: String,
    pub origin_tenant_hash: String,
    pub capability_id: String,
    pub capability_summary: String,
    pub intent_terms: BTreeSet<String>,
    pub domain_abstraction: String,
    pub generalizable_components: Vec<String>,
    pub assumptions: Vec<String>,
    pub lessons_learned: Vec<String>,
    pub regression_tests: Vec<String>,
    pub compatible_models: Vec<String>,
    pub tenant_data_stripped: bool,
    pub confidential_logic_redacted: bool,
    pub source_artifact_digest: String,
}

const SECRET_MARKERS: [&str; 5] = ["api_key", "password", "bearer ", "sk_live_", "-----begin"];

/// AU5: Legacy in-memory dev/test-harness abstraction store (non-authoritative).
/// Production retrieval across the 4 V5 domains lives in `components/intelligence/src/service/retrieval.rs` (`KnowledgeDomain`, PG+Qdrant).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeLibrary {
    entries: BTreeMap<String, KnowledgeEntry>,
}

impl KnowledgeLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publish a generalized, secret-free entry only after full 5-role QA passes.
    pub fn publish_generalized(
        &mut self,
        tenant_id: &str,
        module: &AuthoredModuleSpec,
        qa: &MultiRoleVerificationReport,
        input: KnowledgeAbstractionInput,
    ) -> Check<KnowledgeEntry> {
        if tenant_id.trim().is_empty() {
            return Err("tenant_id required for origin hashing".into());
        }
        if verify_multi_role(module, qa.signoffs.clone())? != *qa {
            return Err(
                "knowledge publication requires passing QA bound to artifact digest".into(),
            );
        }
        let serialized = serde_json::to_string(&input)
            .map_err(|e| e.to_string())?
            .to_ascii_lowercase();
        let tenant_needle = tenant_id.trim().to_ascii_lowercase();
        if serialized.contains(&tenant_needle) {
            return Err("knowledge entry leaks raw tenant identifier".into());
        }
        for marker in SECRET_MARKERS {
            if serialized.contains(marker) {
                return Err(format!("knowledge entry contains secret marker '{marker}'"));
            }
        }
        let intent_terms = semantic_terms(
            &format!(
                "{} {} {}",
                module.contract.id, module.contract.function, input.domain_abstraction
            ),
            &input.generalizable_components,
        );
        let origin_tenant_hash = plan::digest(&("veyndo-tenant-salt-v4", tenant_id));
        let entry = KnowledgeEntry {
            entry_id: input.entry_id.clone(),
            origin_tenant_hash,
            capability_id: module.contract.id.clone(),
            capability_summary: module.contract.function.clone(),
            intent_terms,
            domain_abstraction: input.domain_abstraction,
            generalizable_components: input.generalizable_components,
            assumptions: input.assumptions,
            lessons_learned: input.lessons_learned,
            regression_tests: module.contract.tests.invariants.clone(),
            compatible_models: input.compatible_models,
            tenant_data_stripped: true,
            confidential_logic_redacted: true,
            source_artifact_digest: module.artifact_digest.clone(),
        };
        self.entries.insert(input.entry_id, entry.clone());
        Ok(entry)
    }

    /// Search reusable generalized capabilities across tenants without exposing tenant payloads.
    pub fn search_reusable(&self, query_terms: &BTreeSet<String>) -> Vec<&KnowledgeEntry> {
        self.entries
            .values()
            .filter(|e| e.intent_terms.intersection(query_terms).next().is_some())
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability_contract::{
        CapabilityTestSuite, CompensationContract, ContractExample, CostModel, StateTransition,
        UiRequirements,
    };
    use crate::tasks::SurfaceChannel;

    fn test_contract(id: &str, func: &str, runtime: RuntimeKind) -> CapabilityContract {
        let locales = BTreeMap::from([
            ("en".into(), BTreeMap::from([("title".into(), func.into())])),
            ("de".into(), BTreeMap::from([("title".into(), func.into())])),
            ("es".into(), BTreeMap::from([("title".into(), func.into())])),
        ]);
        CapabilityContract {
            id: id.into(),
            version: "1.0.0".into(),
            provider_id: "sandbox-provider".into(),
            runtime,
            ring: "ring2-transactional".into(),
            function: func.into(),
            eis_verb: None,
            inputs: json!({"type": "object", "properties": {"assetId": {"type": "string"}}}),
            outputs: json!({"type": "object", "properties": {"grade": {"type": "string"}}}),
            preconditions: vec!["authenticated".into()],
            states: vec!["draft".into(), "assessed".into()],
            initial_state: "draft".into(),
            transitions: vec![StateTransition {
                action: "assess".into(),
                operation: format!("{id}.assess"),
                label_key: "title".into(),
                from_states: vec!["draft".into()],
                to_state: "assessed".into(),
                requires_approval: false,
            }],
            permissions: vec!["tradein.write".into()],
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: vec![SurfaceChannel::Storefront, SurfaceChannel::Admin],
                pattern: "assessment".into(),
                required_controls: vec!["media_upload".into()],
                locales,
            },
            events: vec![format!("{id}.completed")],
            compensation: CompensationContract {
                supported: true,
                action: Some("revert".into()),
                from_states: vec!["assessed".into()],
                to_state: Some("draft".into()),
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: "medium".into(),
                estimated_latency_ms: 40,
                external_fee_mode: "none".into(),
            },
            tests: CapabilityTestSuite {
                invariants: vec!["credit never exceeds appraisal cap".into()],
                examples: vec![ContractExample {
                    name: "grade-good".into(),
                    input: json!({"assetId": "m-1"}),
                    expected_output: json!({"grade": "B"}),
                }],
            },
            implementation: None,
        }
    }

    fn machine_tradein_spec() -> ExecutableSpec {
        compile_goal_spec(ExecutableSpec {
            spec_id: "tradein-machines".into(),
            goal_summary: "Accept used machines, upload photos, assess condition, apply credit"
                .into(),
            actors: vec!["customer".into(), "appraiser".into()],
            data_entities: vec![
                "used_asset".into(),
                "appraisal".into(),
                "credit_note".into(),
            ],
            decisions: vec!["approve appraisal amount".into()],
            required_capabilities: vec![
                RequiredCapabilityIntent {
                    name: "identify_customer".into(),
                    intent: "Identify customer party".into(),
                    keywords: vec!["customer".into()],
                    stateful: false,
                    requires_platform_change: false,
                },
                RequiredCapabilityIntent {
                    name: "upload_photos".into(),
                    intent: "Upload asset photos".into(),
                    keywords: vec!["image".into(), "upload".into()],
                    stateful: true,
                    requires_platform_change: false,
                },
                RequiredCapabilityIntent {
                    name: "assess_condition".into(),
                    intent: "Appraise condition of used equipment".into(),
                    keywords: vec!["assess".into(), "condition".into(), "appraisal".into()],
                    stateful: true,
                    requires_platform_change: false,
                },
            ],
            success_metrics: vec!["trade-in conversion rate".into()],
            approval_gates: vec!["merchant approves final credit".into()],
            acceptance_tests: vec![AcceptanceTestSpec {
                id: "at-1".into(),
                given: "customer uploads 3 valid machine photos".into(),
                when: "appraiser grades condition B".into(),
                then: "credit applies to next order".into(),
                invariant: "credit <= appraisal ceiling".into(),
            }],
            digest: String::new(),
        })
        .unwrap()
    }

    fn passing_signoffs(digest: &str) -> Vec<RoleSignOff> {
        vec![
            ("architect", "ctx-arch", VerificationRole::Architect),
            ("dev-agent", "ctx-dev", VerificationRole::Developer),
            ("tester", "ctx-qa", VerificationRole::Tester),
            ("ux-reviewer", "ctx-ux", VerificationRole::UxReviewer),
            (
                "ops-reviewer",
                "ctx-ops",
                VerificationRole::OperationsReviewer,
            ),
        ]
        .into_iter()
        .map(|(rev, ctx, role)| RoleSignOff {
            role,
            reviewer_id: rev.into(),
            context_id: ctx.into(),
            artifact_digest: digest.into(),
            passed: true,
            findings: vec![],
        })
        .collect()
    }

    fn exercise_sandbox(
        authored: &mut AuthoredModuleSpec,
        project: &EphemeralProject,
        policy: &DeveloperRolePolicy,
    ) {
        struct Fixture(bool);
        impl ExtensionSandbox for Fixture {
            fn install(
                &mut self,
                _: &EphemeralProject,
                module: &AuthoredModuleSpec,
            ) -> Check<String> {
                Ok(module.artifact_digest.clone())
            }
            fn execute(
                &mut self,
                _: &str,
                _: &str,
                input: &serde_json::Value,
            ) -> Check<serde_json::Value> {
                assert_eq!(input, &json!({"assetId":"m-1"}));
                Ok(json!({"grade":if self.0 {"B"} else {"C"}}))
            }
        }
        assert!(!authored.installed_in_sandbox && !authored.sandbox_tests_passed);
        let approvals = passing_signoffs(&authored.artifact_digest);
        assert!(verify_multi_role(authored, approvals.clone()).is_err());
        assert!(
            authored
                .run_in_sandbox(project, policy, 1001, &mut Fixture(false))
                .is_err()
        );
        assert!(verify_multi_role(authored, approvals.clone()).is_err());
        authored
            .run_in_sandbox(project, policy, 1002, &mut Fixture(true))
            .unwrap();
        let mut stale = authored.clone();
        stale.business_logic_source.push(' ');
        assert!(verify_multi_role(&stale, approvals.clone()).is_err());
        let replay: AuthoredModuleSpec = serde_json::from_value(json!(authored)).unwrap();
        assert!(verify_multi_role(&replay, approvals.clone()).is_err());
        let mut repeated = approvals.clone();
        repeated[2].reviewer_id = repeated[0].reviewer_id.clone();
        assert!(verify_multi_role(authored, repeated).is_err());
    }
    #[test]
    fn au1_to_au5_tradein_authors_verifies_and_reuses_across_tenants() {
        let mut reg = CapabilityRegistry::new();
        reg.register(test_contract(
            "identity.party",
            "Identify customer party",
            RuntimeKind::NativeRust,
        ))
        .unwrap();
        reg.register(test_contract(
            "media.upload",
            "Upload asset photos and images",
            RuntimeKind::NativeRust,
        ))
        .unwrap();

        let spec = machine_tradein_spec();
        let mut knowledge = KnowledgeLibrary::new();
        let plan_before = plan_capability_reuse(&spec, &reg, &knowledge);
        assert_eq!(plan_before[0].decision, ReuseDecisionKind::ReuseExisting);
        assert_eq!(plan_before[1].decision, ReuseDecisionKind::ReuseExisting);
        assert_eq!(
            plan_before[2].decision,
            ReuseDecisionKind::AuthorNewExtension
        );

        let project = EphemeralProject {
            project_id: "ephem-tradein".into(),
            environment: "sandbox".into(),
            expires_at_epoch_secs: 5_000,
            synthetic_data_isolated: true,
            max_operations_per_hour: 200,
            preview_roles: vec!["customer".into(), "merchant".into()],
            missing_production_prerequisites: vec![],
        };
        let policy = DeveloperRolePolicy {
            agent_id: "dev-agent".into(),
            project_id: "ephem-tradein".into(),
            allowed_sandbox_permissions: BTreeSet::from(["tradein.write".into()]),
            requires_operator_approval_for_publish: true,
        };
        let mut authored = author_missing_extension(
            &project,
            &policy,
            1_000,
            ExtensionAuthoringDraft {
                module_id: "ext.condition_appraisal".into(),
                substrate: ExtensionSubstrate::AppService,
                contract: test_contract(
                    "appraisal.condition",
                    "Assess condition appraisal for used assets",
                    RuntimeKind::ExternalAdapter,
                ),
                business_logic_source: "pub fn score(grade: &str) -> u8 { 80 }".into(),
                persistence_schema_sql: Some(
                    "CREATE TABLE appraisals (id text primary key);".into(),
                ),
                documentation_md: "# Condition appraisal".into(),
                upgrade_plan: "expand-only migration".into(),
                rollback_plan: "disable route and retain table".into(),
            },
        )
        .unwrap();
        exercise_sandbox(&mut authored, &project, &policy);

        // AU4: self-approval rejected, independent 5-role sign-off accepted.
        let mut self_approved = passing_signoffs(&authored.artifact_digest);
        self_approved[2].reviewer_id = "dev-agent".into();
        assert!(verify_multi_role(&authored, self_approved).is_err());
        let qa = verify_multi_role(&authored, passing_signoffs(&authored.artifact_digest)).unwrap();
        assert_eq!(qa.independent_reviewer_count, 5);

        // AU5: raw tenant leakage refused; clean abstraction reused by second tenant (bicycle shop).
        assert!(
            knowledge
                .publish_generalized(
                    "nordic-machines",
                    &authored,
                    &qa,
                    KnowledgeAbstractionInput {
                        entry_id: "k-leak".into(),
                        domain_abstraction: "Built for nordic-machines".into(),
                        generalizable_components: vec!["grading".into()],
                        assumptions: vec![],
                        lessons_learned: vec![],
                        compatible_models: vec![],
                    },
                )
                .is_err()
        );
        let entry = knowledge
            .publish_generalized(
                "nordic-machines",
                &authored,
                &qa,
                KnowledgeAbstractionInput {
                    entry_id: "k-appraisal".into(),
                    domain_abstraction: "Generic used-asset condition appraisal and valuation"
                        .into(),
                    generalizable_components: vec!["condition".into(), "appraisal".into()],
                    assumptions: vec!["evidence images attached".into()],
                    lessons_learned: vec!["cap credit by ceiling".into()],
                    compatible_models: vec!["physical-goods".into(), "rental".into()],
                },
            )
            .unwrap();
        assert!(entry.tenant_data_stripped && entry.confidential_logic_redacted);
        assert!(!entry.origin_tenant_hash.contains("nordic-machines"));

        let bike_spec = compile_goal_spec(ExecutableSpec {
            spec_id: "bike-tradein".into(),
            goal_summary: "Accept used bicycles for trade-in".into(),
            actors: vec!["cyclist".into(), "mechanic".into()],
            data_entities: vec!["used_bike".into()],
            decisions: vec!["approve credit".into()],
            required_capabilities: vec![RequiredCapabilityIntent {
                name: "bike_appraisal".into(),
                intent: "Assess condition appraisal of used bike".into(),
                keywords: vec!["condition".into(), "appraisal".into()],
                stateful: true,
                requires_platform_change: false,
            }],
            success_metrics: vec!["bike trade-in uplift".into()],
            approval_gates: vec!["shop owner approval".into()],
            acceptance_tests: vec![AcceptanceTestSpec {
                id: "bike-1".into(),
                given: "used bike inspected".into(),
                when: "grade assigned".into(),
                then: "credit issued".into(),
                invariant: "credit >= 0".into(),
            }],
            digest: String::new(),
        })
        .unwrap();
        let bike_plan = plan_capability_reuse(&bike_spec, &reg, &knowledge);
        assert_eq!(bike_plan[0].decision, ReuseDecisionKind::ReuseExisting);
        assert_eq!(bike_plan[0].matched[0].source, "knowledge_library");
    }

    #[test]
    fn au3_rejects_expired_sandbox_and_wasm_direct_sql() {
        let expired = EphemeralProject {
            project_id: "old".into(),
            environment: "sandbox".into(),
            expires_at_epoch_secs: 10,
            synthetic_data_isolated: true,
            max_operations_per_hour: 10,
            preview_roles: vec![],
            missing_production_prerequisites: vec![],
        };
        let policy = DeveloperRolePolicy {
            agent_id: "dev".into(),
            project_id: "old".into(),
            allowed_sandbox_permissions: BTreeSet::from(["tradein.write".into()]),
            requires_operator_approval_for_publish: true,
        };
        let draft = ExtensionAuthoringDraft {
            module_id: "ext.calc".into(),
            substrate: ExtensionSubstrate::WasmComponent,
            contract: test_contract("calc.fee", "Calculate fee", RuntimeKind::WasmComponent),
            business_logic_source: "pub fn fee() -> u64 { 1 }".into(),
            persistence_schema_sql: Some("CREATE TABLE bad (id text);".into()),
            documentation_md: "# fee".into(),
            upgrade_plan: "swap wasm".into(),
            rollback_plan: "pin prior hash".into(),
        };
        assert!(author_missing_extension(&expired, &policy, 20, draft.clone()).is_err());
        let active = EphemeralProject {
            expires_at_epoch_secs: 100,
            ..expired
        };
        assert!(author_missing_extension(&active, &policy, 20, draft.clone()).is_err());
        #[cfg(feature = "kernel")]
        {
            let mut wasm = draft;
            wasm.persistence_schema_sql = None;
            wasm.business_logic_source = veyndo_kernel::wasm::LINEAR_EVALUATOR_WAT.into();
            let case = &mut wasm.contract.tests.examples[0];
            case.input = json!({"selectionKey":"device","unitMinor":1000,"quantity":2,"taxBps":1900,"currency":"EUR"});
            case.expected_output = json!({"currency":"EUR","totalMinor":2380,"taxMinor":380});
            let mut module = author_missing_extension(&active, &policy, 20, wasm.clone()).unwrap();
            module.test_wasm_pricing(&active, &policy, 21).unwrap();
            assert!(module.installed_in_sandbox && module.sandbox_tests_passed);
            wasm.contract.tests.examples[0].expected_output =
                json!({"currency":"EUR","totalMinor":1,"taxMinor":0});
            let mut wrong = author_missing_extension(&active, &policy, 20, wasm).unwrap();
            assert!(wrong.test_wasm_pricing(&active, &policy, 21).is_err());
            assert!(!wrong.sandbox_tests_passed);
        }
    }
}
