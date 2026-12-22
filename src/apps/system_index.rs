//! The system index of one shop: every module with its owned operations, the app and native capabilities behind them, services by binding state, and overlaps a reviewer should look at. It lists facts and never grants a call.
use super::action_index::{Duplicate, duplicates};
use super::capability_contract_bridge::{ManifestContractReport, package_report};
use crate::auth::SecureRoutes;
use crate::capabilities::operation;
use crate::foundation::{App, merchant};
use crate::project::{self, Listed, Package};
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::value_digest;
use veyndo_app_platform::domain::{action_admission, approval, package_contract};
use veyndo_core::process_config;
use veyndo_core::{RequestContext, Result};
use veyndo_host::capability_contract::CapabilityContract;
use veyndo_host::tasks::SurfaceChannel;
use veyndo_host::{Binding, OperationRef};

/// The version of the index document; a change of its shape raises it.
const INDEX_VERSION: u8 = 1;
/// Modules per page of the agent tool unless the caller asks for fewer or more.
const PAGE: usize = 8;
const MAX_PAGE: usize = 50;
/// The connector service is addressed through its own delivery entry in the operator's service map.
const CONNECTOR_SERVICE: &str = "webhooks";

/// App and native capabilities of a shop side by side, with overlaps and gaps.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CapabilityInventoryReport {
    /// Installed packages first, then the native modules of this build; `substrate` tells them apart.
    pub(crate) apps: Vec<ManifestContractReport>,
    pub(crate) duplicates: Vec<Duplicate>,
    pub(crate) substrate_counts: BTreeMap<String, usize>,
    pub(crate) total_contracts: usize,
    pub(crate) total_gaps: usize,
}
pub(crate) fn inventory(shop: &str, packages: &[Package]) -> CapabilityInventoryReport {
    let mut apps: Vec<_> = packages
        .iter()
        .map(|package| {
            let mut report = package_report(package, packages);
            // The binding holds the whole package; it is read per app, not for the overview.
            report.binding = None;
            report
        })
        .collect();
    apps.extend(project::compiled_catalog().iter().map(|(name, module)| {
        project::native_report(name, module, project::module_for_shop(shop, name))
    }));
    let mut substrate_counts = BTreeMap::new();
    for report in &apps {
        *substrate_counts
            .entry(report.substrate.clone())
            .or_insert(0) += 1;
    }
    CapabilityInventoryReport {
        duplicates: duplicates(packages),
        substrate_counts,
        total_contracts: apps.iter().map(|r| r.contracts.len()).sum(),
        total_gaps: apps.iter().map(|r| r.unmapped_gaps.len()).sum(),
        apps,
    }
}

/// Who runs a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ModuleKind {
    /// Compiled into the commerce binary and dispatched through its operation registry.
    Native,
    /// A stateless calculation linked into the process; no server operation dispatches it.
    Local,
    /// An installed package.
    App,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexedOperation {
    name: String,
    #[serde(flatten)]
    contract: OperationRef,
    /// The installation includes the operation; the caller's own rights are listed separately.
    available: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexedModule {
    name: String,
    id: String,
    version: String,
    kind: ModuleKind,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    unresolved: Option<String>,
    contract_hash: String,
    source_hash: String,
    bindings: BTreeMap<String, Binding>,
    ports: Vec<String>,
    routes: Vec<String>,
    tables: Vec<String>,
    events: Vec<String>,
    surfaces: Vec<String>,
    studio: Vec<String>,
    operations: Vec<IndexedOperation>,
}
fn indexed(listed: Listed) -> IndexedModule {
    let Listed {
        name,
        module,
        active,
        unresolved,
    } = listed;
    let kind = if module.package.is_some() {
        ModuleKind::App
    } else if project::is_native(&name) {
        ModuleKind::Native
    } else {
        ModuleKind::Local
    };
    IndexedModule {
        kind,
        active,
        unresolved,
        operations: module
            .operations
            .into_iter()
            .map(|(name, contract)| IndexedOperation {
                name,
                contract,
                available: active,
            })
            .collect(),
        name,
        id: module.id,
        version: module.version,
        contract_hash: module.contract_hash,
        source_hash: module.source_hash,
        bindings: module.bindings,
        ports: module.ports,
        routes: module.routes,
        tables: module.tables,
        events: module.events,
        surfaces: module.surfaces,
        studio: module.studio,
    }
}

/// How far the operator bound an external service. Reachability is never claimed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ServiceState {
    /// An address is configured and this package version may use it.
    Configured,
    /// An address is configured, but the installed package digest is not approved for it.
    Unapproved,
    /// The operator configured no address.
    Missing,
}
/// One service dependency; addresses and credentials stay in the operator configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Service {
    id: String,
    module: String,
    state: ServiceState,
    /// The operator pinned exactly this package digest, rather than trusting the bundled version.
    digest_pinned: bool,
    health: &'static str,
}
impl Service {
    /// Whether the actions of this app reach a service the operator bound and approved.
    pub(crate) fn serves(&self, app: &str) -> bool {
        self.id == app && self.state == ServiceState::Configured
    }
}
/// Binding states of the connector and of every package that runs as a service.
pub(crate) fn services(packages: &[Package], apps: &Value, payments: &Value) -> Vec<Service> {
    let entry = |id: &str, module: String, state: ServiceState, digest_pinned: bool| Service {
        id: id.into(),
        module,
        state,
        digest_pinned,
        health: "notProbed",
    };
    let connector = project::compiled_catalog().get("connectors").map(|module| {
        let state = if apps[CONNECTOR_SERVICE].is_object() {
            ServiceState::Configured
        } else {
            ServiceState::Missing
        };
        entry(&module.id, "connectors".into(), state, false)
    });
    connector
        .into_iter()
        .chain(
            packages
                .iter()
                .filter(|p| p.manifest.runtime == "service")
                .map(|p| {
                    let m = &p.manifest;
                    let service = &apps[&m.id];
                    // A payment provider is called through its own version-bound service map.
                    let payment =
                        m.payment_provider.is_some() && payments[&m.id][&m.version].is_object();
                    let pinned = approval::pinned(&p.digest, service);
                    let state = if service.is_object() && !approval::approved(m, service) {
                        ServiceState::Unapproved
                    } else if service.is_object() || payment {
                        ServiceState::Configured
                    } else {
                        ServiceState::Missing
                    };
                    entry(&m.id, format!("app.{}", m.id), state, pinned)
                }),
        )
        .collect()
}

/// The complete index of a shop. The digest covers everything here and nothing about the caller.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SystemIndex {
    version: u8,
    digest: String,
    modules: Vec<IndexedModule>,
    services: Vec<Service>,
    duplicates: Vec<Duplicate>,
}
pub(crate) fn build(shop: &str, packages: &[Package], services: Vec<Service>) -> SystemIndex {
    let mut index = SystemIndex {
        version: INDEX_VERSION,
        digest: String::new(),
        modules: project::tenant_catalog(shop, packages)
            .into_iter()
            .map(indexed)
            .collect(),
        services,
        duplicates: duplicates(packages),
    };
    index.digest = value_digest(&json!(index));
    index
}

/// Which part of the index to return. Filters narrow the modules; the digest always names the whole index.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Selection {
    kind: Option<ModuleKind>,
    /// A module name such as `checkout` or `app.engraving`.
    module: Option<String>,
    /// Only the module that owns this operation.
    operation: Option<String>,
    offset: usize,
    limit: Option<usize>,
}
/// Whether this caller could run an operation of the index right now.
fn admitted(h: &RequestContext, packages: &[Package], name: &str) -> bool {
    if let Some(native) = operation(name) {
        return native.admitted_now(h);
    }
    // Agent credentials cannot call app tools, as in project resolution.
    h.principal.agent_key.is_none()
        && packages
            .iter()
            .filter(|p| p.active)
            .flat_map(|p| p.manifest.actions.iter().map(move |action| (p, action)))
            .any(|(p, action)| {
                package_contract::tool_name(&p.manifest, action) == name
                    && action_admission::authorized(h, action)
            })
}
/// The part of an index a caller asked for.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page {
    version: u8,
    /// Names the whole index, whatever part of it follows.
    digest: String,
    total_modules: usize,
    modules: Vec<IndexedModule>,
    services: Vec<Service>,
    duplicates: Vec<Duplicate>,
    /// The operations of these modules the caller may run right now.
    admitted: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}
/// Applies a selection to an index.
fn page(
    index: SystemIndex,
    selection: Selection,
    default_limit: usize,
    admitted: impl Fn(&str) -> bool,
) -> Page {
    let chosen: Vec<_> = index
        .modules
        .into_iter()
        .filter(|m| selection.kind.is_none_or(|kind| kind == m.kind))
        .filter(|m| selection.module.as_ref().is_none_or(|name| *name == m.name))
        .filter(|m| {
            selection
                .operation
                .as_ref()
                .is_none_or(|name| m.operations.iter().any(|o| o.name == *name))
        })
        .collect();
    let total = chosen.len();
    let limit = selection
        .limit
        .unwrap_or(default_limit)
        .clamp(1, default_limit.max(MAX_PAGE));
    let modules: Vec<_> = chosen
        .into_iter()
        .skip(selection.offset)
        .take(limit)
        .collect();
    let next = selection.offset.saturating_add(modules.len());
    Page {
        version: index.version,
        digest: index.digest,
        total_modules: total,
        admitted: modules
            .iter()
            .flat_map(|m| &m.operations)
            .filter(|o| o.available && admitted(&o.name))
            .map(|o| o.name.clone())
            .collect(),
        modules,
        services: index.services,
        duplicates: index.duplicates,
        next_offset: (next < total).then_some(next),
    }
}
/// One page of the shop's index for HTTP and agents; both describe the same document by the same digest.
pub(crate) async fn read(
    a: &App,
    h: &RequestContext,
    selection: Selection,
    default_limit: usize,
) -> Result<Page> {
    let shop = merchant(a, h)?;
    let packages = project::packages(a, &shop).await?;
    let config = process_config::get();
    let bound = services(&packages, &config.services, &config.payment_services);
    let index = build(&shop, &packages, bound);
    Ok(page(index, selection, default_limit, |name| {
        admitted(h, &packages, name)
    }))
}
/// The page size of the agent tool.
pub(crate) async fn read_page(a: &App, h: &RequestContext, selection: Selection) -> Result<Page> {
    read(a, h, selection, PAGE).await
}

/// Match identifiers and descriptions locally. Only structured contract facts
/// enter the prompt, never free-form instructions from an installed manifest.
fn planner_matches(
    contracts: &[(&CapabilityContract, &str)],
    native: &[(&str, &str)],
    query: &str,
) -> Vec<Value> {
    fn terms(text: &str) -> BTreeSet<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 2)
            .map(str::to_lowercase)
            .collect()
    }
    let wanted = terms(query);
    let mut ranked = Vec::new();
    let mut add = |id: &str, description: &str, facts: Value| {
        let tokens = terms(&format!("{id} {description}"));
        let score =
            wanted.intersection(&tokens).count() + 3 * wanted.intersection(&terms(id)).count();
        if score > 0 {
            ranked.push((std::cmp::Reverse(score), id.to_owned(), facts));
        }
    };
    for (c, app) in contracts {
        add(
            &c.id,
            &c.function,
            json!({"capability":c.id,"provider":app,"version":c.version,"requires":c.dependencies,"permissions":c.permissions,"operations":c.transitions.iter().map(|t|&t.operation).collect::<BTreeSet<_>>()}),
        );
    }
    for (name, description) in native {
        add(
            name,
            description,
            json!({"operation":name,"provider":"native"}),
        );
    }
    ranked.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let mut remaining = 1650usize;
    ranked
        .into_iter()
        .map(|(_, _, facts)| facts)
        .filter(|facts| {
            if let Some(left) = remaining.checked_sub(facts.to_string().len() + 1) {
                remaining = left;
                true
            } else {
                false
            }
        })
        .take(8)
        .collect()
}
/// The app contracts a planner may use for this caller: offered to agents, and every operation behind them admitted by the same rule as a direct call.
fn plannable(
    reports: &[ManifestContractReport],
    admitted: impl Fn(&str) -> bool,
) -> Vec<(&CapabilityContract, &str)> {
    reports
        .iter()
        .flat_map(|r| r.contracts.iter().map(|c| (c, r.app_id.as_str())))
        .filter(|(c, _)| c.ui_requirements.channels.contains(&SurfaceChannel::Agent))
        .filter(|(c, _)| c.transitions.iter().all(|t| admitted(&t.operation)))
        .collect()
}
/// The planner's view of the shop: what matches the request and this caller may run.
fn summary(packages: &[Package], h: &RequestContext, query: &str) -> Value {
    let reports: Vec<_> = packages
        .iter()
        .filter(|p| p.active)
        .map(|p| package_report(p, packages))
        .collect();
    let contracts = plannable(&reports, |name| admitted(h, packages, name));
    let native: Vec<_> = crate::capabilities::OPERATIONS
        .iter()
        .filter(|op| op.admitted_now(h))
        .map(|op| (op.name, op.summary()))
        .collect();
    json!({
        "nativeOperationsCount": native.len(),
        "totalContracts": reports.iter().map(|r| r.contracts.len()).sum::<usize>(),
        "totalGaps": reports.iter().map(|r| r.unmapped_gaps.len()).sum::<usize>(),
        "matches": planner_matches(&contracts, &native, query),
    })
}
/// Tenant-scoped, permission-filtered architecture facts for this planning turn.
pub(crate) async fn summary_for_planner(
    a: &App,
    shop: &str,
    h: &RequestContext,
    query: &str,
) -> Result<Value> {
    Ok(summary(&project::packages(a, shop).await?, h, query))
}

async fn capability_inventory_http(
    State(a): State<App>,
    h: RequestContext,
) -> Result<Json<CapabilityInventoryReport>> {
    let shop = merchant(&a, &h)?;
    let packages = project::packages(&a, &shop).await?;
    Ok(Json(inventory(&shop, &packages)))
}
async fn system_index_http(
    State(a): State<App>,
    h: RequestContext,
    Query(selection): Query<Selection>,
) -> Result<Json<Page>> {
    // A browser reads the index once; only agents need it in pages.
    Ok(Json(read(&a, &h, selection, usize::MAX).await?))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/apps/capability-inventory",
            &[("GET", "apps.read")],
            get(capability_inventory_http),
        )
        .secure_route(
            "/api/apps/system-index",
            &[("GET", "apps.read")],
            get(system_index_http),
        )
}

#[cfg(test)]
#[path = "system_index_tests.rs"]
mod tests;
