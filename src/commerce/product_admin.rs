//! The merchant product list and staged catalogue imports live in the studio component; the server registers them with product creation.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::{get, post};
use veyndo_studio::http::catalog_imports as imports;

pub(crate) use veyndo_studio::http::products::list_products;
pub(crate) fn product_admin_router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/products",
            &[("GET", "catalog.read"), ("POST", "catalog.write")],
            get(list_products).post(super::create_product),
        )
        .secure_route(
            "/api/merchant/catalog-imports",
            &[("GET", "catalog.read"), ("POST", "catalog.write")],
            get(imports::list).post(imports::create),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}",
            &[("GET", "catalog.read")],
            get(imports::get),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}/rows",
            &[("POST", "catalog.write")],
            post(imports::rows).layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}/validate",
            &[("POST", "catalog.write")],
            post(imports::validate),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}/publish",
            &[("POST", "catalog.write")],
            post(imports::publish),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}/cancel",
            &[("POST", "catalog.write")],
            post(imports::cancel),
        )
        .secure_route(
            "/api/merchant/catalog-imports/{id}/errors",
            &[("GET", "catalog.read")],
            get(imports::errors),
        )
}
