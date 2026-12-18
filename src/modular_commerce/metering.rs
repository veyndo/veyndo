//! Usage ingestion and immutable period closure.
use super::{
    App, Deserialize, Json, RequestContext, Result, Router, SecureRoutes, State, UsageTariff,
    Value, bad, merchant, meter_store, post,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RecordMeterReq {
    subscription_id: String,
    external_event_id: String,
    source: String,
    meter_unit: String,
    quantity: i64,
    period_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RateMeterReq {
    subscription_id: String,
    period_key: String,
    tariff_version: String,
    currency: String,
    meter_unit: String,
    tariff: UsageTariff,
}

pub(super) async fn exec_record_metering(a: &App, t: &str, req: RecordMeterReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let res = meter_store::record_measurement(
        &mut tx,
        t,
        &req.subscription_id,
        &req.external_event_id,
        &req.source,
        &req.meter_unit,
        req.quantity,
        &req.period_key,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(res).map_err(|e| bad(e.to_string()))
}

async fn record_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RecordMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_record_metering(&a, &t, req).await?))
}

pub(super) async fn exec_rate_metering(a: &App, t: &str, req: RateMeterReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let rated = meter_store::rate_period(
        &mut tx,
        t,
        &req.subscription_id,
        &req.period_key,
        &req.tariff_version,
        &req.currency,
        &req.meter_unit,
        &req.tariff,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(rated).map_err(|e| bad(e.to_string()))
}

async fn rate_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RateMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_rate_metering(&a, &t, req).await?))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/metering/record",
            &[("POST", "orders.write")],
            post(record_metering),
        )
        .secure_route(
            "/api/merchant/commerce/metering/rate",
            &[("POST", "orders.write")],
            post(rate_metering),
        )
}
