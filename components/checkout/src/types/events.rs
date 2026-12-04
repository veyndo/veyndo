//! The outbox events the checkout component publishes: typed payloads behind `contracts/events/`.
use veyndo_core::event;

event! {
    /// Checkout placed an order; `totalMinor` is the order total in minor units of the order currency.
    #[event(kinds = ["order.placed"], version = 1)]
    pub struct OrderPlaced<'a> {
        order_id: &'a str => "orderId",
        total_minor: i64 => "totalMinor",
    }
}

event! {
    /// The custom field values of a cart or one of its line items were set or removed; `custom` is the stored value document (type, fields, revision; line items keyed by product id).
    #[event(kinds = ["cart.custom_fields_changed"], version = 1)]
    pub struct CustomFieldsChanged<'a> {
        resource: &'a str => "resource",
        id: &'a str => "id",
        line_item: Option<&'a str> => "lineItem",
        type_id: Option<&'a str> => "type",
        revision: i64 => "revision",
        custom: serde_json::Value => "custom",
    }
}

/// The registry entries of this component.
pub const EVENTS: &[veyndo_core::events::Spec] = {
    use veyndo_core::events::Event;
    &[CustomFieldsChanged::SPEC, OrderPlaced::SPEC]
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use veyndo_core::events::Event;

    #[test]
    fn payloads_equal_the_json_the_producers_stored_before() {
        let (id, minor) = ("o", 1250i64);
        assert_eq!(
            OrderPlaced {
                order_id: id,
                total_minor: minor
            }
            .payload()
            .unwrap(),
            json!({"orderId":id,"totalMinor":minor})
        );
    }
}
