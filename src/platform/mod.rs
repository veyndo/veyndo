//! Global SaaS control plane: operator-only aggregate statistics and audited shop provisioning.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::get;
use axum::routing::post;
mod auth;
mod bootstrap;
mod feeds;
pub(crate) use bootstrap::bootstrap_operator;
mod ai;
mod cache;
mod capacity;
mod infrastructure;
mod lifecycle;
mod metrics;
mod outbox;
mod quotas;
mod resources;
mod risk;
mod route_metrics;
mod shop_detail;
pub(crate) use lifecycle::admit;
mod provision;
mod quality;
mod statements;
pub(crate) use auth::authenticate;
use veyndo_shop::http::operator_session::{audit, session};
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/platform/session",
            &[("GET", "platform")],
            get(session),
        )
        .secure_route(
            "/api/platform/overview",
            &[("GET", "platform")],
            get(metrics::overview),
        )
        .secure_route(
            "/api/platform/shops",
            &[("GET", "platform"), ("POST", "platform")],
            get(metrics::shops).post(provision::create),
        )
        .secure_route(
            "/api/platform/shops/{id}",
            &[("GET", "platform")],
            get(shop_detail::detail),
        )
        .secure_route(
            "/api/platform/shops/{id}/status",
            &[("POST", "platform")],
            post(lifecycle::change),
        )
        .secure_route(
            "/api/platform/shops/{id}/quotas",
            &[("GET", "platform"), ("PUT", "platform")],
            get(quotas::get).put(quotas::save),
        )
        .secure_route(
            "/api/platform/shops/{id}/rate-limits",
            &[("GET", "platform"), ("PUT", "platform")],
            get(quotas::rate_limits).put(quotas::save_rate_limits),
        )
        .secure_route(
            "/api/platform/ai",
            &[("GET", "platform"), ("PUT", "platform")],
            get(ai::get).put(ai::save),
        )
        .secure_route(
            "/api/platform/ai/test",
            &[("POST", "platform")],
            post(ai::test),
        )
        .secure_route(
            "/api/platform/infrastructure",
            &[("GET", "platform")],
            get(infrastructure::snapshot),
        )
        .secure_route(
            "/api/platform/metrics",
            &[("GET", "platform")],
            get(route_metrics::metrics),
        )
        .secure_route(
            "/api/platform/feeds",
            &[("GET", "platform")],
            get(feeds::snapshot),
        )
        .secure_route(
            "/api/platform/outbox",
            &[("GET", "platform")],
            get(outbox::snapshot),
        )
        .secure_route(
            "/api/platform/outbox/{tenant}/{id}/replay",
            &[("POST", "platform")],
            post(outbox::replay),
        )
        .secure_route(
            "/api/platform/risk",
            &[("GET", "platform")],
            get(risk::snapshot),
        )
        .secure_route(
            "/api/platform/outbox/{tenant}/replay",
            &[("POST", "platform")],
            post(outbox::replay_shop),
        )
        .secure_route(
            "/api/platform/backlogs",
            &[("GET", "platform")],
            get(outbox::backlogs),
        )
        .secure_route(
            "/api/platform/operations",
            &[("GET", "platform")],
            get(veyndo_shop::http::operator_operations::overview),
        )
        .secure_route(
            "/api/platform/capacity",
            &[("GET", "platform")],
            get(capacity::snapshot),
        )
        .secure_route(
            "/api/platform/statements",
            &[("GET", "platform")],
            get(statements::snapshot),
        )
        .secure_route(
            "/api/platform/quality",
            &[("GET", "platform")],
            get(quality::snapshot),
        )
        .secure_route(
            "/api/platform/shops/{id}/cache/purge",
            &[("POST", "platform")],
            post(cache::purge),
        )
        .secure_route("/api/platform/audit", &[("GET", "platform")], get(audit))
}
