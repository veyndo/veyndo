//! The automation catalogue is owned by the marketing component; the server registers its routes.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::get;
use axum::routing::post;
pub(super) use veyndo_marketing::http::catalog::import;
pub(super) async fn catalog(
    state: axum::extract::State<veyndo_core::State>,
    h: veyndo_core::RequestContext,
) -> veyndo_core::Result<axum::Json<serde_json::Value>> {
    let mut response = veyndo_marketing::http::catalog::catalog(state, h.clone()).await?;
    if let Some(events) = response
        .0
        .get_mut("events")
        .and_then(serde_json::Value::as_array_mut)
    {
        events.retain(|v| {
            v.as_str()
                .is_some_and(|kind| crate::project::event_available(&h, kind))
        });
    }
    Ok(response)
}
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/automation/catalog",
            &[("GET", "automation.read")],
            get(catalog),
        )
        .secure_route(
            "/api/automation/import-condition",
            &[("POST", "automation.manage")],
            post(import),
        )
}
