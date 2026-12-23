//! Server side of core-driven subscriptions: renewal orders placed with a completed copy of the signup cart, the worker step, and the merchant, plan and customer self-service routes. The payments component owns the schedule, dunning and the off-session charge.
use super::instruments::identity;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, State};
use serde_json::Value;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{PortFuture, Result, bad, uid};
use veyndo_payments::ports::Renewals;
use veyndo_payments::service::subscriptions;

/// Places renewal orders with their own agreement, and the access their lines sell as a promise, through the checkout, order
/// and offer owners.
pub(crate) struct RenewalPlacement;

impl Renewals for RenewalPlacement {
    fn place<'a>(
        &'a self,
        tx: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        signup_cart: &'a str,
        key: &'a str,
        order: &'a Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let signup =
                veyndo_checkout::store::carts::completed_data(&mut *tx, tenant, signup_cart)
                    .await?
                    .ok_or(bad("Signup cart missing"))?;
            let cart = uid();
            veyndo_checkout::store::app_carts::insert_completed(
                &mut *tx,
                &cart,
                tenant,
                &uid(),
                &signup,
            )
            .await?;
            let id = order_id(order)?;
            let agreement = veyndo_orders::ports::kernel()?
                .ensure_agreement(&mut *tx, tenant, order)
                .await?
                .agreement;
            veyndo_orders::store::placement::insert_order(
                &mut *tx,
                &veyndo_orders::store::placement::NewOrder {
                    id: &id,
                    tenant,
                    cart: &cart,
                    key,
                    fingerprint: &subscriptions::fingerprint(key, order),
                    data: order,
                },
            )
            .await?;
            crate::modular_commerce::promise_renewed_access(tx, tenant, &agreement, order).await
        })
    }
}

/// The id of a renewal order document.
fn order_id(order: &Value) -> Result<String> {
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Id {
        #[serde(deserialize_with = "veyndo_core::document::lenient")]
        id: Option<String>,
    }
    veyndo_core::document::view::<Id>(order)
        .id
        .ok_or(bad("Renewal order id missing"))
}

/// One subscription step: of the payment worker, or of one shop that does its own work.
pub(crate) async fn once(a: &App, shop: Option<&str>) -> Result<bool> {
    subscriptions::once(&RenewalPlacement, a, shop).await
}

pub(crate) async fn merchant_list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(subscriptions::merchant_list(&a, &h).await?))
}

pub(crate) async fn merchant_command(
    State(a): State<App>,
    h: RequestContext,
    Path((id, op)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(
        subscriptions::merchant_command(&a, &h, &id, &op, &v).await?,
    ))
}

pub(crate) async fn plans(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(subscriptions::plans(&a, &h).await?))
}

pub(crate) async fn save_plan(
    State(a): State<App>,
    h: RequestContext,
    Path(product): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(subscriptions::save_plan(&a, &h, &product, &v).await?))
}

pub(crate) async fn customer_list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let (t, customer) = identity(&a, &h).await?;
    Ok(Json(subscriptions::customer_list(&a, &t, &customer).await?))
}

pub(crate) async fn customer_command(
    State(a): State<App>,
    h: RequestContext,
    Path((id, op)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let (t, customer) = identity(&a, &h).await?;
    Ok(Json(
        subscriptions::command(&a, &t, Some(&customer), &id, &op, &v).await?,
    ))
}
