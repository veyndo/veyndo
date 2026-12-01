//! Neutral feed items as rows of OpenAI's product feed (JSONL): discovery fields, search/checkout eligibility, variants, seller policies and returns. OpenAI ingests full snapshots from a hosted URL; there is no push API.
use super::{Item, Map, Result, Value, feed, json};

pub const CONTENT_TYPE: &str = "application/x-ndjson; charset=utf-8";
pub const MAX_ITEMS: usize = 50;

fn availability(v: &str) -> &'static str {
    match v {
        "in_stock" => "in_stock",
        "preorder" => "pre_order",
        "backorder" => "backorder",
        _ => "out_of_stock",
    }
}

/// Fields the OpenAI feed requires on every row that the neutral model treats as optional.
fn findings(item: &Item) -> Vec<feed::Issue> {
    let mut out = vec![];
    if item.brand.is_none() {
        out.push(feed::issue("brand_required", "brand", "error"));
    }
    if item.seller.name.trim().is_empty() {
        out.push(feed::issue("seller_name_required", "seller", "error"));
    }
    if item.image_link.is_none() {
        out.push(feed::issue("image_required", "imageLink", "error"));
    }
    out
}

/// One JSONL object. Unknown values are omitted, never sent as placeholders.
pub fn object(item: &Item) -> Value {
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| {
        o.insert(k.into(), v);
    };
    put("item_id", json!(item.id));
    put("title", json!(item.title));
    put("description", json!(item.description));
    put("url", json!(item.link));
    put("brand", json!(item.brand));
    put("seller_name", json!(item.seller.name));
    put("image_url", json!(item.image_link));
    if !item.additional_image_links.is_empty() {
        put("additional_image_urls", json!(item.additional_image_links));
    }
    put("availability", json!(availability(&item.availability)));
    put("condition", json!(item.condition));
    put("price", json!(item.price.text()));
    if let Some(sale) = &item.sale_price {
        put("sale_price", json!(sale.text()));
    }
    put("target_countries", json!([item.country]));
    put("store_country", json!(item.country));
    put("is_eligible_search", json!(item.enable_search));
    // Checkout requires search and both seller policies; Core switches it off otherwise.
    put(
        "is_eligible_checkout",
        json!(item.enable_search && item.enable_checkout),
    );
    if let Some(group) = &item.group_id {
        put("group_id", json!(group));
        put("listing_has_variations", json!(true));
        put("variant_dict", json!(item.variant_options));
    }
    for (key, value) in [
        ("gtin", &item.gtin),
        ("mpn", &item.mpn),
        ("product_category", &item.google_product_category),
        ("color", &item.color),
        ("size", &item.size),
        ("material", &item.material),
        ("gender", &item.gender),
        ("age_group", &item.age_group),
        ("seller_privacy_policy", &item.seller.privacy_policy),
        ("seller_tos", &item.seller.terms_of_service),
        ("return_policy", &item.seller.return_policy),
    ] {
        if let Some(v) = value {
            put(key, json!(v));
        }
    }
    if item.google_product_category.is_none()
        && let Some(t) = &item.product_type
    {
        put("product_category", json!(t));
    }
    if let Some(cheapest) = item.shipping.iter().min_by(|a, b| {
        a.price
            .amount
            .parse::<f64>()
            .unwrap_or(f64::MAX)
            .total_cmp(&b.price.amount.parse::<f64>().unwrap_or(f64::MAX))
    }) {
        put("shipping_price", json!(cheapest.price.text()));
    }
    if let Some(accepts) = item.seller.accepts_returns {
        put("accepts_returns", json!(accepts));
        if accepts && let Some(days) = item.seller.return_days {
            put("return_deadline_in_days", json!(days));
        }
    }
    Value::Object(o)
}

/// `map`: the JSONL rows of up to fifty neutral items.
pub fn map(input: &Value) -> Result<Value> {
    let items = feed::items(input, MAX_ITEMS)?;
    let rows = items
        .iter()
        .map(|item| {
            let errors = findings(item);
            let line = errors.is_empty().then(|| object(item).to_string());
            feed::row(&item.id, line, &errors)
        })
        .collect();
    Ok(feed::mapped(CONTENT_TYPE, "", "", rows))
}

#[cfg(test)]
mod tests {
    use super::map;
    use serde_json::{Value, json};

    fn item() -> Value {
        json!({
            "id":"sofa-red","groupId":"sofa","productId":"sofa","title":"Sofa","description":"Soft",
            "link":"https://shop.example.test/p","imageLink":"https://shop.example.test/a.jpg",
            "additionalImageLinks":[],"availability":"preorder","condition":"new",
            "price":{"amount":"79.90","currency":"USD"},"taxExclusive":true,"brand":"Acme",
            "identifierExists":false,"variantOptions":{"color":"Red"},"country":"US","language":"en-US",
            "shipping":[{"country":"US","service":"Express","price":{"amount":"12.00","currency":"USD"}},
                        {"country":"US","service":"Standard","price":{"amount":"5.00","currency":"USD"}}],
            "seller":{"name":"Shop","privacyPolicy":"https://shop.example.test/privacy","termsOfService":"https://shop.example.test/tos","acceptsReturns":true,"returnDays":30},
            "enableSearch":true,"enableCheckout":true
        })
    }

    #[test]
    fn rows_follow_the_product_feed_spec() {
        let mapped = map(&json!({"items":[item()]})).unwrap();
        assert_eq!(mapped["contentType"], "application/x-ndjson; charset=utf-8");
        let row: Value = serde_json::from_str(mapped["rows"][0]["line"].as_str().unwrap()).unwrap();
        assert_eq!(row["item_id"], "sofa-red");
        assert_eq!(row["price"], "79.90 USD");
        assert_eq!(row["availability"], "pre_order");
        assert_eq!(row["target_countries"], json!(["US"]));
        assert_eq!(row["is_eligible_checkout"], true);
        assert_eq!(row["listing_has_variations"], true);
        assert_eq!(row["variant_dict"], json!({"color":"Red"}));
        assert_eq!(row["shipping_price"], "5.00 USD");
        assert_eq!(row["return_deadline_in_days"], 30);
        assert!(row.get("gtin").is_none());
        let mut bare = item();
        bare.as_object_mut().unwrap().remove("brand");
        bare["seller"]["name"] = json!("");
        let mapped = map(&json!({"items":[bare]})).unwrap();
        assert!(mapped["rows"][0]["line"].is_null());
        assert_eq!(mapped["rows"][0]["errors"].as_array().unwrap().len(), 2);
    }
}
