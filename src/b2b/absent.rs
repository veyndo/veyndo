//! Reject company-specific work when the purchasing provider is absent.
use serde_json::Value;
use veyndo_core::{RequestContext, Result, State, conflict};
use veyndo_shop::types::cart::StoredCart;

fn unavailable<T>() -> Result<T> {
    Err(conflict("Company purchasing is not installed"))
}
pub(crate) async fn invoke(
    _: &crate::foundation::App,
    _: &RequestContext,
    _: &str,
    _: &Value,
) -> Result<Value> {
    unavailable()
}
pub(crate) async fn restore_configuration(
    _: &State,
    _: &RequestContext,
    _: &str,
    _: &Value,
) -> Result<Value> {
    unavailable()
}
pub(crate) async fn guard(_: &State, _: &RequestContext, _: &StoredCart) -> Result<()> {
    unavailable()
}
pub(crate) async fn preview(_: &State, _: &StoredCart, _: &mut Value) -> Result<()> {
    unavailable()
}
pub(crate) mod catalog {
    use super::*;
    pub(crate) async fn admit(_: &State, _: &RequestContext, _: &[String]) -> Result<()> {
        unavailable()
    }
    pub(crate) async fn scope(_: &State, _: &RequestContext) -> Result<Option<String>> {
        unavailable()
    }
    pub(crate) async fn listed(
        _: &mut sqlx::PgConnection,
        _: &str,
        _: &str,
    ) -> Result<Vec<String>> {
        unavailable()
    }
}
