//! onX write tools: captured orders through the native paid-order intake, shipments and cancellations through the native order workflow, returns as Returns workspace cases.
use super::Partner;
use super::mapping::{self, CaptureContext, NativeOrder, Stamp};
use super::outbound::{self, RETURNS_APP};
use super::tools::{invalid, once, request_key};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, bad, hash};
use veyndo_shop::service::read_cache::conditions;

/// The `create-sales-order` arguments.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SalesOrder {
    order: Value,
}

/// The order fields the capture reads before mapping.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SalesOrderFacts {
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<SkuLine>,
}

/// A line that names a SKU and a quantity.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SkuLine {
    #[serde(deserialize_with = "lenient")]
    sku: String,
    #[serde(deserialize_with = "lenient")]
    quantity: u64,
}

/// The import result of the native intake.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Imported {
    #[serde(deserialize_with = "lenient")]
    order: ImportedOrder,
    #[serde(deserialize_with = "lenient")]
    replayed: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct ImportedOrder {
    #[serde(deserialize_with = "lenient")]
    id: String,
}

/// `create-sales-order`: maps the onX order exactly and books it through the native paid-order intake
/// of the partner's marketplace channel; the intake replays the same externalId.
pub(super) async fn create_sales_order(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    let (Some(channel), Some(locale)) = (&partner.sales_channel_id, &partner.locale) else {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "This partner has no capture channel".into(),
        ));
    };
    let SalesOrder { order } = view(args);
    let facts: SalesOrderFacts = view(&order);
    let skus: Vec<String> = facts.line_items.iter().map(|l| l.sku.clone()).collect();
    let products: HashMap<String, String> =
        veyndo_catalog::store::exchange_stock::by_skus(&a.core.db, &partner.tenant, &skus)
            .await?
            .into_iter()
            .map(|p| (p.sku, p.id))
            .collect();
    let scale = {
        let mut tx = a.core.db.begin().await?;
        let (settings, _) = veyndo_shop::store::settings::scoped_locked(
            &mut tx,
            &partner.tenant,
            channel,
            &conditions,
        )
        .await?;
        let code = facts.currency.unwrap_or_default().to_ascii_uppercase();
        settings
            .currencies
            .selected(&code)
            .map_err(|_| bad("order.currency: not a currency of this sales channel"))?
            .scale
    };
    let capture = mapping::capture(
        &order,
        &CaptureContext {
            sales_channel_id: channel,
            locale,
            scale,
            products: &products,
        },
    )
    .map_err(invalid)?;
    let unsupported = capture.kept.fields();
    let kept = capture.kept.into_value();
    let imported = veyndo_app_platform::service::external_orders::import_onx(
        &a.core,
        h,
        &partner.id,
        &kept,
        capture.paid_order,
    )
    .await?;
    let Imported {
        order: ImportedOrder { id },
        replayed,
    } = view(&imported);
    let (_, onx) = outbound::order(a, partner, &id).await?;
    Ok(json!({"order": onx, "replayed": replayed, "unsupportedFields": unsupported}))
}

/// The `cancel-order` arguments.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Cancel {
    #[serde(deserialize_with = "lenient")]
    order_id: String,
    line_items: Value,
    reason: Value,
    notify_customer: Value,
    notes: Value,
}

/// The onX fields of a call that are reported and not acted on.
fn reported(fields: &[(&str, &Value)]) -> Vec<String> {
    fields
        .iter()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, _)| (*k).to_owned())
        .collect()
}

/// `cancel-order`: the whole order through the native workflow, which refuses paid or shipped orders.
pub(super) async fn cancel_order(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    let c: Cancel = view(args);
    if !c.line_items.is_null() {
        return Err(bad("lineItems: Veyndo cancels whole orders only"));
    }
    let key = hash(&format!("cancel:{}", c.order_id));
    once(a, partner, ("cancel-order", &key), args, async {
        let (order, _) = outbound::order(a, partner, &c.order_id).await?;
        crate::capabilities::invoke(
            a,
            h,
            "merchant.order.transition",
            &json!({"id":order.id,"revision":order.revision.unwrap_or(1),"kind":"order","state":"cancelled","requestKey":request_key(partner, "cancel", args)}),
        )
        .await?;
        let (_, onx) = outbound::order(a, partner, &c.order_id).await?;
        Ok(json!({"order": onx, "unsupportedFields": reported(&[("reason", &c.reason), ("notifyCustomer", &c.notify_customer), ("notes", &c.notes)])}))
    })
    .await
}

/// The `fulfill-order` arguments Veyndo acts on; the remaining fields are reported.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Fulfill {
    #[serde(deserialize_with = "lenient")]
    order_id: String,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<SkuLine>,
    #[serde(deserialize_with = "lenient")]
    tracking_numbers: Vec<String>,
}

/// The fulfil-order fields Veyndo has no native place for.
const FULFILL_REPORTED: [&str; 16] = [
    "customFields",
    "expectedDeliveryDate",
    "expectedShipDate",
    "locationId",
    "markforAddress",
    "shipByDate",
    "status",
    "tags",
    "shippingAddress",
    "shippingCarrier",
    "shippingClass",
    "shippingCode",
    "shippingNote",
    "shippingPrice",
    "giftNote",
    "incoterms",
];

/// The open package that holds exactly the requested quantities, or one that holds more and must be split first.
fn package(order: &NativeOrder, wanted: &BTreeMap<String, u64>) -> Option<(usize, bool)> {
    let open = order
        .deliveries
        .iter()
        .enumerate()
        .filter(|(_, d)| d.state.as_deref().unwrap_or("open") == "open" && d.booking.is_null());
    let mut larger = None;
    for (i, d) in open {
        let held: BTreeMap<String, u64> = order
            .held(d)
            .into_iter()
            .map(|p| (p.id, p.quantity))
            .collect();
        if &held == wanted {
            return Some((i, false));
        }
        if larger.is_none()
            && wanted
                .iter()
                .all(|(id, q)| held.get(id).is_some_and(|h| h >= q))
        {
            larger = Some((i, true));
        }
    }
    larger
}

/// `fulfill-order`: one parcel with one tracking number leaves an open package; a package holding more is split first.
pub(super) async fn fulfill_order(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    let f: Fulfill = view(args);
    if f.tracking_numbers.len() > 1 {
        return Err(bad(
            "trackingNumbers: Veyndo records one tracking number per fulfilment; send one fulfill-order per parcel",
        ));
    }
    let fields: Map<String, Value> = view(args);
    let mut unsupported: Vec<String> = FULFILL_REPORTED
        .iter()
        .filter(|k| fields.contains_key(**k))
        .map(|k| (*k).to_owned())
        .collect();
    let lines: Vec<Map<String, Value>> = view(fields.get("lineItems").unwrap_or(&Value::Null));
    for key in [
        "unitPrice",
        "unitDiscount",
        "totalPrice",
        "name",
        "customFields",
    ] {
        if lines.iter().any(|l| l.contains_key(key)) {
            unsupported.push(format!("lineItems[].{key}"));
        }
    }
    let key = hash(&args.to_string());
    once(a, partner, ("fulfill-order", &key), args, async {
        let (order, _) = outbound::order(a, partner, &f.order_id).await?;
        let products: HashMap<&str, &str> = order.line_items.iter().map(|l| (l.sku(), l.id.as_str())).collect();
        let mut wanted = BTreeMap::new();
        for (i, l) in f.line_items.iter().enumerate() {
            let product = products
                .get(l.sku.as_str())
                .ok_or_else(|| bad(format!("lineItems[{i}].sku: not a line of this order")))?;
            if wanted.insert((*product).to_owned(), l.quantity).is_some() {
                return Err(bad(format!("lineItems[{i}].sku: listed twice")));
            }
        }
        let (mut index, split) = package(&order, &wanted).ok_or(Error(
            StatusCode::CONFLICT,
            "No open package holds these quantities; they may have shipped already".into(),
        ))?;
        let mut revision = order.revision.unwrap_or(1);
        if split {
            let positions: Vec<Value> = wanted.iter().map(|(id, q)| json!({"id":id,"quantity":q})).collect();
            let split = crate::capabilities::invoke(
                a,
                h,
                "merchant.delivery.split",
                &json!({"id":order.id,"revision":revision,"deliveryIndex":index,"positions":positions,"requestKey":request_key(partner, "split", args)}),
            )
            .await?;
            let after: NativeOrder = view(&split);
            index = after.deliveries.len().saturating_sub(1);
            revision = after.revision.unwrap_or(revision + 1);
        }
        let mut transition = json!({"id":order.id,"revision":revision,"kind":"delivery","state":"shipped","deliveryIndex":index,"requestKey":request_key(partner, "ship", args)});
        if let (Some(code), Value::Object(map)) = (f.tracking_numbers.first(), &mut transition) {
            map.insert("trackingCode".into(), json!(code));
        }
        let shipped = crate::capabilities::invoke(a, h, "merchant.order.transition", &transition).await?;
        let after: NativeOrder = view(&shipped);
        let (_, current) = outbound::order(a, partner, &f.order_id).await?;
        let times: OrderStamp = view(&current);
        let stamp = Stamp {
            tenant: &partner.tenant,
            created: &times.created_at,
            updated: &times.updated_at,
        };
        let id = mapping::fulfillment_id(&order.id, index);
        let fulfillment = mapping::fulfillments_out(&after, &stamp)
            .into_iter()
            .find(|v| view::<IdOnly>(v).id == id)
            .ok_or(sqlx::Error::RowNotFound)?;
        Ok(json!({"fulfillment": fulfillment, "unsupportedFields": unsupported}))
    })
    .await
}

/// A record's ID.
#[derive(Deserialize, Default)]
#[serde(default)]
struct IdOnly {
    #[serde(deserialize_with = "lenient")]
    id: String,
}

/// The stamp texts of an onX order.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderStamp {
    #[serde(deserialize_with = "lenient")]
    created_at: String,
    #[serde(deserialize_with = "lenient")]
    updated_at: String,
}

/// The `create-return` arguments.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CreateReturn {
    #[serde(rename = "return")]
    onx: Value,
}

/// The return fields Veyndo acts on.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReturnInput {
    #[serde(deserialize_with = "lenient")]
    external_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_id: String,
    #[serde(deserialize_with = "lenient")]
    return_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    outcome: Option<String>,
    #[serde(deserialize_with = "lenient")]
    return_line_items: Vec<ReturnLine>,
}

/// One returned line.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReturnLine {
    #[serde(deserialize_with = "lenient")]
    sku: String,
    #[serde(deserialize_with = "lenient")]
    quantity_returned: u64,
    #[serde(deserialize_with = "lenient")]
    return_reason: String,
}

/// A text in the shop's main content language only; other languages inherit it.
fn localized(locale: &str, text: String) -> Value {
    let mut map = Map::new();
    map.insert(locale.to_owned(), Value::String(text));
    Value::Object(map)
}

/// `create-return`: a return case for shipped quantities in the Returns workspace app; the onX return is kept with the case.
pub(super) async fn create_return(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    let CreateReturn { onx } = view(args);
    let r: ReturnInput = view(&onx);
    let key = r
        .external_id
        .clone()
        .unwrap_or_else(|| hash(&args.to_string()));
    once(a, partner, ("create-return", &key), args, async {
        let (order, _) = outbound::order(a, partner, &r.order_id).await?;
        if r.return_line_items.is_empty() {
            return Err(bad("return.returnLineItems: at least one line required"));
        }
        let mut shipped: HashMap<String, u64> = HashMap::new();
        for d in order.deliveries.iter().filter(|d| matches!(d.state.as_deref(), Some("shipped" | "delivered"))) {
            for p in order.held(d) {
                *shipped.entry(order.sku_of(&p.id)).or_default() += p.quantity;
            }
        }
        let mut asked: HashMap<&str, u64> = HashMap::new();
        for l in &r.return_line_items {
            *asked.entry(l.sku.as_str()).or_default() += l.quantity_returned;
        }
        for (sku, quantity) in &asked {
            if shipped.get(*sku).is_none_or(|s| s < quantity) {
                return Err(bad(format!("return.returnLineItems: {sku} was not shipped {quantity} times")));
            }
        }
        let main_locale = {
            let mut tx = a.core.db.begin().await?;
            let (settings, _) =
                veyndo_shop::store::settings::scoped_locked(&mut tx, &partner.tenant, "default", &conditions).await?;
            settings.main_locale
        };
        let label = r.return_number.clone().or(r.external_id.clone()).unwrap_or_else(|| order.id.clone());
        let summary: Vec<String> = r
            .return_line_items
            .iter()
            .map(|l| format!("{} × {} ({})", l.quantity_returned, l.sku, l.return_reason))
            .collect();
        let id = format!("onx-{}", &hash(&format!("{}:{}:{key}", partner.tenant, partner.id))[..24]);
        crate::apps::invoke_app(
            a,
            h,
            RETURNS_APP,
            "save_entries",
            &json!({"id":id,"fields":{"order_id":order.id,"title":localized(&main_locale, format!("onX {label}")),"body":localized(&main_locale, summary.join("\n")),"status":"new"}}),
        )
        .await
        .map_err(|e| match e.0 {
            StatusCode::NOT_FOUND => Error(StatusCode::NOT_FOUND, "Install the Returns workspace app to exchange returns".into()),
            _ => e,
        })?;
        let mut stored = onx.clone();
        if let Value::Object(map) = &mut stored {
            map.insert("id".into(), json!(id));
            map.insert("tenantId".into(), json!(partner.tenant));
            map.insert("status".into(), json!("new"));
            map.insert("outcome".into(), json!(r.outcome.clone().unwrap_or_else(|| "unspecified".into())));
            let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
            map.insert("createdAt".into(), json!(now));
            map.insert("updatedAt".into(), json!(now));
        }
        Ok(json!({"return": stored}))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, NativeOrder, package};
    use serde_json::json;
    use veyndo_core::document::view;

    #[test]
    fn a_parcel_takes_the_exact_open_package_or_splits_a_larger_one() {
        let order: NativeOrder = view(&json!({"id":"o","deliveries":[
            {"state":"shipped","positions":[{"id":"a","quantity":1}]},
            {"state":"open","positions":[{"id":"a","quantity":2},{"id":"b","quantity":1}]},
            {"state":"open","positions":[{"id":"b","quantity":1}]}
        ]}));
        let want = |pairs: &[(&str, u64)]| {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), *v))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(package(&order, &want(&[("b", 1)])), Some((2, false)));
        assert_eq!(package(&order, &want(&[("a", 1)])), Some((1, true)));
        assert_eq!(
            package(&order, &want(&[("a", 2), ("b", 1)])),
            Some((1, false))
        );
        assert_eq!(package(&order, &want(&[("a", 3)])), None);
        let booked: NativeOrder = view(
            &json!({"id":"o","deliveries":[{"state":"open","booking":{"id":"x"},"positions":[{"id":"a","quantity":1}]}]}),
        );
        assert_eq!(package(&booked, &want(&[("a", 1)])), None);
    }

    #[test]
    fn an_imported_package_without_positions_holds_every_line() {
        let order: NativeOrder = view(
            &json!({"id":"o","lineItems":[{"id":"a","quantity":2,"productNumber":"A"}],"deliveries":[{"state":"open"}]}),
        );
        let want = |q: u64| BTreeMap::from([("a".to_owned(), q)]);
        assert_eq!(package(&order, &want(2)), Some((0, false)));
        assert_eq!(package(&order, &want(1)), Some((0, true)));
        assert_eq!(order.held(&order.deliveries[0])[0].quantity, 2);
    }
}
