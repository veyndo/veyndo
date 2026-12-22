//! Resolve the current credential and membership once; bootstrap and sandbox checks share the same boundary.
use super::{credentials, permissions, resolve_identity_channel};
use crate::foundation::App;
use axum::http::StatusCode;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::shop_scope::tenant;
use veyndo_identity::store::credentials::Identity;
fn denied(message: &str) -> Error {
    Error(StatusCode::FORBIDDEN, message.into())
}
fn environment_allowed(parent: Option<&str>, path: &str) -> Result<()> {
    if parent.is_some()
        && ["/api/workspace", "/api/environments", "/api/releases"]
            .iter()
            .any(|live| path.starts_with(live))
    {
        return Err(denied(
            "Manage membership and environments in the live workspace",
        ));
    }
    Ok(())
}
pub(super) async fn resolve(
    a: &App,
    h: &mut RequestContext,
    path: &str,
    protected: bool,
) -> Result<Option<i64>> {
    let selected = header(h, "x-tenant").map(str::to_string);
    let token = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::to_string);
    let Some(token) = token else {
        if selected.is_some()
            || path.starts_with("/store-api/")
            || path.starts_with("/ucp/")
            || path == "/mcp"
            || path.starts_with("/webhooks/")
        {
            ensure_access(a, h).await?;
        }
        let parent = h.access.as_ref().and_then(|s| s.parent.as_deref());
        environment_allowed(parent, path)?;
        if protected
            || parent.is_some()
                && (path.starts_with("/store-api/")
                    || path.starts_with("/api/")
                    || path.starts_with("/ucp/")
                    || path == "/mcp")
        {
            return Err(Error(
                StatusCode::UNAUTHORIZED,
                "Merchant login required".into(),
            ));
        }
        return Ok(None);
    };
    if credentials::bootstrap_matches(&token, &a.identity.bootstrap_token) {
        if !crate::runtime_config::get().allow_bootstrap {
            return Err(Error(
                StatusCode::UNAUTHORIZED,
                "Personal merchant session required".into(),
            ));
        }
        let t = tenant(h)?;
        let private = veyndo_studio::store::workspaces::is_personal_preview(a, &t).await?;
        if private {
            return Err(denied("Personal preview requires its owner session"));
        }
        ensure_access(a, h).await?;
        let access = h.access.as_ref().expect("Admission snapshot loaded");
        h.tenant_status = access.status.clone();
        environment_allowed(access.parent.as_deref(), path)?;
        h.principal.user = Some("bootstrap".into());
        h.principal.role = Some("owner".into());
        h.principal.tenant = Some(t);
        return Ok(None);
    }
    let channel_id = crate::marketing::channel_id(h).to_owned();
    let identity =
        resolve_identity_channel(a, &token, selected.as_deref(), Some(&channel_id)).await?;
    if identity.simulated {
        if !open_to_simulated_roles(path) {
            return Err(denied("A simulated identity has no account of its own"));
        }
        return admit_simulated(h, identity, channel_id);
    }
    if identity
        .preview_owner
        .as_ref()
        .is_some_and(|owner| owner != &identity.user || identity.preview_valid != Some(true))
    {
        return Err(denied(
            "This preview belongs to another user or has expired; run the app again",
        ));
    }
    if let Some(app) = &identity.app {
        let prefix = format!("/api/apps/{app}/core/");
        if !path.starts_with(&prefix) || identity.parent.is_some() {
            return Err(denied(
                "App credential may call only its own live core callback interface",
            ));
        }
        h.principal.app = Some(app.clone());
        h.principal.app_permissions = identity.app_permissions.as_ref().map(|v| v.to_string());
    }
    let chosen = identity.tenant.unwrap_or_default();
    environment_allowed(identity.parent.as_deref(), path)?;
    let scope = identity.parent.clone().unwrap_or_else(|| chosen.clone());
    if identity.scopes.is_some() && scope != identity.default {
        return Err(denied("Integration key is bound to one workspace"));
    }
    let member = identity
        .members
        .iter()
        .find(|m| m.tenant == scope)
        .ok_or(denied("No active membership in this workspace"))?;
    h.insert(
        "x-tenant",
        chosen.parse().map_err(|_| bad("Invalid tenant"))?,
    );
    // Hosted proxies retain their original mount snapshot. Personal identity still
    // uses the freshly read membership/status and channel, never a cross-request cache.
    if h.access.is_none() {
        h.access = Some(std::sync::Arc::new(
            crate::performance::access_snapshot::AccessSnapshot {
                tenant: chosen.clone(),
                channel_id,
                exists: identity.status.is_some(),
                parent: identity.parent.clone(),
                status: identity.status.clone(),
                channel: identity.channel,
                mount: None,
            },
        ));
    }
    h.principal.personal_session = identity.scopes.is_none() && identity.app.is_none();
    h.principal.agent_key = identity.agent_key;
    h.principal.tenant = Some(chosen);
    h.principal.user = Some(identity.user);
    h.principal.role = Some(member.role.clone());
    h.tenant_status = identity.status;
    h.principal.permissions =
        (!member.permissions.is_null()).then(|| member.permissions.to_string());
    if let Some(scopes) = identity.scopes {
        let allowed: Vec<_> = scopes
            .into_iter()
            .filter(|s| permissions::allowed(h, s))
            .collect();
        h.principal.permissions = Some(json!(allowed).to_string());
        h.principal.role = Some("admin".into());
    }
    Ok(identity.key_expiry)
}

/// The interfaces a business runs on. Accounts, workspaces, assistants and simulations belong to people.
fn open_to_simulated_roles(path: &str) -> bool {
    path == "/mcp"
        || ["/store-api/", "/api/merchant/", "/api/b2b/"]
            .iter()
            .any(|interface| path.starts_with(interface))
}

/// A simulated role works in its own private sandbox and nowhere else. A staff role holds exactly the rights
/// listed for it. A storefront visitor passes the sandbox's door and stays anonymous: what it may do is
/// decided by its customer session, as in a public shop.
fn admit_simulated(
    h: &mut RequestContext,
    identity: Identity,
    channel_id: String,
) -> Result<Option<i64>> {
    let shop = identity.tenant.unwrap_or_default();
    if identity.parent.is_none() || identity.preview_owner.is_some() || shop != identity.default {
        return Err(denied("A simulated identity works only in its own sandbox"));
    }
    h.insert("x-tenant", shop.parse().map_err(|_| bad("Invalid tenant"))?);
    h.access = Some(std::sync::Arc::new(
        crate::performance::access_snapshot::AccessSnapshot {
            tenant: shop.clone(),
            channel_id,
            exists: identity.status.is_some(),
            parent: identity.parent,
            status: identity.status.clone(),
            channel: identity.channel,
            mount: None,
        },
    ));
    h.tenant_status = identity.status;
    if let Some(rights) = identity.scopes {
        h.principal.tenant = Some(shop);
        h.principal.user = Some(identity.user);
        h.principal.role = Some("admin".into());
        h.principal.permissions = Some(json!(rights).to_string());
    }
    Ok(identity.key_expiry)
}

// Identity remains uncached. This only reuses the same request's authoritative shop/channel read.
async fn ensure_access(a: &App, h: &mut RequestContext) -> Result<()> {
    if h.access.as_ref().is_some_and(|s| {
        crate::performance::access_snapshot::matches(s, h)
            && s.channel_id == crate::marketing::channel_id(h)
    }) {
        return Ok(());
    }
    let t = tenant(h)?;
    h.access = Some(
        crate::performance::access_snapshot::load(a, None, &t, crate::marketing::channel_id(h))
            .await?,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_roles_reach_the_interfaces_of_a_business_only() {
        for open in [
            "/mcp",
            "/store-api/checkout/order",
            "/api/merchant/products",
            "/api/b2b/quote.offer",
        ] {
            assert!(open_to_simulated_roles(open), "{open}");
        }
        for closed in [
            "/api/auth/session",
            "/api/workspace/members",
            "/api/environments",
            "/api/agent/scenario-businesses",
            "/api/personal-agents",
            "/api/apps/example",
            "/mcp/other",
            "/api/merchantish",
        ] {
            assert!(!open_to_simulated_roles(closed), "{closed}");
        }
    }
}
