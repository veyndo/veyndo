//! Fine-grained workspace overrides. Owners retain control; delegates cannot grant rights they lack.
pub(crate) use veyndo_identity::allowed;
pub(crate) use veyndo_identity::http::access::{revoke_invite, revoke_session, sessions};

/// Project the effective menu rights without modifying stored grants or role definitions.
pub(crate) async fn access(
    h: veyndo_core::RequestContext,
) -> veyndo_core::Result<axum::Json<serde_json::Value>> {
    let mut result = veyndo_identity::http::access::access(h.clone()).await?;
    crate::project::project_access(&h, &mut result.0);
    Ok(result)
}
