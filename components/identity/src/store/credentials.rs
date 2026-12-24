//! Resolves a bearer credential once: the person or app behind it, its workspace memberships and the selected shop.
use serde_json::Value;
use veyndo_core::access::ChannelSnapshot;
use veyndo_core::{Error, Result, State, StatusCode, bad, hash};

#[derive(serde::Deserialize)]
pub struct Member {
    pub tenant: String,
    pub role: String,
    pub permissions: Value,
}
pub struct Identity {
    pub user: String,
    pub default: String,
    pub scopes: Option<Vec<String>>,
    pub app: Option<String>,
    pub app_permissions: Option<Value>,
    pub agent_key: Option<String>,
    pub key_expiry: Option<i64>,
    /// A role of a simulated business: valid in the sandbox named by `default` and nowhere else.
    pub simulated: bool,
    pub tenant: Option<String>,
    pub parent: Option<String>,
    pub preview_owner: Option<String>,
    pub preview_valid: Option<bool>,
    pub status: Option<String>,
    pub members: Vec<Member>,
    pub channel: Option<ChannelSnapshot>,
}
/// The credential snapshot `identity.sql` returns, checked against the schema at compile time.
struct IdentityRow {
    user_id: String,
    default_tenant: String,
    scopes: Option<Value>,
    app_id: Option<String>,
    package_digest: Option<String>,
    app_permissions: Option<Value>,
    agent_key: Option<String>,
    key_expiry: Option<i64>,
    simulated: bool,
    tenant: Option<String>,
    memberships: Value,
}
pub async fn resolve_identity(a: &State, token: &str, selected: Option<&str>) -> Result<Identity> {
    resolve_identity_channel(a, token, selected, None).await
}
pub async fn resolve_identity_channel(
    a: &State,
    token: &str,
    selected: Option<&str>,
    channel: Option<&str>,
) -> Result<Identity> {
    veyndo_runtime::tenant_scope::scoped(veyndo_runtime::tenant_scope::Scope::System, async {
        let mut tx = a.db.begin_read_snapshot().await?;
        let r = sqlx::query_file_as!(IdentityRow, "src/store/identity.sql", hash(token), selected)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Error(
                StatusCode::UNAUTHORIZED,
                "Session or integration key expired or invalid".into(),
            ))?;
        if let Some(app_id) = r.app_id.as_deref() {
            let matched = match r.package_digest.as_deref() {
                Some(digest) => {
                    crate::ports::identity_scope()?
                        .package_matches_digest(&mut tx, &r.default_tenant, app_id, digest)
                        .await?
                }
                None => false,
            };
            if !matched {
                return Err(Error(
                    StatusCode::UNAUTHORIZED,
                    "Session or integration key expired or invalid".into(),
                ));
            }
        }
        let (parent, preview_owner, preview_valid, status, channel_snapshot) =
            if let Some(t) = r.tenant.as_deref() {
                let scope =
                    veyndo_core::store::environments::resolve_preview_access(&mut *tx, t).await?;
                let ch_snap = match channel {
                    Some(ch) => {
                        crate::ports::identity_scope()?
                            .sales_channel(&mut tx, t, ch)
                            .await?
                    }
                    None => None,
                };
                match scope {
                    Some(s) => (
                        s.parent,
                        s.preview_owner,
                        s.preview_valid,
                        Some(s.status),
                        ch_snap,
                    ),
                    None => (None, None, None, None, ch_snap),
                }
            } else {
                (None, None, None, None, None)
            };
        let scopes = r.scopes;
        Ok(Identity {
            user: r.user_id,
            app: r.app_id,
            app_permissions: r.app_permissions,
            agent_key: r.agent_key,
            key_expiry: r.key_expiry,
            simulated: r.simulated,
            default: r.default_tenant,
            tenant: r.tenant,
            parent,
            preview_owner,
            preview_valid,
            status,
            channel: channel_snapshot,
            scopes: scopes
                .map(serde_json::from_value)
                .transpose()
                .map_err(|_| bad("Invalid integration scopes"))?,
            members: serde_json::from_value(r.memberships)
                .map_err(|_| bad("Invalid membership grants"))?,
        })
    })
    .await
}
pub async fn resolve_credential(
    a: &State,
    token: &str,
) -> Result<(String, String, Option<Vec<String>>)> {
    let identity = resolve_identity(a, token, None).await?;
    // Callers grant instance rights to a person; a simulated role is nobody's account.
    if identity.simulated {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "A simulated identity works only in its own sandbox".into(),
        ));
    }
    Ok((identity.user, identity.default, identity.scopes))
}
