//! Native modular company procurement; protocol-specific EDI adapters remain in their app packages.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::get;
use axum::routing::post;
mod access;
mod catalog;
mod contract;
mod gateway;
pub(crate) use contract::{CAPABILITIES, permission, schema};
mod orders;
mod organization;
pub(crate) use organization::save as restore_configuration;
mod purchase;
pub(crate) use access::{guard, guard_conn, identity, surface_context};
pub(crate) use catalog::scope as catalog_scope;
pub(crate) use gateway::invoke;
pub(crate) use purchase::preview;
/// Keep the entire module active for existing companies, even when no purchase is currently open.
pub(crate) async fn unused(a: &App, tenant: &str) -> veyndo_core::Result<bool> {
    Ok(organization::list(&a.core, tenant).await?.is_empty())
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/b2b/{operation}",
            &[("POST", "read")],
            post(gateway::admin),
        )
        .route("/store-api/b2b/{operation}", post(gateway::customer))
        .route(
            "/store-api/b2b/units/{unit}/orders/{id}/receipts/{receipt}/pdf",
            get(orders::receipt),
        )
}
