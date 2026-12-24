//! Idempotent replay of v1 POSTs whose owner has no request key: inside authentication, the first answer to a key is sealed and stored, and a retry with the same key and request gets that answer again.
use super::V1Call;
use crate::foundation::App;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header as read_header, tenant};
use veyndo_core::store::idempotency::{self, Held};

/// Request bodies larger than this are refused before they run (the existing limits are smaller).
const MAX_REQUEST: usize = 2 * 1024 * 1024;
/// Answers larger than this run normally but are not kept; a retry then reports the key as used.
const MAX_KEPT: usize = 512 * 1024;
/// Credentials whose digest scopes a key, so two callers never share one.
const CREDENTIALS: [&str; 3] = ["authorization", "x-customer-token", "sw-context-token"];

pub(crate) async fn layer(State(a): State<App>, request: Request, next: Next) -> Response {
    let Some(key) = request
        .extensions()
        .get::<V1Call>()
        .and_then(|call| call.replay.clone().map(|key| (call.route.id.as_str(), key)))
    else {
        return next.run(request).await;
    };
    // A replay-protected write cannot run if its response cannot be stored.
    if !veyndo_cognition::inference::settings::encryption_ready() {
        return refusal(
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily_unavailable",
            "Idempotent writes require configured response encryption",
            true,
        );
    }
    let (route, key) = key;
    let h = RequestContext::from_request(&request);
    let Ok(shop) = tenant(&h) else {
        return next.run(request).await;
    };
    let scope = veyndo_core::hash(
        &CREDENTIALS
            .iter()
            .map(|name| read_header(&h, name).unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    let (parts, body) = request.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_REQUEST).await else {
        return refusal(
            StatusCode::PAYLOAD_TOO_LARGE,
            "quota_exceeded",
            "The request body is too large",
            false,
        );
    };
    let fingerprint = veyndo_core::hash(&format!(
        "{}\n{}\n{}",
        parts.method,
        parts.uri,
        String::from_utf8_lossy(&bytes)
    ));
    let id = (shop.as_str(), scope.as_str(), key.as_str());
    let db = &a.core.db;
    let held = match idempotency::reserve(db, id, route, &fingerprint).await {
        Ok(held) => held,
        Err(error) => return error.into_response(),
    };
    match held {
        Held::Running { fingerprint: other }
        | Held::Done {
            fingerprint: other, ..
        } if other != fingerprint => refusal(
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
            "This Idempotency-Key was already used for a different request; use a new key",
            false,
        ),
        Held::Running { .. } => refusal(
            StatusCode::CONFLICT,
            "conflict",
            "A request with this Idempotency-Key is still running; retry after it finished",
            true,
        ),
        Held::Done {
            status,
            content_type,
            sealed,
            ..
        } => replayed(id, status, content_type, &sealed),
        Held::Reserved => {
            let response = next
                .run(Request::from_parts(parts, Body::from(bytes)))
                .await;
            keep(db, id, response).await
        }
    }
}

/// Stores a final answer, or frees the key when the answer must not be replayed.
async fn keep(
    db: &veyndo_runtime::scoped_pool::ScopedPool,
    id: (&str, &str, &str),
    response: Response,
) -> Response {
    let status = response.status();
    let final_answer = status.is_success()
        || (status.is_client_error()
            && !matches!(status.as_u16(), 401 | 403 | 408 | 409 | 425 | 429));
    if !final_answer {
        if let Err(error) = idempotency::release(db, id).await {
            tracing::warn!(?error, "v1 idempotency key not released");
        }
        return response;
    }
    let (parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_KEPT).await else {
        // Too large to keep; the key stays reserved so a retry cannot run the write again.
        return refusal(
            StatusCode::BAD_GATEWAY,
            "internal_error",
            "The request ran but its answer is too large to return; read the resource instead of retrying",
            false,
        );
    };
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let stored = std::str::from_utf8(&bytes)
        .map_err(|_| "not UTF-8".to_owned())
        .and_then(|text| veyndo_cognition::inference::settings::seal(&binding(id), text))
        .map(|sealed| (sealed, content_type.clone()));
    match stored {
        Ok((sealed, content_type)) => {
            if let Err(error) =
                idempotency::complete(db, id, status.as_u16(), content_type.as_deref(), &sealed)
                    .await
            {
                tracing::warn!(?error, "v1 idempotency answer not kept");
            }
        }
        Err(error) => {
            tracing::warn!(error, "v1 idempotency answer not sealed");
            // Execution succeeded. Keep the reservation until normal expiry to prevent
            // duplicate effects if the key changes while the request is in flight.
        }
    }
    Response::from_parts(parts, Body::from(bytes))
}

/// The AES-GCM binding of a stored answer: it opens only for the same shop, credential scope and key.
fn binding((tenant, scope, key): (&str, &str, &str)) -> String {
    format!("api-v1-idempotency\n{tenant}\n{scope}\n{key}")
}

fn replayed(
    id: (&str, &str, &str),
    status: u16,
    content_type: Option<String>,
    sealed: &str,
) -> Response {
    let Ok(body) = veyndo_cognition::inference::settings::open(&binding(id), sealed) else {
        // Another platform key sealed it, as after a move to another installation. No retry can open it.
        return refusal(
            StatusCode::BAD_GATEWAY,
            "internal_error",
            "The request ran but its kept answer cannot be read here; read the resource instead of retrying",
            false,
        );
    };
    let mut response =
        (StatusCode::from_u16(status).unwrap_or(StatusCode::OK), body).into_response();
    let headers = response.headers_mut();
    if let Some(value) = content_type.and_then(|v| HeaderValue::from_str(&v).ok()) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert("idempotent-replayed", HeaderValue::from_static("true"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A refusal in the existing error envelope; the v1 response step renders it as Problem JSON.
fn refusal(status: StatusCode, kind: &str, detail: &str, retryable: bool) -> Response {
    let mut response = (
        status,
        axum::Json(
            json!({"errors":[{"kind":kind,"status":status.as_u16(),"detail":detail,
            "retryable":retryable,"pointer":"/headers/Idempotency-Key"}]}),
        ),
    )
        .into_response();
    if retryable {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    }
    response
}
