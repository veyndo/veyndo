//! Neutral feed items as Merchant API (products_v1) product inputs and as rows of a tab-separated Merchant Center feed file; item-level issues of processed products as Core diagnostics.
use super::{Call, Error, Item, Result, Value, checked, feed, identifier, json};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub const CONTENT_TYPE: &str = "text/tab-separated-values; charset=utf-8";
/// The column order of the TSV file, as named in the Merchant Center product data specification.
pub const COLUMNS: [&str; 23] = [
    "id",
    "title",
    "description",
    "link",
    "image_link",
    "additional_image_link",
    "availability",
    "condition",
    "price",
    "sale_price",
    "gtin",
    "mpn",
    "brand",
    "identifier_exists",
    "item_group_id",
    "google_product_category",
    "product_type",
    "color",
    "size",
    "material",
    "gender",
    "age_group",
    "shipping",
];
/// Items per map request and per push job.
pub const MAX_ITEMS: usize = 50;

fn shipping(item: &Item) -> String {
    item.shipping
        .iter()
        .map(|s| format!("{}::{}:{}", s.country, s.service, s.price.text()))
        .collect::<Vec<_>>()
        .join(",")
}

/// One TSV row, or the findings that keep the item out of the file.
pub fn row(item: &Item) -> (Option<String>, Vec<feed::Issue>) {
    if !item.enable_search {
        return (
            None,
            vec![feed::issue("search_disabled", "enableSearch", "info")],
        );
    }
    let o = |v: &Option<String>| v.clone().unwrap_or_default();
    let cells = [
        item.id.clone(),
        item.title.clone(),
        item.description.clone(),
        item.link.clone(),
        o(&item.image_link),
        item.additional_image_links.join(","),
        item.availability.clone(),
        item.condition.clone(),
        item.price.text(),
        item.sale_price
            .as_ref()
            .map(|p| p.text())
            .unwrap_or_default(),
        o(&item.gtin),
        o(&item.mpn),
        o(&item.brand),
        if item.identifier_exists { "yes" } else { "no" }.into(),
        o(&item.group_id),
        o(&item.google_product_category),
        o(&item.product_type),
        o(&item.color),
        o(&item.size),
        o(&item.material),
        o(&item.gender),
        o(&item.age_group),
        shipping(item),
    ];
    (
        Some(
            cells
                .iter()
                .map(|c| feed::tsv_cell(c))
                .collect::<Vec<_>>()
                .join("\t"),
        ),
        vec![],
    )
}

/// `map`: the TSV rows of up to fifty neutral items.
pub fn map(input: &Value) -> Result<Value> {
    let items = feed::items(input, MAX_ITEMS)?;
    let rows = items
        .iter()
        .map(|item| {
            let (line, errors) = row(item);
            feed::row(&item.id, line, &errors)
        })
        .collect();
    Ok(feed::mapped(
        CONTENT_TYPE,
        &format!("{}\n", COLUMNS.join("\t")),
        "",
        rows,
    ))
}

fn upper(v: &str) -> String {
    v.to_ascii_uppercase()
}

fn price(m: &feed::Money) -> Option<Value> {
    Some(json!({"amountMicros": m.micros()?, "currencyCode": m.currency}))
}

/// The `productAttributes` of a product input (camelCase field names of products_v1).
pub fn attributes(item: &Item) -> Result<Value> {
    let mut a = json!({
        "title": item.title,
        "description": item.description,
        "link": item.link,
        "additionalImageLinks": item.additional_image_links,
        "availability": upper(&item.availability),
        "condition": upper(&item.condition),
        "price": price(&item.price).ok_or(Error::Invalid("Invalid item price"))?,
        "identifierExists": item.identifier_exists,
    });
    let set = |a: &mut Value, k: &str, v: Option<Value>| {
        if let (Some(v), Some(o)) = (v, a.as_object_mut()) {
            o.insert(k.into(), v);
        }
    };
    set(
        &mut a,
        "imageLink",
        item.image_link.clone().map(Value::from),
    );
    set(
        &mut a,
        "salePrice",
        item.sale_price.as_ref().and_then(price),
    );
    set(&mut a, "gtins", item.gtin.clone().map(|g| json!([g])));
    set(&mut a, "mpn", item.mpn.clone().map(Value::from));
    set(&mut a, "brand", item.brand.clone().map(Value::from));
    set(
        &mut a,
        "itemGroupId",
        item.group_id.clone().map(Value::from),
    );
    set(
        &mut a,
        "googleProductCategory",
        item.google_product_category.clone().map(Value::from),
    );
    set(
        &mut a,
        "productTypes",
        item.product_type.clone().map(|t| json!([t])),
    );
    set(&mut a, "color", item.color.clone().map(Value::from));
    set(&mut a, "size", item.size.clone().map(Value::from));
    set(&mut a, "material", item.material.clone().map(Value::from));
    set(
        &mut a,
        "gender",
        item.gender.as_deref().map(|g| Value::from(upper(g))),
    );
    set(
        &mut a,
        "ageGroup",
        item.age_group.as_deref().map(|g| Value::from(upper(g))),
    );
    if !item.shipping.is_empty() {
        let rates = item
            .shipping
            .iter()
            .filter_map(|s| {
                Some(json!({"country": s.country, "service": s.service, "price": price(&s.price)?}))
            })
            .collect::<Vec<_>>();
        set(&mut a, "shipping", Some(json!(rates)));
    }
    Ok(a)
}

/// The content language of a product input: the primary subtag of the item's language.
pub fn content_language(language: &str) -> String {
    language
        .split(['-', '_'])
        .next()
        .unwrap_or(language)
        .to_ascii_lowercase()
}

/// The `{contentLanguage}~{feedLabel}~{offerId}` name of a product, base64url-encoded when the
/// offer ID contains a character the plain form cannot carry.
pub fn product_name(language: &str, country: &str, offer: &str) -> String {
    let plain = format!("{}~{country}~{offer}", content_language(language));
    if offer.contains(['/', '%', '~']) {
        URL_SAFE_NO_PAD.encode(plain)
    } else {
        plain
    }
}

/// One Merchant API write of a push job.
pub enum Step {
    Insert(Call),
    Delete(Call),
}

fn base() -> Result<String> {
    veyndo_connector_runtime::network::integration_origin(
        "google_merchant",
        "https://merchantapi.googleapis.com",
    )
}

/// The writes of a push: one insert per item (an item whose search is off is removed), one delete per tombstone.
pub fn plan(settings: &Value, input: &Value, token: &str) -> Result<Vec<Step>> {
    let account = identifier(settings, "merchantId")?;
    let source = identifier(settings, "dataSource")?;
    checked(
        account.bytes().all(|b| b.is_ascii_digit()) && source.bytes().all(|b| b.is_ascii_digit()),
        "Merchant Center account and data source IDs are numeric",
    )?;
    let items = feed::items(input, MAX_ITEMS)?;
    let deletes = feed::deletes(input, MAX_ITEMS)?;
    let language = items.first().map(|i| i.language.clone());
    let country = items.first().map(|i| i.country.clone());
    let language = input
        .get("language")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(language);
    let country = input
        .get("country")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(country);
    let base = base()?;
    let headers = vec![("authorization", format!("Bearer {token}"))];
    let query = format!("dataSource=accounts/{account}/dataSources/{source}");
    let delete = |language: &str, country: &str, id: &str| {
        Step::Delete(Call {
            url: format!(
                "{base}/products/v1/accounts/{account}/productInputs/{}?{query}",
                product_name(language, country, id)
            ),
            body: None,
            headers: headers.clone(),
        })
    };
    let mut steps = vec![];
    for item in &items {
        if !item.enable_search {
            steps.push(delete(&item.language, &item.country, &item.id));
            continue;
        }
        steps.push(Step::Insert(Call {
            url: format!("{base}/products/v1/accounts/{account}/productInputs:insert?{query}"),
            body: Some(json!({
                "offerId": item.id,
                "contentLanguage": content_language(&item.language),
                "feedLabel": item.country,
                "productAttributes": attributes(item)?,
            })),
            headers: headers.clone(),
        }));
    }
    if !deletes.is_empty() {
        let (Some(language), Some(country)) = (language, country) else {
            return Err(Error::Invalid(
                "Deletions need the feed's language and country",
            ));
        };
        for id in &deletes {
            steps.push(delete(&language, &country, id));
        }
    }
    Ok(steps)
}

/// The processed-product URL whose status holds the item-level issues.
pub fn status_url(settings: &Value, language: &str, country: &str, id: &str) -> Result<String> {
    let account = identifier(settings, "merchantId")?;
    Ok(format!(
        "{}/products/v1/accounts/{account}/products/{}",
        base()?,
        product_name(language, country, id)
    ))
}

/// Normalizes `productStatus.itemLevelIssues` of one processed product.
pub fn issues(id: &str, product: &Value) -> Vec<Value> {
    product
        .get("productStatus")
        .and_then(|s| s.get("itemLevelIssues"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(20)
        .map(|i| {
            let text = |k: &str| i.get(k).and_then(Value::as_str).unwrap_or("");
            let severity = match text("severity") {
                "DISAPPROVED" => "error",
                "DEMOTED" => "warning",
                _ => "info",
            };
            feed::diagnostic(
                id,
                text("code"),
                severity,
                text("attribute"),
                text("description"),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Step, attributes, issues, map, plan, product_name};
    use serde_json::json;
    use veyndo_connector_runtime::feed::Item;

    fn item() -> serde_json::Value {
        json!({
            "id":"sofa-red","groupId":"sofa","productId":"sofa","title":"Sofa Rot","description":"Weiches Sofa",
            "link":"https://shop.example.test/products/sofa-red","imageLink":"https://shop.example.test/a.jpg",
            "additionalImageLinks":[],"availability":"in_stock","condition":"new",
            "price":{"amount":"79.90","currency":"EUR"},"salePrice":{"amount":"69.90","currency":"EUR"},
            "taxExclusive":false,"gtin":"4006381333931","brand":"Acme","identifierExists":true,
            "variantOptions":{"color":"Rot"},"country":"DE","language":"de-DE",
            "shipping":[{"country":"DE","service":"Standard","price":{"amount":"4.90","currency":"EUR"}}],
            "seller":{"name":"Shop"},"enableSearch":true,"enableCheckout":false
        })
    }

    #[test]
    fn neutral_items_become_product_inputs_and_rows() {
        let parsed: Item = serde_json::from_value(item()).unwrap();
        let a = attributes(&parsed).unwrap();
        assert_eq!(
            a["price"],
            json!({"amountMicros":"79900000","currencyCode":"EUR"})
        );
        assert_eq!(a["availability"], "IN_STOCK");
        assert_eq!(a["gtins"], json!(["4006381333931"]));
        assert_eq!(a["shipping"][0]["price"]["amountMicros"], "4900000");
        let mapped = map(&json!({"items":[item()]})).unwrap();
        let line = mapped["rows"][0]["line"].as_str().unwrap();
        assert!(line.starts_with("sofa-red\tSofa Rot\t"));
        assert!(line.ends_with("DE::Standard:4.90 EUR"));
        assert_eq!(line.split('\t').count(), 23);
        assert!(mapped["header"].as_str().unwrap().starts_with("id\ttitle"));
    }

    #[test]
    fn pushes_insert_or_remove_and_names_are_encoded() {
        let s = json!({"merchantId":"123","dataSource":"456"});
        let mut hidden = item();
        hidden["enableSearch"] = json!(false);
        let steps = plan(&s, &json!({"items":[item(),hidden],"deletes":["old"]}), "t").unwrap();
        assert!(
            matches!(&steps[0], Step::Insert(c) if c.url.ends_with("productInputs:insert?dataSource=accounts/123/dataSources/456"))
        );
        assert!(
            matches!(&steps[1], Step::Delete(c) if c.url.contains("/productInputs/de~DE~sofa-red?"))
        );
        assert!(
            matches!(&steps[2], Step::Delete(c) if c.url.contains("/productInputs/de~DE~old?"))
        );
        assert!(
            plan(
                &json!({"merchantId":"x/../1","dataSource":"4"}),
                &json!({"items":[]}),
                "t"
            )
            .is_err()
        );
        assert_eq!(product_name("en-US", "US", "a~b"), "ZW5-VVN-YX5i");
    }

    #[test]
    fn item_issues_are_normalized() {
        let found = issues(
            "a",
            &json!({"productStatus":{"itemLevelIssues":[
            {"code":"missing_brand","severity":"DISAPPROVED","attribute":"brand","description":"Missing brand"},
            {"code":"image_small","severity":"DEMOTED"}]}}),
        );
        assert_eq!(found[0]["severity"], "error");
        assert_eq!(found[1]["severity"], "warning");
    }
}
