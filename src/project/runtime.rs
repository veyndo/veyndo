//! Host-owned, immutable native installations for this process. No request may choose its own lock.
use super::{COMPILED, Check, KNOWN, plan};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, OnceLock};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::{Error, RequestContext, Result, StatusCode, shop_scope::tenant};
use veyndo_orders::store::provider_pins::{self, ProviderPin};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation {
    tenant: String,
    project: plan::Frozen,
}

struct Active {
    lock: plan::ProjectLock,
    local: veyndo_host::local::Installed<'static>,
}

impl Active {
    fn install(lock: plan::ProjectLock) -> Check<Self> {
        let local = super::PROJECT.1.bind_verified(&super::PROJECT.0, &lock)?;
        Ok(Self { lock, local })
    }
}

type Profiles = BTreeMap<String, Active>;

/// Only module-exclusive menu scopes belong here. Shared rights such as settings.write survive.
struct OptionalOwner {
    module: &'static str,
    router: Option<fn() -> axum::Router<App>>,
    menu_scopes: &'static [&'static str],
    unused: for<'a> fn(&'a App, &'a str) -> veyndo_core::PortFuture<'a, bool>,
    retained_for: &'static str,
}

const OPTIONAL: &[OptionalOwner] = &[
    OptionalOwner {
        module: "b2b",
        #[cfg(not(feature = "b2b"))]
        router: None,
        #[cfg(feature = "b2b")]
        router: Some(crate::b2b::router),
        menu_scopes: &["b2b.read", "b2b.manage"],
        unused: |a, shop| Box::pin(crate::b2b::unused(a, shop)),
        retained_for: "existing companies",
    },
    OptionalOwner {
        module: "pos",
        #[cfg(feature = "pos")]
        router: Some(crate::pos::router),
        #[cfg(not(feature = "pos"))]
        router: None,
        menu_scopes: &["pos.use"],
        unused: |a, shop| Box::pin(crate::pos::unused(a, shop)),
        retained_for: "existing registers",
    },
];

/// Kernel foundation (`core`) stays present in every application build; every domain or extension module can be omitted cleanly per project/tenant installation.
pub(super) fn optional(name: &str) -> bool {
    name != "core"
}

pub(super) fn built(name: &str) -> bool {
    OPTIONAL
        .iter()
        .all(|owner| owner.module != name || owner.router.is_some())
}
fn complete_build() -> bool {
    OPTIONAL.iter().all(|owner| owner.router.is_some())
}

fn supported(profile: &plan::Contributions) -> Check<()> {
    for name in COMPILED.keys() {
        if !profile.modules.contains(name) && !optional(name) {
            return Err(format!(
                "partial process installation unsupported: cannot yet run without {name}"
            ));
        }
    }
    Ok(())
}

fn parse(data: &[u8]) -> Check<Profiles> {
    let entries: Vec<Installation> = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    if entries.is_empty() {
        return Err("expected at least one tenant project".into());
    }
    let mut profiles = Profiles::new();
    for installation in entries {
        let shop = installation.tenant;
        veyndo_core::validate_tenant(&shop).map_err(|_| "invalid project tenant")?;
        let selected = plan::verified(&super::PROJECT.0, installation.project)?;
        supported(&selected.selected).map_err(|error| format!("{shop}: {error}"))?;
        if profiles
            .insert(shop.clone(), Active::install(selected)?)
            .is_some()
        {
            return Err(format!("duplicate project for {shop}"));
        }
    }
    Ok(profiles)
}

static PROFILES: LazyLock<Profiles> = LazyLock::new(|| {
    let Some(path) = std::env::var_os("VEYNDO_PROJECTS_FILE") else {
        return Profiles::new();
    };
    let bytes = std::fs::read(path).expect("Cannot read VEYNDO_PROJECTS_FILE");
    parse(&bytes).expect("Invalid VEYNDO_PROJECTS_FILE")
});

// A process may only narrow the installation. Unlisted and newly created tenants inherit
// this ceiling. A conflicting explicit installation fails before any bootstrap side effect.
static PROCESS: OnceLock<Active> = OnceLock::new();

fn narrower(selection: &plan::ProjectLock, profile: &plan::ProjectLock) -> Check<()> {
    if let Some(name) = profile
        .selected
        .modules
        .difference(&selection.selected.modules)
        .next()
    {
        return Err(format!("{name} is absent from the process installation"));
    }
    for (name, p) in &profile.providers {
        let Some(parent) = selection.providers.get(name) else {
            return Err(format!(
                "instance {name} is absent from the process installation"
            ));
        };
        if parent.provider_name(name) != p.provider_name(name)
            || p.instance != parent.instance
            || p.contract_hash != parent.contract_hash
            || p.source_hash != parent.source_hash
            || p.version != parent.version
            || p.bound
                .iter()
                .any(|(target, kind)| parent.bound.get(target) != Some(kind))
        {
            return Err(format!("incompatible provider binding {name}"));
        }
    }
    if !profile
        .selected
        .operations
        .is_subset(&selection.selected.operations)
    {
        return Err("operation outside process installation".into());
    }
    Ok(())
}

fn compatible(selection: &plan::ProjectLock, profiles: &Profiles) -> Check<()> {
    supported(&selection.selected)?;
    for (shop, profile) in profiles {
        narrower(selection, &profile.lock).map_err(|e| format!("{shop}: {e}"))?;
    }
    Ok(())
}

pub(super) fn preflight(selection: plan::ProjectLock) -> Check<()> {
    compatible(&selection, &PROFILES)?;
    PROCESS
        .set(Active::install(selection)?)
        .map_err(|_| "process installation already set".into())
}

/// Only the authenticated shop or a verified, narrower stage may select an installed lock.
/// Never substitute a full catalog lock when a scope is unavailable.
fn active(h: &RequestContext) -> Result<&'static Active> {
    let shop = tenant(h)?;
    let denied = || Error(StatusCode::FORBIDDEN, "Project scope unavailable".into());
    let mut ceiling = PROCESS.get().ok_or_else(denied)?;
    if let Some(snapshot) = &h.access {
        if snapshot.tenant != shop {
            return Err(denied());
        }
        if let Some(parent) = snapshot.parent.as_ref().and_then(|id| PROFILES.get(id)) {
            ceiling = parent;
        }
    }
    if let Some(profile) = PROFILES.get(&shop) {
        narrower(&ceiling.lock, &profile.lock).map_err(|_| denied())?;
        return Ok(profile);
    }
    Ok(ceiling)
}

pub(crate) fn active_project(h: &RequestContext) -> Result<&'static plan::ProjectLock> {
    Ok(&active(h)?.lock)
}

pub(crate) fn invoke_local(h: &RequestContext, operation: &str, input: &Value) -> Result<Value> {
    let installation = active(h)?;
    if !installation.lock.selected.operations.contains(operation) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Operation is not installed".into(),
        ));
    }
    installation
        .local
        .call(operation, input.clone())
        .map_err(veyndo_core::bad)
}

fn partial() -> bool {
    !complete_build()
        || PROCESS.get().is_some_and(|p| {
            COMPILED
                .keys()
                .any(|name| !p.lock.selected.modules.contains(name))
        })
}

fn unrestricted() -> bool {
    !partial() && PROFILES.is_empty()
}

/// A server release may change unrelated native source files. Native providers retain
/// their public version. For independently replaceable pure instances also require
/// the exact pinned provider, artifact and configuration, even at the same version.
fn retain_pins(lock: &plan::ProjectLock, pins: &[ProviderPin]) -> Check<()> {
    if pins.len() > 256 {
        return Err("too many distinct open provider bindings to verify".into());
    }
    if !pins.is_empty() && !lock.selected.modules.contains("orders") {
        return Err("open agreements still need the orders module".into());
    }
    for pin in pins {
        if lock.providers.get(&pin.instance).is_none_or(|provider| {
            let name = provider.provider_name(&pin.instance);
            provider.version != pin.version
                || (!COMPILED.contains_key(name)
                    && pin.digest.as_ref() != Some(&plan::digest(provider)))
        }) {
            return Err(format!(
                "cannot retire {}@{}: pinned by an open agreement",
                pin.instance, pin.version
            ));
        }
    }
    Ok(())
}

async fn check_pins(a: &App, shop: &str) -> Result<()> {
    let lock = PROFILES
        .get(shop)
        .or_else(|| PROCESS.get())
        .expect("process installation");
    let mut tx = a.db.begin().await?;
    let pins = provider_pins::open_provider_pins(&mut tx, shop).await?;
    retain_pins(&lock.lock, &pins).map_err(veyndo_core::bad)
}

/// Check existing obligations before starting any worker or listener. Include explicitly
/// configured shops even when they have not been provisioned yet.
pub(crate) async fn prepare(a: &App) {
    let mut shops: BTreeSet<_> = PROFILES.keys().cloned().collect();
    let has_locks = {
        let mut tx = a.db.begin().await.expect("Cannot inspect installed schema");
        provider_pins::has_locked_agreements(&mut tx)
            .await
            .expect("Cannot inspect agreement storage")
    };
    if partial() || has_locks {
        let tenants = veyndo_core::store::tenants::all(&a.db)
            .await
            .expect("Cannot list shops to check project obligations");
        shops.extend(tenants.into_iter().map(|(id, _)| id));
    }
    for shop in shops {
        if has_locks {
            scoped(Scope::Tenant(shop.clone()), check_pins(a, &shop))
                .await
                .unwrap_or_else(|e| {
                    panic!("{shop}: cannot verify open agreement providers: {e:?}")
                });
        }
        for owner in OPTIONAL
            .iter()
            .filter(|o| !module_for_shop(&shop, o.module))
        {
            let unused = scoped(Scope::Tenant(shop.clone()), (owner.unused)(a, &shop))
                .await
                .expect("Cannot check existing project obligations");
            if let Err(reason) =
                veyndo_host::lifecycle::can_deactivate(owner.module, unused, owner.retained_for)
            {
                panic!("{shop}: {reason}");
            }
        }
    }
}

/// Mount only active owners. Shared processes still enforce narrower tenant installations.
pub(crate) fn optional_routers() -> axum::Router<App> {
    OPTIONAL
        .iter()
        .filter(|o| process_includes(o.module))
        .filter_map(|o| o.router)
        .fold(axum::Router::new(), |app, router| app.merge(router()))
}

pub(crate) fn process_includes(module: &str) -> bool {
    super::PROJECT.0.contains_key(module)
        && PROCESS
            .get()
            .is_none_or(|p| p.lock.selected.modules.contains(module))
}

pub(crate) fn module_for_shop(shop: &str, module: &str) -> bool {
    process_includes(module)
        && PROFILES
            .get(shop)
            .is_none_or(|p| p.lock.selected.modules.contains(module))
}

/// A stage cannot expand its live parent's installation. Use the same resolved request scope
/// as the actual owner. Missing scope cannot select an unrestricted profile on a configured host.
fn available(
    h: &RequestContext,
    includes_selection: impl Fn(&plan::Contributions) -> bool,
) -> bool {
    if PROCESS
        .get()
        .is_some_and(|p| !includes_selection(&p.lock.selected))
    {
        return false;
    }
    if PROFILES.is_empty() {
        return true;
    }
    let Ok(shop) = tenant(h) else {
        return false;
    };
    if let Some(snapshot) = &h.access {
        if snapshot.tenant != shop {
            return false;
        }
        if let Some(parent) = &snapshot.parent
            && PROFILES
                .get(parent)
                .is_some_and(|p| !includes_selection(&p.lock.selected))
        {
            return false;
        }
    }
    PROFILES
        .get(&shop)
        .is_none_or(|p| includes_selection(&p.lock.selected))
}

pub(crate) fn module_available(h: &RequestContext, module: &str) -> bool {
    super::PROJECT.0.contains_key(module) && available(h, |p| p.modules.contains(module))
}

fn route_matches(pattern: &str, path: &str) -> bool {
    let pat_segs: Vec<_> = pattern.trim_matches('/').split('/').collect();
    let path_segs: Vec<_> = path.trim_matches('/').split('/').collect();
    if pat_segs.len() != path_segs.len() {
        return false;
    }
    pat_segs
        .iter()
        .zip(path_segs.iter())
        .all(|(pat, seg)| (pat.starts_with('{') && pat.ends_with('}')) || pat == seg)
}

static ROUTE_OWNERS: LazyLock<Vec<(String, String, String)>> = LazyLock::new(|| {
    let mut rows = Vec::new();
    for (module, spec) in COMPILED.iter() {
        for route in &spec.routes {
            if let Some((method, path)) = route.split_once(' ') {
                rows.push((method.to_string(), path.to_string(), module.clone()));
            }
        }
    }
    // Prefer exact static segments over parameterized templates when resolving route owner.
    rows.sort_by_key(|(_, path, _)| {
        let params = path.matches('{').count();
        (params, std::cmp::Reverse(path.len()))
    });
    rows
});

fn route_owner(method: &str, path: &str) -> Option<&'static str> {
    if path == "/health" {
        return None;
    }
    let method = if method == "HEAD" { "GET" } else { method };
    ROUTE_OWNERS
        .iter()
        .find(|(m, pat, _)| m == method && route_matches(pat, path))
        .map(|(_, _, owner)| owner.as_str())
}

/// Application-wide route admission precedes shop resolution and authentication. Disabled
/// owners must not reach SQL, caches or replay middleware through an uninstalled route.
pub(crate) async fn process_gate(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if let Some(owner) = route_owner(request.method().as_str(), request.uri().path())
        && !process_includes(owner)
    {
        return Error(
            StatusCode::NOT_FOUND,
            format!("Module {owner} is not installed in this process"),
        )
        .into_response();
    }
    next.run(request).await
}

/// The narrower tenant gate must run after authentication, before caches and replay.
pub(crate) async fn route_gate(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if !PROFILES.is_empty()
        && let Some(owner) = route_owner(request.method().as_str(), request.uri().path())
        && request
            .extensions()
            .get::<RequestContext>()
            .is_none_or(|h| !module_available(h, owner))
    {
        return Error(
            StatusCode::FORBIDDEN,
            "Module is not installed for this project".into(),
        )
        .into_response();
    }
    next.run(request).await
}

pub(crate) fn operation_available(h: &RequestContext, name: &str) -> bool {
    COMPILED.iter().any(|(owner, m)| {
        m.operations.contains_key(name)
            && available(h, |p| {
                p.modules.contains(owner) && p.operations.contains(name)
            })
    })
}

/// A trigger remains selectable while any installed producer supplies it. Unknown and app
/// events still go through their existing validators. This never discards queued deliveries.
static EVENT_OWNERS: LazyLock<BTreeMap<&'static str, BTreeSet<&'static str>>> =
    LazyLock::new(|| {
        let mut owners = BTreeMap::<_, BTreeSet<_>>::new();
        for (name, module) in KNOWN.iter() {
            for file in &module.events {
                let (kind, _) = file.rsplit_once(".v").expect("versioned event contract");
                owners.entry(kind).or_default().insert(name.as_str());
            }
        }
        owners
    });

pub(crate) fn event_available(h: &RequestContext, kind: &str) -> bool {
    unrestricted()
        || EVENT_OWNERS
            .get(kind)
            .is_none_or(|owners| owners.iter().any(|name| module_available(h, name)))
}

pub(crate) fn require(h: &RequestContext, module: &str) -> Result<()> {
    if !module_available(h, module) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Module is not installed for this project".into(),
        ));
    }
    Ok(())
}

/// Remove module-exclusive menu scopes from the projected response. Stored grants never change.
pub(crate) fn project_access(h: &RequestContext, value: &mut Value) {
    for owner in OPTIONAL
        .iter()
        .filter(|owner| !module_available(h, owner.module))
    {
        for key in ["permissions", "available"] {
            if let Some(scopes) = value.get_mut(key).and_then(Value::as_array_mut) {
                scopes.retain(|s| !s.as_str().is_some_and(|s| owner.menu_scopes.contains(&s)));
            }
        }
    }
    project_surface(h, value);
}

/// Only expose absent modules. Leave every existing full-profile response unchanged.
pub(crate) fn project_surface(h: &RequestContext, value: &mut Value) {
    if unrestricted() {
        return;
    }
    let disabled: Vec<_> = KNOWN
        .keys()
        .filter(|name| !module_available(h, name))
        .collect();
    if !disabled.is_empty()
        && let Some(obj) = value.as_object_mut()
    {
        obj.insert("disabledModules".into(), json!(disabled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(exclude: &[&str]) -> Value {
        let requests = COMPILED
            .iter()
            .filter(|(k, _)| !exclude.contains(&k.as_str()))
            .map(|(_, m)| json!({"id":m.id,"version":"^1"}))
            .collect::<Vec<_>>();
        let desired = serde_json::from_value(json!({"format":1,"capabilities":requests})).unwrap();
        let review = plan::preview(&COMPILED, desired, None).unwrap();
        json!({"tenant":"plain-shop","project":{"lock":review.lock,"lockSha256":review.lock_sha256}})
    }

    #[test]
    fn tenant_installations_preserve_instance_names_and_reject_wider_dispatch() {
        if !super::super::PROJECT.1.contains("pricing.quantity") {
            return; // the reduced commerce build may omit all local calculations
        }
        let project = |tenant: &str, names: &[&str]| {
            let mut capabilities = vec![json!({"id":"runtime.transactions","version":"^1"})];
            capabilities.extend(names.iter().map(|name| {
                json!({"id":"pricing.quantity","version":"^1",
                "instance":{"name":name}})
            }));
            let desired =
                serde_json::from_value(json!({"format":1,"capabilities":capabilities})).unwrap();
            let frozen = plan::freeze(&super::super::PROJECT.0, desired).unwrap();
            json!({"tenant":tenant,"project":frozen})
        };
        let profiles = parse(
            &serde_json::to_vec(&[
                project("first-shop", &["first"]),
                project("second-shop", &["second"]),
                project("both", &["first", "second"]),
            ])
            .unwrap(),
        )
        .unwrap();
        let process = &profiles["both"].lock;
        compatible(process, &profiles).unwrap();
        let first = &profiles["first-shop"];
        let second = &profiles["second-shop"];
        assert!(narrower(&first.lock, &second.lock).is_err());
        assert_ne!(plan::digest(&first.lock), plan::digest(&second.lock));
        let input = json!({"unitMinor":1190,"quantity":3,"scale":2,"taxBps":1900});
        for (installation, active, missing) in
            [(first, "first", "second"), (second, "second", "first")]
        {
            assert_eq!(
                installation
                    .local
                    .call(&format!("{active}.pricing.quantity"), input.clone())
                    .unwrap(),
                json!({"totalMinor":3570,"taxMinor":570,"scale":2})
            );
            assert!(
                installation
                    .local
                    .call(&format!("{missing}.pricing.quantity"), input.clone())
                    .is_err()
            );
            assert!(
                installation
                    .local
                    .call("pricing.quantity", input.clone())
                    .is_err()
            );
        }
    }

    #[test]
    fn provider_retirement_needs_zero_open_pins() {
        let profiles = parse(&serde_json::to_vec(&[entry(&[])]).unwrap()).unwrap();
        let lock = &profiles["plain-shop"].lock;
        assert!(retain_pins(lock, &[]).is_ok());
        let mut pin = ProviderPin {
            instance: "orders".into(),
            version: lock.providers["orders"].version.clone(),
            digest: None,
        };
        retain_pins(lock, std::slice::from_ref(&pin)).unwrap();
        pin.version = "999.0.0".into();
        assert!(retain_pins(lock, std::slice::from_ref(&pin)).is_err());
        pin.instance = "removed".into();
        assert!(retain_pins(lock, &[pin]).is_err());
    }

    #[test]
    #[cfg(feature = "pos")]
    fn process_bounds_all_explicit_tenant_selections() {
        let profiles =
            |exclude: &[&str]| parse(&serde_json::to_vec(&[entry(exclude)]).unwrap()).unwrap();
        let process = profiles(&["pos"]);
        let selected = &process["plain-shop"].lock;
        assert!(
            compatible(selected, &profiles(&[]))
                .unwrap_err()
                .contains("pos")
        );
        assert!(compatible(selected, &profiles(&["pos", "b2b"])).is_ok());
        assert!(compatible(selected, &process).is_ok());
        assert!(compatible(selected, &Profiles::new()).is_ok());
    }

    #[test]
    fn only_a_verified_supported_profile_can_be_installed_once() {
        for excluded in [&[][..], &["b2b"], &["pos"], &["pos", "b2b"]] {
            let profiles = parse(&serde_json::to_vec(&[entry(excluded)]).unwrap()).unwrap();
            let active = &profiles["plain-shop"].lock.selected;
            for (name, module) in COMPILED.iter() {
                let present = !excluded.contains(&name.as_str());
                assert_eq!(active.modules.contains(name), present);
                assert!(
                    module
                        .operations
                        .keys()
                        .all(|op| active.operations.contains(op) == present)
                );
            }
        }
        let one = entry(&["b2b"]);
        let profiles = parse(&serde_json::to_vec(&[&one]).unwrap()).unwrap();
        assert!(
            !profiles["plain-shop"]
                .lock
                .selected
                .operations
                .contains("b2b.company.create")
        );
        assert!(
            profiles["plain-shop"]
                .lock
                .selected
                .operations
                .contains("cart.create")
        );
        assert!(parse(&serde_json::to_vec(&[&one, &one]).unwrap()).is_err());
        // A minimal rental subset without catalog, customers, shipping or marketing now resolves and passes runtime verification.
        let minimal = parse(
            &serde_json::to_vec(&[entry(&[
                "b2b",
                "pos",
                "catalog",
                "customers",
                "shipping",
                "marketing",
                "intelligence",
                "inference",
                "apps",
                "studio",
                "protocols",
            ])])
            .unwrap(),
        )
        .unwrap();
        assert!(
            !minimal["plain-shop"]
                .lock
                .selected
                .modules
                .contains("catalog")
        );
        assert!(
            minimal["plain-shop"]
                .lock
                .selected
                .modules
                .contains("inventory")
        );
        assert_eq!(route_owner("POST", "/store-api/product"), Some("catalog"));
        assert_eq!(
            route_owner("POST", "/api/merchant/commerce/capacity/reserve"),
            Some("inventory")
        );
        let mut stale = one;
        stale["project"]["lockSha256"] = json!("0".repeat(64));
        assert!(parse(&serde_json::to_vec(&[stale]).unwrap()).is_err());
        assert!(parse(b"[]").is_err());
    }
}
