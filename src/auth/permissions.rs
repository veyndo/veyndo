//! Fine-grained workspace overrides. Owners retain control; delegates cannot grant rights they lack.
pub(crate) use veyndo_identity::allowed;
pub(crate) use veyndo_identity::http::access::{revoke_invite, revoke_session, sessions};

/// Project the effective menu rights without modifying stored grants or role definitions.
pub(crate) async fn access(
    h: veyndo_core::RequestContext,
) -> veyndo_core::Result<axum::Json<serde_json::Value>> {
    let mut result = veyndo_identity::http::access::access(h.clone()).await?;
    if !crate::project::module_available(&h, "b2b") {
        for key in ["permissions", "available"] {
            if let Some(scopes) = result
                .0
                .get_mut(key)
                .and_then(serde_json::Value::as_array_mut)
            {
                scopes.retain(|s| !s.as_str().is_some_and(|s| s.starts_with("b2b.")));
            }
        }
    }
    crate::project::project_surface(&h, &mut result.0);
    Ok(result)
}
