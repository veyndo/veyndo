//! onX partner rules without I/O: what a partner may do, which native rights its key needs and which onX event an outbox event is.
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};

/// What a partner may do on the shop's onX server.
pub const CAPABILITIES: [&str; 3] = ["read", "fulfill", "capture"];

/// The onX tools each capability opens; every call still needs the native right of its operation.
pub fn tools(capability: &str) -> &'static [&'static str] {
    match capability {
        "read" => &[
            "get-orders",
            "get-fulfillments",
            "get-returns",
            "get-inventory",
            "x-veyndo-get-events",
            "x-veyndo-ack-events",
        ],
        "fulfill" => &["fulfill-order", "cancel-order", "create-return"],
        "capture" => &["create-sales-order"],
        _ => &[],
    }
}

/// The native rights the partner's integration key carries for its capabilities, sorted and without duplicates.
pub fn scopes(capabilities: &[String]) -> Vec<String> {
    let mut scopes: Vec<String> = capabilities
        .iter()
        .flat_map(|c| match c.as_str() {
            // onX orders and fulfilments carry addresses and the buyer's email.
            "read" => &["orders.read", "customers.pii", "catalog.read"][..],
            "fulfill" => &["orders.read", "orders.write", "customers.pii"][..],
            // The paid-order intake requires exactly these rights of its caller.
            "capture" => &[
                "orders.read",
                "orders.write",
                "payments.manage",
                "customers.pii",
            ][..],
            _ => &[][..],
        })
        .map(|s| (*s).to_owned())
        .collect();
    scopes.sort();
    scopes.dedup();
    scopes
}

/// The onX event types a partner can subscribe to (a Veyndo profile: onX 1.0.0 defines no events).
pub const EVENT_TYPES: [&str; 7] = [
    "order.created",
    "order.accepted",
    "order.completed",
    "order.cancelled",
    "order.updated",
    "fulfillment.shipped",
    "fulfillment.delivered",
];

/// The outbox payload fields the event mapping reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OutboxFacts {
    #[serde(deserialize_with = "lenient")]
    order_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

/// The onX event type and order of one native outbox event, or `None` when no partner hears of it.
pub fn event(kind: &str, data: &Value) -> Option<(&'static str, Option<String>)> {
    let facts: OutboxFacts = view(data);
    let order = facts.order_id;
    let kind = match (kind, facts.state.as_deref()) {
        ("order.placed", _) => "order.created",
        ("order.state_changed", Some("in_progress")) => "order.accepted",
        ("order.state_changed", Some("completed")) => "order.completed",
        ("order.state_changed", Some("cancelled")) => "order.cancelled",
        ("order.state_changed" | "payment.state_changed" | "delivery.split", _) => "order.updated",
        // A note or another audited mutation is an update; a transition already has its own event.
        ("order.updated", _) if facts.kind.as_deref() != Some("transition") => "order.updated",
        ("delivery.state_changed", Some("shipped")) => "fulfillment.shipped",
        ("delivery.state_changed", Some("delivered")) => "fulfillment.delivered",
        _ => return None,
    };
    order.is_some().then_some((kind, order))
}

/// A valid partner name: 1 to 100 characters without control characters.
pub fn name(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    (!trimmed.is_empty() && trimmed.len() <= 100 && !trimmed.chars().any(char::is_control))
        .then_some(trimmed)
}

/// The given capabilities when all are known, at least one is chosen and none repeats.
pub fn capabilities(values: &[String]) -> Option<Vec<String>> {
    let mut sorted = values.to_vec();
    sorted.sort();
    sorted.dedup();
    (!values.is_empty()
        && sorted.len() == values.len()
        && values.iter().all(|c| CAPABILITIES.contains(&c.as_str())))
    .then_some(sorted)
}

/// The given event subscriptions when all are known and none repeats.
pub fn events(values: &[String]) -> Option<Vec<String>> {
    let mut sorted = values.to_vec();
    sorted.sort();
    sorted.dedup();
    (sorted.len() == values.len() && values.iter().all(|e| EVENT_TYPES.contains(&e.as_str())))
        .then_some(sorted)
}

#[cfg(test)]
mod tests {
    use super::{capabilities, event, events, name, scopes, tools};
    use serde_json::json;

    #[test]
    fn capabilities_map_to_the_rights_their_native_operations_check() {
        assert_eq!(
            scopes(&["read".into()]),
            ["catalog.read", "customers.pii", "orders.read"]
        );
        assert_eq!(
            scopes(&["capture".into(), "fulfill".into()]),
            [
                "customers.pii",
                "orders.read",
                "orders.write",
                "payments.manage"
            ]
        );
        assert!(scopes(&["admin".into()]).is_empty());
        assert!(tools("capture").contains(&"create-sales-order"));
        assert!(!tools("read").contains(&"create-sales-order"));
        assert!(tools("unknown").is_empty());
    }

    #[test]
    fn outbox_events_map_to_onx_events_only_with_an_order() {
        let order = |state: &str| json!({"orderId":"o1","state":state});
        assert_eq!(
            event("order.placed", &json!({"orderId":"o1","totalMinor":1})),
            Some(("order.created", Some("o1".into())))
        );
        assert_eq!(
            event("order.state_changed", &order("in_progress")).map(|e| e.0),
            Some("order.accepted")
        );
        assert_eq!(
            event("order.state_changed", &order("cancelled")).map(|e| e.0),
            Some("order.cancelled")
        );
        assert_eq!(
            event("order.state_changed", &order("completed")).map(|e| e.0),
            Some("order.completed")
        );
        assert_eq!(
            event("delivery.state_changed", &order("shipped")).map(|e| e.0),
            Some("fulfillment.shipped")
        );
        assert_eq!(
            event("delivery.state_changed", &order("delivered")).map(|e| e.0),
            Some("fulfillment.delivered")
        );
        assert_eq!(
            event("payment.state_changed", &order("paid")).map(|e| e.0),
            Some("order.updated")
        );
        assert_eq!(
            event("order.updated", &json!({"orderId":"o1","kind":"note"})).map(|e| e.0),
            Some("order.updated")
        );
        assert!(
            event(
                "order.updated",
                &json!({"orderId":"o1","kind":"transition"})
            )
            .is_none()
        );
        assert!(event("delivery.state_changed", &order("open")).is_none());
        assert!(event("order.placed", &json!({"totalMinor":1})).is_none());
        assert!(event("product.updated", &json!({"orderId":"o1"})).is_none());
    }

    #[test]
    fn partner_settings_refuse_unknown_repeated_or_empty_values() {
        assert_eq!(name("  OMS  "), Some("OMS"));
        assert!(name(" ").is_none() && name(&"x".repeat(101)).is_none() && name("a\nb").is_none());
        assert_eq!(
            capabilities(&["read".into(), "capture".into()]),
            Some(vec!["capture".into(), "read".into()])
        );
        assert!(capabilities(&[]).is_none());
        assert!(capabilities(&["read".into(), "read".into()]).is_none());
        assert!(capabilities(&["admin".into()]).is_none());
        assert_eq!(events(&[]), Some(vec![]));
        assert!(events(&["order.created".into(), "order.deleted".into()]).is_none());
    }
}
