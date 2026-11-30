//! Routes of the merchant dispute workspace: list, read with suggested evidence, save the evidence draft, submit or accept; the payments component owns rights, ledger effects and provider jobs.
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, Query, State};
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_payments::service::disputes;

pub(crate) async fn list(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    Ok(Json(
        disputes::list(&a, &h, &json!({"attemptId":q.get("attemptId")})).await?,
    ))
}

pub(crate) async fn read(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    Ok(Json(disputes::read(&a, &h, &id).await?))
}

pub(crate) async fn save(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(disputes::save(&a, &h, &id, &v).await?))
}

pub(crate) async fn command(
    State(a): State<App>,
    h: RequestContext,
    Path((id, operation)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(disputes::command(&a, &h, &id, &operation, &v).await?))
}
