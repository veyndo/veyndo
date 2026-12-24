//! Report transport: one bounded report query or the figures of the business models per request.
use crate::domain::business_figures::BusinessFigures;
use crate::service::reports::{business, invoke};
use axum::Json;
use axum::extract::State as Shared;
use serde_json::Value;
use veyndo_core::{RequestContext, Result, State};

/// Runs the report the body describes.
pub async fn report(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(invoke(&a, &h, &v).await?))
}

/// `GET /api/merchant/reports/business`
pub async fn business_figures(
    Shared(a): Shared<State>,
    h: RequestContext,
) -> Result<Json<BusinessFigures>> {
    Ok(Json(business(&a, &h).await?))
}
