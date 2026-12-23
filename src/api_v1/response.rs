//! Shapes the existing route's answer as v1: page envelopes, field selection, strong ETags and 304, Problem JSON (RFC 9457) with pointers, and deprecation headers.
use super::request::Plan;
use super::table::{Kind, Route, TABLE};
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};

/// Largest existing answer the adapter reshapes; v1 pages and documents are far smaller.
const MAX_ANSWER: usize = 16 * 1024 * 1024;
/// The problem `type` URI prefix; the kind is a stable machine-readable name (docs/api-style.md#errors-problem-json).
const PROBLEM_TYPE: &str = "urn:veyndo:problem:";
/// Where a client finds the OpenAPI contract the server was built with.
pub(crate) const CONTRACT_PATH: &str = "/v1/openapi.json";
const CONTRACT: &str = include_str!("../../contracts/http/v1.openapi.json");

/// One adapter-level failure before or instead of the existing route.
#[derive(Debug)]
pub(crate) struct Problem {
    pub(crate) status: StatusCode,
    pub(crate) kind: &'static str,
    pub(crate) detail: String,
    pub(crate) pointer: Option<String>,
}
impl Problem {
    pub(crate) fn new(status: StatusCode, kind: &'static str, detail: String) -> Self {
        Self {
            status,
            kind,
            detail,
            pointer: None,
        }
    }
    pub(crate) fn invalid(pointer: &str, detail: String) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "validation_error", detail).at(pointer)
    }
    pub(crate) fn at(mut self, pointer: &str) -> Self {
        self.pointer = Some(pointer.to_owned());
        self
    }
    fn entry(&self) -> Value {
        let mut entry = json!({"kind":self.kind,"status":self.status.as_u16(),"detail":self.detail,
            "retryable":matches!(self.status.as_u16(), 429 | 503)});
        if let Some(pointer) = &self.pointer {
            put(&mut entry, "pointer", json!(pointer));
        }
        entry
    }
}

fn title(kind: &str) -> &'static str {
    match kind {
        "validation_error" => "The request is invalid",
        "authentication_required" => "Authentication required",
        "permission_denied" => "Permission denied",
        "not_found" => "Not found",
        "method_not_allowed" => "Method not allowed",
        "conflict" => "Conflict",
        "revision_conflict" => "The resource changed",
        "merge_conflict" => "Both sides changed the same place",
        "quota_exceeded" => "Quota exceeded",
        "rate_limited" => "Too many requests",
        "temporarily_unavailable" => "Temporarily unavailable",
        "provider_unavailable" => "Provider unavailable",
        "output_contract_error" => "Unexpected result",
        _ => "Request failed",
    }
}

/// A Problem JSON response from the problems of the existing envelope (the first one leads).
fn problem_response(
    status: StatusCode,
    mut problems: Vec<Value>,
    instance: &str,
    headers: HeaderMap,
) -> Response {
    // Every entry keeps the shared envelope's members, `code` (the HTTP status as text) included, so one SDK type reads both.
    for entry in &mut problems {
        let code = entry
            .get("status")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(status.as_u16()));
        if let Some(fields) = entry.as_object_mut() {
            fields.entry("code").or_insert(json!(code.to_string()));
        }
    }
    let first = problems.first().cloned().unwrap_or(json!({}));
    let kind = first
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("internal_error")
        .to_owned();
    let mut document = Map::new();
    document.insert("type".into(), json!(format!("{PROBLEM_TYPE}{kind}")));
    document.insert("title".into(), json!(title(&kind)));
    document.insert("status".into(), json!(status.as_u16()));
    document.insert(
        "detail".into(),
        first
            .get("detail")
            .cloned()
            .unwrap_or(json!(status.canonical_reason().unwrap_or("Request failed"))),
    );
    document.insert("instance".into(), json!(instance));
    for key in [
        "kind",
        "retryable",
        "pointer",
        "scope",
        "currentRevision",
        "approval",
    ] {
        if let Some(value) = first.get(key) {
            document.insert(key.into(), value.clone());
        }
    }
    document.insert("errors".into(), json!(problems));
    let mut response = (status, axum::Json(Value::Object(document))).into_response();
    for (name, value) in &headers {
        if keep(name) {
            response.headers_mut().insert(name.clone(), value.clone());
        }
    }
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    finish(response.headers_mut());
    response
}

/// An adapter failure as Problem JSON.
pub(crate) fn problem(route: &Route, problem: Problem, instance: &str) -> Response {
    let mut response = problem_response(
        problem.status,
        vec![problem.entry()],
        instance,
        HeaderMap::new(),
    );
    deprecation(route, response.headers_mut());
    response
}

/// `GET /v1`: the version, header names and route catalogue, for clients that discover the API.
pub(crate) fn index(method: &axum::http::Method) -> Response {
    if method != axum::http::Method::GET && method != axum::http::Method::HEAD {
        return not_allowed("/v1", &["GET"]);
    }
    let routes = TABLE
        .routes
        .iter()
        .map(|r| {
            json!({"id":r.id,"method":r.method,"path":r.path,"summary":r.summary,"request":r.request,
                "response":r.response,"concurrency":r.concurrency,"deprecated":r.deprecated.is_some()})
        })
        .collect::<Vec<_>>();
    let headers = TABLE
        .headers
        .iter()
        .map(|(role, h)| (role.clone(), json!({"name":h.name,"alias":h.alias})))
        .collect::<Map<_, _>>();
    let mut response = axum::Json(
        json!({"version":TABLE.version,"headers":headers,"routes":routes,
        "openapi":CONTRACT_PATH}),
    )
    .into_response();
    discovery(&mut response);
    response
}

/// `GET /v1/openapi.json`: the OpenAPI contract of this version, as `scripts/sdks/generate.py` renders it from the route
/// table.
pub(crate) fn contract(method: &axum::http::Method) -> Response {
    if method != axum::http::Method::GET && method != axum::http::Method::HEAD {
        return not_allowed(CONTRACT_PATH, &["GET"]);
    }
    let mut response = CONTRACT.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    discovery(&mut response);
    response
}

/// What describes the API is the same for every shop and caller of one release.
fn discovery(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    finish(headers);
}

pub(crate) fn missing(instance: &str) -> Response {
    let entry = Problem::new(
        StatusCode::NOT_FOUND,
        "not_found",
        format!("No v1 route {instance}"),
    )
    .entry();
    problem_response(
        StatusCode::NOT_FOUND,
        vec![entry],
        instance,
        HeaderMap::new(),
    )
}

pub(crate) fn not_allowed(instance: &str, allowed: &[&str]) -> Response {
    let entry = Problem::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        format!("{instance} allows {}", allowed.join(", ")),
    )
    .entry();
    let mut headers = HeaderMap::new();
    if let Ok(value) = HeaderValue::from_str(&allowed.join(", ")) {
        headers.insert(header::ALLOW, value);
    }
    problem_response(
        StatusCode::METHOD_NOT_ALLOWED,
        vec![entry],
        instance,
        headers,
    )
}

/// Existing response headers a v1 answer keeps.
fn keep(name: &HeaderName) -> bool {
    !matches!(
        name.as_str(),
        "content-length" | "content-type" | "content-encoding" | "transfer-encoding" | "etag"
    )
}

/// Adds the v1 header names to `Vary` and the API version.
fn finish(headers: &mut HeaderMap) {
    if let Some(vary) = headers.get(header::VARY).and_then(|v| v.to_str().ok()) {
        let mut names = vary.to_owned();
        for shown in TABLE.headers.values() {
            if vary.contains(shown.alias.as_str())
                && !vary
                    .to_ascii_lowercase()
                    .contains(&shown.name.to_ascii_lowercase())
            {
                names.push_str(", ");
                names.push_str(&shown.name);
            }
        }
        if let Ok(value) = HeaderValue::from_str(&names) {
            headers.insert(header::VARY, value);
        }
    }
    if let Ok(value) = HeaderValue::from_str(&TABLE.version) {
        headers.insert(HeaderName::from_static("veyndo-api-version"), value);
    }
}

/// RFC 9745 `Deprecation`, RFC 8594 `Sunset` and the successor link of a deprecated route.
fn deprecation(route: &Route, headers: &mut HeaderMap) {
    let Some(rule) = &route.deprecated else {
        return;
    };
    let date = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
    if let Some(since) = date(&rule.since).and_then(|d| d.and_hms_opt(0, 0, 0)) {
        let at = since.and_utc().timestamp();
        if let Ok(value) = HeaderValue::from_str(&format!("@{at}")) {
            headers.insert(HeaderName::from_static("deprecation"), value);
        }
    }
    if let Some(sunset) = date(&rule.sunset).and_then(|d| d.and_hms_opt(0, 0, 0)) {
        let text = sunset
            .and_utc()
            .format("%a, %d %b %Y %H:%M:%S GMT")
            .to_string();
        if let Ok(value) = HeaderValue::from_str(&text) {
            headers.insert(HeaderName::from_static("sunset"), value);
        }
    }
    if let Some(successor) = &rule.successor
        && let Ok(value) =
            HeaderValue::from_str(&format!("<{successor}>; rel=\"successor-version\""))
    {
        headers.append(header::LINK, value);
    }
}

/// The problems of an existing failure: its `{"errors":[…]}` envelope, or one problem from a plain-text answer.
fn problems_of(status: StatusCode, body: &[u8]) -> Vec<Value> {
    if let Ok(value) = serde_json::from_slice::<Value>(body)
        && let Some(errors) = value
            .get("errors")
            .and_then(Value::as_array)
            .filter(|e| !e.is_empty())
    {
        return errors.clone();
    }
    let kind = match status.as_u16() {
        400 | 422 => "validation_error",
        401 => "authentication_required",
        403 => "permission_denied",
        404 => "not_found",
        405 => "method_not_allowed",
        409 => "conflict",
        413 => "quota_exceeded",
        415 => "validation_error",
        429 => "rate_limited",
        503 => "temporarily_unavailable",
        502 | 504 => "provider_unavailable",
        _ => "internal_error",
    };
    let detail = String::from_utf8_lossy(&body[..body.len().min(500)])
        .trim()
        .to_owned();
    let detail = if detail.is_empty() || status.is_server_error() {
        status
            .canonical_reason()
            .unwrap_or("Request failed")
            .to_owned()
    } else {
        detail
    };
    vec![
        json!({"kind":kind,"status":status.as_u16(),"detail":detail,"retryable":matches!(status.as_u16(), 429 | 503)}),
    ]
}

/// The v1 answer to the existing route's response.
pub(crate) async fn shape(
    route: &Route,
    plan: &Plan,
    answered: Response,
    instance: &str,
) -> Response {
    let (parts, body) = answered.into_parts();
    let status = parts.status;
    if status == StatusCode::NOT_MODIFIED {
        let mut response = Response::from_parts(parts, Body::empty());
        finish(response.headers_mut());
        return response;
    }
    let Ok(bytes) = to_bytes(body, MAX_ANSWER).await else {
        let entry = Problem::new(
            StatusCode::BAD_GATEWAY,
            "internal_error",
            "The answer was too large to return".into(),
        )
        .entry();
        return problem_response(
            StatusCode::BAD_GATEWAY,
            vec![entry],
            instance,
            HeaderMap::new(),
        );
    };
    if !status.is_success() {
        let mut problems = problems_of(status, &bytes);
        let mut status = status;
        // With If-Match, the owner's revision conflict (or its older plain 409 for a changed revision) is a
        // failed precondition; the problem keeps its kind and current revision.
        let kind = problems
            .first()
            .and_then(|p| p.get("kind"))
            .and_then(Value::as_str);
        if plan.if_match.is_some()
            && status == StatusCode::CONFLICT
            && matches!(kind, Some("revision_conflict" | "conflict"))
        {
            status = StatusCode::PRECONDITION_FAILED;
            if let Some(first) = problems.first_mut() {
                put(first, "status", json!(412));
                if first.get("pointer").is_none() {
                    put(first, "pointer", json!("/headers/If-Match"));
                }
            }
        }
        let mut response = problem_response(status, problems, instance, parts.headers);
        deprecation(route, response.headers_mut());
        return response;
    }
    let value = if bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(value) => value,
            Err(_) => {
                // Not JSON (for example a document); passed through unchanged.
                let mut response = Response::from_parts(parts, Body::from(bytes));
                finish(response.headers_mut());
                deprecation(route, response.headers_mut());
                return response;
            }
        }
    };
    let etag = route
        .etag
        .as_ref()
        .and_then(|field| value.get(field))
        .and_then(Value::as_i64)
        .map(|n| format!("\"{n}\""));
    let replayed = parts.headers.contains_key("idempotent-replayed");
    let shaped = match route.kind {
        Kind::List => page(route, plan, value),
        _ => select(&plan.fields, value),
    };
    let success = match route.status {
        Some(code) if status == StatusCode::OK => StatusCode::from_u16(code).unwrap_or(status),
        _ => status,
    };
    let mut response = (success, axum::Json(shaped)).into_response();
    for (name, value) in &parts.headers {
        if keep(name) {
            response.headers_mut().insert(name.clone(), value.clone());
        }
    }
    match etag {
        Some(tag) => {
            if plan.if_none_match.as_deref().is_some_and(|wanted| {
                wanted
                    .split(',')
                    .any(|w| w.trim() == tag || w.trim() == "*")
            }) {
                let mut not_modified = StatusCode::NOT_MODIFIED.into_response();
                if let Ok(value) = HeaderValue::from_str(&tag) {
                    not_modified.headers_mut().insert(header::ETAG, value);
                }
                finish(not_modified.headers_mut());
                return not_modified;
            }
            if let Ok(value) = HeaderValue::from_str(&tag) {
                response.headers_mut().insert(header::ETAG, value);
            }
        }
        // The public response cache's validator stays the answer's ETag where v1 declares none.
        None => {
            if let Some(tag) = parts.headers.get(header::ETAG) {
                response.headers_mut().insert(header::ETAG, tag.clone());
            }
        }
    }
    if replayed {
        response
            .headers_mut()
            .insert("idempotent-replayed", HeaderValue::from_static("true"));
    }
    finish(response.headers_mut());
    deprecation(route, response.headers_mut());
    response
}

/// `{"data":[…],"page":{"limit","nextCursor","hasMore"}}` plus the declared extras.
fn page(route: &Route, plan: &Plan, value: Value) -> Value {
    let Some(list) = &route.list else {
        return value;
    };
    let items = value
        .get(&list.items)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|item| select(&plan.fields, item))
        .collect::<Vec<_>>();
    let next = match value.get("nextCursor") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) => json!(s),
        Some(other) => json!(other.to_string()),
    };
    let has_more = value
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(!next.is_null());
    let limit = value.get("limit").and_then(Value::as_i64).or(plan.limit);
    let mut page = json!({"nextCursor":next,"hasMore":has_more});
    if let Some(limit) = limit {
        put(&mut page, "limit", json!(limit));
    }
    let mut out = json!({"data":items,"page":page});
    for extra in &list.extras {
        if let Some(v) = value.get(extra) {
            out[extra] = v.clone();
        }
    }
    out
}

/// Keeps only the selected top-level fields (and `id`) of a resource.
fn select(fields: &std::collections::BTreeSet<String>, value: Value) -> Value {
    match value {
        Value::Object(map) if !fields.is_empty() => Value::Object(
            map.into_iter()
                .filter(|(k, _)| k == "id" || fields.contains(k))
                .collect(),
        ),
        other => other,
    }
}

/// Sets one member of a JSON object; other values are left unchanged.
pub(super) fn put(value: &mut Value, key: &str, member: Value) {
    if let Some(object) = value.as_object_mut() {
        object.insert(key.to_owned(), member);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_v1::table::Lookup;

    #[test]
    fn existing_envelopes_become_problem_documents_with_pointers() {
        let body = br#"{"errors":[{"kind":"validation_error","code":"400","status":400,"detail":"bad","retryable":false,"pointer":"/items/0"}]}"#;
        let problems = problems_of(StatusCode::BAD_REQUEST, body);
        assert_eq!(problems[0]["pointer"], "/items/0");
        assert_eq!(problems[0]["code"], "400");
        let plain = problems_of(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            b"Expected request with `Content-Type: application/json`",
        );
        assert_eq!(plain[0]["kind"], "validation_error");
        let hidden = problems_of(StatusCode::INTERNAL_SERVER_ERROR, b"panic at sql");
        assert_eq!(hidden[0]["detail"], "Internal Server Error");
    }

    #[test]
    fn pages_wrap_items_and_select_fields() {
        let Lookup::Found(m) = TABLE.find("GET", "/v1/merchant/products") else {
            panic!()
        };
        let mut plan = Plan::default();
        plan.fields.insert("name".into());
        let shaped = page(
            m.route,
            &plan,
            json!({"elements":[{"id":"a","name":"A","price":1}],"hasMore":true,"nextCursor":"a","limit":1}),
        );
        assert_eq!(
            shaped,
            json!({"data":[{"id":"a","name":"A"}],"page":{"nextCursor":"a","hasMore":true,"limit":1}})
        );
    }

    #[test]
    fn deprecated_routes_announce_sunset_and_successor() {
        let mut route: Route = serde_json::from_value(json!({
            "id":"x","method":"GET","path":"/v1/x","target":{"method":"GET","path":"/x"},"kind":"read","response":"X",
            "deprecated":{"since":"2027-01-01","sunset":"2028-01-31","successor":"/v2/x"}
        }))
        .unwrap();
        let mut headers = HeaderMap::new();
        deprecation(&route, &mut headers);
        assert_eq!(headers["deprecation"], "@1798761600");
        assert_eq!(headers["sunset"], "Mon, 31 Jan 2028 00:00:00 GMT");
        assert_eq!(headers[header::LINK], "</v2/x>; rel=\"successor-version\"");
        route.deprecated = None;
        let mut none = HeaderMap::new();
        deprecation(&route, &mut none);
        assert!(none.is_empty());
    }
}
