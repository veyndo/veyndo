//! The neutral product feed model: a feed's configuration, the per-product decisions, the neutral item every surface app maps to its own format, and per-item validation results.
use serde::{Deserialize, Serialize};

/// The shopping surfaces a feed can target; each is served by its own app.
pub const SURFACES: [&str; 3] = ["google_merchant", "meta_catalog", "openai_feed"];

/// Countries whose shopping surfaces expect prices without sales tax.
pub const TAX_EXCLUSIVE_COUNTRIES: [&str; 2] = ["US", "CA"];

/// Which products a feed includes before per-product decisions.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FeedRules {
    /// Category IDs a product must be assigned to (any of them); empty means every category.
    pub categories: Vec<String>,
    /// Category IDs whose products are left out.
    pub exclude_categories: Vec<String>,
    /// Leave out families without stock.
    pub only_available: bool,
}

/// Where a feed reads identifiers and attributes that Veyndo keeps in free product data.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FieldMapping {
    /// Property names (case-insensitive) that may hold a brand when the product has no manufacturer.
    pub brand_properties: Vec<String>,
    /// Property names for a GTIN when the product has no EAN.
    pub gtin_properties: Vec<String>,
    pub color_properties: Vec<String>,
    pub size_properties: Vec<String>,
    pub material_properties: Vec<String>,
    pub gender_properties: Vec<String>,
    pub age_group_properties: Vec<String>,
    /// The condition sent when nothing says otherwise: `new`, `used` or `refurbished`.
    pub condition: String,
    /// A brand used for every product without one (for own-brand shops), never invented per product.
    pub default_brand: Option<String>,
    /// The Google product taxonomy path for every product without an approved category.
    pub default_google_category: Option<String>,
}

impl Default for FieldMapping {
    fn default() -> Self {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect();
        Self {
            brand_properties: names(&["brand", "marke", "marca"]),
            gtin_properties: names(&["gtin", "ean", "upc", "barcode"]),
            color_properties: names(&["color", "colour", "farbe"]),
            size_properties: names(&["size", "größe", "groesse", "talla"]),
            material_properties: names(&["material"]),
            gender_properties: names(&["gender"]),
            age_group_properties: names(&["age_group", "agegroup"]),
            condition: "new".into(),
            default_brand: None,
            default_google_category: None,
        }
    }
}

/// One shipping rate the merchant publishes for the feed's country.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShippingRate {
    pub service: String,
    /// A decimal amount in the feed currency.
    pub price: String,
}

/// The seller facts some surfaces require on every item (OpenAI requires the policies for checkout).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Seller {
    pub name: String,
    pub privacy_policy: Option<String>,
    pub terms_of_service: Option<String>,
    pub return_policy: Option<String>,
    pub accepts_returns: Option<bool>,
    pub return_days: Option<u32>,
}

/// How often a feed is published.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Schedule {
    /// Minutes between delta publications (pushes of changed items); 5–1440.
    pub delta_minutes: u32,
    /// Hours between full publications; 1–720 (Google expects a refresh at least every 30 days).
    pub full_hours: u32,
    /// Whether changes are pushed to the surface's API; otherwise the surface pulls the signed file.
    pub push: bool,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            delta_minutes: 15,
            full_hours: 24,
            push: false,
        }
    }
}

/// What a merchant configures for one feed.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeedConfig {
    /// ISO 3166-1 alpha-2 target country.
    pub country: String,
    /// An enabled shop currency.
    pub currency: String,
    /// An enabled content language; texts fall back to the main language per field.
    pub language: String,
    /// The storefront origin product links and images are published under (https).
    pub shop_url: String,
    #[serde(default)]
    pub rules: FeedRules,
    #[serde(default)]
    pub mapping: FieldMapping,
    #[serde(default)]
    pub shipping: Vec<ShippingRate>,
    #[serde(default)]
    pub seller: Seller,
    #[serde(default)]
    pub schedule: Schedule,
    /// The default for products without a decision: listed in the surface's search.
    #[serde(default = "yes")]
    pub enable_search: bool,
    /// The default for products without a decision: purchasable in the surface's agent checkout.
    #[serde(default)]
    pub enable_checkout: bool,
}

fn yes() -> bool {
    true
}

/// A feed as Studio and the API show it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub id: String,
    pub channel_id: String,
    pub surface: String,
    pub name: String,
    pub enabled: bool,
    pub config: FeedConfig,
    pub revision: i64,
    pub status: String,
    pub mapped_seq: i64,
    pub pushed_seq: i64,
    pub last_full_at: Option<String>,
    pub last_delta_at: Option<String>,
    pub last_diagnostics_at: Option<String>,
    pub last_error: Option<String>,
}

/// What the merchant sends to create or change a feed.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeedInput {
    /// The revision the change was made against; `None` creates a feed.
    pub revision: Option<i64>,
    pub channel_id: String,
    pub surface: String,
    pub name: String,
    pub enabled: bool,
    pub config: FeedConfig,
}

/// A merchant decision for one product in one feed; `None` inherits the feed rule or default.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductDecision {
    pub product_id: String,
    #[serde(default)]
    pub included: Option<bool>,
    #[serde(default)]
    pub enable_search: Option<bool>,
    #[serde(default)]
    pub enable_checkout: Option<bool>,
    /// Approved attribute overrides (`googleProductCategory`, `brand`, `color`, `material`, `gender`, `ageGroup`, `gtin`).
    #[serde(default)]
    pub attributes: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub revision: Option<i64>,
}

/// An amount in one currency, as a decimal text.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Money {
    pub amount: String,
    pub currency: String,
}

/// A shipping rate on an item.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemShipping {
    pub country: String,
    pub service: String,
    pub price: Money,
}

/// The seller facts on an item.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemSeller {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub privacy_policy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms_of_service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_policy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepts_returns: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_days: Option<u32>,
}

/// One offer as every surface app receives it. Field names are Veyndo's, not any surface's.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FeedItem {
    /// The variant's (or a single product's) ID: stable across publications.
    pub id: String,
    /// The family root shared by the variants of one product; `None` for a product without variants.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    pub product_id: String,
    pub title: String,
    pub description: String,
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_link: Option<String>,
    pub additional_image_links: Vec<String>,
    /// `in_stock`, `out_of_stock`, `preorder` or `backorder`.
    pub availability: String,
    /// `new`, `used` or `refurbished`.
    pub condition: String,
    /// The regular price; with a sale, the price before the sale.
    pub price: Money,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sale_price: Option<Money>,
    /// Whether `price` excludes sales tax (United States, Canada).
    pub tax_exclusive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gtin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mpn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    /// False only when the product has neither GTIN nor MPN (custom or handmade goods).
    pub identifier_exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub google_product_category: Option<String>,
    /// The shop's own category path, broad to specific, separated by ` > `.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_group: Option<String>,
    /// The option values that distinguish this variant within its group (`{"color": "Red"}`).
    pub variant_options: std::collections::BTreeMap<String, String>,
    pub country: String,
    pub language: String,
    pub shipping: Vec<ItemShipping>,
    pub seller: ItemSeller,
    pub enable_search: bool,
    pub enable_checkout: bool,
}

/// A validation finding on one item. `error` keeps the item out of the published feed.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemIssue {
    pub code: String,
    pub field: String,
    /// `error` or `warning`.
    pub severity: String,
}

/// A stored item with its state, as preview and export read it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredItem {
    pub item_id: String,
    pub product_id: String,
    pub seq: i64,
    pub valid: bool,
    pub deleted: bool,
    pub item: serde_json::Value,
    pub errors: serde_json::Value,
    pub mapped_errors: serde_json::Value,
    pub issues: serde_json::Value,
    pub updated_at: String,
}

/// An enrichment proposal that waits for the merchant.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub product_id: String,
    pub field: String,
    pub value: String,
    pub evidence: String,
    pub source: String,
    pub status: String,
    pub created_at: String,
}

/// One export, push or diagnostics round.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub kind: String,
    pub status: String,
    pub from_seq: i64,
    pub to_seq: i64,
    pub counts: serde_json::Value,
    pub message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// What a surface app answers when it maps neutral items to its file format.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MappedBatch {
    pub content_type: String,
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub footer: String,
    pub rows: Vec<MappedRow>,
}

/// One mapped item: its file line and the surface's own requirements it fails.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MappedRow {
    pub id: String,
    #[serde(default)]
    pub line: Option<String>,
    #[serde(default)]
    pub errors: Vec<ItemIssue>,
}

/// A diagnostic the surface reported for an item.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceIssue {
    pub id: String,
    pub code: String,
    /// `error`, `warning` or `info`, normalized by the app.
    pub severity: String,
    #[serde(default)]
    pub attribute: String,
    #[serde(default)]
    pub message: String,
}

/// The diagnostics answer of a surface app.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceDiagnostics {
    #[serde(default)]
    pub issues: Vec<SurfaceIssue>,
    /// Item IDs the surface confirmed without issues.
    #[serde(default)]
    pub clean: Vec<String>,
    /// The surface is still processing published items; ask again shortly.
    #[serde(default)]
    pub pending: bool,
}
