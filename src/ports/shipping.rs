//! The server's implementation of the shipping method references port: orders, carts, overrides, rules, flows and purchasing units counted by their owners' stores.
use crate::commerce::Guards;
use sqlx::PgConnection;
use veyndo_core::PortFuture;
use veyndo_shipping::ports::{MethodReference, MethodReferences};

impl MethodReferences for Guards {
    fn orders<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        m: &'a MethodReference<'a>,
    ) -> PortFuture<'a, i64> {
        Box::pin(veyndo_orders::store::references::method_orders(
            tx,
            m.tenant,
            m.snapshot,
            m.id,
            m.channel,
            m.selection,
        ))
    }
    fn carts<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        m: &'a MethodReference<'a>,
    ) -> PortFuture<'a, i64> {
        Box::pin(veyndo_checkout::store::references::method_carts(
            tx,
            m.tenant,
            m.selection,
            m.id,
            m.channel,
            m.legacy,
        ))
    }
    fn overrides<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        m: &'a MethodReference<'a>,
    ) -> PortFuture<'a, i64> {
        Box::pin(veyndo_shop::store::references::method_overrides(
            tx, m.tenant, m.area, m.id,
        ))
    }
    fn rules<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        m: &'a MethodReference<'a>,
    ) -> PortFuture<'a, i64> {
        Box::pin(veyndo_marketing::store::references::mentions(
            tx, m.tenant, m.id,
        ))
    }
    fn units<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        m: &'a MethodReference<'a>,
    ) -> PortFuture<'a, i64> {
        Box::pin(async move {
            if crate::migrations::procurement_absent(tx).await? {
                return Ok(0);
            }
            crate::b2b::references::method_units(tx, m.tenant, m.allowed, m.id).await
        })
    }
}

use serde_json::Value;
use veyndo_app_platform::ports::BookingStep;
pub(super) struct Shipping;
impl veyndo_checkout::ports::DeliveryCalendar for Shipping {
    fn window<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        min: i32,
        max: i32,
    ) -> veyndo_core::PortFuture<'a, (String, String)> {
        Box::pin(veyndo_shipping::store::delivery_dates::window(
            conn, min, max,
        ))
    }
}
impl veyndo_orders::ports::ParcelAllocation for Shipping {
    fn allocate(
        &self,
        source: &Value,
        requested: &Value,
        terminal: bool,
        id: &str,
    ) -> veyndo_core::Result<(Value, Value)> {
        veyndo_shipping::domain::split::allocate(source, requested, terminal, id)
    }
}
impl veyndo_app_platform::ports::CarrierBooking for Shipping {
    fn transition(
        &self,
        parcel: &mut Value,
        reserve: bool,
        closed: bool,
        intent: &Value,
    ) -> veyndo_core::Result<BookingStep> {
        use veyndo_shipping::domain::booking;
        Ok(
            match booking::transition(parcel, reserve, closed, intent)? {
                booking::Step::Settled(answer) => BookingStep::Settled(answer),
                booking::Step::Changed(event) => BookingStep::Changed(event),
            },
        )
    }
}
