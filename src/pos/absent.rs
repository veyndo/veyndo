//! A server without a register must refuse cashier context, discounts and cash, including persisted carts.
use crate::foundation::App;
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use veyndo_core::{RequestContext, Result, conflict};
use veyndo_pricing::catalog::Product;
use veyndo_shop::{Settings, types::cart::StoredCart};

fn unavailable<T>() -> Result<T> {
    Err(conflict("Register support is not installed"))
}

pub(crate) fn guard_cart(h: &RequestContext, c: &StoredCart) -> Result<()> {
    veyndo_shop::domain::cart_admission::request(h, c)?;
    if h.pos.is_some() || c.data.pos_actor.is_some() || c.data.pos_discount.is_some() {
        return unavailable();
    }
    Ok(())
}
pub(crate) fn adjust_quote(
    c: &StoredCart,
    q: Value,
    _: &[Product],
    _: &Settings,
    _: i64,
) -> Result<Value> {
    if c.data.pos_actor.is_some() || c.data.pos_discount.is_some() {
        return unavailable();
    }
    Ok(q)
}
pub(crate) fn validate_settlement(
    h: &RequestContext,
    c: &StoredCart,
    q: &Value,
    _: &Settings,
    _: i64,
) -> Result<()> {
    guard_cart(h, c)?;
    if q.pointer("/paymentMethod/mode").and_then(Value::as_str) == Some("cash") {
        return unavailable();
    }
    Ok(())
}
pub(crate) async fn check_locked(
    _: &mut Transaction<'_, Postgres>,
    _: &RequestContext,
    _: &StoredCart,
) -> Result<()> {
    unavailable()
}
pub(crate) async fn settle(
    _: &mut Transaction<'_, Postgres>,
    h: &RequestContext,
    c: &StoredCart,
    _: &mut Value,
) -> Result<()> {
    guard_cart(h, c)
}
pub(crate) async fn payment_captured(
    _: &mut Transaction<'_, Postgres>,
    _: &str,
    order: &mut Value,
    state: &str,
) -> Result<()> {
    if state == "captured" && order.get("pos").is_some_and(Value::is_object) {
        return unavailable();
    }
    Ok(())
}
pub(crate) async fn configure(
    _: &mut Transaction<'_, Postgres>,
    _: &str,
    _: &str,
    _: &Value,
    _: bool,
) -> Result<()> {
    unavailable()
}
pub(crate) async fn invoke(_: &App, _: &RequestContext, _: &str, _: &Value) -> Result<Value> {
    unavailable()
}
