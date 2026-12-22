//! Which committed changes affect public storefront reads: one classification for the outbox notice and the response caches.
use serde::{Deserialize, Serialize};

/// The PostgreSQL channel on which committed public-read changes reach every replica.
pub const NOTICE_CHANNEL: &str = "veyndo_public_invalidation";
/// The notice kind the HTTP layer sends after a successful merchant mutation that may not publish an event.
pub const MERCHANT_WRITE: &str = "merchant.write";
/// The notice kind of an operator purge: it renews exactly the cache tags it names.
pub const PURGE: &str = "cache.purge";

/// What an operator purge renews: the whole shop, one sales channel, or one kind of resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purge {
    Shop,
    Channel(String),
    Lists,
    Details,
    Navigation,
    Apps,
    Product(String),
}

impl Purge {
    /// Parses an operator request; an ID must be a safe cache tag (1–128 of `[A-Za-z0-9._-]`).
    pub fn parse(scope: &str, id: Option<&str>) -> Option<Self> {
        let id = id.map(str::trim).filter(|id| tag_safe(id));
        Some(match (scope, id) {
            ("shop", _) => Self::Shop,
            ("channel", Some(id)) => Self::Channel(id.into()),
            ("lists", _) => Self::Lists,
            ("details", _) => Self::Details,
            ("navigation", _) => Self::Navigation,
            ("apps", _) => Self::Apps,
            ("product", Some(id)) => Self::Product(id.into()),
            _ => return None,
        })
    }
    /// The cache tag this purge renews; every cached entry carries `all` and its channel tag.
    pub fn tag(&self) -> String {
        match self {
            Self::Shop => "all".into(),
            Self::Channel(id) => format!("channel:{id}"),
            Self::Lists => "lists".into(),
            Self::Details => "details".into(),
            Self::Navigation => "navigation".into(),
            Self::Apps => "apps".into(),
            Self::Product(id) => format!("product:{id}"),
        }
    }
}

/// Whether a product or channel ID can name a cache tag.
pub fn tag_safe(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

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
        "app.activated" | "app.deactivated" | "app.configuration.changed" => Some(Change::Apps),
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
    /// The cache tags a [`PURGE`] notice renews.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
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
        assert_eq!(change("app.deactivated"), Some(Change::Apps));
        assert_eq!(change(MERCHANT_WRITE), Some(Change::Shop));
        assert_eq!(change("migration.record.imported"), Some(Change::Catalog));
    }
    #[test]
    fn notices_round_trip_and_tolerate_missing_fields() {
        let notice = Notice {
            tenant: "shop".into(),
            kind: "product.updated".into(),
            product_id: Some("mug".into()),
            tags: vec![],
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
    #[test]
    fn purges_name_one_safe_tag_and_never_classify_as_a_change() {
        assert_eq!(change(PURGE), None);
        assert_eq!(Purge::parse("shop", None).unwrap().tag(), "all");
        assert_eq!(
            Purge::parse("channel", Some("b2b")).unwrap().tag(),
            "channel:b2b"
        );
        assert_eq!(
            Purge::parse("product", Some(" mug-1 ")).unwrap().tag(),
            "product:mug-1"
        );
        assert_eq!(Purge::parse("product", None), None);
        assert_eq!(Purge::parse("channel", Some("a b")), None);
        assert_eq!(Purge::parse("product", Some(&"x".repeat(129))), None);
        assert_eq!(Purge::parse("everything", None), None);
    }
}
