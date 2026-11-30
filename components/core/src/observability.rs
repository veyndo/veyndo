//! Server-generated request correlation, route metrics and safe structured events, without tokens, query strings or bodies.
use axum::{extract::MatchedPath, extract::Request, middleware::Next, response::Response};
use tracing::Instrument;
pub mod diagnostics;
pub mod routes;
pub async fn request(req: Request, next: Next) -> Response {
    let id = veyndo_runtime::trace::fresh();
    let method = req.method().as_str().to_string();
    // Only route templates, never resource IDs, query strings or OAuth callback secrets.
    let counter = routes::global().counter(
        req.method(),
        req.extensions()
            .get::<MatchedPath>()
            .map_or(routes::UNMATCHED, MatchedPath::as_str),
    );
    let span = tracing::info_span!("http",trace_id=%id,method=%method);
    let started = std::time::Instant::now();
    veyndo_runtime::trace::scoped(
        id.clone(),
        async {
            let (mut response, transactions) =
                veyndo_runtime::request_cost::measured(next.run(req)).await;
            let elapsed = started.elapsed();
            tracing::info!(
                status = response.status().as_u16(),
                elapsed_ms = elapsed.as_millis() as u64,
                db_transactions = transactions,
                "http_completed"
            );
            counter.record(response.status(), elapsed, transactions);
            response
                .headers_mut()
                .insert("x-request-id", id.parse().unwrap());
            routes::count_body(response, counter)
        }
        .instrument(span),
    )
    .await
}
