//! Capabilities a shop shares with the other shops of this installation: the routes of the shop that offers one and of
//! the shop that takes one over. The catalogue, its rules and its rows belong to the apps component; this module joins
//! them with the owners of flows, business models and the records a document may not carry away.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
pub(crate) mod index;
pub(crate) mod languages;
mod offers;
pub(crate) mod own_values;
pub(crate) mod search;
mod sources;
mod takeover;

/// A card and the decisions about every field of one document.
const DECISIONS: usize = 256 * 1024;

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/shared-capabilities",
            &[("GET", "apps.read"), ("POST", "apps.manage")],
            get(offers::list)
                .post(offers::offer)
                .layer(DefaultBodyLimit::max(DECISIONS)),
        )
        .secure_route(
            "/api/shared-capabilities/sources",
            &[("GET", "apps.manage")],
            get(offers::sources),
        )
        .secure_route(
            "/api/shared-capabilities/preview",
            &[("POST", "apps.manage")],
            post(offers::preview).layer(DefaultBodyLimit::max(DECISIONS)),
        )
        .secure_route(
            "/api/shared-capabilities/reviews",
            &[("POST", "apps.manage")],
            post(offers::review),
        )
        .secure_route(
            "/api/shared-capabilities/{id}",
            &[("GET", "apps.read")],
            get(takeover::detail),
        )
        .secure_route(
            "/api/shared-capabilities/{id}/withdraw",
            &[("POST", "apps.manage")],
            post(offers::withdraw),
        )
        .secure_route(
            "/api/shared-capabilities/{id}/take",
            &[("POST", "developer.manage")],
            post(takeover::take),
        )
}
