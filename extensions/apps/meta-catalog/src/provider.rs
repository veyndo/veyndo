//! Neutral feed items as Meta catalog product items: `items_batch` requests (item type `PRODUCT_ITEM`) with their returned handles, CSV rows for a scheduled data feed, and `check_batch_request_status` results as Core diagnostics.
use super::{Call, Error, Item, Result, Value, checked, feed, identifier, json, secret};

pub const CONTENT_TYPE: &str = "text/csv; charset=utf-8";
/// The pinned Graph API version; `/batch` is gone from v27, `items_batch` is current.
pub const GRAPH_VERSION: &str = "v25.0";
pub const COLUMNS: [&str; 23] = [
    "id",
    "title",
    "description",
    "availability",
    "condition",
    "price",
    "sale_price",
    "link",
    "image_link",
    "additional_image_link",
    "brand",
    "gtin",
    "mpn",
    "item_group_id",
    "google_product_category",
    "product_type",
    "color",
    "size",
    "material",
    "gender",
    "age_group",
    "shipping",
    "status",
];
/// Items per map request and per batch job (Meta accepts up to 5000; Core sends bounded batches).
pub const MAX_ITEMS: usize = 50;

fn availability(v: &str) -> &'static str {
    match v {
        "in_stock" => "in stock",
        "preorder" => "preorder",
        "backorder" => "available for order",
        _ => "out of stock",
    }
}

fn status(item: &Item) -> &'static str {
    if item.enable_search {
        "active"
    } else {
        "archived"
    }
}

/// The product item fields of a batch request (`data`).
pub fn data(item: &Item) -> Value {
    let mut d = json!({
        "id": item.id,
        "title": item.title,
        "description": item.description,
        "availability": availability(&item.availability),
        "condition": item.condition,
        "price": item.price.text(),
        "link": item.link,
        "status": status(item),
    });
    let o = d.as_object_mut().expect("object literal");
    let mut set = |k: &str, v: Option<Value>| {
        if let Some(v) = v {
            o.insert(k.into(), v);
        }
    };
    set("image_link", item.image_link.clone().map(Value::from));
    set(
        "additional_image_link",
        (!item.additional_image_links.is_empty()).then(|| json!(item.additional_image_links)),
    );
    set(
        "sale_price",
        item.sale_price.as_ref().map(|p| Value::from(p.text())),
    );
    set("brand", item.brand.clone().map(Value::from));
    set("gtin", item.gtin.clone().map(Value::from));
    set("mpn", item.mpn.clone().map(Value::from));
    set("item_group_id", item.group_id.clone().map(Value::from));
    set(
        "google_product_category",
        item.google_product_category.clone().map(Value::from),
    );
    set("product_type", item.product_type.clone().map(Value::from));
    set("color", item.color.clone().map(Value::from));
    set("size", item.size.clone().map(Value::from));
    set("material", item.material.clone().map(Value::from));
    set("gender", item.gender.clone().map(Value::from));
    set("age_group", item.age_group.clone().map(Value::from));
    if !item.shipping.is_empty() {
        let rates = item
            .shipping
            .iter()
            .map(|s| {
                json!({"shipping_country": s.country, "shipping_service": s.service,
                    "shipping_price_value": s.price.amount, "shipping_price_currency": s.price.currency})
            })
            .collect::<Vec<_>>();
        set("shipping", Some(json!(rates)));
    }
    d
}

/// Findings Meta's catalog requires beyond the neutral validation.
fn findings(item: &Item) -> Vec<feed::Issue> {
    let mut out = vec![];
    if item.brand.is_none() {
        out.push(feed::issue("brand_required", "brand", "error"));
    }
    out
}

/// One CSV row (archived items stay in the file with status `archived`).
pub fn row(item: &Item) -> (Option<String>, Vec<feed::Issue>) {
    let errors = findings(item);
    if !errors.is_empty() {
        return (None, errors);
    }
    let o = |v: &Option<String>| v.clone().unwrap_or_default();
    let cells = [
        item.id.clone(),
        item.title.clone(),
        item.description.clone(),
        availability(&item.availability).into(),
        item.condition.clone(),
        item.price.text(),
        item.sale_price
            .as_ref()
            .map(|p| p.text())
            .unwrap_or_default(),
        item.link.clone(),
        o(&item.image_link),
        item.additional_image_links.join(","),
        o(&item.brand),
        o(&item.gtin),
        o(&item.mpn),
        o(&item.group_id),
        o(&item.google_product_category),
        o(&item.product_type),
        o(&item.color),
        o(&item.size),
        o(&item.material),
        o(&item.gender),
        o(&item.age_group),
        item.shipping
            .iter()
            .map(|s| format!("{}::{}:{}", s.country, s.service, s.price.text()))
            .collect::<Vec<_>>()
            .join(","),
        status(item).into(),
    ];
    (
        Some(
            cells
                .iter()
                .map(|c| feed::csv_cell(c))
                .collect::<Vec<_>>()
                .join(","),
        ),
        vec![],
    )
}

/// `map`: the CSV rows of up to fifty neutral items.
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
        &format!("{}\n", COLUMNS.join(",")),
        "",
        rows,
    ))
}

fn base() -> Result<String> {
    veyndo_connector_runtime::network::integration_origin(
        "meta_catalog",
        "https://graph.facebook.com",
    )
}

fn catalog(settings: &Value) -> Result<String> {
    let id = identifier(settings, "catalogId")?;
    checked(
        id.bytes().all(|b| b.is_ascii_digit()),
        "The Meta catalog ID is numeric",
    )?;
    Ok(id)
}

/// `push`: one `items_batch` request with UPDATE (upsert) and DELETE requests.
pub fn prepare(settings: &Value, key: &str, input: &Value) -> Result<Call> {
    secret(key)?;
    let catalog = catalog(settings)?;
    let items = feed::items(input, MAX_ITEMS)?;
    let deletes = feed::deletes(input, MAX_ITEMS)?;
    checked(
        !items.is_empty() || !deletes.is_empty(),
        "Nothing to publish",
    )?;
    let mut requests = items
        .iter()
        .filter(|i| findings(i).is_empty())
        .map(|i| json!({"method": "UPDATE", "data": data(i)}))
        .collect::<Vec<_>>();
    requests.extend(
        deletes
            .iter()
            .map(|id| json!({"method": "DELETE", "data": {"id": id}})),
    );
    checked(
        !requests.is_empty(),
        "No item meets Meta's catalog requirements",
    )?;
    Ok(Call {
        url: format!("{}/{GRAPH_VERSION}/{catalog}/items_batch", base()?),
        headers: vec![("authorization", format!("Bearer {key}"))],
        body: Some(
            json!({"item_type": "PRODUCT_ITEM", "allow_upsert": true, "requests": requests}),
        ),
    })
}

/// The receipt of an accepted batch: its handles and the per-item validation Meta returned at once.
pub fn receipt(_: u16, v: &Value) -> Result<Value> {
    let handles = v
        .get("handles")
        .and_then(Value::as_array)
        .ok_or(Error::Invalid("Meta returned no batch handles"))?;
    let invalid = v
        .get("validation_status")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_ITEMS * 2)
        .flat_map(|s| {
            let id = s
                .get("retailer_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let list = |k: &str, severity: &'static str| {
                s.get(k)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(5)
                    .map(|e| {
                        let message = e.get("message").and_then(Value::as_str).unwrap_or("");
                        feed::diagnostic(&id, "meta_validation", severity, "", message)
                    })
                    .collect::<Vec<_>>()
            };
            let mut found = list("errors", "error");
            found.extend(list("warnings", "warning"));
            found
        })
        .collect::<Vec<_>>();
    Ok(json!({"state": "accepted", "handles": handles, "validation": invalid}))
}

/// The status URL of one batch handle.
pub fn status_url(settings: &Value, handle: &str) -> Result<String> {
    checked(
        !handle.is_empty()
            && handle.len() <= 200
            && handle.bytes().all(|b| {
                b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':' || b == b'='
            }),
        "Invalid batch handle",
    )?;
    Ok(format!(
        "{}/{GRAPH_VERSION}/{}/check_batch_request_status?handle={handle}&load_ids_of_invalid_requests=true&fields=handle,status,errors,warnings,errors_total_count,ids_of_invalid_requests",
        base()?,
        catalog(settings)?
    ))
}

/// Whether Meta is still processing a batch of the answer.
pub fn processing(answer: &Value) -> bool {
    answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|b| {
            b.get("status")
                .and_then(Value::as_str)
                .is_some_and(|s| s != "finished" && s != "error")
        })
}

/// Normalizes a batch status answer: invalid request IDs as errors, warnings with their item.
pub fn status_issues(answer: &Value) -> Vec<Value> {
    let mut out = vec![];
    for batch in answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(5)
    {
        for id in batch
            .get("ids_of_invalid_requests")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .take(200)
        {
            out.push(feed::diagnostic(
                id,
                "meta_invalid_request",
                "error",
                "",
                "Meta rejected this item in a catalog batch",
            ));
        }
        for list in ["errors", "warnings"] {
            for w in batch
                .get(list)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(200)
            {
                if let Some(id) = w.get("id").and_then(Value::as_str) {
                    let message = w.get("message").and_then(Value::as_str).unwrap_or("");
                    let severity = if list == "errors" { "error" } else { "warning" };
                    out.push(feed::diagnostic(id, "meta_batch", severity, "", message));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{map, prepare, receipt, status_issues, status_url};
    use serde_json::json;

    fn item(brand: bool) -> serde_json::Value {
        let mut v = json!({
            "id":"sofa-red","groupId":"sofa","productId":"sofa","title":"Sofa, \"red\"","description":"Soft",
            "link":"https://shop.example.test/p","imageLink":"https://shop.example.test/a.jpg",
            "additionalImageLinks":["https://shop.example.test/b.jpg","https://shop.example.test/c.jpg"],
            "availability":"in_stock","condition":"new","price":{"amount":"79.90","currency":"EUR"},
            "identifierExists":false,"country":"DE","language":"de-DE","shipping":[],
            "seller":{"name":"Shop"},"enableSearch":false,"enableCheckout":false
        });
        if brand {
            v["brand"] = json!("Acme");
        }
        v
    }

    #[test]
    fn batches_and_rows() {
        let s = json!({"catalogId":"123"});
        let call = prepare(
            &s,
            "token",
            &json!({"items":[item(true), item(false)],"deletes":["gone"]}),
        )
        .unwrap();
        assert!(call.url.ends_with("/v25.0/123/items_batch"));
        let body = call.body.unwrap();
        assert_eq!(body["item_type"], "PRODUCT_ITEM");
        assert_eq!(body["requests"].as_array().unwrap().len(), 2);
        assert_eq!(body["requests"][0]["data"]["availability"], "in stock");
        assert_eq!(body["requests"][0]["data"]["status"], "archived");
        assert_eq!(
            body["requests"][1],
            json!({"method":"DELETE","data":{"id":"gone"}})
        );
        let mapped = map(&json!({"items":[item(true), item(false)]})).unwrap();
        let line = mapped["rows"][0]["line"].as_str().unwrap();
        assert!(line.starts_with("sofa-red,\"Sofa, \"\"red\"\"\",Soft,in stock,new,79.90 EUR,"));
        assert!(
            line.contains("\"https://shop.example.test/b.jpg,https://shop.example.test/c.jpg\"")
        );
        assert_eq!(mapped["rows"][1]["errors"][0]["code"], "brand_required");
        assert!(
            prepare(
                &json!({"catalogId":"1/2"}),
                "token",
                &json!({"items":[item(true)]})
            )
            .is_err()
        );
    }

    #[test]
    fn receipts_and_status() {
        let r = receipt(200, &json!({"handles":["h1"],"validation_status":[{"retailer_id":"a","errors":[{"message":"Bad price"}]}]})).unwrap();
        assert_eq!(r["handles"], json!(["h1"]));
        assert_eq!(r["validation"][0]["id"], "a");
        assert!(receipt(200, &json!({})).is_err());
        assert!(status_url(&json!({"catalogId":"1"}), "h&x=1").is_err());
        let found = status_issues(
            &json!({"data":[{"status":"finished","ids_of_invalid_requests":["a"],"warnings":[{"id":"b","message":"Small image"}]}]}),
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[1]["severity"], "warning");
    }
}
