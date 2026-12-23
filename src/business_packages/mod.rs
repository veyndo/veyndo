//! The business of a shop as a signed package for another installation: what leaves and what holds it back, the files a
//! Git repository can keep, and what a private sandbox of the receiving shop takes over after a person approved every
//! permission, price and address. The format belongs to `veyndo_host::business_package`, the lists of what may leave to
//! `veyndo_core::document_release` and the writing to the release chain of the studio component.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
mod export;
mod import;
mod inputs;
mod leaving;
mod origin;
mod review;
mod selection;
mod signing;
mod tools;
mod units;
mod upgrade;
pub(crate) use signing::sign;
pub(crate) use tools::{OPERATIONS, call, owns, permission, schema};
use veyndo_host::business_package::BYTES;

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

/// The decisions about the units of one business.
const DECISIONS: usize = 4 * 1024 * 1024;
/// The files of a package as JSON, in which every line break and quotation mark takes two bytes.
const FILES: usize = BYTES / 2 * 3;

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/business-packages",
            &[("GET", "environments.read")],
            get(export::list),
        )
        .secure_route(
            "/api/business-packages/preview",
            &[("POST", "environments.manage")],
            post(export::preview_http).layer(DefaultBodyLimit::max(DECISIONS)),
        )
        .secure_route(
            "/api/business-packages/export",
            &[("POST", "environments.manage")],
            post(export::export_http).layer(DefaultBodyLimit::max(DECISIONS)),
        )
        .secure_route(
            "/api/environments/{id}/package",
            &[("POST", "environments.manage")],
            post(import::import_http).layer(DefaultBodyLimit::max(FILES)),
        )
        .secure_route(
            "/api/environments/{id}/package/review",
            &[("POST", "environments.manage")],
            post(review::review_http).layer(DefaultBodyLimit::max(FILES)),
        )
}
