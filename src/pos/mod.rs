//! Authenticated POS adapters reuse the native catalog/cart/checkout/receipt and durable event owners.
#[cfg(feature = "pos")]
use crate::auth::SecureRoutes;
use crate::foundation::App;
#[cfg(feature = "pos")]
use axum::Router;
#[cfg(feature = "pos")]
use axum::routing::get;
#[cfg(feature = "pos")]
use axum::routing::post;
#[cfg(feature = "pos")]
mod config;
#[cfg(feature = "pos")]
pub(crate) use veyndo_pos::service::discount::apply as adjust_quote;
#[cfg(feature = "pos")]
mod gateway;
#[cfg(feature = "pos")]
mod register_host;
#[cfg(feature = "pos")]
mod schema;
#[cfg(feature = "pos")]
mod settlement;
#[cfg(feature = "pos")]
pub(crate) use config::configure;
#[cfg(feature = "pos")]
pub(crate) use gateway::invoke;
#[cfg(feature = "pos")]
pub(crate) use schema::CAPABILITIES;
#[cfg(feature = "pos")]
pub(crate) use schema::schema;
#[cfg(feature = "pos")]
pub(crate) use settlement::{check_locked, payment_captured, settle, validate_settlement};
/// Any register, including an inactive one, may have existing sales and receipts.
pub(crate) async fn unused(a: &App, tenant: &str) -> veyndo_core::Result<bool> {
    if !crate::project::process_includes("shop")
        && crate::migrations::channels_absent(&mut *a.db.begin().await?).await?
    {
        return Ok(true);
    }
    Ok(
        veyndo_marketing::store::pos_channels::channels(&a.core, tenant)
            .await?
            .is_empty(),
    )
}

#[cfg(feature = "pos")]
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/pos/channels",
            &[("GET", "pos.use")],
            get(gateway::channels),
        )
        .secure_route(
            "/api/pos/{channel}/{operation}",
            &[("POST", "pos.use")],
            post(gateway::route),
        )
}
#[cfg(feature = "pos")]
pub(crate) use veyndo_pos::service::guard::cart as guard_cart;

#[cfg(not(feature = "pos"))]
mod absent;
#[cfg(not(feature = "pos"))]
pub(crate) use absent::*;
