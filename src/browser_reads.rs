//! Cross-origin calls of the public Store API, limited to the operations in contracts/browser-reads.json.
//!
//! The handbook's Try-it panels and browser storefronts on another origin may read public catalog data, and the
//! embeddable offer flow may fill a guest cart and hand it to the shop's own checkout.
//! Only listed method/path templates qualify, never with a bearer credential, buyer token or cookie,
//! and a preflight may only ask for the listed headers; the cart's own token is one of them for the cart operations
//! alone. Credentials are never allowed (`*` origin), so a browser cannot attach cookies to a readable response.
//! POST /mcp keeps its own origin policy.
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::LazyLock;

/// The header that carries the token of one cart.
const CART: &str = "sw-context-token";

type Operations = Vec<(Method, Vec<String>)>;

struct Policy {
    headers: Vec<String>,
    reads: Operations,
    cart: Operations,
}

/// What another origin may do with a listed operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admission {
    Read,
    /// Works on one guest cart, named by its token.
    Cart,
}

static POLICY: LazyLock<Policy> =
    LazyLock::new(|| parse(include_str!("../contracts/browser-reads.json")));

/// The wire shape of contracts/browser-reads.json; `body` and `description` serve the handbook only.
#[derive(serde::Deserialize)]
struct Contract {
    headers: Vec<String>,
    reads: Vec<Operation>,
    cart: Vec<Operation>,
}

#[derive(serde::Deserialize)]
struct Operation {
    method: String,
    path: String,
}

fn parse(text: &str) -> Policy {
    let contract: Contract = serde_json::from_str(text).expect("browser read contract");
    let headers = contract
        .headers
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    Policy {
        headers,
        reads: operations(&contract.reads),
        cart: operations(&contract.cart),
    }
}

fn operations(listed: &[Operation]) -> Operations {
    listed
        .iter()
        .map(|one| {
            let method = Method::from_bytes(one.method.as_bytes()).expect("HTTP method");
            assert!(
                method == Method::GET || method == Method::POST,
                "browser operations are GET or POST"
            );
            (method, segments(&one.path).map(str::to_owned).collect())
        })
        .collect()
}

fn segments(path: &str) -> impl Iterator<Item = &str> {
    path.trim_start_matches('/').split('/')
}

/// A `{name}` template segment matches exactly one non-empty path segment.
fn matches(template: &[String], path: &str) -> bool {
    let parts: Vec<&str> = segments(path).collect();
    template.len() == parts.len()
        && template.iter().zip(&parts).all(|(t, p)| {
            if t.starts_with('{') {
                !p.is_empty()
            } else {
                t == p
            }
        })
}

fn admitted(policy: &Policy, method: &Method, path: &str) -> Option<Admission> {
    let listed = |operations: &Operations| {
        operations
            .iter()
            .any(|(m, template)| m == method && matches(template, path))
    };
    if listed(&policy.cart) {
        Some(Admission::Cart)
    } else {
        listed(&policy.reads).then_some(Admission::Read)
    }
}

/// Whether the request names a person or a cart another origin has no business with here.
fn credentialed(headers: &HeaderMap, admission: Admission) -> bool {
    headers.contains_key(header::AUTHORIZATION)
        || headers.contains_key(header::COOKIE)
        || headers.contains_key("x-customer-token")
        || (admission != Admission::Cart && headers.contains_key(CART))
}

fn allowed_headers(policy: &Policy, admission: Admission) -> Vec<&str> {
    let cart = (admission == Admission::Cart).then_some(CART);
    policy
        .headers
        .iter()
        .map(String::as_str)
        .chain(cart)
        .collect()
}

fn requested_headers_allowed(policy: &Policy, headers: &HeaderMap, admission: Admission) -> bool {
    let Some(requested) = headers.get(header::ACCESS_CONTROL_REQUEST_HEADERS) else {
        return true;
    };
    let Ok(requested) = requested.to_str() else {
        return false;
    };
    let allowed = allowed_headers(policy, admission);
    requested
        .split(',')
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .all(|h| allowed.contains(&h.as_str()))
}

fn preflight(policy: &Policy, method: &Method, admission: Admission) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_str(method.as_str()).expect("method header"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_str(&allowed_headers(policy, admission).join(", ")).expect("header list"),
    );
    headers.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("600"),
    );
    response
}

pub(crate) async fn apply(request: Request, next: Next) -> Response {
    if !request.headers().contains_key(header::ORIGIN) {
        return next.run(request).await;
    }
    let policy = &*POLICY;
    let path = request.uri().path().to_owned();
    if request.method() == Method::OPTIONS {
        let asked = request
            .headers()
            .get(header::ACCESS_CONTROL_REQUEST_METHOD)
            .and_then(|v| Method::from_bytes(v.as_bytes()).ok());
        let listed = asked.and_then(|m| Some((admitted(policy, &m, &path)?, m)));
        if let Some((admission, method)) = listed {
            if requested_headers_allowed(policy, request.headers(), admission) {
                return preflight(policy, &method, admission);
            }
            // A listed operation asked for a credential or another header: refuse without CORS headers.
            return StatusCode::FORBIDDEN.into_response();
        }
        return next.run(request).await;
    }
    let open = admitted(policy, request.method(), &path)
        .is_some_and(|admission| !credentialed(request.headers(), admission));
    let mut response = next.run(request).await;
    if open {
        response.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> &'static Policy {
        &POLICY
    }

    #[test]
    fn contract_parses_and_names_no_credential() {
        assert!(!policy().reads.is_empty());
        assert!(policy().headers.iter().any(|h| h == "x-tenant"));
        assert!(!policy().headers.iter().any(|h| h == "authorization"));
        assert!(!policy().headers.iter().any(|h| h == "sw-context-token"));
    }

    #[test]
    fn templates_match_one_segment_per_parameter() {
        let p = policy();
        let reads = |method, path| admitted(p, &method, path) == Some(Admission::Read);
        let closed = |method, path| admitted(p, &method, path).is_none();
        assert!(reads(Method::POST, "/store-api/product"));
        assert!(reads(Method::GET, "/store-api/product/coat-m"));
        assert!(reads(Method::GET, "/store-api/commerce/tasks/machine-hire"));
        assert!(closed(Method::GET, "/store-api/product/"));
        assert!(closed(Method::GET, "/store-api/product/a/b/c"));
        assert!(closed(Method::DELETE, "/store-api/product/coat-m"));
        assert!(closed(Method::GET, "/store-api/account/orders"));
        assert!(closed(Method::POST, "/store-api/checkout/order"));
        assert!(closed(Method::POST, "/mcp"));
    }

    #[test]
    fn the_embedded_flow_fills_a_guest_cart_and_nothing_else() {
        let p = policy();
        for path in [
            "/store-api/checkout/cart",
            "/store-api/checkout/cart/line-item",
            "/store-api/commerce/capacity/reserve",
            "/store-api/commerce/capacity/release",
            "/store-api/checkout/handoff",
        ] {
            assert_eq!(
                admitted(p, &Method::POST, path),
                Some(Admission::Cart),
                "{path}"
            );
        }
        for (method, path) in [
            (Method::GET, "/store-api/checkout/cart"),
            (Method::PUT, "/store-api/checkout/cart"),
            (Method::POST, "/store-api/checkout/handoff/recover"),
            (Method::POST, "/store-api/checkout/order"),
            (Method::GET, "/store-api/account/commerce"),
            (Method::POST, "/store-api/commerce/eis/execute"),
            (Method::GET, "/store-api/commerce/entitlements/cart-1"),
        ] {
            assert_eq!(admitted(p, &method, path), None, "{method} {path}");
        }
        let sent = |name: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(name, HeaderValue::from_static("a"));
            headers
        };
        // Only a cart operation takes the token of a cart; no operation takes a person's credential.
        assert!(!credentialed(&sent(CART), Admission::Cart));
        assert!(credentialed(&sent(CART), Admission::Read));
        for name in ["authorization", "cookie", "x-customer-token"] {
            for admission in [Admission::Cart, Admission::Read] {
                assert!(credentialed(&sent(name), admission), "{name}");
            }
        }
        let mut asked = HeaderMap::new();
        asked.insert(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            HeaderValue::from_static("content-type, x-tenant, sw-context-token"),
        );
        assert!(requested_headers_allowed(p, &asked, Admission::Cart));
        assert!(!requested_headers_allowed(p, &asked, Admission::Read));
    }

    #[test]
    fn credentials_and_unlisted_headers_are_refused() {
        let p = policy();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            HeaderValue::from_static("content-type, x-tenant"),
        );
        assert!(requested_headers_allowed(p, &headers, Admission::Read));
        headers.insert(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            HeaderValue::from_static("x-tenant, authorization"),
        );
        assert!(!requested_headers_allowed(p, &headers, Admission::Read));
        headers.insert(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            HeaderValue::from_static("sw-context-token"),
        );
        assert!(!requested_headers_allowed(p, &headers, Admission::Read));
        let mut sent = HeaderMap::new();
        assert!(!credentialed(&sent, Admission::Read));
        sent.insert(header::COOKIE, HeaderValue::from_static("a=b"));
        assert!(credentialed(&sent, Admission::Read));
    }
}
