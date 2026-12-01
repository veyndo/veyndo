//! Product feed routes: the Studio feed endpoints under the catalog rights and the signed public file that shopping surfaces pull.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::{get, post};
use veyndo_catalog::http::feeds;

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/feeds",
            &[("GET", "catalog.read"), ("POST", "catalog.write")],
            get(feeds::list).post(feeds::create),
        )
        .secure_route(
            "/api/merchant/feeds/{id}",
            &[
                ("GET", "catalog.read"),
                ("PUT", "catalog.write"),
                ("DELETE", "catalog.write"),
            ],
            get(feeds::detail).put(feeds::save).delete(feeds::remove),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/items",
            &[("GET", "catalog.read")],
            get(feeds::items),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/products",
            &[("GET", "catalog.read"), ("PUT", "catalog.write")],
            get(feeds::decisions).put(feeds::decide),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/export",
            &[("GET", "catalog.read")],
            get(feeds::export),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/sync",
            &[("POST", "catalog.write")],
            post(feeds::sync),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/rotate",
            &[("POST", "catalog.write")],
            post(feeds::rotate),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/enrich",
            &[("POST", "catalog.write")],
            post(feeds::enrich),
        )
        .secure_route(
            "/api/merchant/feeds/{id}/suggestions",
            &[("GET", "catalog.read"), ("PUT", "catalog.write")],
            get(feeds::suggestions).put(feeds::decide_suggestion),
        )
        .route("/feeds/{tenant}/{id}/{token}", get(feeds::file))
}
