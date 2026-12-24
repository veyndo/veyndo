//! Minimal Ring-0 Axum server exposing kernel diagnostics and generic verb dispatch without domain routes.
use crate::eis::{
    all_eis_verbs, build_action_space_report, execute_eis_verb, register_wasm_evaluator_persistent,
    sync_and_collect_evaluators,
};
use crate::principal::ApprovalRequest;
use crate::store::PgKernelStore;
use crate::traits::{
    IdempotencyKey, KernelError, KernelRegistry, KernelVerb, OperationReceipt, ProjectLock,
    RequestScope,
};
use axum::Json;
use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

/// The shortest token that opens a reachable server.
const MIN_TOKEN: usize = 32;

/// Who may call the server. A request names its tenant and principal itself, so whoever reaches the server can act for all of them:
/// on a loopback address that is the person at the machine, anywhere else a caller has to know the token.
#[derive(Clone)]
pub struct ServerAccess {
    /// The digest of the token; nothing on a loopback address without one.
    token: Option<[u8; 32]>,
}

impl ServerAccess {
    /// Refuses an address others can reach without a token that is long enough.
    pub fn for_address(address: SocketAddr, token: Option<&str>) -> Result<Self, String> {
        let token = token.map(str::trim).filter(|token| !token.is_empty());
        if token.is_some_and(|token| token.len() < MIN_TOKEN) {
            return Err(format!(
                "KERNEL_ACCESS_TOKEN needs at least {MIN_TOKEN} characters"
            ));
        }
        if token.is_none() && !address.ip().is_loopback() {
            return Err(format!(
                "{address} can be reached by others: set KERNEL_ACCESS_TOKEN or bind to 127.0.0.1"
            ));
        }
        Ok(Self {
            token: token.map(|token| Sha256::digest(token).into()),
        })
    }

    fn admits(&self, headers: &HeaderMap) -> bool {
        let Some(expected) = self.token else {
            return true;
        };
        let presented: [u8; 32] = headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map_or([0; 32], |token| Sha256::digest(token.trim()).into());
        // Digests are compared to the end, so the time says nothing about the token.
        expected
            .iter()
            .zip(presented)
            .fold(0, |differs, (a, b)| differs | (a ^ b))
            == 0
    }

    /// Ask every request to `router` for the token.
    pub fn guard(self, router: Router) -> Router {
        router.layer(axum::middleware::from_fn(
            move |request: Request, next: Next| {
                let admitted = self.admits(request.headers());
                async move {
                    if admitted {
                        next.run(request).await
                    } else {
                        kernel_error_response(KernelError::unauthenticated(
                            "This server needs its access token",
                        ))
                    }
                }
            },
        ))
    }
}

/// Shared state for the empty Ring-0 `veyndo-kernel` HTTP process.
#[derive(Clone)]
pub struct KernelServerState {
    pub store: PgKernelStore,
    pub registry: Arc<RwLock<KernelRegistry>>,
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EisExecuteBody {
    #[serde(default)]
    pub scope: Option<RequestScope>,
    pub verb: String,
    #[serde(default)]
    pub args: Value,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActionSpaceQuery {
    pub tenant: Option<String>,
    pub principal_id: Option<String>,
    pub agreement_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterWasmEvaluatorBody {
    pub tenant: String,
    pub port_id: String,
    pub version: String,
    pub source_wat: String,
    #[serde(default)]
    pub unit_schema: Value,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct McpRpcParams {
    name: Option<String>,
    arguments: Option<Value>,
    tenant: Option<String>,
    principal_id: Option<String>,
    agreement_id: Option<String>,
    idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct McpRpcEnvelope {
    #[serde(default)]
    jsonrpc: String,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: McpRpcParams,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KernelErrorBody {
    code: String,
    message: String,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    approval: Option<Box<ApprovalRequest>>,
}

/// Convert KernelError into deterministic HTTP status + typed JSON body.
pub fn kernel_error_response(err: KernelError) -> Response {
    let status = match err.code.as_str() {
        "unauthenticated" => StatusCode::UNAUTHORIZED,
        "unauthorized" | KernelError::APPROVAL_REQUIRED => StatusCode::FORBIDDEN,
        "not_found" => StatusCode::NOT_FOUND,
        "conflict" | "reconciliation_required" => StatusCode::CONFLICT,
        "validation_error" => StatusCode::BAD_REQUEST,
        "busy" => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(KernelErrorBody {
            code: err.code,
            message: err.message,
            retryable: err.retryable,
            approval: err.approval,
        }),
    )
        .into_response()
}

/// Build the minimal Ring-0 router (health, kernel tables, EIS v1 routes, evaluator registration, and MCP; zero shop/domain routes).
pub fn kernel_router(state: KernelServerState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/kernel/tables", get(tables_handler))
        .route("/kernel/execute", post(execute_handler))
        .route("/api/v1/kernel/eis/verbs", get(eis_verbs_handler))
        .route(
            "/api/v1/kernel/eis/action-space",
            get(eis_action_space_handler),
        )
        .route("/api/v1/kernel/eis/execute", post(eis_execute_handler))
        .route(
            "/api/v1/kernel/eis/evaluators",
            get(eis_list_evaluators_handler).post(eis_register_evaluator_handler),
        )
        .route("/mcp", post(kernel_mcp_handler))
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
        return kernel_error_response(KernelError::unauthorized(
            "tenant and principal_id required",
        ));
    }
    if req.idempotency_key.0.trim().is_empty() {
        return kernel_error_response(KernelError::validation("idempotency_key required"));
    }
    match dispatch_ring0_verb(&state, req).await {
        Ok(receipt) => (StatusCode::OK, Json(receipt)).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

fn header_str(headers: &HeaderMap, key: &str) -> Option<String> {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn current_project_lock(state: &KernelServerState) -> ProjectLock {
    let caps = state
        .registry
        .read()
        .map(|g| {
            g.releases
                .values()
                .flat_map(|r| r.capabilities.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    ProjectLock {
        project_id: "ring0-empty-host".into(),
        modules: BTreeMap::new(),
        capabilities: caps,
        lock_digest: state.project_lock_digest.clone(),
    }
}

fn kernel_verb_to_eis(verb: KernelVerb) -> (&'static str, Value) {
    match verb {
        KernelVerb::InspectProjectLock => ("inspect_project_lock", json!({})),
        KernelVerb::DiscoverOffers { model_id } => {
            ("discover_offers", json!({ "modelId": model_id }))
        }
        KernelVerb::InspectActionSpace { agreement_id } => (
            "inspect_action_space",
            json!({ "agreementId": agreement_id }),
        ),
        KernelVerb::ReadLedgerStatement {
            account_id,
            agreement_id,
        } => (
            "read_ledger_statement",
            json!({ "accountId": account_id, "agreementId": agreement_id }),
        ),
        KernelVerb::ReserveAllocation {
            pool_id,
            quantity,
            ttl_seconds,
            slot_start_ms,
            slot_end_ms,
        } => (
            "reserve_allocation",
            json!({
                "poolId": pool_id,
                "quantity": quantity,
                "ttlSeconds": ttl_seconds,
                "slotStartSecs": slot_start_ms,
                "slotEndSecs": slot_end_ms,
            }),
        ),
        KernelVerb::RequestQuote {
            offer_id,
            offer_version,
            valuation_input,
        } => (
            "request_quote",
            json!({
                "offerId": offer_id,
                "offerVersion": offer_version,
                "valuationInput": valuation_input,
            }),
        ),
        KernelVerb::CommitAgreement {
            quote_id,
            approval_digest,
        } => (
            "commit_agreement",
            json!({ "quoteId": quote_id, "approvalDigest": approval_digest }),
        ),
        KernelVerb::ProposeAmendment {
            agreement_id,
            reason,
        } => (
            "propose_amendment",
            json!({ "agreementId": agreement_id, "reason": reason }),
        ),
        KernelVerb::AcceptAmendment {
            agreement_id,
            amendment_id,
            proposal_digest,
            approval_digest,
        } => (
            "accept_amendment",
            json!({
                "agreementId": agreement_id,
                "amendmentId": amendment_id,
                "proposalDigest": proposal_digest,
                "approvalDigest": approval_digest,
            }),
        ),
        KernelVerb::SubmitAttestation {
            agreement_id,
            obligation_id,
            attestation_type,
            proof_digest,
            evidence,
        } => (
            "submit_attestation",
            json!({
                "agreementId": agreement_id,
                "obligationId": obligation_id,
                "attestationType": attestation_type,
                "proofDigest": proof_digest,
                "evidence": evidence,
            }),
        ),
        KernelVerb::RecordMeterReading {
            agreement_id,
            period_key,
            meter_key,
            quantity,
            unit,
        } => (
            "record_meter_reading",
            json!({
                "agreementId": agreement_id,
                "periodKey": period_key,
                "meterKey": meter_key,
                "quantity": quantity,
                "unit": unit,
            }),
        ),
        KernelVerb::CloseBillingPeriod {
            agreement_id,
            period_key,
            approval_digest,
        } => (
            "close_billing_period",
            json!({
                "agreementId": agreement_id,
                "periodKey": period_key,
                "approvalDigest": approval_digest,
            }),
        ),
        KernelVerb::ApproveMandateAction {
            mandate_id,
            approval_digest,
        } => (
            "approve_mandate_action",
            json!({ "mandateId": mandate_id, "approvalDigest": approval_digest }),
        ),
        KernelVerb::ReconcileEffect { effect_id } => {
            ("reconcile_effect", json!({ "effectId": effect_id }))
        }
    }
}

async fn dispatch_ring0_verb(
    state: &KernelServerState,
    req: ExecuteVerbRequest,
) -> Result<OperationReceipt, KernelError> {
    let lock = current_project_lock(state);
    let (op_name, args) = kernel_verb_to_eis(req.verb);
    execute_eis_verb(
        &state.store,
        &state.registry,
        &lock,
        req.scope,
        op_name,
        args,
        req.idempotency_key,
    )
    .await
}

async fn eis_verbs_handler() -> Response {
    (StatusCode::OK, Json(json!({ "verbs": all_eis_verbs() }))).into_response()
}

async fn eis_action_space_handler(
    State(state): State<KernelServerState>,
    headers: HeaderMap,
    Query(q): Query<ActionSpaceQuery>,
) -> Response {
    let Some(tenant) = q.tenant.or_else(|| header_str(&headers, "x-tenant")) else {
        return kernel_error_response(KernelError::unauthorized("tenant required"));
    };
    let Some(principal_id) = q
        .principal_id
        .or_else(|| header_str(&headers, "x-principal-id"))
    else {
        return kernel_error_response(KernelError::unauthorized("principalId required"));
    };
    let lock = current_project_lock(&state);
    let scope = RequestScope {
        tenant,
        principal_id,
        role: header_str(&headers, "x-principal-role").unwrap_or_else(|| "operator".into()),
        agreement: None,
    };
    match build_action_space_report(
        &state.store,
        &state.registry,
        &lock,
        &scope,
        q.agreement_id.as_deref(),
    )
    .await
    {
        Ok(report) => (StatusCode::OK, Json(report)).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn eis_execute_handler(
    State(state): State<KernelServerState>,
    headers: HeaderMap,
    Json(body): Json<EisExecuteBody>,
) -> Response {
    let scope = match body.scope {
        Some(s) => s,
        None => RequestScope {
            tenant: header_str(&headers, "x-tenant").unwrap_or_default(),
            principal_id: header_str(&headers, "x-principal-id").unwrap_or_default(),
            role: header_str(&headers, "x-principal-role").unwrap_or_else(|| "operator".into()),
            agreement: None,
        },
    };
    let idem = body
        .idempotency_key
        .or_else(|| header_str(&headers, "idempotency-key"))
        .unwrap_or_default();
    let lock = current_project_lock(&state);
    match execute_eis_verb(
        &state.store,
        &state.registry,
        &lock,
        scope,
        &body.verb,
        body.args,
        IdempotencyKey(idem),
    )
    .await
    {
        Ok(receipt) => (StatusCode::OK, Json(receipt)).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn eis_list_evaluators_handler(
    State(state): State<KernelServerState>,
    headers: HeaderMap,
    Query(q): Query<ActionSpaceQuery>,
) -> Response {
    let Some(tenant) = q.tenant.or_else(|| header_str(&headers, "x-tenant")) else {
        return kernel_error_response(KernelError::unauthorized("tenant required"));
    };
    match sync_and_collect_evaluators(&state.store, &state.registry, &tenant).await {
        Ok(evaluators) => {
            (StatusCode::OK, Json(json!({ "evaluators": evaluators }))).into_response()
        }
        Err(err) => kernel_error_response(err),
    }
}

async fn eis_register_evaluator_handler(
    State(state): State<KernelServerState>,
    Json(body): Json<RegisterWasmEvaluatorBody>,
) -> Response {
    match register_wasm_evaluator_persistent(
        &state.store,
        &state.registry,
        &body.tenant,
        &body.port_id,
        &body.version,
        &body.source_wat,
        body.unit_schema,
    )
    .await
    {
        Ok(ev) => (StatusCode::OK, Json(json!({ "evaluator": ev }))).into_response(),
        Err(err) => kernel_error_response(err),
    }
}

async fn kernel_mcp_handler(
    State(state): State<KernelServerState>,
    headers: HeaderMap,
    Json(req): Json<McpRpcEnvelope>,
) -> Response {
    let _ = &req.jsonrpc;
    let id = req.id.clone().unwrap_or(Value::Null);
    let tenant = req
        .params
        .tenant
        .clone()
        .or_else(|| header_str(&headers, "x-tenant"))
        .unwrap_or_else(|| "default".into());
    let principal_id = req
        .params
        .principal_id
        .clone()
        .or_else(|| header_str(&headers, "x-principal-id"))
        .unwrap_or_else(|| "operator".into());
    let scope = RequestScope {
        tenant,
        principal_id,
        role: "operator".into(),
        agreement: None,
    };
    let lock = current_project_lock(&state);
    let result: Result<Value, KernelError> = match req.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-11-25",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "veyndo-kernel", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => build_action_space_report(
            &state.store,
            &state.registry,
            &lock,
            &scope,
            req.params.agreement_id.as_deref(),
        )
        .await
        .map(|space| json!({ "tools": space.mcp_tools })),
        "tools/call" => {
            let name = req.params.name.unwrap_or_default();
            let args = req.params.arguments.unwrap_or_else(|| json!({}));
            let idem = req
                .params
                .idempotency_key
                .or_else(|| header_str(&headers, "idempotency-key"))
                .unwrap_or_else(|| format!("mcp-{}", uuid::Uuid::new_v4()));
            execute_eis_verb(
                &state.store,
                &state.registry,
                &lock,
                scope,
                &name,
                args,
                IdempotencyKey(idem),
            )
            .await
            .map(|receipt| {
                json!({
                    "content": [{ "type": "text", "text": serde_json::to_string(&receipt).unwrap_or_default() }],
                    "structuredContent": receipt,
                    "isError": false
                })
            })
        }
        other => Err(KernelError::validation(format!(
            "unknown MCP method '{other}'"
        ))),
    };
    match result {
        Ok(res) => (
            StatusCode::OK,
            Json(json!({ "jsonrpc": "2.0", "id": id, "result": res })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32000,
                    "message": err.message,
                    "data": { "code": err.code, "approval": err.approval },
                }
            })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn address(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    #[test]
    fn an_address_others_reach_needs_a_token() {
        for open in ["0.0.0.0:8090", "[::]:8090", "192.0.2.7:8090"] {
            assert!(ServerAccess::for_address(address(open), None).is_err());
            assert!(ServerAccess::for_address(address(open), Some("  ")).is_err());
            assert!(ServerAccess::for_address(address(open), Some("short")).is_err());
            assert!(ServerAccess::for_address(address(open), Some(TOKEN)).is_ok());
        }
        for local in ["127.0.0.1:8090", "[::1]:8090"] {
            assert!(ServerAccess::for_address(address(local), None).is_ok());
            assert!(ServerAccess::for_address(address(local), Some("short")).is_err());
        }
    }

    #[test]
    fn a_token_is_asked_for_wherever_one_is_set() {
        let with = |value: Option<&str>| {
            let mut headers = HeaderMap::new();
            if let Some(value) = value {
                headers.insert(AUTHORIZATION, value.parse().unwrap());
            }
            headers
        };
        let guarded = ServerAccess::for_address(address("127.0.0.1:0"), Some(TOKEN)).unwrap();
        assert!(guarded.admits(&with(Some(&format!("Bearer {TOKEN}")))));
        for refused in [None, Some(TOKEN), Some("Bearer "), Some("Bearer other")] {
            assert!(!guarded.admits(&with(refused)), "{refused:?}");
        }
        let local = ServerAccess::for_address(address("127.0.0.1:0"), None).unwrap();
        assert!(local.admits(&with(None)));
    }
}
