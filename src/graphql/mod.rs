//! GraphQL transport for storefront and merchant clients: limits and runs queries whose resolvers call existing owners.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use async_graphql::parser::types::{DocumentOperations, OperationType, Selection};
use async_graphql::{EmptySubscription, ErrorExtensions, ObjectType, Schema, SubscriptionType};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use veyndo_core::Error;
use veyndo_core::request_context::RequestContext;

mod document;
mod loaders;
mod merchant;
pub(crate) mod runtime;
mod storefront;
pub(crate) use runtime::metrics;
use runtime::{Outcome, settings};

/// The storefront endpoint every Store API layer (admission, channel access, rate limits, cache) already classifies.
pub(crate) const STOREFRONT_PATH: &str = "/store-api/graphql";
/// The public alias of the storefront endpoint; rewritten to [`STOREFRONT_PATH`] before routing.
const ALIAS: &str = "/graphql";
pub(crate) const MERCHANT_PATH: &str = "/api/graphql";
/// Deepest selection nesting a query may use; `GRAPHQL_MAX_DEPTH` may only lower it.
pub(crate) const MAX_DEPTH: usize = 10;
/// Highest computed query cost (a list field costs its page size times its selection); `GRAPHQL_MAX_COMPLEXITY` may lower it.
pub(crate) const MAX_COMPLEXITY: usize = 5_000;
/// Delegated reads and writes one request may start (one per loader batch); `GRAPHQL_MAX_CALLS` may lower it.
pub(crate) const MAX_CALLS: usize = 40;

type Graph<Q, M> = Schema<Q, M, EmptySubscription>;
pub(crate) type StorefrontSchema = Graph<storefront::Query, storefront::Mutation>;
pub(crate) type MerchantSchema = Graph<merchant::Query, merchant::Mutation>;

fn build<Q, M>(query: Q, mutation: M) -> Graph<Q, M>
where
    Q: ObjectType + 'static,
    M: ObjectType + 'static,
    EmptySubscription: SubscriptionType,
{
    let settings = settings();
    let builder = Schema::build(query, mutation, EmptySubscription)
        .limit_depth(settings.depth)
        .limit_complexity(settings.complexity)
        .limit_recursive_depth(32)
        .limit_directives(8);
    if settings.introspection {
        builder.finish()
    } else {
        builder.disable_introspection().finish()
    }
}

pub(crate) static STOREFRONT: LazyLock<StorefrontSchema> =
    LazyLock::new(|| build(storefront::Query, storefront::Mutation));
pub(crate) static MERCHANT: LazyLock<MerchantSchema> =
    LazyLock::new(|| build(merchant::Query, merchant::Mutation));

pub(crate) fn router() -> Router<App> {
    // Reading the settings here makes an invalid GRAPHQL* variable stop startup.
    let _ = settings();
    Router::new()
        .route(
            "/store-api/graphql",
            get(storefront_endpoint).post(storefront_endpoint),
        )
        .route(
            "/store-api/graphql/schema.graphql",
            get(|| async { schema_text(settings().surfaces.storefront(), || STOREFRONT.sdl()) }),
        )
        .secure_route(
            "/api/graphql",
            &[("GET", "read"), ("POST", "read")],
            get(merchant_endpoint).post(merchant_endpoint),
        )
        .secure_route(
            "/api/graphql/schema.graphql",
            &[("GET", "read")],
            get(|| async { schema_text(settings().surfaces.merchant(), || MERCHANT.sdl()) }),
        )
}

/// The SDL of an enabled endpoint; hidden like introspection when that is off.
fn schema_text(enabled: bool, text: impl FnOnce() -> String) -> Response {
    if !enabled || !settings().introspection {
        return disabled();
    }
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        )],
        text(),
    )
        .into_response()
}

fn disabled() -> Response {
    metrics().refused();
    Error(
        StatusCode::NOT_FOUND,
        "GraphQL is not enabled on this deployment".into(),
    )
    .into_response()
}

/// `/graphql` is served by the storefront endpoint: rewriting it before routing gives it every Store API rule.
pub(crate) fn alias(mut request: Request) -> Request {
    if request.uri().path() == ALIAS {
        let target = match request.uri().query() {
            Some(query) => format!("{STOREFRONT_PATH}?{query}"),
            None => STOREFRONT_PATH.to_owned(),
        };
        if let Ok(uri) = target.parse::<Uri>() {
            *request.uri_mut() = uri;
        }
    }
    request
}

/// Operations whose committed event already renews the public reads they affect.
const EVENTED: [&str; 2] = ["merchant.product.save", "merchant.product.create"];

/// One request's delegation budget, shared by its resolvers and loaders.
pub(crate) struct Call {
    pub(crate) app: App,
    pub(crate) h: RequestContext,
    calls: AtomicUsize,
    wrote: AtomicBool,
}
impl Call {
    fn new(app: App, h: RequestContext) -> Arc<Self> {
        Arc::new(Self {
            app,
            h,
            calls: AtomicUsize::new(0),
            wrote: AtomicBool::new(false),
        })
    }
    /// Counts one delegated read or write; past the call limit the field fails instead of fanning out.
    pub(crate) fn admit(&self) -> async_graphql::Result<()> {
        let limit = settings().calls;
        if self.calls.fetch_add(1, Relaxed) >= limit {
            let mut error = async_graphql::Error::new(format!(
                "A GraphQL request may start at most {limit} delegated reads and writes"
            ));
            error = error.extend_with(|_, e| {
                e.set("code", "QUOTA_EXCEEDED");
                e.set("kind", "quota_exceeded");
                e.set("status", 429);
                e.set("retryable", false);
            });
            return Err(error);
        }
        Ok(())
    }
    /// One native operation through the shared dispatcher: same admission, input schema and owner as MCP.
    pub(crate) async fn operation(&self, name: &str, args: Value) -> async_graphql::Result<Value> {
        self.admit()?;
        let value = crate::capabilities::invoke(&self.app, &self.h, name, &args)
            .await
            .map_err(problem)?;
        // Product saves publish their own typed `product.*` event, like their REST routes (`public_cache::EVENTED`).
        if crate::capabilities::writes(name) && !EVENTED.contains(&name) {
            self.wrote.store(true, Relaxed);
        }
        Ok(value)
    }
}

/// A Store API or operation failure as a GraphQL error: the detail is the message, the problem the extensions.
pub(crate) fn problem(error: Error) -> async_graphql::Error {
    let fields = error.problem();
    let mut converted = async_graphql::Error::new(error.1.clone());
    converted = converted.extend_with(|_, extensions| {
        if let Value::Object(fields) = &fields {
            for (key, value) in fields {
                if key == "code" || key == "detail" {
                    continue;
                }
                if let Ok(value) = async_graphql::Value::from_json(value.clone()) {
                    extensions.set(key, value);
                }
            }
            let kind = fields
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("internal_error");
            extensions.set("code", kind.to_ascii_uppercase());
        }
    });
    converted
}

/// The selected operation of a parsed request document.
fn selected<'d>(
    document: &'d async_graphql::parser::types::ExecutableDocument,
    name: Option<&str>,
) -> Option<&'d async_graphql::parser::types::OperationDefinition> {
    match (&document.operations, name) {
        (DocumentOperations::Single(op), _) => Some(&op.node),
        (DocumentOperations::Multiple(ops), Some(name)) => ops.get(name).map(|op| &op.node),
        (DocumentOperations::Multiple(ops), None) if ops.len() == 1 => {
            ops.values().next().map(|op| &op.node)
        }
        _ => None,
    }
}

/// Root fields an anonymous visitor may share through the public response cache; they read only catalogue,
/// navigation and currency facts. Carts, accounts, checkout and every mutation stay personal.
const PUBLIC_FIELDS: [&str; 7] = [
    "products",
    "product",
    "navigation",
    "currencies",
    "__typename",
    "__schema",
    "__type",
];

/// Whether a storefront GraphQL request is a pure public read; the response cache stores nothing else.
pub(crate) fn public(method: &Method, uri: &Uri, body: &[u8]) -> bool {
    let Some(request) = parse(method, uri, body) else {
        return false;
    };
    let Ok(document) = async_graphql::parser::parse_query(&request.query) else {
        return false;
    };
    let Some(operation) = selected(&document, request.operation_name.as_deref()) else {
        return false;
    };
    operation.ty == OperationType::Query
        && operation.selection_set.node.items.iter().all(|item| {
            matches!(&item.node, Selection::Field(field)
                if PUBLIC_FIELDS.contains(&field.node.name.node.as_str()))
        })
}

/// The single GraphQL request of a GET query string or JSON body; batches are refused.
fn parse(method: &Method, uri: &Uri, body: &[u8]) -> Option<async_graphql::Request> {
    if method == Method::GET {
        let query = uri.query().unwrap_or("");
        let mut request = async_graphql::Request::new("");
        let mut variables = None;
        for (key, value) in form_urlencoded(query) {
            match key.as_str() {
                "query" => request.query = value,
                "operationName" => request.operation_name = Some(value),
                "variables" => variables = Some(value),
                _ => {}
            }
        }
        if let Some(variables) = variables {
            let variables: Value = serde_json::from_str(&variables).ok()?;
            request.variables = async_graphql::Variables::from_json(variables);
        }
        return (!request.query.is_empty()).then_some(request);
    }
    serde_json::from_slice::<async_graphql::Request>(body).ok()
}

/// Decodes `application/x-www-form-urlencoded` pairs of a query string.
fn form_urlencoded(query: &str) -> Vec<(String, String)> {
    fn decode(text: &str) -> Option<String> {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'+' => out.push(b' '),
                b'%' => {
                    let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
                    out.push(u8::from_str_radix(hex, 16).ok()?);
                    i += 2;
                }
                b => out.push(b),
            }
            i += 1;
        }
        String::from_utf8(out).ok()
    }
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(key)?, decode(value)?))
        })
        .collect()
}

fn refused(status: StatusCode, detail: &str) -> Response {
    metrics().refused();
    Error(status, detail.into()).into_response()
}

/// The kind of each error for the counters; a refused document (depth, complexity) has no Problem and counts as `limit`.
fn kinds(errors: &[async_graphql::ServerError]) -> Vec<String> {
    errors
        .iter()
        .map(|error| {
            let kind = error
                .extensions
                .as_ref()
                .and_then(|e| e.get("kind"))
                .and_then(|v| match v {
                    async_graphql::Value::String(s) => Some(s.clone()),
                    _ => None,
                });
            kind.unwrap_or_else(|| {
                let message = error.message.to_ascii_lowercase();
                if message.contains("too deep") || message.contains("too complex") {
                    "limit".into()
                } else {
                    "document".into()
                }
            })
        })
        .collect()
}

/// A client-chosen operation name, bounded for logs.
fn operation_label(name: Option<&str>) -> String {
    name.filter(|n| n.len() <= 64 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .unwrap_or("anonymous")
        .to_owned()
}

/// Parses, checks and executes one request against a schema with this request's identity and loaders.
async fn execute<Q, M>(
    schema: &Graph<Q, M>,
    merchant: bool,
    call: Arc<Call>,
    method: Method,
    uri: Uri,
    body: Bytes,
    data: impl FnOnce(async_graphql::Request) -> async_graphql::Request,
) -> Response
where
    Q: ObjectType + 'static,
    M: ObjectType + 'static,
{
    let Some(request) = parse(&method, &uri, &body) else {
        return refused(
            StatusCode::BAD_REQUEST,
            "Send one GraphQL request: {\"query\":…,\"variables\":…} or a GET query string",
        );
    };
    let mutation = match async_graphql::parser::parse_query(&request.query) {
        Ok(document) => selected(&document, request.operation_name.as_deref())
            .is_some_and(|op| op.ty == OperationType::Mutation),
        Err(_) => false,
    };
    if mutation && method == Method::GET {
        return refused(
            StatusCode::METHOD_NOT_ALLOWED,
            "GraphQL mutations require POST",
        );
    }
    let surface = if merchant { "merchant" } else { "storefront" };
    let span = tracing::info_span!("graphql", surface, operation = %operation_label(request.operation_name.as_deref()), mutation);
    let request = data(request.data(call.clone()));
    let mut response = tracing::Instrument::instrument(schema.execute(request), span.clone()).await;
    let delegated = call.calls.load(Relaxed).min(settings().calls + 1);
    let errors = kinds(&response.errors);
    for (error, kind) in response.errors.iter().zip(&errors) {
        if kind == "internal_error" {
            // The detail stays out of the log like the REST access log; path and surface locate the field.
            span.in_scope(|| tracing::warn!(path = ?error.path, "graphql field failed with an internal error"));
        }
    }
    metrics().record(&Outcome {
        merchant,
        mutation,
        delegated,
        errors,
    });
    response.extensions.insert(
        "veyndo".into(),
        async_graphql::Value::from_json(json!({"delegatedCalls":delegated})).unwrap_or_default(),
    );
    let failed = !response.errors.is_empty();
    let mut http = axum::Json(response).into_response();
    if failed || mutation {
        http.headers_mut().insert(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
    }
    if call.wrote.load(Relaxed)
        && let Ok(tenant) = veyndo_core::shop_scope::tenant(&call.h)
    {
        crate::performance::public_cache::merchant_wrote(&call.app, &tenant).await;
    }
    http
}

/// `GET|POST /store-api/graphql` (and `/graphql`): storefront queries and cart/checkout mutations.
async fn storefront_endpoint(
    State(a): State<App>,
    h: RequestContext,
    method: Method,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !settings().surfaces.storefront() {
        return disabled();
    }
    let call = Call::new(a, h);
    let products = loaders::storefront_products(&call);
    execute(&STOREFRONT, false, call, method, uri, body, |request| {
        request.data(products)
    })
    .await
}

/// `GET|POST /api/graphql`: merchant reads and writes; every field runs its native operation's admission.
async fn merchant_endpoint(
    State(a): State<App>,
    h: RequestContext,
    method: Method,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !settings().surfaces.merchant() {
        return disabled();
    }
    let call = Call::new(a, h);
    let categories = loaders::merchant_categories(&call);
    execute(&MERCHANT, true, call, method, uri, body, |request| {
        request.data(categories)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The committed SDL is the published contract; `VEYNDO_WRITE_GRAPHQL_SDL=1` rewrites it after a schema change.
    #[test]
    fn committed_sdl_matches_the_schemas() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("contracts/graphql");
        for (file, text) in [
            ("storefront.graphql", STOREFRONT.sdl()),
            ("merchant.graphql", MERCHANT.sdl()),
        ] {
            let path = root.join(file);
            if std::env::var_os("VEYNDO_WRITE_GRAPHQL_SDL").is_some() {
                std::fs::create_dir_all(&root).unwrap();
                std::fs::write(&path, &text).unwrap();
            }
            let committed = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                committed == text,
                "{file} differs from the schema; run VEYNDO_WRITE_GRAPHQL_SDL=1 cargo test --bin veyndo graphql"
            );
        }
    }

    #[test]
    fn only_anonymous_catalogue_queries_are_public() {
        let post = |query: &str| {
            public(
                &Method::POST,
                &Uri::from_static(STOREFRONT_PATH),
                json!({"query":query}).to_string().as_bytes(),
            )
        };
        assert!(post("{ products { elements { id } } }"));
        assert!(post(
            "query Q { product(id:\"mug\") { product { name } } navigation { complete } }"
        ));
        assert!(!post("{ cart { id } }"));
        assert!(!post("{ products { elements { id } } customer { email } }"));
        assert!(!post("mutation { cartCreate { id } }"));
        assert!(!post("{ ...F } fragment F on Query { cart { id } }"));
        assert!(!post("not graphql"));
        assert!(!post(
            "query A { products { hasMore } } query B { cart { id } }"
        ));
        let get = Uri::from_static("/store-api/graphql?query=%7B+products+%7B+hasMore+%7D+%7D");
        assert!(public(&Method::GET, &get, b""));
        assert!(!public(
            &Method::POST,
            &get,
            b"[{\"query\":\"{products{hasMore}}\"}]"
        ));
    }

    #[test]
    fn the_alias_keeps_its_query_and_nothing_else_moves() {
        let request = |uri: &str| {
            alias(
                Request::builder()
                    .uri(uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
        };
        assert_eq!(
            request("/graphql?query=x").uri(),
            "/store-api/graphql?query=x"
        );
        assert_eq!(request("/graphql").uri(), STOREFRONT_PATH);
        assert_eq!(request("/graphql/x").uri(), "/graphql/x");
        assert_eq!(request("/api/graphql").uri(), MERCHANT_PATH);
    }

    #[test]
    fn problems_keep_their_pointer_and_name_their_kind() {
        let error = problem(veyndo_core::Failure::revision_at(7, "/revision", "Changed"));
        let value =
            serde_json::to_value(error.into_server_error(async_graphql::Pos::default())).unwrap();
        let extensions = value.get("extensions").cloned().unwrap_or_default();
        assert_eq!(extensions.get("code"), Some(&json!("REVISION_CONFLICT")));
        assert_eq!(extensions.get("pointer"), Some(&json!("/revision")));
        assert_eq!(extensions.get("currentRevision"), Some(&json!(7)));
        assert_eq!(extensions.get("status"), Some(&json!(409)));
    }
}
