//! The system index of one shop: every native module, installed app and bundled package it could install, with availability, owned operations and origin, services by binding state, and overlaps a reviewer should look at. It answers a need with the entries that meet it in the order native, installed, installable, shared by another shop, lists facts and never grants a call.
use super::action_index::{Duplicate, duplicates};
use super::capability_contract_bridge::{ManifestContractReport, package_report};
use super::need_match::Need;
use crate::auth::{SecureRoutes, allowed};
use crate::capabilities::operation;
use crate::foundation::{App, merchant};
use crate::project::{self, Availability, Listed, Package};
use crate::sharing::search::{self, PREFIX, Shared};
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::{Manifest, value_digest};
use veyndo_app_model::origin::Origin;
use veyndo_app_platform::domain::bundled_purpose::purpose;
use veyndo_app_platform::domain::distribution::PLATFORM_PUBLISHER;
use veyndo_app_platform::domain::{action_admission, approval, package_contract};
use veyndo_core::process_config;
use veyndo_core::{RequestContext, Result};
use veyndo_host::capability_contract::CapabilityContract;
use veyndo_host::tasks::SurfaceChannel;
use veyndo_host::{Binding, OperationRef};

/// The version of the index document; a change of its shape raises it.
const INDEX_VERSION: u8 = 3;
/// Modules per page of the agent tool unless the caller asks for fewer or more.
const PAGE: usize = 8;
const MAX_PAGE: usize = 50;
/// Shared capabilities that answer one need; a catalogue request gets a page of them.
const SHARED: usize = 5;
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
    /// An installed or installable package.
    App,
}
/// Where a package comes from, and whether that is more than its own word.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Provenance {
    #[serde(flatten)]
    origin: Origin,
    /// Its publisher signed the package, or the server ships exactly this content.
    verified: bool,
}
impl Provenance {
    fn of(package: &Package) -> Option<Self> {
        let m = &package.manifest;
        let release = |publisher: &str| Origin {
            publisher: publisher.to_owned(),
            name: m.name.get("en").unwrap_or(&m.id).clone(),
            version: m.version.clone(),
            digest: package.digest.clone(),
        };
        // The signature was checked when the package was installed, and it covers every statement in it.
        let proven = match &m.distribution {
            Some(signed) => Some(signed.publisher.as_str()),
            None => approval::approved(m, &Value::Null).then_some(PLATFORM_PUBLISHER),
        };
        let origin = m.origin.clone();
        match proven {
            Some(publisher) => Some(Self {
                origin: origin.unwrap_or_else(|| release(publisher)),
                verified: true,
            }),
            None => origin.map(|origin| Self {
                origin,
                verified: false,
            }),
        }
    }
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
    availability: Availability,
    /// Its name by language, as the module or package states it.
    title: BTreeMap<String, String>,
    /// What a bundled package is for, by language.
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<&'static BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<Provenance>,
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
    /// The sentences a need is compared with.
    #[serde(skip)]
    statements: Vec<String>,
}
/// What a package says about itself: its names, its purpose and each of its actions.
fn package_statements(m: &Manifest) -> Vec<String> {
    let described = m.presentation.iter().flat_map(|p| p.description.values());
    m.name
        .values()
        .chain(purpose(&m.id).into_iter().flat_map(BTreeMap::values))
        .chain(described)
        .cloned()
        .chain(
            m.actions
                .iter()
                .map(|a| format!("{} {}", a.name, a.description)),
        )
        .collect()
}
/// The index entry of a module; `package` is the app behind it.
fn indexed(listed: Listed, package: Option<&Package>) -> IndexedModule {
    let Listed {
        name,
        module,
        availability,
        unresolved,
    } = listed;
    let title = match (package, module.capability) {
        (Some(p), _) => p.manifest.name.clone().into_iter().collect(),
        (None, Some(capability)) => capability.title,
        (None, None) => BTreeMap::new(),
    };
    let statements = match package {
        Some(p) => package_statements(&p.manifest),
        None => title
            .values()
            .cloned()
            .chain(module.operations.keys().filter_map(|name| {
                operation(name).map(|native| format!("{name} {}", native.summary()))
            }))
            .collect(),
    };
    let kind = if module.package.is_some() {
        ModuleKind::App
    } else if project::is_native(&name) {
        ModuleKind::Native
    } else {
        ModuleKind::Local
    };
    IndexedModule {
        kind,
        availability,
        title,
        purpose: package.and_then(|p| purpose(&p.manifest.id)),
        license: package.and_then(|p| p.manifest.license.clone()),
        origin: package.and_then(Provenance::of),
        statements,
        unresolved,
        operations: module
            .operations
            .into_iter()
            .map(|(name, contract)| IndexedOperation {
                name,
                contract,
                available: availability.ready(),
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
/// The bundled packages a shop has not installed, whatever version of them it may have had before.
pub(super) fn installable(packages: &[Package]) -> Vec<Package> {
    approval::bundled()
        .filter_map(|text| serde_json::from_str::<Manifest>(text).ok())
        .filter(|m| packages.iter().all(|p| p.manifest.id != m.id))
        .map(|manifest| Package {
            digest: approval::canonical_digest(&manifest),
            manifest,
            active: false,
            contract: None,
        })
        .collect()
}
pub(crate) fn build(shop: &str, packages: &[Package], services: Vec<Service>) -> SystemIndex {
    let offered = installable(packages);
    let package = |name: &str| {
        let id = name.strip_prefix("app.")?;
        packages
            .iter()
            .chain(&offered)
            .find(|p| p.manifest.id == id)
    };
    let mut index = SystemIndex {
        version: INDEX_VERSION,
        digest: String::new(),
        modules: project::tenant_catalog(shop, packages, &offered)
            .into_iter()
            .map(|listed| {
                let package = package(&listed.name);
                indexed(listed, package)
            })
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
    availability: Option<Availability>,
    /// What the shop should be able to do, in the merchant's own words. The entries that meet it come in the order
    /// native, installed, installable, shared, each step best first.
    need: Option<String>,
    /// A module name such as `checkout`, `app.engraving` or `shared.<offer>`.
    module: Option<String>,
    /// Only the module that owns this operation.
    operation: Option<String>,
    offset: usize,
    limit: Option<usize>,
}
/// Whether this caller could run an operation of the index right now.
pub(super) fn admitted(h: &RequestContext, packages: &[Package], name: &str) -> bool {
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
    /// What other shops of this installation offer for the need, best answer first: the last step of the search. The
    /// digest does not cover it, because it changes with their decisions.
    shared: Vec<Shared>,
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
    let mut chosen: Vec<_> = index
        .modules
        .into_iter()
        .filter(|m| selection.kind.is_none_or(|kind| kind == m.kind))
        .filter(|m| {
            selection
                .availability
                .is_none_or(|wanted| wanted == m.availability)
        })
        .filter(|m| selection.module.as_ref().is_none_or(|name| *name == m.name))
        .filter(|m| {
            selection
                .operation
                .as_ref()
                .is_none_or(|name| m.operations.iter().any(|o| o.name == *name))
        })
        .collect();
    if let Some(need) = selection.need.as_deref().map(Need::new) {
        let fit = |m: &IndexedModule| need.fit(&m.name, m.statements.iter().map(String::as_str));
        chosen.retain(|m| need.met(fit(m)));
        // What needs less work comes first; within one step the better answer does.
        chosen.sort_by_cached_key(|m| {
            (
                m.availability.step(),
                Reverse(fit(m)),
                m.availability,
                m.name.clone(),
            )
        });
    }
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
        shared: vec![],
        services: index.services,
        duplicates: index.duplicates,
        next_offset: (next < total).then_some(next),
    }
}
/// The shared part of a page: answers to a need, the catalogue when it is asked for, or one named entry.
async fn shared(a: &App, shop: &str, selection: &Selection) -> Result<Vec<Shared>> {
    let limit = selection.limit.unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE);
    let app = selection.kind.is_none_or(|kind| kind == ModuleKind::App);
    if let Some(name) = &selection.module {
        let names = name.starts_with(PREFIX).then(|| name.clone());
        return search::still(a, shop, names.as_slice()).await;
    }
    let wanted = match selection.availability {
        None => selection.need.is_some(),
        Some(wanted) => wanted == Availability::Shared,
    };
    if !wanted || !app || selection.operation.is_some() || selection.offset > 0 {
        return Ok(vec![]);
    }
    let need = selection.need.as_deref();
    let limit = if need.is_some() {
        limit.min(SHARED)
    } else {
        limit
    };
    search::find(a, shop, need, None, limit).await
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
    let shared = shared(a, &shop, &selection).await?;
    let found = page(index, selection, default_limit, |name| {
        admitted(h, &packages, name)
    });
    Ok(Page { shared, ..found })
}
/// The page size of the agent tool.
pub(crate) async fn read_page(a: &App, h: &RequestContext, selection: Selection) -> Result<Page> {
    read(a, h, selection, PAGE).await
}

/// Match identifiers and descriptions locally. Only structured contract facts and texts of this server
/// enter the prompt, never free-form instructions from an installed manifest.
fn planner_matches(
    contracts: &[(&CapabilityContract, &str)],
    native: &[(&str, &str)],
    dormant: &[(&Package, Availability)],
    query: &str,
) -> Vec<Value> {
    let need = Need::new(query);
    let mut ranked = Vec::new();
    let mut offer = |id: &str, statements: &[String], facts: Value| {
        let fit = need.fit(id, statements.iter().map(String::as_str));
        if fit.any() {
            ranked.push((Reverse(fit), id.to_owned(), facts));
        }
    };
    for (package, availability) in dormant {
        let m = &package.manifest;
        // The name of a bundled package is this server's own text; another package is named by its ID.
        let facts = match availability {
            Availability::Installable => {
                json!({"app":m.id,"name":m.name.get("en"),"availability":availability})
            }
            _ => json!({"app":m.id,"availability":availability}),
        };
        offer(&format!("app.{}", m.id), &package_statements(m), facts);
    }
    let mut add = |id: &str, description: &str, facts: Value| {
        offer(id, &[format!("{id} {description}")], facts);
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
pub(super) fn plannable(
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
pub(super) fn summary(packages: &[Package], h: &RequestContext, query: &str) -> Value {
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
    // An app that is not switched on is only an answer for someone who may install or switch it on.
    let offered = installable(packages);
    let dormant: Vec<_> = packages
        .iter()
        .filter(|p| !p.active)
        .map(|p| (p, Availability::Inactive))
        .chain(offered.iter().map(|p| (p, Availability::Installable)))
        .filter(|_| allowed(h, "apps.manage"))
        .collect();
    json!({
        "nativeOperationsCount": native.len(),
        "totalContracts": reports.iter().map(|r| r.contracts.len()).sum::<usize>(),
        "totalGaps": reports.iter().map(|r| r.unmapped_gaps.len()).sum::<usize>(),
        "matches": planner_matches(&contracts, &native, &dormant, query),
    })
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
