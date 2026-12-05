//! Translates one v1 request into the request of the existing route: header aliases, cursor, filter, sort, expand and field parameters, If-Match and Idempotency-Key.
use super::V1Call;
use super::response::Problem;
use super::table::{
    FilterType, IdempotencyMode, Input, Kind, Matched, Route, SortStyle, TABLE, encode,
};
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The largest v1 request body read by the adapter; the existing route keeps its own, usually smaller limit.
const MAX_BODY: usize = 2 * 1024 * 1024;
/// Idempotency keys are opaque client strings of visible ASCII.
const MAX_KEY: usize = 200;

/// What the response step needs to know about the translated request.
#[derive(Default)]
pub(crate) struct Plan {
    /// Top-level fields to keep (`fields=`); empty keeps every field.
    pub(crate) fields: BTreeSet<String>,
    pub(crate) limit: Option<i64>,
    pub(crate) if_none_match: Option<String>,
    /// The revision named by If-Match, when the request sent one.
    pub(crate) if_match: Option<i64>,
    /// The v1 body of a composed route (`compose.rs` builds the existing body itself).
    pub(crate) body: Option<Value>,
    pub(crate) params: Vec<(String, String)>,
}

pub(crate) async fn translate(
    matched: Matched<'static>,
    request: Request,
) -> Result<(Request, Plan), Problem> {
    let route = matched.route;
    let (mut parts, body) = request.into_parts();
    // The adapter reshapes the existing answer, so it must arrive uncompressed.
    parts.headers.remove(header::ACCEPT_ENCODING);
    alias_headers(&mut parts.headers)?;
    for role in &route.requires {
        let shown = TABLE.header(role);
        if !parts.headers.contains_key(shown.alias.as_str()) {
            return Err(Problem::new(
                StatusCode::UNAUTHORIZED,
                "authentication_required",
                format!("{} header required", shown.name),
            )
            .at(&format!("/headers/{}", shown.name)));
        }
    }
    let mut plan = Plan {
        params: matched.params.clone(),
        if_none_match: text(&parts.headers, header::IF_NONE_MATCH),
        ..Plan::default()
    };
    let params = query(route, parts.uri.query().unwrap_or(""), &mut plan)?;
    let if_match = if_match(route, &parts.headers)?;
    plan.if_match = if_match;
    let key = idempotency_key(route, &parts.method, &parts.headers)?;
    let mut legacy_body = match route.input {
        Input::Body => Some(json_object(body).await?),
        Input::QueryToBody => Some(Value::Object(params.clone())),
        Input::None | Input::Query => None,
    };
    if route.compose.is_some() {
        plan.body = legacy_body.take();
    }
    if let Some(Value::Object(fields)) = &mut legacy_body {
        refuse(route, fields)?;
    }
    if route.compose.is_none() {
        if let (Some(rule), Some(revision)) = (&route.if_match, if_match) {
            object(&mut legacy_body).insert(rule.field.clone(), json!(revision));
        }
        if let (Some(rule), Some(key)) = (&route.idempotency, &key)
            && rule.mode == IdempotencyMode::Field
        {
            let field = rule.field.clone().unwrap_or_else(|| "requestKey".into());
            object(&mut legacy_body).insert(field, json!(key));
        }
    }
    let mut path = route.target.path.clone();
    for (name, value) in &matched.params {
        path = path.replace(&format!("{{{name}}}"), &encode(value));
    }
    if route.input == Input::Query && !params.is_empty() {
        path.push('?');
        path.push_str(&query_string(&params));
    }
    parts.uri = path
        .parse::<Uri>()
        .map_err(|_| Problem::invalid("", "The request cannot be translated".into()))?;
    parts.method = Method::from_bytes(route.target.method.as_bytes()).unwrap_or(Method::GET);
    parts.headers.remove(header::CONTENT_LENGTH);
    let body = match &legacy_body {
        Some(value) => {
            parts.headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            Body::from(serde_json::to_vec(value).unwrap_or_default())
        }
        None => {
            parts.headers.remove(header::CONTENT_TYPE);
            Body::empty()
        }
    };
    let replay = key.filter(|_| {
        route
            .idempotency
            .as_ref()
            .is_some_and(|rule| rule.mode == IdempotencyMode::Replay)
    });
    parts.extensions.insert(V1Call { route, replay });
    Ok((Request::from_parts(parts, body), plan))
}

/// Puts every v1 header under the transport name the existing routes read; two different values are refused.
pub(crate) fn alias_headers(headers: &mut HeaderMap) -> Result<(), Problem> {
    for shown in TABLE.headers.values() {
        let Some(value) = headers.get(shown.name.as_str()).cloned() else {
            continue;
        };
        let legacy = HeaderName::from_bytes(shown.alias.as_bytes())
            .map_err(|_| Problem::invalid("", "Invalid header table".into()))?;
        if headers
            .get(&legacy)
            .is_some_and(|current| *current != value)
        {
            return Err(Problem::invalid(
                &format!("/headers/{}", shown.name),
                format!(
                    "{} and {} name different values; send one of them",
                    shown.name, shown.alias
                ),
            ));
        }
        headers.remove(shown.name.as_str());
        headers.insert(legacy, value);
    }
    Ok(())
}

fn text(headers: &HeaderMap, name: header::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// The revision a strong `If-Match: "<revision>"` names; required where the route declares it.
fn if_match(route: &Route, headers: &HeaderMap) -> Result<Option<i64>, Problem> {
    let Some(rule) = &route.if_match else {
        return Ok(None);
    };
    let Some(raw) = text(headers, header::IF_MATCH) else {
        if rule.optional {
            return Ok(None);
        }
        return Err(Problem::new(
            StatusCode::PRECONDITION_REQUIRED,
            "validation_error",
            "If-Match with the resource's ETag required".into(),
        )
        .at("/headers/If-Match"));
    };
    raw.trim()
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v >= 0)
        .map(Some)
        .ok_or(Problem::invalid(
            "/headers/If-Match",
            "If-Match must be one strong ETag such as \"3\"".into(),
        ))
}

/// The Idempotency-Key every v1 POST needs.
fn idempotency_key(
    route: &Route,
    method: &Method,
    headers: &HeaderMap,
) -> Result<Option<String>, Problem> {
    if *method != Method::POST {
        return Ok(None);
    }
    let key = text(headers, HeaderName::from_static("idempotency-key")).ok_or(Problem::invalid(
        "/headers/Idempotency-Key",
        "Idempotency-Key required on every POST".into(),
    ))?;
    let minimum = match &route.idempotency {
        Some(rule) if rule.mode == IdempotencyMode::Field => 8,
        _ => 1,
    };
    if key.len() < minimum || key.len() > MAX_KEY || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Problem::invalid(
            "/headers/Idempotency-Key",
            format!("Idempotency-Key must be {minimum} to {MAX_KEY} visible ASCII characters"),
        ));
    }
    Ok(Some(key))
}

async fn json_object(body: Body) -> Result<Value, Problem> {
    let bytes = to_bytes(body, MAX_BODY).await.map_err(|_| {
        Problem::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "quota_exceeded",
            format!("Request bodies are limited to {MAX_BODY} bytes"),
        )
    })?;
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(value @ Value::Object(_)) => Ok(value),
        Ok(_) => Err(Problem::invalid(
            "",
            "The body must be a JSON object".into(),
        )),
        Err(e) => Err(Problem::invalid(
            "",
            format!("The body is not valid JSON: {e}"),
        )),
    }
}

fn object(body: &mut Option<Value>) -> &mut Map<String, Value> {
    if !matches!(body, Some(Value::Object(_))) {
        *body = Some(json!({}));
    }
    match body {
        Some(Value::Object(fields)) => fields,
        _ => unreachable!(),
    }
}

/// Refuses body members the v1 route does not accept (for example stock on a content write).
fn refuse(route: &Route, body: &Map<String, Value>) -> Result<(), Problem> {
    let whole = Value::Object(body.clone());
    for rule in &route.refuse {
        if whole.pointer(&rule.pointer).is_some() {
            return Err(Problem::invalid(&rule.pointer, rule.detail.clone()));
        }
    }
    Ok(())
}

/// Translates the v1 query into the existing route's parameters; an unknown or invalid parameter names its pointer.
fn query(route: &Route, raw: &str, plan: &mut Plan) -> Result<Map<String, Value>, Problem> {
    let mut out = Map::new();
    let body = route.input == Input::QueryToBody;
    let mut seen = BTreeSet::new();
    for (key, value) in pairs(raw)? {
        let pointer = format!("/query/{key}");
        if !seen.insert(key.clone()) {
            return Err(Problem::invalid(&pointer, format!("{key} appears twice")));
        }
        let list = route.list.as_ref().filter(|_| route.kind == Kind::List);
        match key.as_str() {
            "fields" => {
                for field in value.split(',').filter(|f| !f.is_empty()) {
                    if !field
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        return Err(Problem::invalid(&pointer, format!("Invalid field {field}")));
                    }
                    plan.fields.insert(field.to_owned());
                }
            }
            "limit" => {
                let Some(target) = list.and_then(|l| l.limit.as_ref()) else {
                    return Err(Problem::invalid(
                        &pointer,
                        "This list is not paginated".into(),
                    ));
                };
                let max = list.and_then(|l| l.max_limit).unwrap_or(100);
                let n = value
                    .parse::<i64>()
                    .ok()
                    .filter(|n| (1..=max).contains(n))
                    .ok_or(Problem::invalid(
                        &pointer,
                        format!("limit must be an integer from 1 to {max}"),
                    ))?;
                plan.limit = Some(n);
                out.insert(target.clone(), if body { json!(n) } else { json!(value) });
            }
            "cursor" => {
                let Some(target) = list.and_then(|l| l.cursor.as_ref()) else {
                    return Err(Problem::invalid(
                        &pointer,
                        "This list has a single page".into(),
                    ));
                };
                if value.is_empty() || value.len() > 500 {
                    return Err(Problem::invalid(&pointer, "Invalid cursor".into()));
                }
                out.insert(target.clone(), json!(value));
            }
            "q" => {
                let target = route.search.as_ref().ok_or(Problem::invalid(
                    &pointer,
                    "This route has no search".into(),
                ))?;
                out.insert(target.clone(), json!(value));
            }
            "sort" => sort(route, &value, &pointer, &mut out)?,
            "expand" => {
                for name in value.split(',').filter(|f| !f.is_empty()) {
                    let flags = route.expand.get(name).ok_or(Problem::invalid(
                        &pointer,
                        format!("{name} cannot be expanded here"),
                    ))?;
                    for (k, v) in flags {
                        out.insert(k.clone(), v.clone());
                    }
                }
            }
            _ if key.starts_with("filter[") => filter(route, &key, &value, body, &mut out)?,
            _ => {
                let declared = route.query.get(&key).ok_or(Problem::invalid(
                    &pointer,
                    format!("Unknown parameter {key}"),
                ))?;
                out.insert(key.clone(), typed(declared, &value, &pointer, body)?);
            }
        }
    }
    if route.search_required && !route.search.as_ref().is_some_and(|s| out.contains_key(s)) {
        return Err(Problem::invalid("/query/q", "q required".into()));
    }
    if !route.exclusive.iter().any(|k| out.contains_key(k)) {
        for (key, value) in &route.defaults {
            out.entry(key.clone()).or_insert(value.clone());
        }
    }
    Ok(out)
}

fn typed(declared: &Value, value: &str, pointer: &str, body: bool) -> Result<Value, Problem> {
    match declared.get("type").and_then(Value::as_str) {
        Some("integer") => {
            let n = value
                .parse::<i64>()
                .map_err(|_| Problem::invalid(pointer, "An integer is required".into()))?;
            Ok(if body { json!(n) } else { json!(value) })
        }
        _ => Ok(json!(value)),
    }
}

/// `sort=price` or `sort=-price`, one key per request.
fn sort(
    route: &Route,
    value: &str,
    pointer: &str,
    out: &mut Map<String, Value>,
) -> Result<(), Problem> {
    let rule = route.sort.as_ref().ok_or(Problem::invalid(
        pointer,
        "This list cannot be sorted".into(),
    ))?;
    if value.contains(',') {
        return Err(Problem::invalid(pointer, "Sort by one key".into()));
    }
    let unknown = || {
        let keys = rule.values.keys().cloned().collect::<Vec<_>>().join(", ");
        Problem::invalid(
            pointer,
            format!("Unsupported sort {value}; use one of {keys}"),
        )
    };
    match rule.style {
        SortStyle::Token => {
            out.insert(
                rule.to.clone(),
                json!(rule.values.get(value).ok_or_else(unknown)?),
            );
        }
        SortStyle::Field => {
            let (field, direction) = match value.strip_prefix('-') {
                Some(field) => (field, "desc"),
                None => (value, "asc"),
            };
            out.insert(
                rule.to.clone(),
                json!(rule.values.get(field).ok_or_else(unknown)?),
            );
            if let Some(name) = &rule.direction {
                out.insert(name.clone(), json!(direction));
            }
        }
    }
    Ok(())
}

/// `filter[name]=value` or `filter[name][op]=value` with op `eq`, `gte`, `lte` or `in`.
fn filter(
    route: &Route,
    key: &str,
    value: &str,
    body: bool,
    out: &mut Map<String, Value>,
) -> Result<(), Problem> {
    let pointer = format!("/query/{key}");
    let inner = key
        .strip_prefix("filter[")
        .and_then(|k| k.strip_suffix(']'))
        .ok_or(Problem::invalid(
            &pointer,
            "Use filter[name] or filter[name][op]".into(),
        ))?;
    let name = match inner.split_once("][") {
        Some((field, "eq")) => field.to_owned(),
        Some((field, op @ ("gte" | "lte" | "in"))) => format!("{field}.{op}"),
        Some(_) => return Err(Problem::invalid(&pointer, "Unknown filter operator".into())),
        None => inner.to_owned(),
    };
    let rule = route
        .filters
        .get(&name)
        .ok_or(Problem::invalid(&pointer, format!("Unknown filter {name}")))?;
    let wrong = |what: &str| Problem::invalid(&pointer, format!("{what} required"));
    let converted = match rule.kind {
        FilterType::String | FilterType::Csv => json!(value),
        FilterType::Boolean => match value {
            "true" => json!(true),
            "false" => json!(false),
            _ => return Err(wrong("true or false")),
        },
        FilterType::Number => {
            let n = value
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .ok_or(wrong("A number"))?;
            json!(n)
        }
        FilterType::Integer => json!(value.parse::<i64>().map_err(|_| wrong("An integer"))?),
        FilterType::List => {
            let values = value
                .split(',')
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>();
            if values.is_empty() || values.len() > 100 {
                return Err(wrong("One to 100 comma-separated values"));
            }
            json!(values)
        }
    };
    let converted = if body || converted.is_string() {
        converted
    } else {
        match &converted {
            Value::Array(items) => json!(
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            other => json!(other.to_string()),
        }
    };
    out.insert(rule.to.clone(), converted);
    Ok(())
}

/// `application/x-www-form-urlencoded` pairs of a query string.
fn pairs(raw: &str) -> Result<Vec<(String, String)>, Problem> {
    raw.split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            match (unescape(k), unescape(v)) {
                (Some(k), Some(v)) => Ok((k, v)),
                _ => Err(Problem::invalid("/query", "Malformed query string".into())),
            }
        })
        .collect()
}

fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                out.push(u8::from_str_radix(text.get(i + 1..i + 3)?, 16).ok()?);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn query_string(params: &Map<String, Value>) -> String {
    params
        .iter()
        .map(|(k, v)| {
            let text = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            format!("{}={}", encode(k), encode(&text))
        })
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_v1::table::Lookup;

    fn route(method: &str, path: &str) -> &'static Route {
        match TABLE.find(method, path) {
            Lookup::Found(m) => m.route,
            _ => panic!("{method} {path}"),
        }
    }

    #[test]
    fn list_queries_become_the_existing_criteria() {
        let mut plan = Plan::default();
        let r = route("GET", "/v1/storefront/products");
        let out = query(
            r,
            "limit=5&cursor=abc&sort=-price&filter[category]=c1&filter[price][gte]=10&filter[id][in]=a,b&expand=facets&q=cup",
            &mut plan,
        )
        .unwrap();
        assert_eq!(
            Value::Object(out),
            json!({"limit":5,"after":"abc","sort":"price-desc","categoryId":"c1","minPrice":10.0,"ids":["a","b"],"facets":true,"search":"cup"})
        );
        assert_eq!(plan.limit, Some(5));
        let merchant = route("GET", "/v1/merchant/products");
        let out = query(
            merchant,
            "sort=-productNumber&filter[active]=true",
            &mut plan,
        )
        .unwrap();
        assert_eq!(
            Value::Object(out),
            json!({"sort":"number","direction":"desc","active":"true"})
        );
    }

    #[test]
    fn invalid_queries_name_the_parameter() {
        let mut plan = Plan::default();
        let r = route("GET", "/v1/storefront/products");
        for (raw, pointer) in [
            ("limit=0", "/query/limit"),
            ("limit=101", "/query/limit"),
            ("sort=colour", "/query/sort"),
            ("filter[colour]=red", "/query/filter[colour]"),
            ("filter[available]=yes", "/query/filter[available]"),
            ("expand=reviews", "/query/expand"),
            ("page=2", "/query/page"),
            ("limit=1&limit=2", "/query/limit"),
        ] {
            let problem = query(r, raw, &mut plan).err().unwrap();
            assert_eq!(problem.pointer.as_deref(), Some(pointer), "{raw}");
        }
        let search = route("GET", "/v1/storefront/search");
        assert_eq!(
            query(search, "", &mut plan)
                .err()
                .unwrap()
                .pointer
                .as_deref(),
            Some("/query/q")
        );
        let addresses = route("GET", "/v1/storefront/account/addresses");
        assert!(query(addresses, "cursor=x", &mut plan).is_err());
    }

    #[test]
    fn v1_headers_alias_the_transport_headers_and_conflicts_are_refused() {
        let mut headers = HeaderMap::new();
        headers.insert("veyndo-shop", HeaderValue::from_static("shop-a"));
        headers.insert("veyndo-channel", HeaderValue::from_static("web"));
        alias_headers(&mut headers).unwrap();
        assert_eq!(headers.get("x-tenant").unwrap(), "shop-a");
        assert_eq!(headers.get("sw-sales-channel-id").unwrap(), "web");
        assert!(headers.get("veyndo-shop").is_none());
        let mut same = HeaderMap::new();
        same.insert("veyndo-shop", HeaderValue::from_static("shop-a"));
        same.insert("x-tenant", HeaderValue::from_static("shop-a"));
        assert!(alias_headers(&mut same).is_ok());
        let mut both = HeaderMap::new();
        both.insert("veyndo-shop", HeaderValue::from_static("shop-a"));
        both.insert("x-tenant", HeaderValue::from_static("shop-b"));
        assert_eq!(
            alias_headers(&mut both).err().unwrap().pointer.as_deref(),
            Some("/headers/Veyndo-Shop")
        );
    }

    #[test]
    fn if_match_and_idempotency_keys_are_checked() {
        let r = route("PUT", "/v1/merchant/products/x");
        let mut headers = HeaderMap::new();
        assert_eq!(
            if_match(r, &headers).err().unwrap().status,
            StatusCode::PRECONDITION_REQUIRED
        );
        headers.insert(header::IF_MATCH, HeaderValue::from_static("W/\"3\""));
        assert!(if_match(r, &headers).is_err());
        headers.insert(header::IF_MATCH, HeaderValue::from_static("\"3\""));
        assert_eq!(if_match(r, &headers).unwrap(), Some(3));
        let post = route("POST", "/v1/storefront/carts");
        let mut headers = HeaderMap::new();
        assert!(idempotency_key(post, &Method::POST, &headers).is_err());
        headers.insert("idempotency-key", HeaderValue::from_static("k 1"));
        assert!(idempotency_key(post, &Method::POST, &headers).is_err());
        headers.insert("idempotency-key", HeaderValue::from_static("k-1"));
        assert_eq!(
            idempotency_key(post, &Method::POST, &headers)
                .unwrap()
                .as_deref(),
            Some("k-1")
        );
        let field = route("POST", "/v1/merchant/customers");
        assert!(
            idempotency_key(field, &Method::POST, &headers).is_err(),
            "request keys need 8 characters"
        );
    }
}
