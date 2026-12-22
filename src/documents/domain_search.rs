//! Knowledge domain search route; the intelligence component owns the domains, their rights and the retrieval.
use crate::foundation::App;
use axum::Json;
use axum::extract::State;
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;

pub(crate) async fn search(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_intelligence::service::domain_search::search(a.models(), &h, &v).await?,
    ))
}
