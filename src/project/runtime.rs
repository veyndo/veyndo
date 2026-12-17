//! Host-owned, immutable native installations for this process. No request may choose its own lock.
use super::{COMPILED, Check, plan};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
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
    menu_scopes: &'static [&'static str],
    unused: for<'a> fn(&'a App, &'a str) -> veyndo_core::PortFuture<'a, bool>,
    retained_for: &'static str,
}

const OPTIONAL: &[OptionalOwner] = &[
    OptionalOwner {
        module: "b2b",
        menu_scopes: &["b2b.read", "b2b.manage"],
        unused: |a, shop| Box::pin(crate::b2b::unused(a, shop)),
        retained_for: "existing companies",
    },
    OptionalOwner {
        module: "pos",
        menu_scopes: &["pos.use"],
        unused: |a, shop| Box::pin(crate::pos::unused(a, shop)),
        retained_for: "existing registers",
    },
];

/// Only owners with working ingress guards and a check for outstanding business can be omitted.
/// Never turn a plan for a yet unsupported partial installation into a running full installation.
fn parse(data: &[u8]) -> Check<Profiles> {
    let entries: Vec<Installation> = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    if entries.is_empty() {
        return Err("expected at least one tenant project".into());
    }
    let mut profiles = Profiles::new();
    for installation in entries {
        let shop = installation.tenant;
        veyndo_core::validate_tenant(&shop).map_err(|_| "invalid project tenant")?;
        let selected = plan::verified(&COMPILED, installation.project)?.selected;
        for name in COMPILED.keys() {
            if !selected.modules.contains(name)
                && !OPTIONAL.iter().any(|owner| owner.module == name)
            {
                return Err(format!("{shop}: cannot yet run without {name}"));
            }
        }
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

/// Parse every supplied tenant lock before application bootstrap can mutate storage.
/// The outstanding-business check still needs the migrated database in prepare().
pub(super) fn preflight() {
    LazyLock::force(&PROFILES);
}

/// Run after migration, before any worker or HTTP listener. Fail closed on unavailable storage.
pub(crate) async fn prepare(a: &App) {
    for (shop, profile) in PROFILES.iter() {
        for owner in OPTIONAL
            .iter()
            .filter(|o| !profile.modules.contains(o.module))
        {
            let unused = scoped(Scope::Tenant(shop.clone()), (owner.unused)(a, shop))
                .await
                .expect("Cannot check existing project obligations");
            assert!(
                unused,
                "{shop}: keep {} installed for {}",
                owner.module, owner.retained_for
            );
        }
    }
}

pub(crate) fn module_for_shop(shop: &str, module: &str) -> bool {
    PROFILES
        .get(shop)
        .is_none_or(|p| p.modules.contains(module))
}

/// A stage cannot expand its live parent's installation. Use the same resolved request scope
/// as the actual owner. Missing scope cannot select an unrestricted profile on a configured host.
fn available(
    h: &RequestContext,
    includes_selection: impl Fn(&plan::Contributions) -> bool,
) -> bool {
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
    available(h, |p| p.modules.contains(module))
}

pub(crate) fn operation_available(h: &RequestContext, name: &str) -> bool {
    available(h, |p| p.operations.contains(name))
}

/// A trigger remains selectable while any installed producer supplies it. Unknown and app
/// events still go through their existing validators. This never discards queued deliveries.
static EVENT_OWNERS: LazyLock<BTreeMap<&'static str, BTreeSet<&'static str>>> =
    LazyLock::new(|| {
        let mut owners = BTreeMap::<_, BTreeSet<_>>::new();
        for (name, module) in COMPILED.iter() {
            for file in &module.events {
                let (kind, _) = file.rsplit_once(".v").expect("versioned event contract");
                owners.entry(kind).or_default().insert(name.as_str());
            }
        }
        owners
    });

pub(crate) fn event_available(h: &RequestContext, kind: &str) -> bool {
    PROFILES.is_empty()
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
    if PROFILES.is_empty() {
        return;
    }
    let disabled: Vec<_> = COMPILED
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
        assert!(parse(&serde_json::to_vec(&[entry(&["b2b", "studio"])]).unwrap()).is_err());
        let mut stale = one;
        stale["project"]["lockSha256"] = json!("0".repeat(64));
        assert!(parse(&serde_json::to_vec(&[stale]).unwrap()).is_err());
        assert!(parse(b"[]").is_err());
    }
}
