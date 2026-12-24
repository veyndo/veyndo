//! Resolve active packages through the existing tenant stores and app port resolver. Never install from a plan.
use super::{Binding, COMPILED, Catalog, Check, Module, OperationRef, plan};
use crate::capabilities::OPERATIONS;
use crate::foundation::App;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::{Manifest, value_digest};
use veyndo_app_platform::domain::{
    action_admission,
    package_contract::{self, Contract},
    port_wiring::{self, Installed},
};
use veyndo_app_platform::store::{app_host_reads, package_contracts};
use veyndo_core::shop_scope::tenant;
use veyndo_core::{RequestContext, Result, bad, conflict};
use veyndo_host::{PackageRef, PortRef};

/// One installed package version with the signed contract stored for exactly that version.
pub(crate) struct Package {
    pub(crate) manifest: Manifest,
    pub(crate) digest: String,
    pub(crate) active: bool,
    pub(crate) contract: Option<Contract>,
}

#[derive(Deserialize)]
struct Row {
    id: String,
    version: String,
    digest: String,
    active: bool,
    manifest: Value,
}

type Packages = BTreeMap<String, Package>;

/// Every installed package of a shop with its current contract, inactive ones included.
///
/// Bracket the contract read with the complete version, digest, active flag and revision listing.
/// A concurrent installation invalidates this reading. Nothing here is an installation lease.
pub(crate) async fn packages(a: &App, shop: &str) -> Result<Vec<Package>> {
    let listing = app_host_reads::packages(&a.db, shop).await?;
    let contracts = package_contracts::installed(&a.db, shop).await?;
    if listing != app_host_reads::packages(&a.db, shop).await? {
        return Err(conflict(
            "Installed apps changed while planning. Refresh the project.",
        ));
    }
    with_contracts(listing, contracts)
}
/// The same packages as the caller's transaction sees them, with what it installed so far. The caller holds the
/// shop's installation fence.
pub(crate) async fn packages_in(conn: &mut sqlx::PgConnection, shop: &str) -> Result<Vec<Package>> {
    let listing = app_host_reads::packages(&mut *conn, shop).await?;
    with_contracts(listing, package_contracts::installed(conn, shop).await?)
}
fn with_contracts(listing: Vec<Value>, contracts: Vec<(String, Contract)>) -> Result<Vec<Package>> {
    let mut contracts: BTreeMap<_, _> = contracts.into_iter().collect();
    let mut packages = Vec::with_capacity(listing.len());
    for row in listing {
        let row: Row = serde_json::from_value(row).map_err(|_| bad("Invalid package listing"))?;
        let manifest: Manifest =
            serde_json::from_value(row.manifest).map_err(|_| bad("Invalid installed package"))?;
        let contract = contracts.remove(&row.id);
        if manifest.id != row.id
            || manifest.version != row.version
            || row.digest.is_empty()
            || contract
                .as_ref()
                .is_some_and(|c| c.app != row.id || c.version != row.version)
        {
            return Err(conflict("Package and contract disagree"));
        }
        packages.push(Package {
            manifest,
            digest: row.digest,
            active: row.active,
            contract,
        });
    }
    if !contracts.is_empty() {
        return Err(conflict("Missing manifest for active contract"));
    }
    Ok(packages)
}
/// The active packages a project may resolve against, by app ID.
async fn load(a: &App, h: &RequestContext) -> Result<Packages> {
    Ok(packages(a, &tenant(h)?)
        .await?
        .into_iter()
        .filter(|p| p.active)
        .map(|p| (p.manifest.id.clone(), p))
        .collect())
}

type Links = (BTreeMap<String, Binding>, BTreeMap<String, PortRef>);
/// The packages and ports a package version is wired to, or why one is missing.
fn links<'a>(
    p: &Package,
    find: impl Fn(&str) -> Option<&'a Package>,
    installed: &[Installed<'_>],
) -> Check<Links> {
    let m = &p.manifest;
    let mut bindings = BTreeMap::from([("apps".to_owned(), Binding::Required)]);
    if let Some(distribution) = &m.distribution {
        for dep in &distribution.dependencies {
            let other =
                find(&dep.app).ok_or_else(|| format!("{} requires app {}", m.id, dep.app))?;
            veyndo_app_model::distribution::require_version(
                dep,
                &other.manifest,
                &other.manifest.version,
            )
            .map_err(|_| {
                format!(
                    "{} requires {} by {} at {}",
                    m.id, dep.app, dep.publisher, dep.version
                )
            })?;
            bindings.insert(format!("app.{}", dep.app), Binding::Required);
        }
    }
    let mut ports = BTreeMap::new();
    if let Some(c) = &p.contract {
        for port in &c.consumes {
            let (app, provided) =
                port_wiring::resolve(&m.id, port, installed).ok_or_else(|| {
                    format!("{} requires port {} at {}", m.id, port.name, port.version)
                })?;
            let provider = format!("app.{app}");
            bindings.insert(provider.clone(), Binding::Required);
            let schema_hash = value_digest(
                &json!({"inputSchema":provided.input_schema,"outputSchema":provided.output_schema}),
            );
            ports.insert(
                port.name.clone(),
                PortRef {
                    provider,
                    version: provided.version.clone(),
                    action: provided.action.clone(),
                    schema_hash,
                },
            );
        }
    }
    Ok((bindings, ports))
}
/// The module contract of a package version with the given links.
fn describe(p: &Package, (bindings, ports): Links) -> Module {
    let m = &p.manifest;
    let c = p.contract.as_ref();
    let package = PackageRef {
        digest: p.digest.clone(),
        contract_digest: c.map(package_contract::digest),
        permissions: m.permissions.iter().cloned().collect(),
        ports,
    };
    let mut operations = BTreeMap::new();
    for action in m.actions.iter().filter(|a| a.mcp != Some(false)) {
        let (facts, _) = package_contract::facts(m, action, c);
        let input = m
            .entities
            .iter()
            .find(|e| action.handler == "list" && action.entity.as_deref() == Some(&e.name))
            .map(|e| veyndo_app_model::query_contract::list_input_schema(e, &action.input_schema))
            .unwrap_or_else(|| action.input_schema.clone());
        let schema_hash =
            value_digest(&json!({"inputSchema":input,"outputSchema":action.output_schema}));
        operations.insert(
            package_contract::tool_name(m, action),
            OperationRef {
                schema_hash,
                has_output: action.output_schema.is_some(),
                requires_approval: facts.requires_approval(),
                permissions: facts.permissions,
                requires: facts.requires,
            },
        );
    }
    let contract_hash =
        value_digest(&json!({"package":package,"operations":operations,"bindings":bindings}));
    Module {
        id: format!("app.{}", m.id),
        version: m.version.clone(),
        contract_hash,
        source_hash: p.digest.clone(),
        bindings,
        operations,
        ports: c
            .into_iter()
            .flat_map(|v| v.provides.iter().map(|p| p.name.clone()))
            .collect(),
        routes: m
            .api_routes
            .iter()
            .map(|r| {
                format!(
                    "{} /{}/apps/{}/http/{}",
                    r.method,
                    if r.scope == "storefront" {
                        "store-api"
                    } else {
                        "api"
                    },
                    m.id,
                    r.path
                )
            })
            .collect(),
        events: m
            .events
            .iter()
            .map(|e| format!("app.{}:{e}", m.id))
            .collect(),
        surfaces: m
            .surfaces
            .iter()
            .map(|s| format!("{}/{}", s.location, s.id))
            .collect(),
        migrations: m
            .schema_migrations
            .iter()
            .map(|s| format!("{}->{}", s.from_version, m.version))
            .collect(),
        package: Some(package),
        capability: None,
        tables: Vec::new(),
        studio: Vec::new(),
        tests: Vec::new(),
    }
}

/// How far a catalog entry is from being used in one shop, in the order a need is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Availability {
    /// Part of this server and on in this shop.
    Native,
    /// An installed app that is switched on.
    Active,
    /// Installed or built in, but switched off in this shop.
    Inactive,
    /// A bundled package this shop has not installed.
    Installable,
    /// A capability another shop of this installation shares; this shop would take over a private copy.
    Shared,
}
impl Availability {
    /// Whether the shop can use the entry without installing or switching on anything.
    pub(crate) fn ready(self) -> bool {
        matches!(self, Self::Native | Self::Active)
    }
    /// The step of the search order this belongs to: native, installed, installable, shared.
    pub(crate) fn step(self) -> u8 {
        match self {
            Self::Native => 0,
            Self::Active | Self::Inactive => 1,
            Self::Installable => 2,
            Self::Shared => 3,
        }
    }
}
/// A module of a shop's catalog and whether this shop can use it now.
pub(crate) struct Listed {
    pub(crate) name: String,
    pub(crate) module: Module,
    pub(crate) availability: Availability,
    /// Why an installed package cannot be resolved into a project.
    pub(crate) unresolved: Option<String>,
}
/// Every module a shop has or could have: the host catalog, each installed package and each `offered`
/// one, wired by the same rules a project resolution uses. A package that would not resolve stays
/// listed with the reason.
pub(crate) fn tenant_catalog(shop: &str, packages: &[Package], offered: &[Package]) -> Vec<Listed> {
    let native = super::host_catalog().iter().map(|(name, module)| Listed {
        name: name.clone(),
        module: module.clone(),
        // A local descriptor has no owner to omit; it is part of every process.
        availability: if !COMPILED.contains_key(name) || super::module_for_shop(shop, name) {
            Availability::Native
        } else {
            Availability::Inactive
        },
        unresolved: None,
    });
    let enabled: Vec<&Package> = packages.iter().filter(|p| p.active).collect();
    let installed: Vec<_> = enabled
        .iter()
        .filter_map(|p| {
            p.contract.as_ref().map(|contract| Installed {
                app: &p.manifest.id,
                contract,
            })
        })
        .collect();
    let find = |id: &str| enabled.iter().copied().find(|p| p.manifest.id == id);
    let state = |p: &Package| {
        if p.active {
            Availability::Active
        } else {
            Availability::Inactive
        }
    };
    let apps = packages
        .iter()
        .map(|p| (p, state(p)))
        .chain(offered.iter().map(|p| (p, Availability::Installable)));
    let apps = apps.map(|(p, availability)| {
        let (links, unresolved) = match links(p, find, &installed) {
            Ok(links) => (links, None),
            Err(reason) => (
                (
                    BTreeMap::from([("apps".to_owned(), Binding::Required)]),
                    BTreeMap::new(),
                ),
                Some(reason),
            ),
        };
        Listed {
            name: format!("app.{}", p.manifest.id),
            module: describe(p, links),
            availability,
            unresolved,
        }
    });
    native.chain(apps).collect()
}

fn extend(catalog: &mut Catalog, packages: &Packages, mut pending: BTreeSet<String>) -> Check<()> {
    let installed: Vec<_> = packages
        .values()
        .filter_map(|p| {
            p.contract.as_ref().map(|contract| Installed {
                app: &p.manifest.id,
                contract,
            })
        })
        .collect();
    while let Some(key) = pending.pop_first() {
        if catalog.contains_key(&key) {
            continue;
        }
        let id = key
            .strip_prefix("app.")
            .ok_or("invalid package reference")?;
        let p = packages
            .get(id)
            .ok_or_else(|| format!("no active installation for {key}"))?;
        let module = describe(p, links(p, |id| packages.get(id), &installed)?);
        pending.extend(
            module
                .bindings
                .keys()
                .filter(|k| k.starts_with("app."))
                .cloned(),
        );
        catalog.insert(key, module);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    desired: plan::ProjectSpec,
    previous: Option<plan::ProjectSpec>,
    expected_lock_sha256: Option<String>,
}

/// Admission is sampled separately and never included in the hash or replayed as a grant.
pub(crate) async fn inspect(a: &App, h: &RequestContext, input: &Value) -> Result<Value> {
    let request: Request =
        serde_json::from_value(input.clone()).map_err(|_| bad("Invalid project request"))?;
    // A tenant workspace request continues to require the nonempty contract advertised over MCP.
    if std::iter::once(&request.desired)
        .chain(request.previous.iter())
        .any(|s| s.capabilities.is_empty())
    {
        return Err(bad("A workspace project needs at least one capability"));
    }
    let apps: BTreeSet<_> = std::iter::once(&request.desired)
        .chain(request.previous.iter())
        .flat_map(|s| &s.capabilities)
        .filter(|r| r.id.starts_with("app."))
        .map(|r| r.id.clone())
        .collect();
    let packages = if apps.is_empty() {
        Packages::new()
    } else {
        load(a, h).await?
    };
    let mut catalog = COMPILED.clone();
    extend(&mut catalog, &packages, apps).map_err(|e| conflict(&e))?;
    let mut result = plan::preview(&catalog, request.desired, request.previous).map_err(bad)?;
    if request
        .expected_lock_sha256
        .is_some_and(|digest| digest != result.lock_sha256)
    {
        return Err(conflict(
            "The resolved project changed. Review the current lock.",
        ));
    }
    result.mode = "workspace-preview-only";
    let selected = &result.lock.selected.operations;
    let native: BTreeSet<_> = OPERATIONS
        .iter()
        .filter(|op| selected.contains(op.name))
        .map(|op| op.name)
        .collect();
    let mut external: BTreeSet<_> = OPERATIONS
        .iter()
        .filter(|op| selected.contains(op.name) && op.needs_provider())
        .map(|op| op.name.to_owned())
        .collect();
    let mut active = BTreeSet::new();
    for p in packages.values() {
        let id = format!("app.{}", p.manifest.id);
        if !result.lock.selected.modules.contains(&id) {
            continue;
        }
        active.insert(id);
        for action in &p.manifest.actions {
            let name = package_contract::tool_name(&p.manifest, action);
            if selected.contains(&name)
                && matches!(
                    package_contract::facts(&p.manifest, action, p.contract.as_ref())
                        .0
                        .cost(),
                    veyndo_app_platform::domain::app_facts::Cost::Provider
                        | veyndo_app_platform::domain::app_facts::Cost::Model
                )
            {
                external.insert(name);
            }
        }
    }
    let mut admitted: BTreeSet<_> = OPERATIONS
        .iter()
        .filter(|op| selected.contains(op.name) && op.admitted(a, h))
        .map(|op| op.name.to_owned())
        .collect();
    if h.principal.agent_key.is_none() {
        for p in packages.values() {
            for action in &p.manifest.actions {
                let name = package_contract::tool_name(&p.manifest, action);
                if selected.contains(&name) && action_admission::authorized(h, action) {
                    admitted.insert(name);
                }
            }
        }
    }
    Ok(
        json!({"resolution":result,"currentAdmission":{"admitted":admitted,"denied":selected-&admitted},
        "runtimeReadiness":{"registeredNative":native,"activePackages":active,
         "externalChecksRequired":external,"providerHealth":"notProbed"},"installationPerformed":false}),
    )
}
