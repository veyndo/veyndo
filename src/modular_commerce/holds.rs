//! Time windows somebody holds: a visitor for their cart until they order, the shop for itself, and the end of both.
//!
//! A hold belongs to the cart whose token reserved it. Only that cart can order or free it, one order takes it over, and it
//! ends with the cart or after a day.
use super::checkout::agreement_window;
use super::{agreement_for, authority, internal, map_kernel_err, order_stage};
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::capacity::{self, Booking, Holder};
use axum::extract::{ConnectInfo, State};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::net::SocketAddr;
use veyndo_checkout::store::carts;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Result, bad, conflict, hash, uid};
use veyndo_inventory::store::allocations as windows;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::ports::order_of;

/// How many resources one round of the worker frees.
const RESOURCES_PER_ROUND: i64 = 200;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReserveReq {
    id: Option<String>,
    resource_key: String,
    order_id: Option<String>,
    /// The cart the merchant holds the window for. Without a cart and an order the shop blocks the time itself.
    cart_id: Option<String>,
    starts_at: i64,
    ends_at: i64,
    quantity: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReleaseReq {
    id: String,
}

/// The kernel's part of an answer about a window it holds.
fn answer(window: &windows::AllocationRow) -> Result<Value> {
    let mut answer = serde_json::to_value(window).map_err(internal)?;
    if let Some(fields) = answer.as_object_mut() {
        fields.insert("authority".into(), json!("kernel"));
        fields.insert("kernelAllocationId".into(), json!(window.id));
    }
    Ok(answer)
}

/// Reserve a window for an order, for an open cart or as a time the shop blocks.
pub(super) async fn reserve(a: &App, t: &str, req: ReserveReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    if req.order_id.is_some() && req.cart_id.is_some() {
        return Err(bad(
            "A window is reserved for an order or for a cart, not for both",
        ));
    }
    let mut tx = a.core.db.begin().await?;
    if let Some(cart) = &req.cart_id
        && !carts::lock_open(&mut tx, t, cart).await?
    {
        return Err(conflict(
            "This cart is not open; reserve the time without it",
        ));
    }
    let agreement = match req.order_id.as_deref() {
        Some(order) => agreement_for(&mut tx, t, order).await?,
        None => None,
    };
    order_stage(&mut tx, t, agreement.as_ref())
        .await?
        .takes_promises()?;
    let booking = Booking {
        id: &id,
        resource_key: &req.resource_key,
        order: agreement.as_ref().map(order_of).or(req.order_id.as_deref()),
        holder: req.cart_id.as_deref().map(|cart| Holder {
            cart,
            visitor: None,
        }),
        starts_at: req.starts_at,
        ends_at: req.ends_at,
        quantity: req.quantity,
    };
    let window = capacity::book(&mut tx, t, &booking).await?;
    let mut val = answer(&window)?;
    if let Some(agreement) = &agreement {
        agreement_window(&mut tx, t, agreement, &window).await?;
        if let Some(fields) = val.as_object_mut() {
            fields.insert("kernelAgreementId".into(), json!(agreement.id));
        }
    }
    tx.commit().await?;
    Ok(val)
}

pub(super) async fn reserve_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReserveReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(reserve(&a, &t, req).await?))
}

/// Free a window nobody ordered. One an order holds ends with the order's own steps: the return of the rented thing or
/// the cancellation. Released on its own it would be booked twice.
pub(super) async fn release(a: &App, t: &str, req: ReleaseReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    if let Some(order) = windows::holder(&mut tx, t, &req.id).await? {
        return Err(conflict(&format!(
            "Order {order} holds this window; it ends when the rental is returned or the order is cancelled"
        )));
    }
    let kernel_released = PgKernelStore::release_allocation_in_conn(&mut tx, t, &req.id)
        .await
        .map_err(map_kernel_err)?
        .is_some();
    let released = windows::release_window(&mut tx, t, &req.id).await?;
    authority::require(&mut tx, t, kernel_released || !released).await?;
    tx.commit().await?;
    Ok(if kernel_released {
        json!({"id": req.id, "released": true, "authority": "kernel", "kernelAllocationId": req.id})
    } else {
        json!({"id": req.id, "released": released, "authority": "legacy_unmigrated"})
    })
}

/// Runs the native operation of the same name.
pub(super) async fn invoke(a: &App, t: &str, name: &str, v: &Value) -> Result<Value> {
    let read = |e: serde_json::Error| bad(e.to_string());
    if name == "commerce.capacity.reserve" {
        reserve(a, t, serde_json::from_value(v.clone()).map_err(read)?).await
    } else {
        release(a, t, serde_json::from_value(v.clone()).map_err(read)?).await
    }
}

pub(super) async fn release_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleaseReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(release(&a, &t, req).await?))
}

/// The open cart a storefront request proves with its token, locked: a hold cannot begin while the cart ends.
async fn own_cart(conn: &mut PgConnection, h: &RequestContext, t: &str) -> Result<carts::CartRow> {
    let token = header(h, "sw-context-token")
        .ok_or_else(|| bad("Open a cart first; a reserved time belongs to it"))?;
    carts::lock_by_token(conn, t, token)
        .await?
        .filter(|cart| cart.status == "open")
        .ok_or_else(|| conflict("This cart is not open any more; start a new one"))
}

/// What tells visitors apart over all their carts: the account the cart is bound to, else the address the request came
/// from, never stored as such. Nothing when a proxy the shop does not trust hides it.
fn visitor(
    t: &str,
    h: &RequestContext,
    customer: Option<&str>,
    connected: Option<SocketAddr>,
) -> Option<String> {
    let who = match customer.filter(|id| !id.is_empty()) {
        Some(customer) => format!("customer:{customer}"),
        None => veyndo_core::rate_limit::visitor(veyndo_core::rate_limit::peer(
            connected.map(|address| address.ip()),
            header(h, "x-forwarded-for"),
            &veyndo_core::process_config::get().trusted_proxies,
        ))?,
    };
    Some(hash(&format!("capacity:{t}:{who}")))
}

/// `POST /store-api/commerce/capacity/reserve`: hold a window for the cart of the request.
pub(super) async fn storefront_reserve_http(
    State(a): State<App>,
    connected: Option<Extension<ConnectInfo<SocketAddr>>>,
    h: RequestContext,
    Json(req): Json<ReserveReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    if req.id.is_some() || req.order_id.is_some() || req.cart_id.is_some() {
        return Err(bad(
            "A storefront hold takes resourceKey, startsAt, endsAt and quantity; it belongs to the cart of the request, the shop assigns its ID and the order claims it at checkout",
        ));
    }
    let mut tx = a.core.db.begin().await?;
    let cart = own_cart(&mut tx, &h, &t).await?.into_cart()?;
    let visitor = visitor(
        &t,
        &h,
        cart.data.customer_id.as_deref(),
        connected.map(|Extension(ConnectInfo(address))| address),
    );
    let booking = Booking {
        id: &uid(),
        resource_key: &req.resource_key,
        order: None,
        holder: Some(Holder {
            cart: &cart.id,
            visitor: visitor.as_deref(),
        }),
        starts_at: req.starts_at,
        ends_at: req.ends_at,
        quantity: req.quantity,
    };
    let window = capacity::book(&mut tx, &t, &booking).await?;
    tx.commit().await?;
    Ok(Json(answer(&window)?))
}

/// `POST /store-api/commerce/capacity/release`: free a window the cart of the request holds. One of another cart answers
/// like one that does not exist.
pub(super) async fn storefront_release_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleaseReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let cart = own_cart(&mut tx, &h, &t).await?;
    let released = capacity::release_cart(&mut tx, &t, &cart.id, Some(&req.id)).await?;
    tx.commit().await?;
    Ok(Json(json!({"id": req.id, "released": released > 0})))
}

/// Free the windows of lines an edit took out of a cart. `subjects` are the subjects of the removed lines.
pub(crate) async fn leave_cart(
    conn: &mut PgConnection,
    t: &str,
    cart: &str,
    subjects: &[String],
) -> Result<()> {
    for held in subjects.iter().filter_map(|s| s.strip_prefix("alloc:")) {
        capacity::release_cart(&mut *conn, t, cart, Some(held)).await?;
    }
    Ok(())
}

/// Cancel an open cart together with everything it holds; the number of carts changed.
pub(crate) async fn cancel_cart(a: &App, t: &str, cart: &str) -> Result<u64> {
    let mut tx = a.core.db.begin().await?;
    let cancelled = carts::cancel_open(&mut tx, t, cart).await?;
    if cancelled > 0 {
        capacity::release_cart(&mut tx, t, cart, None).await?;
    }
    tx.commit().await?;
    Ok(cancelled)
}

/// Cancel the open cart of a token together with everything it holds. A cart that was ordered or cancelled stays as it is.
pub(crate) async fn give_up_cart(a: &App, t: &str, token: &str) -> Result<()> {
    let mut tx = a.core.db.begin().await?;
    if let Some(cart) = carts::lock_by_token(&mut tx, t, token).await?
        && carts::cancel_open(&mut tx, t, &cart.id).await? > 0
    {
        capacity::release_cart(&mut tx, t, &cart.id, None).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Free what was held longer than a cart may hold it, for one shop or for all the shared workers serve. Availability
/// ignores such a hold already; this brings the kernel in line. A resource that fails waits for the next round and stops no
/// other. Whether there may be more to free.
pub(crate) async fn release_ended_once(a: &veyndo_core::State, shop: Option<&str>) -> Result<bool> {
    let mut conn = a.db.begin().await?;
    let ended = windows::resources_with_ended_holds(&mut conn, shop, RESOURCES_PER_ROUND).await?;
    conn.commit().await?;
    let full = i64::try_from(ended.len()).is_ok_and(|found| found == RESOURCES_PER_ROUND);
    let mut freed = false;
    for (tenant, resource) in ended {
        match release_ended_of(a, &tenant, &resource).await {
            Ok(released) => freed |= released > 0,
            Err(e) => eprintln!("ended holds of a resource status={}", e.0.as_u16()),
        }
    }
    Ok(full && freed)
}

async fn release_ended_of(a: &veyndo_core::State, tenant: &str, resource: &str) -> Result<usize> {
    let mut tx = a.db.begin().await?;
    let released = capacity::release_ended(&mut tx, tenant, resource).await?;
    tx.commit().await?;
    Ok(released)
}
