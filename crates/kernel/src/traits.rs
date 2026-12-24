//! Core trait contracts, canonical lock resolution, and verb dispatch types for Ring-0 and Ring-1 ports.
use crate::binding::{ModelDefinition, ModelLock};
use crate::effects::{EffectOutcome, OutboxEffect};
use crate::obligation_dag::ObligationDag;
use crate::principal::ApprovalRequest;
use crate::valuation::{TaxBasis, ValuationInput, ValuationOutput, bundled_rules};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Error returned while validating module capabilities or port registration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractError(pub String);

impl std::fmt::Display for ContractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ContractError {}

/// Error returned by deterministic side-effect-free valuation/policy evaluators.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyError(pub String);

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PolicyError {}

/// Error returned when resolving a ProjectSpec against available module releases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveError(pub String);

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ResolveError {}

/// Error returned by the algebraic model compiler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileError(pub String);

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CompileError {}

/// Error returned by transactional kernel verb execution.
impl From<ContractError> for KernelError {
    fn from(err: ContractError) -> Self {
        Self::validation(err.0)
    }
}

impl From<PolicyError> for KernelError {
    fn from(err: PolicyError) -> Self {
        Self::validation(err.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KernelError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    /// What another person has to approve before the same action can succeed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<Box<ApprovalRequest>>,
}

impl KernelError {
    /// The code of an action that waits for another person's approval.
    pub const APPROVAL_REQUIRED: &'static str = "approval_required";

    fn new(code: &str, message: String, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message,
            retryable,
            approval: None,
        }
    }

    /// The caller has no account that could own what it asks for.
    pub fn unauthenticated(msg: impl Into<String>) -> Self {
        Self::new("unauthenticated", msg.into(), false)
    }

    /// The one answer for an unknown ID and for an ID that belongs to someone else.
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new("not_found", msg.into(), false)
    }

    /// The refusal of an action above an approval threshold; it names what has to be approved.
    pub fn approval_required(msg: impl Into<String>, request: ApprovalRequest) -> Self {
        Self {
            approval: Some(Box::new(request)),
            ..Self::new(Self::APPROVAL_REQUIRED, msg.into(), false)
        }
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new("conflict", msg.into(), false)
    }

    pub fn validation(msg: impl Into<String>) -> Self {
        Self::new("validation_error", msg.into(), false)
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::new("unauthorized", msg.into(), false)
    }

    pub fn reconciliation_required(msg: impl Into<String>) -> Self {
        Self::new("reconciliation_required", msg.into(), true)
    }

    /// Somebody else is still at the same records, or no connection became free. Nothing was changed; the same call can be
    /// sent again.
    pub fn busy(msg: impl Into<String>) -> Self {
        Self::new("busy", msg.into(), true)
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new("internal_error", msg.into(), false)
    }
}

impl std::fmt::Display for KernelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for KernelError {}

/// Runtime implementation backing a Ring-1 port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PortRuntimeKind {
    NativeRust,
    WasmComponent,
}

/// Unique versioned and digest-pinned identifier of a ValuationPort or EffectAdapterPort.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionedPortId {
    pub port_id: String,
    pub version: String,
    pub runtime_kind: PortRuntimeKind,
    pub digest: String,
}

impl VersionedPortId {
    pub fn new(
        port_id: impl Into<String>,
        version: impl Into<String>,
        runtime_kind: PortRuntimeKind,
        digest: impl Into<String>,
    ) -> Result<Self, ContractError> {
        let port_id = port_id.into();
        let version = version.into();
        let digest = digest.into();
        if port_id.trim().is_empty() {
            return Err(ContractError("port_id must not be empty".into()));
        }
        Version::parse(&version)
            .map_err(|e| ContractError(format!("invalid SemVer '{version}': {e}")))?;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ContractError(format!(
                "port '{port_id}' digest must be 64 hex chars"
            )));
        }
        Ok(Self {
            port_id,
            version,
            runtime_kind,
            digest: digest.to_ascii_lowercase(),
        })
    }
}

/// Signed release metadata for a native Rust or Wasm Ring-1 module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleRelease {
    pub id: String,
    pub version: String,
    pub artifact_digest: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub ports: Vec<VersionedPortId>,
}

/// Name, version and digest of a price rule.
type RuleKey = (String, String, String);

fn rule_key(rule: &VersionedPortId) -> RuleKey {
    (
        rule.port_id.clone(),
        rule.version.clone(),
        rule.digest.clone(),
    )
}

/// A price rule that ships with the host. Every shop can use it; `offered` ones also price offers that pin no rule.
struct NativeRule {
    port: Arc<dyn ValuationPort>,
    offered: bool,
}

/// Registry of the Ring-1 ports of a process: native price rules for every shop, and the rules of each shop for that shop alone.
///
/// A rule is found by shop, name, version and digest. A missing digest is an error of the caller's request, never a
/// reason to take another rule of the same name.
pub struct KernelRegistry {
    pub releases: BTreeMap<(String, String), ModuleRelease>,
    native: BTreeMap<RuleKey, NativeRule>,
    shops: BTreeMap<String, BTreeMap<RuleKey, Arc<dyn ValuationPort>>>,
    #[cfg(feature = "async-runtime")]
    adapters: BTreeMap<String, std::sync::Arc<dyn EffectAdapterPort>>,
}

impl Default for KernelRegistry {
    fn default() -> Self {
        Self {
            releases: BTreeMap::new(),
            native: bundled_rules()
                .into_iter()
                .map(|port| {
                    let key = rule_key(port.port_id());
                    (
                        key,
                        NativeRule {
                            port,
                            offered: false,
                        },
                    )
                })
                .collect(),
            shops: BTreeMap::new(),
            #[cfg(feature = "async-runtime")]
            adapters: BTreeMap::new(),
        }
    }
}

impl KernelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_release(&mut self, release: ModuleRelease) -> Result<(), ContractError> {
        Version::parse(&release.version).map_err(|e| {
            ContractError(format!("invalid module version '{}': {e}", release.version))
        })?;
        if release.artifact_digest.len() != 64
            || !release
                .artifact_digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err(ContractError(format!(
                "module '{}' artifactDigest must be 64 hex characters",
                release.id
            )));
        }
        let key = (release.id.clone(), release.version.clone());
        if self.releases.contains_key(&key) {
            return Err(ContractError(format!(
                "duplicate release {}:{}",
                release.id, release.version
            )));
        }
        self.releases.insert(key, release);
        Ok(())
    }

    /// Offer a native price rule to every shop. Code of a shop never enters here.
    pub fn register_valuation(
        &mut self,
        port: std::sync::Arc<dyn ValuationPort>,
    ) -> Result<(), ContractError> {
        let rule = port.port_id().clone();
        if rule.runtime_kind != PortRuntimeKind::NativeRust {
            return Err(ContractError(format!(
                "price rule '{}' is no native rule; register it for its shop",
                rule.port_id
            )));
        }
        let changed = self.native.keys().any(|(name, version, digest)| {
            *name == rule.port_id && *version == rule.version && *digest != rule.digest
        });
        if changed {
            return Err(ContractError(format!(
                "duplicate valuation port '{}@{}'",
                rule.port_id, rule.version
            )));
        }
        self.native.insert(
            rule_key(&rule),
            NativeRule {
                port,
                offered: true,
            },
        );
        Ok(())
    }

    /// Whether a native rule has this name, so that no shop can take it.
    pub fn is_native_rule(&self, name: &str) -> bool {
        self.native.keys().any(|(native, _, _)| native == name)
    }

    /// Load a price rule of one shop. The same code again changes nothing; other code under the same name and version is refused.
    pub fn register_shop_valuation(
        &mut self,
        tenant: &str,
        port: std::sync::Arc<dyn ValuationPort>,
    ) -> Result<(), ContractError> {
        let rule = port.port_id().clone();
        if tenant.trim().is_empty() {
            return Err(ContractError("a price rule needs its shop".into()));
        }
        if self.is_native_rule(&rule.port_id) {
            return Err(ContractError(format!(
                "price rule name '{}' belongs to a rule of the host",
                rule.port_id
            )));
        }
        let own = self.shops.entry(tenant.to_string()).or_default();
        let changed = own.keys().any(|(name, version, digest)| {
            *name == rule.port_id && *version == rule.version && *digest != rule.digest
        });
        if changed {
            return Err(ContractError(format!(
                "price rule '{}@{}' already registered with different digest",
                rule.port_id, rule.version
            )));
        }
        own.entry(rule_key(&rule)).or_insert(port);
        Ok(())
    }

    /// The rule with exactly this name, version and digest: a native one or the shop's own.
    pub fn valuation(
        &self,
        tenant: &str,
        rule: &VersionedPortId,
    ) -> Option<std::sync::Arc<dyn ValuationPort>> {
        let key = rule_key(rule);
        self.native
            .get(&key)
            .map(|native| Arc::clone(&native.port))
            .or_else(|| self.shops.get(tenant)?.get(&key).cloned())
    }

    /// The rules a shop can choose from: the offered native ones and its own.
    pub fn valuations_for(&self, tenant: &str) -> Vec<VersionedPortId> {
        let native = self
            .native
            .values()
            .filter(|native| native.offered)
            .map(|native| native.port.port_id().clone());
        let own = self
            .shops
            .get(tenant)
            .into_iter()
            .flat_map(BTreeMap::values)
            .map(|port| port.port_id().clone());
        native.chain(own).collect()
    }

    #[cfg(feature = "async-runtime")]
    pub fn register_effect_adapter(
        &mut self,
        adapter: std::sync::Arc<dyn EffectAdapterPort>,
    ) -> Result<(), ContractError> {
        let id = adapter.adapter_id().port_id.clone();
        if self.adapters.contains_key(&id) {
            return Err(ContractError(format!("duplicate effect adapter '{id}'")));
        }
        self.adapters.insert(id, adapter);
        Ok(())
    }

    #[cfg(feature = "async-runtime")]
    pub fn effect_adapter(
        &self,
        adapter_id: &str,
    ) -> Option<std::sync::Arc<dyn EffectAdapterPort>> {
        self.adapters.get(adapter_id).cloned()
    }
}

/// Uniform contract for native Rust modules and isolated Wasm/WIT modules.
pub trait EconomicModule: Send + Sync {
    fn release_manifest(&self) -> ModuleRelease;
    fn register_ports(&self, registry: &mut KernelRegistry) -> Result<(), ContractError>;
}

/// Side-effect-free valuation & policy port (Ring 1, Rust native or Wasm/WIT).
pub trait ValuationPort: Send + Sync {
    fn port_id(&self) -> &VersionedPortId;
    fn evaluate(&self, input: ValuationInput) -> Result<ValuationOutput, PolicyError>;
    /// Whether this rule takes the prices of `input` with or without tax; most add the tax on top.
    fn tax_basis(&self, _input: &ValuationInput) -> TaxBasis {
        TaxBasis::Net
    }
}

/// Asynchronous external effect port strictly outside open DB transactions (Ring 1).
#[cfg(feature = "async-runtime")]
#[async_trait::async_trait]
pub trait EffectAdapterPort: Send + Sync {
    fn adapter_id(&self) -> &VersionedPortId;
    async fn dispatch(&self, effect: &OutboxEffect) -> EffectOutcome;
    async fn reconcile(&self, effect: &OutboxEffect) -> EffectOutcome;
}

/// Synchronous external effect port variant when async-runtime feature is off.
#[cfg(not(feature = "async-runtime"))]
pub trait EffectAdapterPort: Send + Sync {
    fn adapter_id(&self) -> &VersionedPortId;
    fn dispatch_sync(&self, effect: &OutboxEffect) -> EffectOutcome;
    fn reconcile_sync(&self, effect: &OutboxEffect) -> EffectOutcome;
}

/// Declarative project dependency request resolved against released modules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSpec {
    pub project_id: String,
    #[serde(default)]
    pub module_requirements: BTreeMap<String, String>,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
}

/// Deterministic content-addressed lock of selected module releases and active ports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLock {
    pub project_id: String,
    pub modules: BTreeMap<String, ModuleRelease>,
    pub capabilities: Vec<String>,
    pub lock_digest: String,
}

/// Canonical lowercase SHA-256 hex digest over any serializable struct.
pub fn canonical_sha256<T: Serialize>(value: &T) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Deterministically resolve a ProjectSpec against available immutable module releases.
pub fn resolve_project(
    spec: ProjectSpec,
    releases: &[ModuleRelease],
) -> Result<ProjectLock, ResolveError> {
    if spec.project_id.trim().is_empty() {
        return Err(ResolveError("project_id must not be empty".into()));
    }

    let mut by_id: BTreeMap<&str, Vec<&ModuleRelease>> = BTreeMap::new();
    for rel in releases {
        by_id.entry(rel.id.as_str()).or_default().push(rel);
    }

    let mut selected: BTreeMap<String, ModuleRelease> = BTreeMap::new();
    let mut pending: Vec<(String, String)> = spec
        .module_requirements
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut reqs_by_module: BTreeMap<String, Vec<VersionReq>> = BTreeMap::new();

    while let Some((mod_id, raw_req)) = pending.pop() {
        let req = VersionReq::parse(&raw_req).map_err(|e| {
            ResolveError(format!(
                "invalid version requirement '{raw_req}' for '{mod_id}': {e}"
            ))
        })?;
        reqs_by_module.entry(mod_id.clone()).or_default().push(req);

        let candidates = by_id
            .get(mod_id.as_str())
            .ok_or_else(|| ResolveError(format!("unknown module '{mod_id}'")))?;

        let mut matching: Vec<(Version, &ModuleRelease)> = Vec::new();
        for c in candidates {
            let ver = Version::parse(&c.version).map_err(|e| {
                ResolveError(format!("invalid release version '{}': {e}", c.version))
            })?;
            if reqs_by_module[&mod_id].iter().all(|r| r.matches(&ver)) {
                matching.push((ver, *c));
            }
        }
        matching.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.artifact_digest.cmp(&b.1.artifact_digest))
        });
        let (_, chosen) = matching.first().ok_or_else(|| {
            ResolveError(format!("no release matches all constraints for '{mod_id}'"))
        })?;

        let replaced = selected.get(&mod_id).map(|old| &old.version) != Some(&chosen.version);
        if replaced {
            for (dep_id, dep_req) in &chosen.dependencies {
                pending.push((dep_id.clone(), dep_req.clone()));
            }
            selected.insert(mod_id, (*chosen).clone());
        }
    }

    let mut cap_set = BTreeSet::new();
    for rel in selected.values() {
        for cap in &rel.capabilities {
            cap_set.insert(cap.clone());
        }
    }
    for req_cap in &spec.required_capabilities {
        if !cap_set.contains(req_cap) {
            return Err(ResolveError(format!(
                "required capability '{req_cap}' is not provided by any resolved module"
            )));
        }
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct LockPayload<'a> {
        project_id: &'a str,
        modules: &'a BTreeMap<String, ModuleRelease>,
        capabilities: &'a [String],
    }

    let capabilities: Vec<String> = cap_set.into_iter().collect();
    let lock_digest = canonical_sha256(&LockPayload {
        project_id: &spec.project_id,
        modules: &selected,
        capabilities: &capabilities,
    })
    .map_err(ResolveError)?;

    Ok(ProjectLock {
        project_id: spec.project_id,
        modules: selected,
        capabilities,
        lock_digest,
    })
}

/// Compile a declarative ModelDefinition against a verified ProjectLock into an immutable ModelLock.
pub fn compile_model(def: ModelDefinition, lock: &ProjectLock) -> Result<ModelLock, CompileError> {
    if def.model_id.trim().is_empty() || def.version.trim().is_empty() {
        return Err(CompileError("model_id and version are required".into()));
    }
    Version::parse(&def.version)
        .map_err(|e| CompileError(format!("invalid model version '{}': {e}", def.version)))?;
    for req_cap in &def.required_capabilities {
        if !lock.capabilities.contains(req_cap) {
            return Err(CompileError(format!(
                "model '{}' requires unavailable capability '{req_cap}'",
                def.model_id
            )));
        }
    }
    for node in &def.obligations {
        node.validate().map_err(|e| CompileError(e.message))?;
    }
    let dag = ObligationDag::new(def.obligations.clone(), def.edges.clone());
    dag.validate_acyclic()
        .map_err(|e| CompileError(format!("obligation DAG cycle detected: {e}")))?;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ModelDigestPayload<'a> {
        project_lock_digest: &'a str,
        def: &'a ModelDefinition,
    }
    let digest = canonical_sha256(&ModelDigestPayload {
        project_lock_digest: &lock.lock_digest,
        def: &def,
    })
    .map_err(CompileError)?;

    Ok(ModelLock {
        id: format!("{}@{}", def.model_id, def.version),
        model_id: def.model_id.clone(),
        version: def.version.clone(),
        project_lock_digest: lock.lock_digest.clone(),
        digest,
        definition: def,
    })
}

/// Authenticated execution scope for any Ring-0 kernel verb.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestScope {
    pub tenant: String,
    pub principal_id: String,
    pub role: String,
    /// The one agreement a storefront host has proven to be the caller's although its principal is no party, for
    /// example by the token of the cart it was ordered with. Only the host sets it; it is never read from a request.
    #[serde(skip)]
    pub agreement: Option<String>,
}

/// Deterministic 64-hex idempotency token required on mutating kernel verbs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IdempotencyKey(pub String);

/// All 14 universal EIS v1 kernel verbs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verb", content = "params", rename_all = "snake_case")]
pub enum KernelVerb {
    InspectProjectLock,
    DiscoverOffers {
        model_id: Option<String>,
    },
    InspectActionSpace {
        agreement_id: Option<String>,
    },
    ReadLedgerStatement {
        account_id: Option<String>,
        agreement_id: Option<String>,
    },
    ReserveAllocation {
        pool_id: String,
        quantity: i64,
        ttl_seconds: u64,
        slot_start_ms: Option<i64>,
        slot_end_ms: Option<i64>,
    },
    RequestQuote {
        offer_id: String,
        offer_version: i32,
        valuation_input: ValuationInput,
    },
    CommitAgreement {
        quote_id: String,
        #[serde(default)]
        approval_digest: Option<String>,
    },
    ProposeAmendment {
        agreement_id: String,
        reason: String,
    },
    AcceptAmendment {
        agreement_id: String,
        amendment_id: String,
        proposal_digest: String,
        #[serde(default)]
        approval_digest: Option<String>,
    },
    SubmitAttestation {
        agreement_id: String,
        obligation_id: String,
        attestation_type: String,
        proof_digest: String,
        evidence: serde_json::Value,
    },
    RecordMeterReading {
        agreement_id: String,
        period_key: String,
        meter_key: String,
        quantity: i64,
        unit: String,
    },
    CloseBillingPeriod {
        agreement_id: String,
        period_key: String,
        #[serde(default)]
        approval_digest: Option<String>,
    },
    ApproveMandateAction {
        mandate_id: String,
        approval_digest: String,
    },
    ReconcileEffect {
        effect_id: String,
    },
}

/// Canonical receipt produced identically across HTTP, SDK, CLI, and MCP channels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationReceipt {
    pub operation: String,
    pub revision: i64,
    pub tenant: String,
    pub actor: String,
    pub idempotency_key: String,
    pub affected_ids: Vec<String>,
    pub events: Vec<String>,
    pub external_status: Option<String>,
    pub next_actions: Vec<String>,
    #[serde(default)]
    pub result: serde_json::Value,
}

/// Deterministic kernel verb execution contract (backed by `store::PgKernelStore` when postgres is active).
pub async fn execute_verb_in_memory(
    scope: RequestScope,
    verb: KernelVerb,
    idempotency: IdempotencyKey,
    lock: &ProjectLock,
) -> Result<OperationReceipt, KernelError> {
    if scope.tenant.trim().is_empty() || scope.principal_id.trim().is_empty() {
        return Err(KernelError::unauthorized(
            "tenant and principal_id required",
        ));
    }
    if idempotency.0.trim().is_empty() {
        return Err(KernelError::validation("idempotency key required"));
    }
    let op_name = match &verb {
        KernelVerb::InspectProjectLock => "inspect_project_lock",
        KernelVerb::DiscoverOffers { .. } => "discover_offers",
        KernelVerb::InspectActionSpace { .. } => "inspect_action_space",
        KernelVerb::ReadLedgerStatement { .. } => "read_ledger_statement",
        KernelVerb::ReserveAllocation { .. } => "reserve_allocation",
        KernelVerb::RequestQuote { .. } => "request_quote",
        KernelVerb::CommitAgreement { .. } => "commit_agreement",
        KernelVerb::ProposeAmendment { .. } => "propose_amendment",
        KernelVerb::AcceptAmendment { .. } => "accept_amendment",
        KernelVerb::SubmitAttestation { .. } => "submit_attestation",
        KernelVerb::RecordMeterReading { .. } => "record_meter_reading",
        KernelVerb::CloseBillingPeriod { .. } => "close_billing_period",
        KernelVerb::ApproveMandateAction { .. } => "approve_mandate_action",
        KernelVerb::ReconcileEffect { .. } => "reconcile_effect",
    };
    Ok(OperationReceipt {
        operation: op_name.into(),
        revision: 1,
        tenant: scope.tenant,
        actor: scope.principal_id,
        idempotency_key: idempotency.0,
        affected_ids: vec![lock.project_id.clone()],
        events: vec![format!("kernel.{op_name}")],
        external_status: None,
        next_actions: Vec::new(),
        result: serde_json::json!({}),
    })
}
