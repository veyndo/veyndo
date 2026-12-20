//! Payment operations required during checkout. They share the caller's transaction and never contact a PSP.
use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_core::{PortFuture, RequestContext, Result, conflict};
use veyndo_shop::Settings;
use veyndo_shop::types::{cart::StoredCart, settings::Payment};

/// The same adapter handles method selection, payment preparation and the final admission.
/// An installation that only takes manual orders can omit this port.
pub trait PurchasePayments: Send + Sync {
    fn methods_locked<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        currency: &'a str,
        settings: Settings,
    ) -> PortFuture<'a, Settings>;

    fn provider_ready(&self, tenant: &str, payment_method: &str) -> Result<()>;

    /// Validate the requested return origin before preparing the attempt.
    fn prepare_payment<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        cart: &'a StoredCart,
        order: &'a mut Value,
        minor: i64,
        requested_origin: Option<&'a str>,
    ) -> PortFuture<'a, ()>;

    /// Only after the prepared attempt has been compared with the buyer's review.
    fn funding_and_risk<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()>;

    /// Required for agent purchases, including those without an external payment.
    fn admit_agent<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a Value,
        total: (i64, &'a str),
        categories: &'a [String],
    ) -> PortFuture<'a, ()>;
}

pub(crate) fn require(port: Option<&dyn PurchasePayments>) -> Result<&dyn PurchasePayments> {
    port.ok_or_else(|| conflict("Checkout requires a payment provider"))
}

pub(crate) fn without_provider(methods: &mut [Payment]) {
    for method in methods {
        if method.mode == "app" || method.provider.is_some() {
            method.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_provider_removes_external_methods_and_never_activates_a_method() {
        let payment = |mode: &str, provider: Option<&str>, active: bool| -> Payment {
            serde_json::from_value(json!({"id":"m","name":"Method","businessOnly":false,
                "mode":mode,"provider":provider,"active":active}))
            .unwrap()
        };
        let mut methods = [
            payment("manual", None, true),
            payment("manual", None, false),
            payment("app", None, true),
            payment("app", Some("card"), true),
            payment("manual", Some("card"), true),
        ];
        without_provider(&mut methods);
        assert_eq!(
            methods.map(|m| m.active),
            [true, false, false, false, false]
        );
        assert!(require(None).is_err());
    }
}
