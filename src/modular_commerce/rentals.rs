//! Rental handover and return commands.
use super::{
    App, Deserialize, Json, RequestContext, Result, Router, SecureRoutes, State, Value, bad,
    cap_store, json, merchant, order_store, post, uid,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreateRentalReq {
    id: Option<String>,
    order_id: String,
    resource_key: String,
    allocation_id: Option<String>,
    #[serde(default)]
    deposit_minor: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TransitionRentalReq {
    id: String,
    action: String,
    revision: i64,
    #[serde(default)]
    damage_minor: i64,
}

pub(super) async fn exec_create_rental(a: &App, t: &str, req: CreateRentalReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let rental = order_store::create_rental(
        &mut tx,
        t,
        &id,
        &req.order_id,
        &req.resource_key,
        req.allocation_id.as_deref(),
        req.deposit_minor,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(rental).map_err(|e| bad(e.to_string()))
}

async fn create_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CreateRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_create_rental(&a, &t, req).await?))
}

pub(super) async fn exec_transition_rental(
    a: &App,
    t: &str,
    req: TransitionRentalReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let rental = order_store::transition_rental(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.damage_minor,
    )
    .await?;
    let mut capacity_released = false;
    if matches!(req.action.as_str(), "return_clean" | "close")
        && let Some(alloc_id) = rental.allocation_id.as_deref()
    {
        capacity_released = cap_store::release_window(&mut tx, t, alloc_id).await?;
    }
    tx.commit().await?;
    Ok(json!({
        "rental": rental,
        "capacityReleased": capacity_released,
    }))
}

async fn transition_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<TransitionRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_transition_rental(&a, &t, req).await?))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/rentals",
            &[("POST", "orders.write")],
            post(create_rental),
        )
        .secure_route(
            "/api/merchant/commerce/rentals/transition",
            &[("POST", "orders.write")],
            post(transition_rental),
        )
}
