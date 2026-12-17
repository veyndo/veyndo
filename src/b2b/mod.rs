//! Native modular company procurement; protocol-specific EDI adapters remain in their app packages.
#[cfg(feature = "b2b")]
use crate::auth::SecureRoutes;
use crate::foundation::App;
#[cfg(feature = "b2b")]
use axum::Router;
#[cfg(feature = "b2b")]
use axum::routing::get;
#[cfg(feature = "b2b")]
use axum::routing::post;
#[cfg(feature = "b2b")]
mod access;
#[cfg(feature = "b2b")]
mod contract;
#[cfg(feature = "b2b")]
mod gateway;
#[cfg(feature = "b2b")]
pub(crate) use contract::{CAPABILITIES, permission, schema};
#[cfg(feature = "b2b")]
mod orders;
#[cfg(feature = "b2b")]
mod organization;
#[cfg(feature = "b2b")]
pub(crate) use organization::save as restore_configuration;
#[cfg(feature = "b2b")]
mod purchase;
#[cfg(feature = "b2b")]
pub(crate) use access::guard;
#[cfg(feature = "b2b")]
pub(crate) use gateway::invoke;
#[cfg(feature = "b2b")]
pub(crate) use purchase::preview;
/// Keep the entire module active for existing companies, even when no purchase is currently open.
pub(crate) async fn unused(a: &App, tenant: &str) -> veyndo_core::Result<bool> {
    if !crate::project::process_includes("b2b") {
        let mut tx = a.db.begin().await?;
        if crate::migrations::procurement_absent(&mut tx).await? {
            return Ok(true);
        }
    }
    references::unused(&a.core, tenant).await
}

#[cfg(feature = "b2b")]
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

#[cfg(feature = "b2b")]
pub(crate) use veyndo_b2b::store::{catalog, references};
#[cfg(not(feature = "b2b"))]
mod absent;
#[cfg(not(feature = "b2b"))]
// Only the owner's read-only migration guards survive removal of the service.
#[path = "../../components/b2b/src/store/references.rs"]
pub(crate) mod references;
#[cfg(not(feature = "b2b"))]
pub(crate) use absent::*;
