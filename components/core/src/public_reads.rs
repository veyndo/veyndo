//! Which committed changes affect public storefront reads: one classification for the outbox notice and the response caches.
use serde::{Deserialize, Serialize};

/// The PostgreSQL channel on which committed public-read changes reach every replica.
pub const NOTICE_CHANNEL: &str = "veyndo_public_invalidation";
/// The notice kind the HTTP layer sends after a successful merchant mutation that may not publish an event.
pub const MERCHANT_WRITE: &str = "merchant.write";

/// What part of a shop's public reads a committed change can alter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// One product's content or price (its listings and detail pages).
    Product,
    /// Catalogue content without a single named product (imports, applied proposals, price reverts).
    Catalog,
    /// Installed storefront apps and their configuration.
    Apps,
    /// Shop configuration, releases, hosted frontends or an unclassified merchant write: every public read.
    Shop,
}

/// The public-read change of an outbox event kind. Orders, payments, customers and other private
/// events return `None`: a sale never invalidates descriptions, media or navigation, and public stock
/// is bounded-stale by the cache's freshness bound instead.
pub fn change(kind: &str) -> Option<Change> {
    match kind {
        "product.created" | "product.updated" | "product.published" => Some(Change::Product),
        "migration.record.imported" | "merchant.change.applied" | "ai.autonomy.reverted" => {
            Some(Change::Catalog)
        }
        "app.activated" | "app.configuration.changed" => Some(Change::Apps),
        "commerce.configured"
        | "settings.master_data_changed"
        | "frontend.configured"
        | "frontend.disconnected"
        | "shop.release.published"
        | MERCHANT_WRITE => Some(Change::Shop),
        _ => None,
    }
}

/// The payload of one notice on [`NOTICE_CHANNEL`].
#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Notice {
    pub tenant: String,
    pub kind: String,
    #[serde(rename = "productId", skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sales_and_private_events_never_touch_public_reads() {
        for kind in [
            "order.placed",
            "order.state_changed",
            "payment.captured",
            "customer.updated",
            "b2b.catalog_changed",
            "cache.invalidate",
            "pos.sale_completed",
            "subscription.renewed",
        ] {
            assert_eq!(change(kind), None, "{kind}");
        }
        assert_eq!(change("product.updated"), Some(Change::Product));
        assert_eq!(change("app.activated"), Some(Change::Apps));
        assert_eq!(change(MERCHANT_WRITE), Some(Change::Shop));
        assert_eq!(change("migration.record.imported"), Some(Change::Catalog));
    }
    #[test]
    fn notices_round_trip_and_tolerate_missing_fields() {
        let notice = Notice {
            tenant: "shop".into(),
            kind: "product.updated".into(),
            product_id: Some("mug".into()),
        };
        let text = serde_json::to_string(&notice).unwrap();
        assert_eq!(
            text,
            r#"{"tenant":"shop","kind":"product.updated","productId":"mug"}"#
        );
        assert_eq!(serde_json::from_str::<Notice>(&text).unwrap(), notice);
        let old: Notice = serde_json::from_str(r#"{"tenant":"shop"}"#).unwrap();
        assert_eq!(old.kind, "");
    }
}
