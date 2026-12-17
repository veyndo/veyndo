//! Host-owned, immutable native installations for this process. No request may choose its own lock.
use super::{COMPILED, Check, plan};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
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
            if !selected.modules.contains(name) && name != "b2b" {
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

/// Run after migration, before any worker or HTTP listener. Fail closed on unavailable storage.
pub(crate) async fn prepare(a: &App) {
    for (shop, profile) in PROFILES.iter() {
        if !profile.modules.contains("b2b") {
            let unused = scoped(Scope::Tenant(shop.clone()), crate::b2b::unused(a, shop))
                .await
                .expect("Cannot check existing B2B obligations");
            assert!(unused, "{shop}: keep B2B installed for existing companies");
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

pub(crate) fn require(h: &RequestContext, module: &str) -> Result<()> {
    if !module_available(h, module) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Module is not installed for this project".into(),
        ));
    }
    Ok(())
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
