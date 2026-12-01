//! Pure product feed rules: configuration bounds, which products a feed includes, how a product family becomes neutral feed items, GTIN check digits, per-item validation, change hashes and the signature of the public feed URL.
use crate::types::feeds::{
    FeedConfig, FeedItem, FeedRules, ItemIssue, ItemSeller, ItemShipping, Money, ProductDecision,
    SURFACES, TAX_EXCLUSIVE_COUNTRIES,
};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use veyndo_core::{Result, bad};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::decimal::Decimal;

/// Items a surface accepts per item ID length (Google's `offerId` is the strictest).
pub const MAX_ID: usize = 50;
pub const MAX_TITLE: usize = 150;
pub const MAX_DESCRIPTION: usize = 5000;

/// The shop facts a configuration is checked against.
pub struct ShopFacts<'a> {
    pub currencies: &'a [String],
    pub locales: &'a [String],
    pub channels: &'a [String],
}

fn https(url: &str) -> bool {
    url.len() <= 2000
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn short_list(values: &[String], max: usize, len: usize) -> bool {
    values.len() <= max
        && values
            .iter()
            .all(|v| !v.trim().is_empty() && v.len() <= len && !v.chars().any(char::is_control))
}

/// Refuses a feed whose name, surface, channel, country, currency, language, links, shipping,
/// seller facts, mapping or schedule is out of bounds for this shop.
pub fn validate_config(
    surface: &str,
    name: &str,
    channel: &str,
    c: &FeedConfig,
    shop: &ShopFacts,
) -> Result<()> {
    if !SURFACES.contains(&surface) {
        return Err(bad("Unknown shopping surface"));
    }
    if name.trim().is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
        return Err(bad("Feed name must have 1 to 100 characters"));
    }
    if !shop.channels.iter().any(|c| c == channel) {
        return Err(bad("Select a sales channel of this shop"));
    }
    if c.country.len() != 2 || !c.country.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(bad("Target country must be an ISO 3166-1 alpha-2 code"));
    }
    if !shop.currencies.iter().any(|v| v == &c.currency) {
        return Err(bad("Feed currency must be enabled in the shop"));
    }
    if !shop.locales.iter().any(|v| v == &c.language) {
        return Err(bad("Feed language must be an enabled content language"));
    }
    if !https(&c.shop_url) || c.shop_url.ends_with('/') || c.shop_url.contains(['?', '#']) {
        return Err(bad(
            "Storefront address must be an https origin without trailing slash",
        ));
    }
    if c.shipping.len() > 10
        || c.shipping.iter().any(|s| {
            s.service.trim().is_empty()
                || s.service.len() > 100
                || s.service.contains(':')
                || Decimal::parse(&s.price)
                    .map(|p| p < Decimal::ZERO || p > Decimal::integer(100_000))
                    .unwrap_or(true)
        })
    {
        return Err(bad(
            "Shipping rates need a service name and a non-negative price",
        ));
    }
    let seller = &c.seller;
    if seller.name.len() > 100
        || seller.name.chars().any(char::is_control)
        || [
            &seller.privacy_policy,
            &seller.terms_of_service,
            &seller.return_policy,
        ]
        .into_iter()
        .flatten()
        .any(|u| !https(u))
        || seller.return_days.is_some_and(|d| d == 0 || d > 365)
    {
        return Err(bad("Seller name and policy links (https) are invalid"));
    }
    let m = &c.mapping;
    if ![
        &m.brand_properties,
        &m.gtin_properties,
        &m.color_properties,
        &m.size_properties,
        &m.material_properties,
        &m.gender_properties,
        &m.age_group_properties,
    ]
    .into_iter()
    .all(|v| short_list(v, 20, 100))
        || !["new", "used", "refurbished"].contains(&m.condition.as_str())
        || m.default_brand
            .as_deref()
            .is_some_and(|b| b.trim().is_empty() || b.len() > 70)
        || m.default_google_category
            .as_deref()
            .is_some_and(|b| b.trim().is_empty() || b.len() > 500)
    {
        return Err(bad("Field mapping is invalid"));
    }
    if !short_list(&c.rules.categories, 200, 100)
        || !short_list(&c.rules.exclude_categories, 200, 100)
    {
        return Err(bad("Feed rules name too many categories"));
    }
    let s = &c.schedule;
    if !(5..=1440).contains(&s.delta_minutes) || !(1..=720).contains(&s.full_hours) {
        return Err(bad(
            "Delta publication runs every 5 to 1440 minutes, full every 1 to 720 hours",
        ));
    }
    if s.push && surface == "openai_feed" {
        return Err(bad(
            "This surface pulls the signed feed file; it has no push API",
        ));
    }
    Ok(())
}

/// The digest of what items are built from: configuration plus the shop's language/currency setup.
pub fn digest(c: &FeedConfig, channel: &str, listing: &str) -> String {
    let text = serde_json::to_string(&(c, channel, listing)).unwrap_or_default();
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Whether a product family belongs in the feed: the merchant's decision first, then the rules.
pub fn included(
    rules: &FeedRules,
    decision: Option<&ProductDecision>,
    categories: &[String],
    hidden_in_channel: bool,
    available: bool,
) -> bool {
    if hidden_in_channel {
        return false;
    }
    if let Some(choice) = decision.and_then(|d| d.included) {
        return choice;
    }
    if rules.only_available && !available {
        return false;
    }
    if categories
        .iter()
        .any(|c| rules.exclude_categories.contains(c))
    {
        return false;
    }
    rules.categories.is_empty() || categories.iter().any(|c| rules.categories.contains(c))
}

/// A GTIN is 8, 12, 13 or 14 digits whose last digit is the GS1 check digit.
pub fn gtin_valid(gtin: &str) -> bool {
    let digits = gtin
        .bytes()
        .map(|b| b.wrapping_sub(b'0'))
        .collect::<Vec<_>>();
    if ![8, 12, 13, 14].contains(&digits.len()) || digits.iter().any(|d| *d > 9) {
        return false;
    }
    let (body, check) = digits.split_at(digits.len() - 1);
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| u32::from(*d) * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    (10 - sum % 10) % 10 == u32::from(check[0])
}

/// A GTIN written with spaces or dashes, reduced to its digits; anything else stays as written.
pub fn normalized_gtin(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        trimmed.chars().filter(char::is_ascii_digit).collect()
    } else {
        trimmed.to_owned()
    }
}

/// The text of a JSON value that is a string or a list whose first entry is one.
fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Array(a) => a.first().and_then(text_of),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}

/// The first property among `names` (case-insensitive), from the variant and then its root.
fn property(products: &[&Product], names: &[String]) -> Option<String> {
    products.iter().find_map(|p| {
        let map = p.properties.as_object()?;
        names.iter().find_map(|name| {
            map.iter()
                .find(|(k, _)| k.to_lowercase() == name.to_lowercase())
                .and_then(|(_, v)| text_of(v))
        })
    })
}

/// An identifier stored in `extra` (`ean`, `manufacturer`, `manufacturerNumber`), variant first.
fn identifier(products: &[&Product], key: &str) -> Option<String> {
    products
        .iter()
        .find_map(|p| p.extra.get(key).and_then(text_of))
}

/// Plain feed text: control characters removed, whitespace collapsed, bounded in characters.
pub fn plain(text: &str, max: usize) -> String {
    let collapsed = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    collapsed.chars().take(max).collect()
}

/// Percent-encodes a path segment.
fn segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Image URLs of a product's media, absolute under the storefront origin; https only.
fn images(p: &Product, origin: &str) -> Vec<String> {
    p.media
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|m| {
                    m.get("type")
                        .and_then(Value::as_str)
                        .is_none_or(|t| t == "image")
                })
                .filter_map(|m| m.get("url").and_then(Value::as_str))
                .filter_map(|url| {
                    if url.starts_with("https://") {
                        Some(url.to_owned())
                    } else if url.starts_with('/') && !url.starts_with("//") {
                        Some(format!("{origin}{url}"))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The localized name of an option value (`extra.optionValues.group.value.locale`), else the raw value.
fn option_label(root: &Product, group: &str, value: &str, language: &str, main: &str) -> String {
    root.extra
        .get("optionValues")
        .and_then(|g| g.get(group))
        .and_then(|v| v.get(value))
        .map(|texts| crate::domain::content::translated_string(texts, language, main).to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| value.to_owned())
}

/// The effective texts of one product in the feed language.
pub struct Texts {
    pub name: String,
    pub description: String,
}

/// The price facts of one product in the feed currency, computed by the pricing owner.
pub struct Prices {
    pub price: Money,
    pub sale_price: Option<Money>,
}

/// What building items needs besides the family itself.
pub struct BuildContext<'a> {
    pub config: &'a FeedConfig,
    pub main_locale: &'a str,
    pub texts: &'a std::collections::HashMap<String, Texts>,
    pub prices: &'a std::collections::HashMap<String, Prices>,
    pub decision: Option<&'a ProductDecision>,
    /// Decimal places of the feed currency.
    pub scale: u8,
}

fn seller_of(c: &FeedConfig) -> ItemSeller {
    ItemSeller {
        name: c.seller.name.clone(),
        privacy_policy: c.seller.privacy_policy.clone(),
        terms_of_service: c.seller.terms_of_service.clone(),
        return_policy: c.seller.return_policy.clone(),
        accepts_returns: c.seller.accepts_returns,
        return_days: c.seller.return_days,
    }
}

/// The feed's shipping rates at the currency's decimal places.
fn shipping_rates(c: &FeedConfig, scale: u8) -> Vec<ItemShipping> {
    c.shipping
        .iter()
        .filter_map(|s| {
            let minor = Decimal::parse(&s.price).ok()?.ratio().rounded(scale).ok()?;
            Some(ItemShipping {
                country: c.country.clone(),
                service: s.service.clone(),
                price: Money {
                    amount: fixed_text(minor.minor(), scale),
                    currency: c.currency.clone(),
                },
            })
        })
        .collect()
}

/// The localized option values that set a variant apart (none for a product without variants).
fn variant_options(
    p: &Product,
    root: &Product,
    language: &str,
    main: &str,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(options) = p.options.as_object().filter(|_| p.id != root.id) {
        for (group, value) in options {
            if let Some(value) = text_of(value) {
                out.insert(
                    group.clone(),
                    option_label(root, group, &value, language, main),
                );
            }
        }
    }
    out
}

/// The storefront address of an offer: ID, localized slug and the feed language.
fn link_of(c: &FeedConfig, id: &str, slug: Option<&str>) -> String {
    let mut link = format!("{}/products/{}", c.shop_url, segment(id));
    if let Some(slug) = slug {
        link = format!("{link}/{}", segment(slug));
    }
    format!("{link}?language={}", segment(&c.language))
}

/// The neutral items of one product family: one per variant, or the product itself without variants.
pub fn build_items(root: &Product, family: &[&Product], ctx: &BuildContext) -> Vec<FeedItem> {
    let c = ctx.config;
    let variants = family
        .iter()
        .filter(|p| p.parent_id.is_some())
        .copied()
        .collect::<Vec<_>>();
    let offers = if variants.is_empty() {
        vec![root]
    } else {
        variants
    };
    let attr = |key: &str| {
        ctx.decision
            .and_then(|d| d.attributes.get(key))
            .filter(|v| !v.trim().is_empty())
            .cloned()
    };
    let slug = root
        .extra
        .get("seo")
        .map(|seo| crate::domain::content::translated_object(seo, &c.language, ctx.main_locale))
        .and_then(|seo| seo.get("slug").and_then(Value::as_str).map(str::to_owned))
        .filter(|s| !s.is_empty());
    let search = ctx
        .decision
        .and_then(|d| d.enable_search)
        .unwrap_or(c.enable_search);
    let checkout = search
        && ctx
            .decision
            .and_then(|d| d.enable_checkout)
            .unwrap_or(c.enable_checkout);
    let seller = seller_of(c);
    let shipping = shipping_rates(c, ctx.scale);
    let root_images = images(root, &c.shop_url);
    offers
        .into_iter()
        .filter_map(|p| {
            let lineage: Vec<&Product> = if p.id == root.id {
                vec![root]
            } else {
                vec![p, root]
            };
            let texts = ctx.texts.get(&p.id).or_else(|| ctx.texts.get(&root.id))?;
            let root_texts = ctx.texts.get(&root.id).unwrap_or(texts);
            let prices = ctx.prices.get(&p.id)?;
            let mut pictures = images(p, &c.shop_url);
            if pictures.is_empty() {
                pictures.clone_from(&root_images);
            }
            let variant_options = variant_options(p, root, &c.language, ctx.main_locale);
            let from_options = |names: &[String]| {
                variant_options
                    .iter()
                    .find(|(k, _)| names.iter().any(|n| n.eq_ignore_ascii_case(k)))
                    .map(|(_, v)| v.clone())
            };
            let m = &c.mapping;
            let gtin = attr("gtin")
                .or_else(|| identifier(&lineage, "ean"))
                .or_else(|| property(&lineage, &m.gtin_properties))
                .map(|g| normalized_gtin(&g));
            let mpn = identifier(&lineage, "manufacturerNumber").map(|v| plain(&v, 70));
            let brand = attr("brand")
                .or_else(|| identifier(&lineage, "manufacturer"))
                .or_else(|| property(&lineage, &m.brand_properties))
                .or_else(|| m.default_brand.clone())
                .map(|v| plain(&v, 70));
            let link = link_of(c, &p.id, slug.as_deref());
            let description = if texts.description.trim().is_empty() {
                &root_texts.description
            } else {
                &texts.description
            };
            Some(FeedItem {
                id: p.id.clone(),
                group_id: (p.id != root.id).then(|| root.id.clone()),
                product_id: root.id.clone(),
                title: plain(&texts.name, MAX_TITLE + 1),
                description: plain(description, MAX_DESCRIPTION + 1),
                link,
                image_link: pictures.first().cloned(),
                additional_image_links: pictures.iter().skip(1).take(10).cloned().collect(),
                availability: if p.stock > 0 {
                    "in_stock"
                } else {
                    "out_of_stock"
                }
                .into(),
                condition: m.condition.clone(),
                price: prices.price.clone(),
                sale_price: prices.sale_price.clone(),
                tax_exclusive: TAX_EXCLUSIVE_COUNTRIES.contains(&c.country.as_str()),
                identifier_exists: gtin.is_some() || mpn.is_some(),
                gtin,
                mpn,
                brand,
                google_product_category: attr("googleProductCategory")
                    .or_else(|| m.default_google_category.clone()),
                product_type: Some(plain(&root.category, 750)).filter(|s| !s.is_empty()),
                color: attr("color")
                    .or_else(|| from_options(&m.color_properties))
                    .or_else(|| property(&lineage, &m.color_properties)),
                size: from_options(&m.size_properties)
                    .or_else(|| property(&lineage, &m.size_properties)),
                material: attr("material").or_else(|| property(&lineage, &m.material_properties)),
                gender: attr("gender").or_else(|| property(&lineage, &m.gender_properties)),
                age_group: attr("ageGroup").or_else(|| property(&lineage, &m.age_group_properties)),
                variant_options,
                country: c.country.clone(),
                language: c.language.clone(),
                shipping: shipping.clone(),
                seller: seller.clone(),
                enable_search: search,
                enable_checkout: checkout,
            })
        })
        .collect()
}

fn issue(code: &str, field: &str, severity: &str) -> ItemIssue {
    ItemIssue {
        code: code.into(),
        field: field.into(),
        severity: severity.into(),
    }
}

/// The findings on one item. Errors keep it out of the published feed; warnings inform.
/// Checkout without the seller's policy links is switched off on the item itself.
pub fn validate_item(item: &mut FeedItem) -> Vec<ItemIssue> {
    let mut out = vec![];
    if item.id.is_empty() || item.id.chars().count() > MAX_ID {
        out.push(issue("id_too_long", "id", "error"));
    }
    if item.title.trim().is_empty() {
        out.push(issue("title_missing", "title", "error"));
    } else if item.title.chars().count() > MAX_TITLE {
        out.push(issue("title_too_long", "title", "warning"));
        item.title = item.title.chars().take(MAX_TITLE).collect();
    }
    if item.description.trim().is_empty() {
        out.push(issue("description_missing", "description", "error"));
    } else if item.description.chars().count() > MAX_DESCRIPTION {
        out.push(issue("description_too_long", "description", "warning"));
        item.description = item.description.chars().take(MAX_DESCRIPTION).collect();
    }
    if !https(&item.link) {
        out.push(issue("link_invalid", "link", "error"));
    }
    if item.image_link.is_none() {
        out.push(issue("image_missing", "imageLink", "error"));
    }
    if Decimal::parse(&item.price.amount).map_or(true, |p| p <= Decimal::ZERO) {
        out.push(issue("price_invalid", "price", "error"));
    }
    if let Some(gtin) = &item.gtin
        && !gtin_valid(gtin)
    {
        out.push(issue("gtin_invalid", "gtin", "error"));
    }
    if item.brand.is_none() {
        out.push(issue("brand_missing", "brand", "warning"));
    }
    if !item.identifier_exists {
        out.push(issue("identifiers_missing", "gtin", "warning"));
    }
    if item.google_product_category.is_none() {
        out.push(issue(
            "google_category_missing",
            "googleProductCategory",
            "warning",
        ));
    }
    if item.shipping.is_empty() {
        out.push(issue("shipping_missing", "shipping", "warning"));
    }
    if item.seller.name.trim().is_empty() {
        out.push(issue("seller_missing", "seller", "warning"));
    }
    if item.enable_checkout
        && (item.seller.privacy_policy.is_none() || item.seller.terms_of_service.is_none())
    {
        out.push(issue(
            "checkout_policies_missing",
            "enableCheckout",
            "warning",
        ));
        item.enable_checkout = false;
    }
    out
}

/// The change hash of an item: equal items publish nothing.
pub fn item_hash(item: &FeedItem) -> String {
    let text = serde_json::to_string(item).unwrap_or_default();
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// The signature of a feed's public file URL; a new secret invalidates every earlier URL.
pub fn url_token(secret: &str, tenant: &str, feed: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key");
    mac.update(tenant.as_bytes());
    mac.update(b"\n");
    mac.update(feed.as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Constant-time comparison of a presented URL token with the expected one.
pub fn token_matches(expected: &str, presented: &str) -> bool {
    expected.len() == presented.len()
        && expected
            .bytes()
            .zip(presented.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// A fixed-scale decimal text for a minor amount: `7990, 2` → `79.90`, `5, 0` → `5`.
pub fn fixed_text(minor: i64, scale: u8) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let digits = minor.unsigned_abs().to_string();
    let scale = usize::from(scale);
    if scale == 0 {
        return format!("{sign}{digits}");
    }
    let padded = format!("{digits:0>width$}", width = scale + 1);
    let (whole, fraction) = padded.split_at(padded.len() - scale);
    format!("{sign}{whole}.{fraction}")
}

#[cfg(test)]
mod tests {
    use super::{
        BuildContext, Prices, ShopFacts, Texts, build_items, fixed_text, gtin_valid, included,
        normalized_gtin, token_matches, url_token, validate_config, validate_item,
    };
    use crate::types::feeds::{FeedConfig, FeedRules, Money, ProductDecision};
    use serde_json::json;
    use std::collections::HashMap;
    use veyndo_pricing::catalog::Product;

    fn config() -> FeedConfig {
        serde_json::from_value(json!({
            "country":"DE","currency":"EUR","language":"de-DE","shopUrl":"https://shop.example.test",
            "shipping":[{"service":"Standard","price":"4.90"}],
            "seller":{"name":"Example","privacyPolicy":"https://shop.example.test/privacy"},
            "enableCheckout":true
        }))
        .unwrap()
    }

    fn product(id: &str, parent: Option<&str>, stock: i32) -> Product {
        serde_json::from_value(json!({
            "id":id,"name":id,"category":"Furniture","description":"Desc","price":10.0,"tax_rate":19.0,
            "stock":stock,"revision":1,"list_price":null,"regulation_price":null,"advanced_prices":[],
            "min_purchase":1,"purchase_steps":1,"max_purchase":null,"parent_id":parent,
            "options":if parent.is_some(){json!({"color":"red"})}else{json!({})},
            "media":[{"url":"/media/a.jpg","id":"a"}],"properties":{"Brand":"Acme"},"delivery_days":2,
            "extra":{"ean":"4006381 333931","optionValues":{"color":{"red":{"de-DE":"Rot"}}},"seo":{"de-DE":{"slug":"sofa"}}}
        }))
        .unwrap()
    }

    #[test]
    fn gtin_check_digits() {
        assert!(gtin_valid("4006381333931"));
        assert!(gtin_valid("96385074"));
        assert!(gtin_valid("036000291452"));
        assert!(!gtin_valid("4006381333932"));
        assert!(!gtin_valid("12345"));
        assert!(!gtin_valid("40063813339a1"));
        assert_eq!(normalized_gtin(" 4006381-333931 "), "4006381333931");
        assert_eq!(normalized_gtin("ABC 1"), "ABC 1");
    }

    #[test]
    fn decisions_win_over_rules_and_hidden_channels_win_over_both() {
        let rules = FeedRules {
            categories: vec!["a".into()],
            exclude_categories: vec!["x".into()],
            only_available: true,
        };
        let yes = ProductDecision {
            included: Some(true),
            ..Default::default()
        };
        assert!(included(&rules, None, &["a".into()], false, true));
        assert!(!included(&rules, None, &["b".into()], false, true));
        assert!(!included(
            &rules,
            None,
            &["a".into(), "x".into()],
            false,
            true
        ));
        assert!(!included(&rules, None, &["a".into()], false, false));
        assert!(included(&rules, Some(&yes), &["b".into()], false, false));
        assert!(!included(&rules, Some(&yes), &["a".into()], true, true));
    }

    #[test]
    fn variants_become_grouped_localized_items() {
        let root = product("sofa", None, 0);
        let red = product("sofa-red", Some("sofa"), 3);
        let family = vec![&root, &red];
        let mut texts = HashMap::new();
        texts.insert(
            "sofa".into(),
            Texts {
                name: "Sofa".into(),
                description: "Weiches  Sofa\n".into(),
            },
        );
        texts.insert(
            "sofa-red".into(),
            Texts {
                name: "Sofa Rot".into(),
                description: String::new(),
            },
        );
        let mut prices = HashMap::new();
        prices.insert(
            "sofa-red".into(),
            Prices {
                price: Money {
                    amount: "12.00".into(),
                    currency: "EUR".into(),
                },
                sale_price: None,
            },
        );
        let c = config();
        let items = build_items(
            &root,
            &family,
            &BuildContext {
                config: &c,
                main_locale: "en-GB",
                texts: &texts,
                prices: &prices,
                decision: None,
                scale: 2,
            },
        );
        assert_eq!(items.len(), 1);
        let mut item = items[0].clone();
        assert_eq!(item.group_id.as_deref(), Some("sofa"));
        assert_eq!(item.description, "Weiches Sofa");
        assert_eq!(item.variant_options.get("color").unwrap(), "Rot");
        assert_eq!(item.gtin.as_deref(), Some("4006381333931"));
        assert_eq!(item.brand.as_deref(), Some("Acme"));
        assert_eq!(
            item.link,
            "https://shop.example.test/products/sofa-red/sofa?language=de-DE"
        );
        assert_eq!(
            item.image_link.as_deref(),
            Some("https://shop.example.test/media/a.jpg")
        );
        assert_eq!(item.availability, "in_stock");
        let issues = validate_item(&mut item);
        // Checkout without terms of service is switched off with a warning, never published.
        assert!(!item.enable_checkout);
        assert!(issues.iter().any(|i| i.code == "checkout_policies_missing"));
        assert!(issues.iter().all(|i| i.severity == "warning"), "{issues:?}");
    }

    #[test]
    fn invalid_items_report_errors() {
        let root = product("x".repeat(60).as_str(), None, 0);
        let mut texts = HashMap::new();
        texts.insert(
            root.id.clone(),
            Texts {
                name: String::new(),
                description: "d".into(),
            },
        );
        let mut prices = HashMap::new();
        prices.insert(
            root.id.clone(),
            Prices {
                price: Money {
                    amount: "0".into(),
                    currency: "EUR".into(),
                },
                sale_price: None,
            },
        );
        let c = config();
        let mut item = build_items(
            &root,
            &[&root],
            &BuildContext {
                config: &c,
                main_locale: "de-DE",
                texts: &texts,
                prices: &prices,
                decision: None,
                scale: 2,
            },
        )
        .remove(0);
        item.gtin = Some("4006381333932".into());
        let codes = validate_item(&mut item)
            .into_iter()
            .filter(|i| i.severity == "error")
            .map(|i| i.code)
            .collect::<Vec<_>>();
        assert_eq!(
            codes,
            [
                "id_too_long",
                "title_missing",
                "price_invalid",
                "gtin_invalid"
            ]
        );
    }

    #[test]
    fn configuration_bounds() {
        let shop = ShopFacts {
            currencies: &["EUR".into()],
            locales: &["de-DE".into()],
            channels: &["default".into()],
        };
        let c = config();
        assert!(validate_config("google_merchant", "DE", "default", &c, &shop).is_ok());
        assert!(validate_config("unknown", "DE", "default", &c, &shop).is_err());
        assert!(validate_config("google_merchant", "DE", "other", &c, &shop).is_err());
        let mut bad = c.clone();
        bad.shop_url = "http://shop.example.test".into();
        assert!(validate_config("google_merchant", "DE", "default", &bad, &shop).is_err());
        let mut bad = c.clone();
        bad.currency = "USD".into();
        assert!(validate_config("google_merchant", "DE", "default", &bad, &shop).is_err());
        let mut push = c;
        push.schedule.push = true;
        assert!(validate_config("openai_feed", "DE", "default", &push, &shop).is_err());
        assert!(validate_config("meta_catalog", "DE", "default", &push, &shop).is_ok());
    }

    #[test]
    fn signed_urls_and_amounts() {
        let a = url_token("secret", "shop", "feed");
        assert_eq!(a.len(), 64);
        assert!(token_matches(&a, &url_token("secret", "shop", "feed")));
        assert!(!token_matches(&a, &url_token("other", "shop", "feed")));
        assert!(!token_matches(&a, &url_token("secret", "shop2", "feed")));
        assert_eq!(fixed_text(7990, 2), "79.90");
        assert_eq!(fixed_text(5, 2), "0.05");
        assert_eq!(fixed_text(5, 0), "5");
        assert_eq!(fixed_text(1234, 3), "1.234");
    }
}
