//! The Stripe payment provider hosted by the connector service: Connect onboarding, PaymentIntents with the Payment Element, ledger operations, webhooks, disputes, payouts, saved methods, delegated credentials and Terminal behind the provider-neutral payment RPC; the core owns the ledger.
pub mod account;
mod client;
pub mod config;
pub mod delegated;
pub mod disputes;
pub mod effects;
pub mod failure;
mod form;
pub mod intents;
pub mod methods;
pub mod money;
pub mod onboarding;
pub mod operations;
pub mod receipts;
pub mod rpc;
mod store;
pub mod terminal;
#[cfg(test)]
mod test_mode;
pub mod tokens;
pub mod ui;
pub mod webhooks;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use veyndo_connector_runtime::Store;

/// The path prefix of every Stripe route on the connector service.
pub const PREFIX: &str = "/payments/stripe";

/// The Stripe routes, mounted next to the connector's app gateway; configuration comes from `STRIPE_PAYMENTS`.
pub fn router(store: Store) -> Router {
    let state = rpc::Service {
        store,
        config: config::get(),
    };
    let r = |path: &str| format!("{PREFIX}{path}");
    Router::new()
        .route(&r("/v1/onboarding"), post(rpc::onboarding_route))
        .route(&r("/v1/payments/execute"), post(rpc::execute_route))
        .route(&r("/v1/payments/account"), post(rpc::account_route))
        .route(&r("/v1/terminal"), post(rpc::terminal_route))
        .route(&r("/webhooks/{environment}"), post(rpc::webhook_route))
        .route(&r("/checkout"), get(rpc::checkout_route))
        .route(&r("/checkout.js"), get(rpc::script_route))
        .route(&r("/session"), post(rpc::session_route))
        .route(&r("/confirm"), post(rpc::confirm_route))
        .route(&r("/go/{token}"), get(rpc::approval_route))
        .route(&r("/connect/oauth"), get(rpc::oauth_route))
        .route(&r("/connect/return"), get(rpc::return_route))
        .route(&r("/connect/{token}"), get(rpc::connect_route))
        // Stripe event payloads can exceed the gateway's 64 KiB action limit.
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(state)
}
