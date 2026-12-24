//! The simulator lives in the intelligence component; the server registers their routes and lends the agent port.
use crate::agent_host::Host;
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Json;
use axum::Router;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::routing::get;
use axum::routing::post;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
pub(crate) use veyndo_intelligence::service::scenarios::{capabilities, schema, visible};
pub(crate) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    veyndo_intelligence::service::scenarios::invoke(&Host(a), h, name, v).await
}
pub(super) async fn execute(
    a: &App,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    veyndo_intelligence::service::scenarios::execute(&Host(a), t, id, h, request).await
}
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/agent/scenarios",
            &[("POST", "assistant.use"), ("GET", "assistant.use")],
            post(create).get(list),
        )
        .secure_route(
            "/api/agent/scenario-businesses",
            &[("POST", "assistant.use")],
            post(business),
        )
        .secure_route(
            "/api/agent/scenario-years",
            &[("POST", "assistant.use"), ("GET", "assistant.use")],
            post(year).get(year_plan),
        )
        .secure_route(
            "/api/agent/scenario-years/{id}/evidence",
            &[("GET", "assistant.use")],
            get(year_evidence),
        )
        .secure_route(
            "/api/agent/scenario-years/{id}/comparison",
            &[("GET", "assistant.use")],
            get(year_comparison),
        )
        .secure_route(
            "/api/agent/scenario-clock",
            &[("POST", "environments.manage")],
            post(clock),
        )
        .secure_route(
            "/api/agent/scenarios/{id}/stop",
            &[("POST", "assistant.use")],
            post(stop),
        )
        .secure_route(
            "/api/agent/scenario-stock",
            &[("POST", "catalog.write")],
            post(stock),
        )
        .secure_route(
            "/api/agent/scenario-readiness",
            &[("GET", "assistant.use")],
            get(readiness),
        )
        .secure_route(
            "/api/agent/scenario-probes",
            &[("POST", "assistant.use"), ("GET", "assistant.use")],
            post(probe).get(attacks),
        )
        .secure_route(
            "/api/agent/scenarios/{id}",
            &[("GET", "assistant.use")],
            get(status),
        )
}
async fn create(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(invoke(&a, &h, "merchant.scenario.create", &v).await?))
}
async fn business(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.business", &v).await?,
    ))
}
async fn year(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(invoke(&a, &h, "merchant.scenario.year", &v).await?))
}
async fn year_plan(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.year.plan", &json!({})).await?,
    ))
}
/// Which bookings of a year to show.
#[derive(Deserialize)]
struct Behind {
    figure: Option<String>,
    /// The part of the offer the figure is counted for.
    part: Option<String>,
    after: Option<i32>,
}
async fn year_evidence(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(behind): Query<Behind>,
) -> Result<Json<Value>> {
    let after = behind.after.unwrap_or(0);
    let mut v = json!({"id":id,"after":after});
    for (name, value) in [("figure", behind.figure), ("part", behind.part)] {
        if let Some(value) = value {
            v[name] = json!(value);
        }
    }
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.year.evidence", &v).await?,
    ))
}
/// The year to compare with.
#[derive(Deserialize)]
struct Other {
    shop: String,
    year: String,
}
async fn year_comparison(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(other): Query<Other>,
) -> Result<Json<Value>> {
    let v = json!({"id":id,"otherShop":other.shop,"otherId":other.year});
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.year.compare", &v).await?,
    ))
}
async fn clock(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.clock.set", &v).await?,
    ))
}
async fn stop(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.stop", &json!({"id":id})).await?,
    ))
}
async fn readiness(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.readiness", &json!({})).await?,
    ))
}
async fn stock(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(invoke(&a, &h, "merchant.scenario.stock", &v).await?))
}
async fn attacks(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.attacks", &json!({})).await?,
    ))
}
async fn probe(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.probe", &json!({})).await?,
    ))
}
async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.list", &json!({})).await?,
    ))
}
async fn status(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    Ok(Json(
        invoke(&a, &h, "merchant.scenario.status", &json!({"id":id})).await?,
    ))
}
