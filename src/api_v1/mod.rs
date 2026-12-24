//! API v1 protocol adapter: translates a /v1 request into the existing route it names, sends it through the same router (auth, permissions, tenant checks, rate limits, public cache), and shapes the answer per docs/api-style.md.
use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::response::Response;
use std::convert::Infallible;
use tower::{Service, ServiceExt};

mod compose;
mod replay;
mod request;
mod response;
pub(crate) mod table;

pub(crate) use replay::layer as replay;

/// Set on the translated request: which v1 route it serves and, for replayed POSTs, its key. Never read from the wire.
#[derive(Clone)]
pub(crate) struct V1Call {
    pub(crate) route: &'static table::Route,
    pub(crate) replay: Option<String>,
}

/// The served router with /v1 in front of it; every other path goes straight through.
pub(crate) fn front<S>(inner: S) -> Router
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + Sync + 'static,
    S::Future: Send + 'static,
{
    Router::new().fallback_service(tower::service_fn(move |request: Request| {
        let inner = inner.clone();
        async move { Ok::<_, Infallible>(serve(inner, request).await) }
    }))
}

/// Whether a path belongs to the v1 API.
pub(crate) fn is_v1(path: &str) -> bool {
    path == "/v1" || path.starts_with("/v1/")
}

async fn serve<S>(inner: S, request: Request) -> Response
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    if !is_v1(request.uri().path()) {
        return call(inner, request).await;
    }
    // The existing answer is read uncompressed (request::translate drops Accept-Encoding); the shaped one is compressed here.
    let shaped = tower::ServiceBuilder::new()
        .layer(crate::performance::delivery::compression())
        .service(tower::service_fn(move |request: Request| {
            let inner = inner.clone();
            async move { Ok::<_, Infallible>(v1(inner, request).await) }
        }));
    match shaped.oneshot(request).await {
        Ok(response) => response.map(Body::new),
        Err(never) => match never {},
    }
}

async fn v1<S>(inner: S, request: Request) -> Response
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    let instance = request.uri().path().to_owned();
    if instance == "/v1" || instance == "/v1/" {
        return response::index(request.method());
    }
    if instance == response::CONTRACT_PATH {
        return response::contract(request.method());
    }
    let head = request.method() == axum::http::Method::HEAD;
    let matched = match table::TABLE.find(request.method().as_str(), &instance) {
        table::Lookup::Found(matched) => matched,
        table::Lookup::Method(allowed) => return response::not_allowed(&instance, &allowed),
        table::Lookup::Missing => return response::missing(&instance),
    };
    let route = matched.route;
    let (legacy, plan) = match request::translate(matched, request).await {
        Ok(translated) => translated,
        Err(problem) => return response::problem(route, problem, &instance),
    };
    let answered = match &route.compose {
        Some(name) => compose::run(inner, name, &plan, legacy).await,
        None => call(inner, legacy).await,
    };
    let mut shaped = response::shape(route, &plan, answered, &instance).await;
    if head {
        *shaped.body_mut() = Body::empty();
    }
    shaped
}

/// One request through the served router.
pub(crate) async fn call<S>(inner: S, request: Request) -> Response
where
    S: Service<Request, Response = Response, Error = Infallible> + Send + 'static,
    S::Future: Send + 'static,
{
    match inner.oneshot(request).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}
