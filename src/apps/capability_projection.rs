//! Turns capability contracts back into package source: a whole manifest, one new action in a draft, or an update of an existing draft action. The provider's implementation supplies what the contract cannot say, and the same compiler as an installation decides about the result.
use super::capability_binding::{
    self as binding, IMPLEMENTATION_CHANGED, Implementation, WITHOUT_ACTION, contracts_to_manifest,
    refuse,
};
use super::capability_contract_bridge::{ManifestContractReport, package_report};
use crate::auth::SecureRoutes;
use crate::foundation::{App, merchant};
use crate::project::{self, Package};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_app_model::Action;
use veyndo_app_model::manifest::{Manifest, canonical_digest, value_digest};
use veyndo_app_platform::domain::package_contract::{self, Contract as SignedContract};
use veyndo_core::{Error, RequestContext, Result, StatusCode, conflict};
use veyndo_host::capability_contract::CapabilityContract;

/// The draft has no action the contract could update.
pub(crate) const NOT_IN_DRAFT: &str = "capabilityActionNotInDraft";
/// Reports with a full package binding exceed the default request limit.
const REPORT_LIMIT: usize = 4 * 1024 * 1024;

/// Restores the action a contract stands for from the package that provides it in this shop.
pub(crate) fn contract_to_manifest_action(
    contract: &CapabilityContract,
    packages: &[Package],
) -> Result<Action> {
    if contract.implementation.is_none() || project::is_native(&contract.provider_id) {
        return Err(refuse("/contract/implementation", WITHOUT_ACTION));
    }
    let package = packages
        .iter()
        .find(|p| p.manifest.id == contract.provider_id)
        .ok_or_else(|| conflict(IMPLEMENTATION_CHANGED))?;
    let mut report = package_report(package, packages);
    let bound = report
        .binding
        .as_ref()
        .ok_or_else(|| refuse("/binding", binding::WITHOUT_BINDING))?;
    let found = binding::implementation(contract, &bound.implementations)?;
    if !matches!(found, Implementation::Action { .. }) {
        return Err(refuse("/contract/implementation", WITHOUT_ACTION));
    }
    let issued = report
        .contracts
        .iter_mut()
        .find(|c| c.id == contract.id)
        .ok_or_else(|| conflict(IMPLEMENTATION_CHANGED))?;
    *issued = contract.clone();
    let restored = contracts_to_manifest(&report)?;
    let name = contract.transitions.first().map(|t| t.action.as_str());
    restored
        .actions
        .into_iter()
        .find(|a| Some(a.name.as_str()) == name)
        .ok_or_else(|| conflict(IMPLEMENTATION_CHANGED))
}

/// A field on which the draft and the contract disagree and the draft was kept.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FieldConflict {
    pub(crate) field: &'static str,
    pub(crate) draft: Value,
    pub(crate) contract: Value,
}
/// The existing action with what the contract may add, the merchant's own settings that were kept, and technical fields that disagree.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Merged {
    pub(crate) action: Action,
    pub(crate) preserved_fields: Vec<&'static str>,
    pub(crate) conflicts: Vec<FieldConflict>,
}
/// Updates an existing action from a contract. The draft owns every decision already made in it; a contract fills an empty description or a missing output schema of the same implementation and never replaces how the action works.
pub(crate) fn merge_action_preserving_human_edits(existing: &Action, incoming: &Action) -> Merged {
    let Action {
        name: _,
        description,
        handler,
        entity,
        input_schema,
        output_schema,
        public,
        read_only,
        flow_allowed,
        permission,
        required_permissions,
        mcp,
    } = incoming;
    let mut action = existing.clone();
    let same_implementation = handler == &existing.handler && entity == &existing.entity;
    if existing.description.trim().is_empty() {
        action.description = description.clone();
    }
    if existing.output_schema.is_none() && same_implementation {
        action.output_schema = output_schema.clone();
    }
    let preserved_fields = [
        ("description", action.description != *description),
        ("public", existing.public != *public),
        ("readOnly", existing.read_only != *read_only),
        ("flowAllowed", existing.flow_allowed != *flow_allowed),
        ("permission", existing.permission != *permission),
        (
            "requiredPermissions",
            existing.required_permissions != *required_permissions,
        ),
        ("mcp", existing.mcp != *mcp),
    ]
    .into_iter()
    .filter_map(|(field, differs)| differs.then_some(field))
    .collect();
    let conflicts = [
        ("handler", json!(existing.handler), json!(handler)),
        ("entity", json!(existing.entity), json!(entity)),
        (
            "inputSchema",
            existing.input_schema.clone(),
            input_schema.clone(),
        ),
        (
            "outputSchema",
            json!(action.output_schema),
            json!(output_schema),
        ),
    ]
    .into_iter()
    .filter(|(_, draft, contract)| value_digest(draft) != value_digest(contract))
    .map(|(field, draft, contract)| FieldConflict {
        field,
        draft,
        contract,
    })
    .collect();
    Merged {
        action,
        preserved_fields,
        conflicts,
    }
}
/// Puts the action into the draft and lets the installation compiler decide about the whole package.
fn placed(mut manifest: Manifest, action: &Action) -> Result<Manifest> {
    match manifest.actions.iter_mut().find(|a| a.name == action.name) {
        Some(existing) => *existing = action.clone(),
        None => manifest.actions.push(action.clone()),
    }
    super::validate(&manifest)?;
    Ok(manifest)
}

/// A contract and the draft it should be applied to.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Projection {
    contract: CapabilityContract,
    manifest: Manifest,
}
/// The draft with one action added or updated, and the contract it came from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Applied<T> {
    #[serde(flatten)]
    change: T,
    manifest: Manifest,
    capability_id: String,
    version: String,
}
impl<T> Applied<T> {
    fn new(contract: &CapabilityContract, change: T, manifest: Manifest) -> Self {
        Self {
            change,
            manifest,
            capability_id: contract.id.clone(),
            version: contract.version.clone(),
        }
    }
}
#[derive(Serialize)]
pub(crate) struct Added {
    action: Action,
}
/// Adds the action behind a contract to the draft, compiled as a whole.
pub(crate) fn projected(
    contract: &CapabilityContract,
    draft: Manifest,
    packages: &[Package],
) -> Result<Applied<Added>> {
    let action = contract_to_manifest_action(contract, packages)?;
    let manifest = placed(draft, &action)?;
    Ok(Applied::new(contract, Added { action }, manifest))
}
/// Updates the draft's own version of that action, compiled as a whole.
pub(crate) fn merged(
    contract: &CapabilityContract,
    draft: Manifest,
    packages: &[Package],
) -> Result<Applied<Merged>> {
    let incoming = contract_to_manifest_action(contract, packages)?;
    let existing = draft
        .actions
        .iter()
        .find(|action| action.name == incoming.name)
        .ok_or_else(|| refuse("/manifest/actions", NOT_IN_DRAFT))?;
    let merged = merge_action_preserving_human_edits(existing, &incoming);
    let manifest = placed(draft, &merged.action)?;
    Ok(Applied::new(contract, merged, manifest))
}
async fn to_manifest_action(
    State(a): State<App>,
    h: RequestContext,
    Json(request): Json<Projection>,
) -> Result<Json<Applied<Added>>> {
    let t = merchant(&a, &h)?;
    let packages = project::packages(&a, &t).await?;
    projected(&request.contract, request.manifest, &packages).map(Json)
}
async fn merge_action(
    State(a): State<App>,
    h: RequestContext,
    Json(request): Json<Projection>,
) -> Result<Json<Applied<Merged>>> {
    let t = merchant(&a, &h)?;
    let packages = project::packages(&a, &t).await?;
    merged(&request.contract, request.manifest, &packages).map(Json)
}

/// Rebuilds an installable package from a capability report; nothing is stored or installed.
fn restored(report: &ManifestContractReport) -> Result<(Manifest, Option<SignedContract>)> {
    let manifest = contracts_to_manifest(report)?;
    super::validate(&manifest)?;
    let contract = report.binding.as_ref().and_then(|b| b.contract.clone());
    if let Some(contract) = &contract {
        package_contract::validate(
            &manifest,
            contract,
            &crate::runtime_config::get().publishers,
        )?;
    }
    Ok((manifest, contract))
}
async fn to_manifest(
    State(a): State<App>,
    h: RequestContext,
    Json(report): Json<ManifestContractReport>,
) -> Result<Json<Value>> {
    merchant(&a, &h)?;
    let (manifest, contract) = restored(&report)?;
    Ok(Json(json!({
        "digest": canonical_digest(&manifest),
        "unchanged": binding::unchanged(&report, &manifest),
        "manifest": manifest,
        "contract": contract,
    })))
}
/// The contracts of one installed app with the binding that restores its package.
async fn of_app(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<ManifestContractReport>> {
    let t = merchant(&a, &h)?;
    let packages = project::packages(&a, &t).await?;
    let package = packages
        .iter()
        .find(|p| p.manifest.id == id)
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "App not installed".into()))?;
    Ok(Json(package_report(package, &packages)))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/apps/capability-contracts/to-manifest",
            &[("POST", "apps.manage")],
            post(to_manifest).layer(DefaultBodyLimit::max(REPORT_LIMIT)),
        )
        .secure_route(
            "/api/apps/capability-contracts/to-manifest-action",
            &[("POST", "apps.manage")],
            post(to_manifest_action),
        )
        .secure_route(
            "/api/apps/capability-contracts/merge-action",
            &[("POST", "apps.manage")],
            post(merge_action),
        )
        .secure_route(
            "/api/apps/{id}/capability-contracts",
            &[("GET", "apps.read")],
            get(of_app),
        )
}
