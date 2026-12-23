//! Private cloned shops live in the studio component; the server registers their routes and lends the release port.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::Path;
use axum::extract::State;
use axum::routing::get;
use axum::routing::post;
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
mod release_host;
pub(crate) mod tools;
pub(crate) use release_host::Releases;
pub(crate) use veyndo_core::store::environments::live_parent as parent_conn;
pub(crate) use veyndo_studio::service::staging::snapshot;
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/environments",
            &[
                ("GET", "environments.read"),
                ("POST", "environments.manage"),
            ],
            get(veyndo_studio::service::staging::list).post(create),
        )
        .secure_route(
            "/api/environments/{id}/diff",
            &[("GET", "environments.read")],
            get(diff),
        )
        .secure_route(
            "/api/environments/{id}/release",
            &[("POST", "environments.manage")],
            post(release).layer(DefaultBodyLimit::max(
                veyndo_studio::service::staging::REQUEST,
            )),
        )
        .secure_route(
            "/api/releases",
            &[("POST", "environments.manage")],
            post(record),
        )
        .secure_route(
            "/api/releases/{id}",
            &[("GET", "environments.read")],
            get(veyndo_studio::service::staging::contents),
        )
        .secure_route(
            "/api/releases/{id}/take-back/review",
            &[("POST", "environments.manage")],
            post(review_take_back).layer(DefaultBodyLimit::max(
                veyndo_studio::service::staging::REQUEST,
            )),
        )
        .secure_route(
            "/api/releases/{id}/take-back",
            &[("POST", "environments.manage")],
            post(take_back).layer(DefaultBodyLimit::max(
                veyndo_studio::service::staging::REQUEST,
            )),
        )
}
pub(crate) async fn live(a: &App, h: &RequestContext) -> Result<String> {
    veyndo_studio::service::staging::live(a, h).await
}
pub(crate) async fn owned(a: &App, live: &str, stage: &str) -> Result<Value> {
    veyndo_studio::service::staging::owned(a, live, stage).await
}
async fn diff(State(a): State<App>, h: RequestContext, id: Path<String>) -> Result<Json<Value>> {
    veyndo_studio::service::staging::diff(&Releases(&a), h, id).await
}
async fn create(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_studio::service::staging::create(&Releases(&a), h, v).await?,
    ))
}
pub(crate) async fn create_preview(
    a: &App,
    h: &RequestContext,
    name: &str,
    actor: &str,
) -> Result<Value> {
    veyndo_studio::service::staging::create_preview(&Releases(a), h.clone(), name, actor).await
}
async fn record(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_studio::service::staging::record(&Releases(&a), h).await?,
    ))
}
async fn release(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_studio::service::staging::release(&Releases(&a), h, id, v).await?,
    ))
}
async fn review_take_back(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_studio::service::staging::review_take_back(&Releases(&a), h, id, v).await?,
    ))
}
async fn take_back(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_studio::service::staging::take_back(&Releases(&a), h, id, v).await?,
    ))
}
