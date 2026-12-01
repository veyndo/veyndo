//! Routes of the merchant risk workspace: the review queue and one assessment, the risk policy with its Rule Builder rules, and the review decision; the payments component owns rights, decisions, payment jobs and events.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Json;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use serde_json::Value;
use std::collections::HashMap;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_payments::service::risk;

pub(crate) async fn list(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    Ok(Json(
        risk::list(&a, &h, q.get("filter").map(String::as_str)).await?,
    ))
}

pub(crate) async fn read(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    Ok(Json(risk::read(&a, &h, &id).await?))
}

pub(crate) async fn settings(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(risk::settings(&a, &h).await?))
}

pub(crate) async fn save(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(risk::save_settings(&a, &h, &v).await?))
}

pub(crate) async fn review(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        risk::review(&a, &super::host::PaymentHost, &h, &id, &v).await?,
    ))
}

/// The risk routes with their rights: reads need `payments.read`, policy changes and review decisions `payments.manage`.
pub(crate) fn routes() -> Router<App> {
    Router::new()
        .secure_route("/api/payments/risk", &[("GET", "payments.read")], get(list))
        .secure_route(
            "/api/payments/risk/settings",
            &[("GET", "payments.read"), ("PUT", "payments.manage")],
            get(settings).put(save),
        )
        .secure_route(
            "/api/payments/risk/{id}",
            &[("GET", "payments.read")],
            get(read),
        )
        .secure_route(
            "/api/payments/risk/{id}/review",
            &[("POST", "payments.manage")],
            post(review),
        )
}
