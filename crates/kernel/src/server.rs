//! Minimal Ring-0 Axum server exposing kernel diagnostics and generic verb dispatch without domain routes.
use crate::store::PgKernelStore;
use crate::traits::{KernelError, KernelRegistry, KernelVerb, OperationReceipt, RequestScope, IdempotencyKey};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Shared state for the empty Ring-0 `veyndo-kernel` HTTP process.
#[derive(Clone)]
pub struct KernelServerState {
    pub store: PgKernelStore,
    pub registry: Arc<KernelRegistry>,
    pub project_lock_digest: String,
    pub commit_sha: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KernelHealthResponse {
    pub status: &'static str,
    pub mode: &'static str,
    pub project_lock_digest: String,
    pub commit_sha: String,
    pub table_count: usize,
    pub tables: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteVerbRequest {
    pub scope: RequestScope,
    pub idempotency_key: IdempotencyKey,
    pub verb: KernelVerb,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KernelErrorBody {
    code: String,
    message: String,
    retryable: bool,
}

/// Convert KernelError into deterministic HTTP status + typed JSON body.
pub fn kernel_error_response(err: KernelError) -> Response {
    let status = match err.code.as_str() {
        "unauthorized" => StatusCode::FORBIDDEN,
        "conflict" | "reconciliation_required" => StatusCode::CONFLICT,
        "validation_error" => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(KernelErrorBody {
            code: err.code,
            message: err.message,
            retryable: err.retryable,
        }),
    )
        .into_response()
}

/// Build the minimal Ring-0 router (`/health` and `/kernel/tables`, zero shop/domain routes).
pub fn kernel_router(state: KernelServerState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/kernel/tables", get(tables_handler))
        .route("/kernel/execute", post(execute_handler))
        .with_state(state)
}

async fn health_handler(State(state): State<KernelServerState>) -> Response {
    match state.store.table_inventory().await {
        Ok(tables) => (
            StatusCode::OK,
            Json(KernelHealthResponse {
                status: "ok",
                mode: "ring0-empty-host",
                project_lock_digest: state.project_lock_digest,
                commit_sha: state.commit_sha,
                table_count: tables.len(),
                tables,
            }),
        )
            .into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn tables_handler(State(state): State<KernelServerState>) -> Response {
    match state.store.table_inventory().await {
        Ok(tables) => (StatusCode::OK, Json(tables)).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn execute_handler(
    State(state): State<KernelServerState>,
    Json(req): Json<ExecuteVerbRequest>,
) -> Response {
    if req.scope.tenant.trim().is_empty() || req.scope.principal_id.trim().is_empty() {
        return kernel_error_response(KernelError::unauthorized("tenant and principal_id required"));
    }
    if req.idempotency_key.0.trim().is_empty() {
        return kernel_error_response(KernelError::validation("idempotency_key required"));
    }
    match dispatch_ring0_verb(&state, req).await {
        Ok(receipt) => (StatusCode::OK, Json(receipt)).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn dispatch_ring0_verb(
    state: &KernelServerState,
    req: ExecuteVerbRequest,
) -> Result<OperationReceipt, KernelError> {
    let lock = crate::traits::ProjectLock {
        project_id: "ring0-empty-host".into(),
        modules: Default::default(),
        capabilities: state.registry.releases.values().flat_map(|r| r.capabilities.clone()).collect(),
        lock_digest: state.project_lock_digest.clone(),
    };
    crate::traits::execute_verb_in_memory(req.scope, req.verb, req.idempotency_key, &lock).await
}
