//! Pricing, recording and fulfilment ports. The checkout fixes transaction order and scope.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{PortFuture, Result, conflict};
use veyndo_pricing::cart::Item;
use veyndo_shop::types::cart::StoredCart;

pub trait Stock: Send + Sync {
    /// The exact ordered lines checked before and after the product locks.
    fn reserve<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        items: &'a [Item],
    ) -> PortFuture<'a, ()>;
}

pub trait Downloads: Send + Sync {
    /// Bind download entitlements to this order while its transaction is open.
    fn grant<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        products: &'a [String],
        order: &'a str,
    ) -> PortFuture<'a, ()>;
}

pub enum Pricing {
    Preview,
    Purchase,
}

pub trait Promotions: Send + Sync {
    fn quote<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        quote: Value,
        mode: Pricing,
    ) -> PortFuture<'a, Value>;
    fn record<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        quote: &'a Value,
    ) -> PortFuture<'a, ()>;
}

pub(crate) fn without_promotions(coupons: &[String], base: Value) -> Result<Value> {
    if !coupons.is_empty() {
        return Err(conflict(
            "Cart contains coupons but promotions are unavailable",
        ));
    }
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::without_promotions;
    use serde_json::json;

    #[test]
    fn optional_promotions_leave_the_quote_intact_but_cannot_drop_a_coupon() {
        let base = json!({"price":{"totalMinor":123}});
        assert_eq!(without_promotions(&[], base.clone()).unwrap(), base);
        assert!(without_promotions(&["coupon".into()], base).is_err());
    }
}
