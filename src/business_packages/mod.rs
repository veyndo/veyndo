//! The business of a shop as a signed package for another installation: what leaves and what holds it back, the files a
//! Git repository can keep, and what a private sandbox of the receiving shop takes over after a person approved every
//! permission, price, address, statement of an app contract and source of a page. The format belongs to
//! `veyndo_host::business_package`, the lists of what may leave to `veyndo_core::document_release` and the writing to the
//! release chain of the studio component.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_path_to_error::Segment;
use veyndo_core::{Error, Result};
mod export;
mod import;
mod inputs;
mod leaving;
mod origin;
mod pages;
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

/// Reads a request about a business. The refusal names the place that says something else than it should, and what.
fn understood<T: DeserializeOwned>(asked: Value) -> Result<T> {
    serde_path_to_error::deserialize(asked).map_err(|wrong| {
        let steps = wrong.path().iter().filter_map(|step| match step {
            Segment::Seq { index } => Some(index.to_string()),
            Segment::Map { key } => Some(key.replace('~', "~0").replace('/', "~1")),
            Segment::Enum { variant } => Some(variant.clone()),
            Segment::Unknown => None,
        });
        let place: String = steps.map(|step| format!("/{step}")).collect();
        let named = if place.is_empty() {
            "The request"
        } else {
            &place
        };
        let told = excerpt(&wrong.inner().to_string());
        Error::validation(&place, format!("{named} is not valid: {told}"))
    })
}

/// The start and the end of a long text. What stands at a place comes first, and what belongs there last.
fn excerpt(text: &str) -> String {
    const SIDE: usize = 120;
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 2 * SIDE {
        return text.to_owned();
    }
    let side = |part: &[char]| part.iter().collect::<String>();
    let (start, end) = (&chars[..SIDE], &chars[chars.len() - SIDE..]);
    format!("{} … {}", side(start), side(end))
}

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
            "/api/business-packages/pages",
            &[("GET", "channels.read"), ("POST", "channels.manage")],
            get(pages::list_http).post(pages::build_http),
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
