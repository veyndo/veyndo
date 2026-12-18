//! Window availability, buyer-bound holds and merchant allocation commands.
use super::{
    App, Deserialize, Error, Json, Path, RequestContext, Result, Router, SecureRoutes, State,
    StatusCode, Value, bad, cap_store, get, json, merchant, offers, post, tenant, uid,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PoolReq {
    resource_key: String,
    total_capacity: i32,
    #[serde(default = "unit_default")]
    unit: String,
}
fn unit_default() -> String {
    "unit".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReserveCapReq {
    id: Option<String>,
    resource_key: String,
    order_id: Option<String>,
    starts_at: i64,
    ends_at: i64,
    quantity: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReleaseCapReq {
    id: String,
}

pub(super) async fn exec_upsert_pool(a: &App, t: &str, req: PoolReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    cap_store::upsert_pool(&mut tx, t, &req.resource_key, req.total_capacity, &req.unit).await?;
    tx.commit().await?;
    Ok(
        json!({"resourceKey": req.resource_key, "totalCapacity": req.total_capacity, "unit": req.unit}),
    )
}

async fn upsert_pool(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<PoolReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_upsert_pool(&a, &t, req).await?))
}

pub(super) async fn exec_reserve_capacity(a: &App, t: &str, req: ReserveCapReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let alloc = cap_store::reserve_window(
        &mut tx,
        t,
        &id,
        &req.resource_key,
        req.order_id.as_deref(),
        req.starts_at,
        req.ends_at,
        req.quantity,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(alloc).map_err(|e| bad(e.to_string()))
}

async fn reserve_capacity(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReserveCapReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_reserve_capacity(&a, &t, req).await?))
}

pub(super) async fn exec_release_capacity(a: &App, t: &str, req: ReleaseCapReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let released = cap_store::release_window(&mut tx, t, &req.id).await?;
    tx.commit().await?;
    Ok(json!({"id": req.id, "released": released}))
}

async fn release_capacity(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleaseCapReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_release_capacity(&a, &t, req).await?))
}

async fn list_capacity(
    State(a): State<App>,
    h: RequestContext,
    Path(resource_key): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let rows = cap_store::list_for_resource(&mut tx, &t, &resource_key).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"resourceKey": resource_key, "allocations": rows}),
    ))
}

async fn storefront_pools_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let pools = cap_store::list_pools(&mut tx, &t).await?;
    tx.commit().await?;
    Ok(Json(json!({"pools": pools})))
}

async fn storefront_capacity_http(
    State(a): State<App>,
    h: RequestContext,
    Path(resource_key): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let pool = cap_store::pool(&mut tx, &t, &resource_key)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Capacity pool not found".into()))?;
    // Public availability never discloses individual claims or order references.
    let allocations: Vec<_> = cap_store::list_for_resource(&mut tx, &t, &resource_key)
        .await?
        .into_iter()
        .filter(|row| row.state != "released")
        .map(|row| json!({"startsAt":row.starts_at,"endsAt":row.ends_at,"quantity":row.quantity}))
        .collect();
    tx.commit().await?;
    Ok(Json(
        json!({"resourceKey":resource_key, "pool":pool, "allocations":allocations}),
    ))
}

pub(super) fn public_hold_id(actor: &str, nonce: &str) -> String {
    let owner = veyndo_host::plan::digest(&("capacity-hold-v1", actor, nonce));
    format!("hold_{nonce}_{}", &owner[..32])
}

async fn storefront_reserve_capacity_http(
    State(a): State<App>,
    h: RequestContext,
    Json(mut req): Json<ReserveCapReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    if req.id.is_some() || req.order_id.is_some() {
        return Err(bad("Reservation and order identifiers are server assigned"));
    }
    let actor = offers::hold_actor(&a, &h).await?;
    let id = public_hold_id(&actor, &uid());
    let subject = format!("alloc:{id}:{}", req.resource_key);
    if subject.len() > 160 {
        return Err(bad("Resource key exceeds capacity subject length"));
    }
    req.id = Some(id);
    let mut result = exec_reserve_capacity(&a, &t, req).await?;
    result
        .as_object_mut()
        .ok_or_else(|| bad("Invalid hold receipt"))?
        .insert("subjectId".into(), json!(subject));
    Ok(Json(result))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/capacity/pools",
            &[("POST", "settings.write")],
            post(upsert_pool),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/reserve",
            &[("POST", "orders.write")],
            post(reserve_capacity),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/release",
            &[("POST", "orders.write")],
            post(release_capacity),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/{resourceKey}",
            &[("GET", "orders.read")],
            get(list_capacity),
        )
        .route("/store-api/commerce/capacity", get(storefront_pools_http))
        .route(
            "/store-api/commerce/capacity/{resourceKey}",
            get(storefront_capacity_http),
        )
        .route(
            "/store-api/commerce/capacity/reserve",
            post(storefront_reserve_capacity_http),
        )
}
