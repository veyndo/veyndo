//! Host-owned, immutable native installations for this process. No request may choose its own lock.
use super::{COMPILED, Check, KNOWN, plan};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, OnceLock};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::{Error, RequestContext, Result, StatusCode, shop_scope::tenant};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation {
    tenant: String,
    project: plan::Frozen,
}

type Profiles = BTreeMap<String, plan::Contributions>;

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
        let selected = plan::verified(&super::PROJECT.0, installation.project)?.selected;
        supported(&selected).map_err(|error| format!("{shop}: {error}"))?;
        if profiles.insert(shop.clone(), selected).is_some() {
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
static PROCESS: OnceLock<plan::Contributions> = OnceLock::new();

fn compatible(selection: &plan::Contributions, profiles: &Profiles) -> Check<()> {
    supported(selection)?;
    for (shop, profile) in profiles {
        if let Some(name) = profile.modules.difference(&selection.modules).next() {
            return Err(format!(
                "{shop}: {name} is absent from the process installation"
            ));
        }
    }
    Ok(())
}

pub(super) fn preflight(selection: plan::Contributions) -> Check<()> {
    compatible(&selection, &PROFILES)?;
    if COMPILED
        .keys()
        .any(|name| !selection.modules.contains(name))
    {
        PROCESS
            .set(selection)
            .map_err(|_| "process installation already set")?;
    }
    Ok(())
}

fn unrestricted() -> bool {
    complete_build() && PROCESS.get().is_none() && PROFILES.is_empty()
}

/// Check existing obligations before starting any worker or listener. Include explicitly
/// configured shops even when they have not been provisioned yet.
pub(crate) async fn prepare(a: &App) {
    let mut shops: BTreeSet<_> = PROFILES.keys().cloned().collect();
    if !complete_build() || PROCESS.get().is_some() {
        let tenants = veyndo_core::store::tenants::all(&a.db)
            .await
            .expect("Cannot list shops to check project obligations");
        shops.extend(tenants.into_iter().map(|(id, _)| id));
    }
    for shop in shops {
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
    built(module) && PROCESS.get().is_none_or(|p| p.modules.contains(module))
}

pub(crate) fn module_for_shop(shop: &str, module: &str) -> bool {
    process_includes(module)
        && PROFILES
            .get(shop)
            .is_none_or(|p| p.modules.contains(module))
}

/// A stage cannot expand its live parent's installation. Use the same resolved request scope
/// as the actual owner. Missing scope cannot select an unrestricted profile on a configured host.
fn available(
    h: &RequestContext,
    includes_selection: impl Fn(&plan::Contributions) -> bool,
) -> bool {
    if PROCESS.get().is_some_and(|p| !includes_selection(p)) {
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
            && PROFILES.get(parent).is_some_and(|p| !includes_selection(p))
        {
            return false;
        }
    }
    PROFILES.get(&shop).is_none_or(includes_selection)
}

pub(crate) fn module_available(h: &RequestContext, module: &str) -> bool {
    built(module) && available(h, |p| p.modules.contains(module))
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
    if matches!(
        path,
        "/health" | "/release/status" | "/mcp" | "/api/capabilities"
    ) {
        return None;
    }
    ROUTE_OWNERS
        .iter()
        .find(|(m, pat, _)| m == method && route_matches(pat, path))
        .map(|(_, _, owner)| owner.as_str())
}

/// Ingress gate enforcing per-process and per-tenant module selection on every registered route.
pub(crate) async fn route_gate(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if let Some(owner) = route_owner(request.method().as_str(), request.uri().path())
        && !matches!(owner, "core" | "host")
    {
        if !process_includes(owner) {
            return Error(
                StatusCode::NOT_FOUND,
                format!("Module {owner} is not installed in this process"),
            )
            .into_response();
        }
        if let Some(h) = request.extensions().get::<RequestContext>()
            && !module_available(h, owner)
        {
            return Error(
                StatusCode::FORBIDDEN,
                "Module is not installed for this project".into(),
            )
            .into_response();
        }
    }
    next.run(request).await
}

pub(crate) fn operation_available(h: &RequestContext, name: &str) -> bool {
    !OPTIONAL
        .iter()
        .any(|o| o.router.is_none() && KNOWN[o.module].operations.contains_key(name))
        && KNOWN
            .iter()
            .find(|(_, m)| m.operations.contains_key(name))
            .is_none_or(|(owner, _)| owner == "core" || owner == "host" || process_includes(owner))
        && available(h, |p| p.operations.contains(name))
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
    #[cfg(feature = "pos")]
    fn process_bounds_all_explicit_tenant_selections() {
        let profiles =
            |exclude: &[&str]| parse(&serde_json::to_vec(&[entry(exclude)]).unwrap()).unwrap();
        let process = profiles(&["pos"]);
        let selected = &process["plain-shop"];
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
            let active = &profiles["plain-shop"];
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
                .operations
                .contains("b2b.company.create")
        );
        assert!(profiles["plain-shop"].operations.contains("cart.create"));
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
        assert!(!minimal["plain-shop"].modules.contains("catalog"));
        assert!(minimal["plain-shop"].modules.contains("inventory"));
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
