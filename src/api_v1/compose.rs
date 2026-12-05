//! Price and stock subresources of a product: projections of the existing product editor route. A write reads the editor document, changes only its price or stock members and saves it through the same route at the If-Match clock, so the product owner keeps both CAS checks.
use super::call;
use super::request::Plan;
use super::response::{Problem, put};
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};
use std::convert::Infallible;
use tower::Service;

/// Price members of `commerce` that `PUT …/prices` may change.
const PRICE_FIELDS: [&str; 6] = [
    "price",
    "taxRate",
    "listPrice",
    "referencePrice",
    "regulationPrice",
    "advancedPrices",
];
/// Answers larger than this are not reshaped (the editor document is far smaller).
const MAX_DOCUMENT: usize = 4 * 1024 * 1024;

pub(crate) async fn run<S>(inner: S, name: &str, plan: &Plan, legacy: Request) -> Response
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    let (parts, _) = legacy.into_parts();
    let write = parts.method == Method::PUT;
    let template = parts.headers;
    let extensions = parts.extensions;
    let path = parts.uri.path().to_owned();
    let request = |method: Method, body: Option<&Value>| {
        let mut builder = Request::builder().method(method).uri(path.as_str());
        for (k, v) in &template {
            if k != header::CONTENT_LENGTH && k != header::CONTENT_TYPE {
                builder = builder.header(k, v);
            }
        }
        let mut request = match body {
            Some(value) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(value).unwrap_or_default())),
            None => builder.body(Body::empty()),
        }
        .unwrap_or_default();
        *request.extensions_mut() = extensions.clone();
        request
    };
    let (status, document) = match read(call(inner.clone(), request(Method::GET, None)).await).await
    {
        Ok(read) => read,
        Err(response) => return *response,
    };
    if write {
        let changed = match change(name, plan, document) {
            Ok(changed) => changed,
            Err(problem) => return failure(problem),
        };
        let saved = call(inner.clone(), request(Method::PUT, Some(&changed))).await;
        if !saved.status().is_success() {
            return saved;
        }
        return match read(call(inner, request(Method::GET, None)).await).await {
            Ok((status, document)) => project(name, plan, status, &document),
            Err(response) => *response,
        };
    }
    project(name, plan, status, &document)
}

/// The JSON document of a successful existing answer, or that answer unchanged.
async fn read(response: Response) -> Result<(StatusCode, Value), Box<Response>> {
    if !response.status().is_success() {
        return Err(Box::new(response));
    }
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, MAX_DOCUMENT).await.unwrap_or_default();
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(value) => Ok((parts.status, value)),
        Err(_) => Err(Box::new(Response::from_parts(parts, Body::from(bytes)))),
    }
}

/// The editor document with only the subresource's members replaced and the If-Match clock set.
fn change(name: &str, plan: &Plan, mut document: Value) -> Result<Value, Problem> {
    let body = plan.body.clone().unwrap_or(json!({}));
    let Value::Object(input) = body else {
        return Err(Problem::invalid(
            "",
            "The body must be a JSON object".into(),
        ));
    };
    let revision = plan.if_match.ok_or(
        Problem::new(
            StatusCode::PRECONDITION_REQUIRED,
            "validation_error",
            "If-Match with the resource's ETag required".into(),
        )
        .at("/headers/If-Match"),
    )?;
    let commerce = document
        .get_mut("commerce")
        .and_then(Value::as_object_mut)
        .ok_or(Problem::new(
            StatusCode::BAD_GATEWAY,
            "internal_error",
            "The product document has no commerce section".into(),
        ))?;
    match name {
        "product-prices" => {
            for (key, value) in input {
                if !PRICE_FIELDS.contains(&key.as_str()) {
                    return Err(Problem::invalid(
                        &format!("/{key}"),
                        format!("{key} is not a price field"),
                    ));
                }
                commerce.insert(key, value);
            }
            // Omitting stock selects the content clock; stock stays as stored.
            commerce.remove("stock");
            put(&mut document, "contentRevision", json!(revision));
        }
        "product-stock" => {
            if let Some(key) = input.keys().find(|k| *k != "stock") {
                return Err(Problem::invalid(
                    &format!("/{key}"),
                    format!("{key} is not a stock field"),
                ));
            }
            let stock = input
                .get("stock")
                .and_then(Value::as_i64)
                .filter(|n| *n >= 0)
                .ok_or(Problem::invalid(
                    "/stock",
                    "stock must be a non-negative integer".into(),
                ))?;
            // An explicit absolute quantity is checked against the aggregate clock.
            commerce.insert("stock".into(), json!(stock));
            put(&mut document, "revision", json!(revision));
        }
        _ => {
            return Err(Problem::new(
                StatusCode::NOT_FOUND,
                "not_found",
                "Unknown composed resource".into(),
            ));
        }
    }
    Ok(document)
}

/// The subresource view of an editor document.
fn project(name: &str, plan: &Plan, status: StatusCode, document: &Value) -> Response {
    let commerce = document.get("commerce").cloned().unwrap_or(json!({}));
    let id = plan.params.first().map(|(_, v)| v.clone()).or_else(|| {
        document
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
    });
    let mut view = Map::new();
    view.insert("productId".into(), json!(id));
    if name == "product-stock" {
        view.insert(
            "stock".into(),
            commerce.get("stock").cloned().unwrap_or(Value::Null),
        );
        view.insert(
            "revision".into(),
            document.get("revision").cloned().unwrap_or(Value::Null),
        );
    } else {
        view.insert(
            "currency".into(),
            document
                .pointer("/extra/priceCurrency")
                .cloned()
                .unwrap_or(Value::Null),
        );
        for key in PRICE_FIELDS {
            view.insert(
                key.into(),
                commerce.get(key).cloned().unwrap_or(Value::Null),
            );
        }
        view.insert(
            "contentRevision".into(),
            document
                .get("contentRevision")
                .cloned()
                .unwrap_or(Value::Null),
        );
    }
    (status, axum::Json(Value::Object(view))).into_response()
}

/// An adapter problem in the existing envelope, so `response::shape` renders it like any other failure.
fn failure(problem: Problem) -> Response {
    let mut entry = json!({"kind":problem.kind,"status":problem.status.as_u16(),"detail":problem.detail,"retryable":false});
    if let Some(pointer) = problem.pointer {
        put(&mut entry, "pointer", json!(pointer));
    }
    (problem.status, axum::Json(json!({"errors":[entry]}))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Value {
        json!({"id":"mug","revision":4,"contentRevision":2,"extra":{"priceCurrency":"EUR"},
            "commerce":{"price":10.0,"taxRate":19.0,"stock":7,"listPrice":null,"advancedPrices":[]}})
    }

    #[test]
    fn a_price_write_changes_prices_only_and_names_the_content_clock() {
        let plan = Plan {
            body: Some(json!({"price":12.5})),
            if_match: Some(2),
            ..Plan::default()
        };
        let changed = change("product-prices", &plan, editor()).unwrap();
        assert_eq!(changed["commerce"]["price"], 12.5);
        assert!(
            changed["commerce"].get("stock").is_none(),
            "stock is omitted"
        );
        assert_eq!(changed["contentRevision"], 2);
        assert_eq!(
            changed["revision"], 4,
            "the aggregate clock is left as read"
        );
        let unknown = Plan {
            body: Some(json!({"stock":1})),
            if_match: Some(2),
            ..Plan::default()
        };
        assert_eq!(
            change("product-prices", &unknown, editor())
                .err()
                .unwrap()
                .pointer
                .as_deref(),
            Some("/stock")
        );
    }

    #[test]
    fn a_stock_write_names_the_aggregate_clock() {
        let plan = Plan {
            body: Some(json!({"stock":3})),
            if_match: Some(4),
            ..Plan::default()
        };
        let changed = change("product-stock", &plan, editor()).unwrap();
        assert_eq!(changed["commerce"]["stock"], 3);
        assert_eq!(changed["revision"], 4);
        let negative = Plan {
            body: Some(json!({"stock":-1})),
            if_match: Some(4),
            ..Plan::default()
        };
        assert!(change("product-stock", &negative, editor()).is_err());
        let missing = Plan {
            body: Some(json!({"stock":1})),
            ..Plan::default()
        };
        assert_eq!(
            change("product-stock", &missing, editor())
                .err()
                .unwrap()
                .status,
            StatusCode::PRECONDITION_REQUIRED
        );
    }
}
