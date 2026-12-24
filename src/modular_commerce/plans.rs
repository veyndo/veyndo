//! The resolved plan of a business model in a shop, as every route, tool and command reads it: what the active native modules and installed apps declare, who may call their operations, and the refusal that states each reason.
use super::sold::Sales;
use super::{
    App, BusinessModelProfile, DesignPlanReq, Json, Path, RequestContext, Result, State,
    SurfaceChannel, Value, apply_scoped_region_patch, audit_direction, bad, builtin_catalog,
    internal, json, load_builtin_profile, merchant, order_store, plan_site_from_tasks,
    propose_three_directions, publish_site, shop_settings, tenant,
};
use crate::apps::capability_contract_bridge::{package_dependencies, package_key, package_report};
use crate::apps::system_index::{Service, services};
use crate::project::{self, Package};
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_platform::domain::package_contract::tool_name;
use veyndo_core::{Error, process_config};
use veyndo_host::capability_contract::{
    CapabilityDependency, CapabilityRegistry, Release, ResolutionConflict,
};
use veyndo_host::profile::owning_capability;
use veyndo_host::resolved_plan::{
    Caller, InstalledApp, ResolvedPlan, Shop, explain, resolve_model,
};
use veyndo_host::surface_channels::build_storefront_bundle;

/// App handlers that answer from the package's own service.
const SERVICE_HANDLERS: [&str; 2] = ["service", "job"];

/// Everything a business model can use in one shop.
pub(super) struct ShopCapabilities {
    registry: CapabilityRegistry,
    apps: BTreeMap<String, InstalledApp>,
    callers: BTreeMap<String, Caller>,
}

impl ShopCapabilities {
    /// `includes` names the native modules the shop runs.
    fn new(includes: impl Fn(&str) -> bool, packages: &[Package], bound: &[Service]) -> Self {
        let mut shop = Self {
            registry: CapabilityRegistry::new(),
            apps: BTreeMap::new(),
            callers: BTreeMap::new(),
        };
        for (name, module) in project::compiled_catalog() {
            if includes(name) {
                shop.callers.extend(module.operations.keys().map(|name| {
                    let caller = if project::shopper_operation(name) {
                        Caller::Shopper
                    } else {
                        Caller::Merchant
                    };
                    (name.clone(), caller)
                }));
            }
        }
        for (name, contract) in project::declared_contracts() {
            if includes(name) {
                // One module declares one capability under its own id, so nothing can collide here.
                let registered = shop.registry.register(contract.clone());
                debug_assert!(registered.is_ok(), "{registered:?}");
            }
        }
        for package in packages {
            shop.install(package, packages, bound);
        }
        shop
    }

    fn install(&mut self, package: &Package, packages: &[Package], bound: &[Service]) {
        let m = &package.manifest;
        let mut app = InstalledApp {
            version: m.version.clone(),
            active: package.active,
            ..InstalledApp::default()
        };
        if package.active {
            for contract in package_report(package, packages).contracts {
                let id = contract.id.clone();
                let operations: BTreeSet<String> = contract
                    .transitions
                    .iter()
                    .map(|t| t.operation.clone())
                    .collect();
                // A contract without a text in every interface language cannot be offered to people.
                if self.registry.register(contract).is_ok() {
                    app.capabilities.push(id);
                } else {
                    app.withheld.extend(operations);
                }
            }
            let served = m.runtime != "service" || bound.iter().any(|s| s.serves(&m.id));
            for action in &m.actions {
                if served || !SERVICE_HANDLERS.contains(&action.handler.as_str()) {
                    let caller = if action.public {
                        Caller::Shopper
                    } else {
                        Caller::Merchant
                    };
                    self.callers.insert(tool_name(m, action), caller);
                }
            }
            self.release(package);
        }
        self.apps.insert(m.id.clone(), app);
    }

    /// Names the versions other packages can depend on: the package itself and the ports it provides.
    fn release(&mut self, package: &Package) {
        let m = &package.manifest;
        if let Some(distribution) = &m.distribution {
            let dependencies = package_dependencies(m)
                .map(|(capability_id, version_req)| CapabilityDependency {
                    capability_id,
                    version_req,
                    optional: false,
                })
                .collect();
            self.registry.register_release(
                package_key(&distribution.publisher, &m.id),
                Release {
                    provider_id: m.id.clone(),
                    version: m.version.clone(),
                    digest: Some(package.digest.clone()),
                    dependencies,
                },
            );
        }
        for port in package.contract.iter().flat_map(|c| &c.provides) {
            self.registry.register_release(
                format!("port.{}", port.name),
                Release {
                    provider_id: m.id.clone(),
                    version: port.version.clone(),
                    digest: None,
                    dependencies: Vec::new(),
                },
            );
        }
    }

    pub(super) async fn load(a: &App, h: &RequestContext, t: &str) -> Result<Self> {
        Ok(Self::with_packages(h, &project::packages(a, t).await?))
    }

    /// The same for packages the caller read itself, so a release is checked against the shop it leaves behind.
    pub(super) fn with_packages(h: &RequestContext, packages: &[Package]) -> Self {
        let config = process_config::get();
        let bound = services(packages, &config.services, &config.payment_services);
        Self::new(
            |module| project::module_available(h, module),
            packages,
            &bound,
        )
    }

    /// Whether an active provider offers the capability in a version the range admits.
    pub(super) fn offers(&self, capability: &str, range: &str) -> bool {
        let Ok(range) = VersionReq::parse(range) else {
            return false;
        };
        let providers = self.registry.providers_for(owning_capability(capability));
        providers
            .iter()
            .filter_map(|contract| Version::parse(&contract.version).ok())
            .any(|version| range.matches(&version))
    }

    /// The installed version of an app, active or not.
    pub(super) fn installed(&self, app: &str) -> Option<&str> {
        self.apps.get(app).map(|app| app.version.as_str())
    }

    fn resolve(
        &self,
        profile: &BusinessModelProfile,
    ) -> std::result::Result<ResolvedPlan, Vec<ResolutionConflict>> {
        let shop = Shop {
            registry: &self.registry,
            apps: &self.apps,
            caller: &|operation| self.callers.get(operation).copied(),
        };
        resolve_model(profile, &model_digest(profile), &shop)
    }

    /// The plan of a model in this shop, or a 409 that states every reason why there is none.
    pub(super) fn plan(&self, profile: &BusinessModelProfile) -> Result<ResolvedPlan> {
        self.resolve(profile).map_err(|conflicts| {
            Error::conflict_because(
                format!(
                    "{}@{} cannot run in this shop: {}",
                    profile.id,
                    profile.version,
                    explain(&conflicts)
                ),
                conflicts,
            )
        })
    }

    /// The same plan for a visitor, who learns which capability is unavailable but no installed version.
    fn plan_for_visitor(&self, profile: &BusinessModelProfile) -> Result<ResolvedPlan> {
        self.resolve(profile).map_err(|conflicts| {
            let reasons: Vec<_> = conflicts
                .iter()
                .map(|c| json!({"code": c.code, "capabilityId": c.capability_id}))
                .collect();
            Error::conflict_because("This offer is not available at the moment".into(), reasons)
        })
    }
}

/// The digest of a published model, or of the built-in profile. The server wrote `compiledDigest` when it
/// compiled the model; a profile that a caller sends never gets here before it was compared with that.
fn model_digest(profile: &BusinessModelProfile) -> String {
    profile
        .parameters
        .get("compiledDigest")
        .and_then(Value::as_str)
        .map_or_else(|| veyndo_host::plan::digest(profile), str::to_owned)
}

/// The profile of a model in the version the shop sells: one of its own or a built-in one.
async fn profile_on_sale(a: &App, t: &str, id: &str) -> Result<BusinessModelProfile> {
    let (settings, _) = shop_settings(&a.core, t).await?;
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::list_model_definitions(&mut tx, t).await?;
    let active = &settings.active_business_models;
    let sales = Sales::read(&mut tx, t, &stored, active).await?;
    tx.commit().await?;
    match sales.profile(&stored, id)? {
        Some(profile) => Ok(profile),
        None => load_builtin_profile(id),
    }
}

/// The plan of a stored or built-in model for a signed-in caller, in the version on sale.
pub(super) async fn plan_of(
    a: &App,
    h: &RequestContext,
    t: &str,
    id: &str,
) -> Result<ResolvedPlan> {
    let profile = profile_on_sale(a, t, id).await?;
    ShopCapabilities::load(a, h, t).await?.plan(&profile)
}

/// The plan of a profile against the modules of this build, for commands and release checks.
pub(crate) fn plan_of_build(
    profile: &BusinessModelProfile,
) -> std::result::Result<ResolvedPlan, String> {
    ShopCapabilities::new(project::process_includes, &[], &[])
        .resolve(profile)
        .map_err(|conflicts| explain(&conflicts))
}

/// What the built-in models of this build could not offer: unresolved capabilities and unknown operations.
pub(super) fn unmapped_task_actions() -> Result<Vec<String>> {
    let shop = ShopCapabilities::new(project::process_includes, &[], &[]);
    let mut unmapped = BTreeSet::new();
    for profile in builtin_catalog()? {
        match shop.resolve(profile) {
            Ok(plan) => unmapped.extend(plan.missing_bindings().into_iter().map(str::to_owned)),
            Err(conflicts) => {
                unmapped.insert(format!("{}: {}", profile.id, explain(&conflicts)));
            }
        }
    }
    Ok(unmapped.into_iter().collect())
}

pub(super) fn parse_channel(name: &str) -> Result<SurfaceChannel> {
    SurfaceChannel::parse(name).ok_or_else(|| bad("Unknown surface channel"))
}

pub(super) fn wire(value: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(internal)
}

pub(super) async fn plan_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path((profile_id, channel)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let channel = parse_channel(&channel)?;
    let plan = plan_of(&a, &h, &t, &profile_id).await?;
    Ok(Json(wire(plan.surface(channel))?))
}

pub(super) async fn storefront_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path(profile_id): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let profile = profile_on_sale(&a, &t, &profile_id).await?;
    let plan = ShopCapabilities::load(&a, &h, &t)
        .await?
        .plan_for_visitor(&profile)?;
    Ok(Json(wire(build_storefront_bundle(&plan, &t))?))
}

pub(super) async fn design_plan_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignPlanReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let plan = plan_of(&a, &h, &t, &req.profile_id).await?;
    let site_map = plan_site_from_tasks(&plan.surface(SurfaceChannel::Storefront)).map_err(bad)?;
    let directions = propose_three_directions(&req.brand_name).map_err(bad)?;
    let audits: Vec<_> = directions
        .iter()
        .map(|d| audit_direction(&site_map, d))
        .collect();
    Ok(Json(json!({
        "planDigest": plan.digest,
        "siteMap": site_map,
        "directions": directions,
        "audits": audits,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DesignPublishReq {
    profile_id: String,
    brand_name: String,
    direction_id: String,
    #[serde(default)]
    region_patches: BTreeMap<String, String>,
}

pub(super) async fn design_publish_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignPublishReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    crate::auth::permit(&h, "channels.manage")?;
    let plan = plan_of(&a, &h, &t, &req.profile_id).await?;
    let mut selected = propose_three_directions(&req.brand_name)
        .map_err(bad)?
        .into_iter()
        .find(|d| d.id == req.direction_id)
        .ok_or_else(|| bad("Unknown design direction"))?;
    for (region, patch) in &req.region_patches {
        apply_scoped_region_patch(&mut selected, region, patch).map_err(bad)?;
    }
    let site_map = plan_site_from_tasks(&plan.surface(SurfaceChannel::Storefront)).map_err(bad)?;
    let audit = audit_direction(&site_map, &selected);
    let perms = BTreeSet::from(["storefront.publish".to_string()]);
    let published = publish_site(&plan, &selected, &perms).map_err(bad)?;
    Ok(Json(json!({
        "planDigest": plan.digest,
        "published": published,
        "audit": audit,
        "direction": selected,
    })))
}

#[cfg(test)]
#[path = "plans_tests.rs"]
mod tests;
