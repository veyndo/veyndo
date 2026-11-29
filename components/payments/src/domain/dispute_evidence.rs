//! The dispute evidence a shop already holds for an order: what was bought, how and when it shipped, and the legal texts frozen at purchase; the merchant reviews it before anything is sent.
use crate::domain::disputes::{Evidence, EvidenceDocument, Shipping};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use veyndo_core::document::{lenient, view};

/// The order fields evidence is built from.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Order {
    #[serde(deserialize_with = "lenient")]
    order_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_date_time: Option<String>,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<Line>,
    #[serde(deserialize_with = "lenient")]
    deliveries: Vec<Delivery>,
    #[serde(deserialize_with = "lenient")]
    legal: Legal,
    #[serde(deserialize_with = "lenient")]
    cart: Cart,
}

/// One bought line.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    #[serde(deserialize_with = "lenient")]
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    product_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<i64>,
}

/// One delivery with its carrier tracking.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Delivery {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    tracking_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    tracking_url: Option<String>,
    #[serde(deserialize_with = "lenient")]
    shipped_at: Option<String>,
    #[serde(deserialize_with = "lenient")]
    shipping_method: Method,
}

/// The shipping method of a delivery.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Method {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
}

/// The legal texts frozen into the order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Legal {
    #[serde(deserialize_with = "lenient")]
    documents: HashMap<String, HashMap<String, String>>,
}

/// The cart's language.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Cart {
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
}

/// The text of a frozen legal document in the order's language: exact locale, then its language, then any.
fn text(texts: &HashMap<String, String>, locale: &str) -> Option<String> {
    let language = locale.split('-').next().unwrap_or(locale);
    texts
        .get(locale)
        .or_else(|| texts.get(language))
        .or_else(|| {
            let mut keys: Vec<_> = texts.keys().collect();
            keys.sort();
            keys.first().and_then(|k| texts.get(*k))
        })
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

fn clip(value: String, limit: usize) -> String {
    value.chars().take(limit).collect()
}

/// Suggests evidence from the order document; nothing customer-identifying is copied.
pub fn suggest(order: &Value) -> Evidence {
    let o: Order = view(order);
    let locale = o.cart.locale.clone().unwrap_or_else(|| "en-GB".into());
    let lines: Vec<String> = o
        .line_items
        .iter()
        .filter_map(|l| {
            let label = l.label.as_deref()?;
            Some(match &l.product_number {
                Some(n) => format!("{} × {label} ({n})", l.quantity.unwrap_or(1)),
                None => format!("{} × {label}", l.quantity.unwrap_or(1)),
            })
        })
        .collect();
    let shipped = o
        .deliveries
        .iter()
        .find(|d| d.tracking_code.is_some())
        .or_else(|| o.deliveries.first());
    let shipping = shipped.map(|d| Shipping {
        carrier: d.shipping_method.name.clone().map(|n| clip(n, 100)),
        tracking_number: d.tracking_code.clone().map(|n| clip(n, 100)),
        shipped_at: d
            .shipped_at
            .as_deref()
            .and_then(|t| t.get(..10))
            .filter(|t| chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok())
            .map(str::to_owned),
        documentation: d
            .tracking_url
            .clone()
            .or_else(|| d.state.clone().map(|s| format!("Delivery state: {s}")))
            .map(|n| clip(n, 2000)),
    });
    let legal = |key: &str| o.legal.documents.get(key).and_then(|t| text(t, &locale));
    let mut documents = Vec::new();
    for (key, kind, name) in [
        ("terms", "terms", "terms.txt"),
        ("withdrawal", "refund_policy", "withdrawal-policy.txt"),
        ("shipping", "other", "shipping-policy.txt"),
    ] {
        if let Some(t) = legal(key) {
            documents.push(EvidenceDocument {
                kind: kind.into(),
                name: name.into(),
                content_type: "text/plain".into(),
                text: clip(t, 20_000),
            });
        }
    }
    let mut description = lines.join("\n");
    if let Some(n) = &o.order_number {
        description = format!("Order {n}\n{description}");
    }
    Evidence {
        product_description: Some(clip(description, 20_000)).filter(|d| !d.trim().is_empty()),
        refund_policy: legal("withdrawal").map(|t| clip(t, 20_000)),
        service_date: o
            .order_date_time
            .as_deref()
            .and_then(|t| t.get(..10))
            .filter(|t| chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok())
            .map(str::to_owned),
        shipping,
        documents,
        ..Evidence::default()
    }
}

#[cfg(test)]
mod tests {
    use super::suggest;
    use serde_json::json;

    #[test]
    fn evidence_comes_from_the_order_without_customer_data() {
        let order = json!({"orderNumber":"RAC-1","orderDateTime":"2026-11-20T10:00:00Z","cart":{"locale":"de-DE"},
            "lineItems":[{"label":"Notebook","productNumber":"NB-1","quantity":2}],
            "deliveries":[{"state":"shipped","trackingCode":"T1","trackingUrl":"https://carrier.example/1","shippingMethod":{"name":"DHL"}}],
            "legal":{"documents":{"withdrawal":{"de":"Widerruf","en":"Withdrawal"},"terms":{"en-GB":"Terms"}}},
            "billingAddress":{"name":"Private Person"},"orderCustomer":{"email":"private@example.test"}});
        let e = suggest(&order);
        assert_eq!(
            e.product_description.as_deref(),
            Some("Order RAC-1\n2 × Notebook (NB-1)")
        );
        assert_eq!(e.refund_policy.as_deref(), Some("Widerruf"));
        assert_eq!(e.service_date.as_deref(), Some("2026-11-20"));
        let s = e.shipping.clone().unwrap();
        assert_eq!(
            (s.carrier.as_deref(), s.tracking_number.as_deref()),
            (Some("DHL"), Some("T1"))
        );
        assert_eq!(e.documents.len(), 2);
        assert!(e.validate().is_ok());
        let text = serde_json::to_string(&e).unwrap();
        assert!(!text.contains("Private Person") && !text.contains("private@example.test"));
        assert!(suggest(&json!(null)).is_empty());
    }
}
