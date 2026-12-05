//! R5 extensibility routes: custom types and values, webhook subscriptions, bulk exports and OAuth client credentials, each served by its owning component.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::{get, post};
pub(crate) mod custom_fields;

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/custom-types",
            &[("GET", "read"), ("POST", "developer.manage")],
            get(custom_fields::list_types).post(custom_fields::create_type),
        )
        .secure_route(
            "/api/merchant/custom-types/{id}",
            &[
                ("GET", "read"),
                ("PUT", "developer.manage"),
                ("DELETE", "developer.manage"),
            ],
            get(custom_fields::get_type)
                .put(custom_fields::update_type)
                .delete(custom_fields::delete_type),
        )
        .secure_route(
            "/api/merchant/custom-fields/{resource}",
            &[("GET", "read")],
            get(custom_fields::search),
        )
        .secure_route(
            "/api/merchant/custom-fields/{resource}/{id}",
            &[("GET", "read"), ("PUT", "read")],
            get(custom_fields::get_values).put(custom_fields::set_values),
        )
        .merge(webhooks())
        .merge(exports())
        .merge(oauth())
}

/// Webhook subscriptions without an app (apps component).
fn webhooks() -> Router<App> {
    use veyndo_app_platform::http::webhook_subscriptions as w;
    Router::new()
        .secure_route(
            "/api/merchant/webhooks",
            &[("GET", "developer.read"), ("POST", "developer.manage")],
            get(w::list).post(w::create),
        )
        .secure_route(
            "/api/merchant/webhooks/{id}",
            &[
                ("GET", "developer.read"),
                ("PUT", "developer.manage"),
                ("DELETE", "developer.manage"),
            ],
            get(w::detail).put(w::update).delete(w::remove),
        )
        .secure_route(
            "/api/merchant/webhooks/{id}/rotate-secret",
            &[("POST", "developer.manage")],
            post(w::rotate),
        )
        .secure_route(
            "/api/merchant/webhooks/{id}/test",
            &[("POST", "developer.manage")],
            post(w::test),
        )
        .secure_route(
            "/api/merchant/webhooks/{id}/deliveries",
            &[("GET", "developer.read")],
            get(w::deliveries),
        )
        .secure_route(
            "/api/merchant/webhooks/{id}/deliveries/{event}/replay",
            &[("POST", "developer.manage")],
            post(w::replay),
        )
}

/// Bulk exports on the import job pipeline (studio component).
fn exports() -> Router<App> {
    use veyndo_studio::http::bulk_exports as e;
    Router::new()
        .secure_route(
            "/api/merchant/exports",
            &[("GET", "read"), ("POST", "read")],
            get(e::list).post(e::create),
        )
        .secure_route(
            "/api/merchant/exports/{id}",
            &[("GET", "read")],
            get(e::detail),
        )
        .secure_route(
            "/api/merchant/exports/{id}/download",
            &[("GET", "read")],
            get(e::download),
        )
        .secure_route(
            "/api/merchant/exports/{id}/cancel",
            &[("POST", "read")],
            post(e::cancel),
        )
}

/// OAuth 2.0 client credentials (identity component); the token endpoint authenticates the client itself.
fn oauth() -> Router<App> {
    use veyndo_identity::http::oauth_clients as o;
    Router::new()
        .secure_route(
            "/api/workspace/oauth-clients",
            &[("GET", "team.manage"), ("POST", "team.manage")],
            get(o::list).post(o::create),
        )
        .secure_route(
            "/api/workspace/oauth-clients/{id}",
            &[("DELETE", "team.manage")],
            axum::routing::delete(o::revoke),
        )
        .secure_route(
            "/api/workspace/oauth-clients/{id}/rotate",
            &[("POST", "team.manage")],
            post(o::rotate),
        )
        .secure_route("/api/oauth/token", &[("POST", "public")], post(o::token))
}
