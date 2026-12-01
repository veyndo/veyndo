//! onX read tools and the event extension: native orders, packages, return cases and stock as onX records, and the partner's queued events.
use super::Partner;
use super::mapping::{self, NativeOrder, Stamp};
use super::tools::invalid;
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_app_platform::store::onx_partners;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_identity::permit;
use veyndo_orders::store::exchange_reads::{self, ExchangeFilter, ExchangeSort};

/// The app whose records are the shop's return cases.
pub(super) const RETURNS_APP: &str = "returns_workspace";
/// The largest page any onX read returns.
const MAX_PAGE: i64 = 100;

/// The paging and time filters the onX query tools share.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Window {
    #[serde(deserialize_with = "lenient")]
    created_at_min: Option<String>,
    #[serde(deserialize_with = "lenient")]
    created_at_max: Option<String>,
    #[serde(deserialize_with = "lenient")]
    updated_at_min: Option<String>,
    #[serde(deserialize_with = "lenient")]
    updated_at_max: Option<String>,
    #[serde(deserialize_with = "lenient")]
    sort: Option<String>,
    #[serde(deserialize_with = "lenient")]
    page_size: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    skip: Option<i64>,
}
impl Window {
    /// The validated filter of this window; a page above 100 or an offset above 10,000 is refused, not cut.
    fn filter(&self) -> Result<ExchangeFilter> {
        let time = |value: &Option<String>, field: &str| {
            value
                .as_deref()
                .map(|v| mapping::timestamp(v, field).map_err(invalid))
                .transpose()
        };
        let limit = self.page_size.unwrap_or(10);
        let offset = self.skip.unwrap_or(0);
        if !(1..=MAX_PAGE).contains(&limit) {
            return Err(bad("pageSize: Veyndo returns at most 100 records per page"));
        }
        if !(0..=10_000).contains(&offset) {
            return Err(bad("skip: at most 10000"));
        }
        Ok(ExchangeFilter {
            created_min: time(&self.created_at_min, "createdAtMin")?,
            created_max: time(&self.created_at_max, "createdAtMax")?,
            updated_min: time(&self.updated_at_min, "updatedAtMin")?,
            updated_max: time(&self.updated_at_max, "updatedAtMax")?,
            sort: match self.sort.as_deref() {
                Some("createdAtAsc") => ExchangeSort::CreatedAsc,
                Some("updatedAtAsc") => ExchangeSort::UpdatedAsc,
                Some("updatedAtDesc") => ExchangeSort::UpdatedDesc,
                _ => ExchangeSort::CreatedDesc,
            },
            limit,
            offset,
            ..ExchangeFilter::default()
        })
    }
}

/// The `get-orders` arguments besides the shared window.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderQuery {
    #[serde(deserialize_with = "lenient")]
    ids: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    external_ids: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    statuses: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    names: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    include_line_items: Option<bool>,
}

/// Native rights every order read needs: onX orders carry addresses and the buyer's email.
fn may_read_orders(h: &RequestContext) -> Result<()> {
    permit(h, "orders.read")?;
    permit(h, "customers.pii")
}

/// One page of native orders with their onX stamps.
async fn orders(
    a: &App,
    partner: &Partner,
    filter: &ExchangeFilter,
) -> Result<Vec<(NativeOrder, String, String)>> {
    Ok(exchange_reads::page(&a.core, &partner.tenant, filter)
        .await?
        .into_iter()
        .map(|row| (view::<NativeOrder>(&row.data), row.created, row.updated))
        .collect())
}

/// One order of the shop as an onX Order.
pub(super) async fn order(a: &App, partner: &Partner, id: &str) -> Result<(NativeOrder, Value)> {
    let filter = ExchangeFilter {
        ids: vec![id.to_owned()],
        limit: 1,
        ..ExchangeFilter::default()
    };
    let (order, created, updated) = orders(a, partner, &filter)
        .await?
        .into_iter()
        .next()
        .ok_or(Error(StatusCode::NOT_FOUND, "Order not found".into()))?;
    let stamp = Stamp {
        tenant: &partner.tenant,
        created: &created,
        updated: &updated,
    };
    let out = mapping::order_out(&order, &stamp, true);
    Ok((order, out))
}

/// `get-orders`.
pub(super) async fn get_orders(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    may_read_orders(h)?;
    let q: OrderQuery = view(args);
    let mut filter = view::<Window>(args).filter()?;
    filter.ids = q.ids;
    filter.external_ids = q.external_ids;
    filter.states = q.statuses;
    filter.numbers = q.names;
    let rows = orders(a, partner, &filter).await?;
    let lines = q.include_line_items.unwrap_or(true);
    Ok(
        json!({"orders": rows.iter().map(|(o, created, updated)| mapping::order_out(o, &Stamp{tenant:&partner.tenant,created,updated}, lines)).collect::<Vec<_>>()}),
    )
}

/// The `get-fulfillments` arguments besides the shared window.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct FulfillmentQuery {
    #[serde(deserialize_with = "lenient")]
    ids: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    order_ids: Vec<String>,
}

/// `get-fulfillments`: shipped and delivered packages; paging counts packages over at most 200 orders.
pub(super) async fn get_fulfillments(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    may_read_orders(h)?;
    let q: FulfillmentQuery = view(args);
    let window = view::<Window>(args).filter()?;
    if window.offset + window.limit > 200 {
        return Err(bad(
            "skip + pageSize: Veyndo pages fulfilments over at most 200 records",
        ));
    }
    let mut ids = q.order_ids.clone();
    for id in &q.ids {
        let (order, _) = id
            .rsplit_once("-d")
            .ok_or(bad("ids: not a Veyndo fulfilment ID"))?;
        ids.push(order.to_owned());
    }
    let (skip, take) = (window.offset as usize, window.limit as usize);
    let filter = ExchangeFilter {
        ids,
        offset: 0,
        limit: window.offset + window.limit,
        ..window
    };
    let all: Vec<Value> = orders(a, partner, &filter)
        .await?
        .iter()
        .flat_map(|(o, created, updated)| {
            mapping::fulfillments_out(
                o,
                &Stamp {
                    tenant: &partner.tenant,
                    created,
                    updated,
                },
            )
        })
        .filter(|f| {
            q.ids.is_empty()
                || f.as_object()
                    .and_then(|m| m.get("id"))
                    .and_then(Value::as_str)
                    .is_some_and(|id| q.ids.iter().any(|w| w == id))
        })
        .skip(skip)
        .take(take)
        .collect();
    Ok(json!({"fulfillments": all}))
}

/// The `get-inventory` arguments.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct InventoryQuery {
    #[serde(deserialize_with = "lenient")]
    skus: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    location_ids: Option<Vec<String>>,
}

/// The one inventory location of a Veyndo shop.
const LOCATION: &str = "default";

/// `get-inventory`: available stock per SKU; Veyndo has no separate on-hand or reserved figures.
pub(super) async fn get_inventory(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    permit(h, "catalog.read")?;
    let q: InventoryQuery = view(args);
    if q.skus.is_empty() || q.skus.len() > 100 {
        return Err(bad("skus: 1 to 100 SKUs"));
    }
    if q.location_ids
        .as_ref()
        .is_some_and(|l| !l.iter().any(|l| l == LOCATION))
    {
        return Ok(json!({"inventory": []}));
    }
    let rows = veyndo_catalog::store::exchange_stock::by_skus(&a.core.db, &partner.tenant, &q.skus)
        .await?;
    Ok(
        json!({"inventory": rows.iter().filter(|r| r.active).map(|r| json!({
        "tenantId": partner.tenant,
        "locationId": LOCATION,
        "sku": r.sku,
        "available": r.stock.max(0),
    })).collect::<Vec<_>>()}),
    )
}

/// The `get-returns` arguments besides the shared window.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReturnQuery {
    #[serde(deserialize_with = "lenient")]
    ids: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    order_ids: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    return_numbers: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    statuses: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    outcomes: Vec<String>,
}

/// A return case record of the Returns workspace app.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Case {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    order_id: String,
    #[serde(deserialize_with = "lenient")]
    status: Option<String>,
    #[serde(deserialize_with = "lenient", alias = "createdAt")]
    created_at: Option<String>,
    #[serde(deserialize_with = "lenient", alias = "updatedAt")]
    updated_at: Option<String>,
}

/// One page of app records.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Cases {
    #[serde(deserialize_with = "lenient")]
    elements: Vec<Value>,
}

/// The onX return an earlier `create-return` stored for a case.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Snapshot {
    #[serde(rename = "return")]
    onx: Value,
}

/// The fields of a stored onX return the case view completes.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SnapshotFacts {
    #[serde(deserialize_with = "lenient")]
    outcome: Option<String>,
    #[serde(deserialize_with = "lenient")]
    return_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    created_at: Option<String>,
}

/// A stored time as the onX UTC time (`…Z`); PostgreSQL and RFC 3339 texts are accepted.
fn utc(text: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(text)
        .or_else(|_| chrono::DateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f%#z"))
        .ok()
        .map(|t| {
            t.with_timezone(&chrono::Utc)
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string()
        })
}

/// A return case as an onX Return: status and order from the case, lines and outcome from its onX creation.
fn return_out(partner: &Partner, case: &Case, snapshot: Option<&Value>) -> Value {
    let mut out = snapshot
        .cloned()
        .unwrap_or_else(|| json!({"outcome":"unspecified","returnLineItems":[]}));
    let facts: SnapshotFacts = view(&out);
    // The onX creation time wins over the case's; times the case stores are normalised to onX UTC.
    let created = facts
        .created_at
        .as_deref()
        .and_then(utc)
        .or_else(|| case.created_at.as_deref().and_then(utc))
        .unwrap_or_default();
    let updated = case
        .updated_at
        .as_deref()
        .and_then(utc)
        .filter(|u| *u >= created)
        .unwrap_or_else(|| created.clone());
    if let Value::Object(map) = &mut out {
        map.insert("id".into(), json!(case.id));
        map.insert("orderId".into(), json!(case.order_id));
        map.insert("tenantId".into(), json!(partner.tenant));
        map.insert("createdAt".into(), json!(created));
        map.insert("updatedAt".into(), json!(updated));
        map.insert(
            "outcome".into(),
            json!(facts.outcome.unwrap_or_else(|| "unspecified".into())),
        );
        if let Some(status) = &case.status {
            map.insert("status".into(), json!(status));
        }
        if let Some(number) = facts.return_number {
            map.insert("returnNumber".into(), json!(number));
        }
    }
    out
}

/// The shop's return cases, newest first, with the onX return each was created from.
pub(super) async fn cases(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    order_ids: &[String],
) -> Result<Vec<Value>> {
    let mut elements = vec![];
    let filters: Vec<Value> = if order_ids.is_empty() {
        vec![json!({"limit":100})]
    } else {
        order_ids
            .iter()
            .map(|o| json!({"limit":100,"filter":{"order_id":o}}))
            .collect()
    };
    for input in filters {
        let page = crate::apps::invoke_app(a, h, RETURNS_APP, "list_entries", &input)
            .await
            .map_err(|e| match e.0 {
                StatusCode::NOT_FOUND => Error(
                    StatusCode::NOT_FOUND,
                    "Install the Returns workspace app to exchange returns".into(),
                ),
                _ => e,
            })?;
        elements.extend(view::<Cases>(&page).elements);
    }
    let cases: Vec<Case> = elements.iter().map(view).collect();
    let ids: Vec<String> = cases.iter().map(|c| c.id.clone()).collect();
    let snapshots: HashMap<String, Value> =
        onx_partners::return_snapshots(&a.core, &partner.tenant, &ids)
            .await?
            .into_iter()
            .map(|(id, response)| (id, view::<Snapshot>(&response).onx))
            .collect();
    Ok(cases
        .iter()
        .map(|c| return_out(partner, c, snapshots.get(&c.id)))
        .collect())
}

/// The onX fields a return filter compares.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReturnFacts {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    return_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    outcome: Option<String>,
    #[serde(deserialize_with = "lenient")]
    created_at: String,
    #[serde(deserialize_with = "lenient")]
    updated_at: String,
}

/// `get-returns`.
pub(super) async fn get_returns(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    args: &Value,
) -> Result<Value> {
    may_read_orders(h)?;
    let q: ReturnQuery = view(args);
    let window = view::<Window>(args).filter()?;
    let any = |list: &Vec<String>, value: &Option<String>| {
        list.is_empty() || value.as_ref().is_some_and(|v| list.contains(v))
    };
    let within = |value: &str, min: &Option<String>, max: &Option<String>| {
        min.as_deref().is_none_or(|m| value >= m) && max.as_deref().is_none_or(|m| value <= m)
    };
    let mut all: Vec<Value> = cases(a, h, partner, &q.order_ids)
        .await?
        .into_iter()
        .filter(|r| {
            let f: ReturnFacts = view(r);
            (q.ids.is_empty() || q.ids.contains(&f.id))
                && any(&q.return_numbers, &f.return_number)
                && any(&q.statuses, &f.status)
                && any(&q.outcomes, &f.outcome)
                && within(&f.created_at, &window.created_min, &window.created_max)
                && within(&f.updated_at, &window.updated_min, &window.updated_max)
        })
        .collect();
    all.sort_by_key(|r| view::<ReturnFacts>(r).created_at);
    if window.sort != ExchangeSort::CreatedAsc {
        all.reverse();
    }
    Ok(
        json!({"returns": all.into_iter().skip(window.offset as usize).take(window.limit as usize).collect::<Vec<_>>()}),
    )
}

/// The `x-veyndo-get-events` arguments.
#[derive(Deserialize, Default)]
#[serde(default)]
struct EventQuery {
    #[serde(deserialize_with = "lenient")]
    limit: Option<i64>,
}

/// `x-veyndo-get-events`: the partner's oldest unacknowledged events; each hand-out counts an attempt.
pub(super) async fn get_events(a: &App, partner: &Partner, args: &Value) -> Result<Value> {
    let q: EventQuery = view(args);
    let mut tx = a.core.db.begin().await?;
    let rows =
        onx_partners::take(&mut tx, &partner.tenant, &partner.id, q.limit.unwrap_or(50)).await?;
    tx.commit().await?;
    Ok(
        json!({"onxVersion": super::ONX_VERSION, "events": rows.iter().map(veyndo_app_platform::http::onx_partners::delivery_json).collect::<Vec<_>>()}),
    )
}

/// The `x-veyndo-ack-events` arguments.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AckQuery {
    #[serde(deserialize_with = "lenient")]
    event_ids: Vec<String>,
}

/// `x-veyndo-ack-events`: acknowledging again changes nothing.
pub(super) async fn ack_events(a: &App, partner: &Partner, args: &Value) -> Result<Value> {
    let q: AckQuery = view(args);
    let ids = q
        .event_ids
        .iter()
        .map(|id| {
            id.parse::<i64>()
                .map_err(|_| bad("eventIds: not an event ID"))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut tx = a.core.db.begin().await?;
    let acknowledged =
        onx_partners::acknowledge(&mut tx, &partner.tenant, &partner.id, &ids).await?;
    tx.commit().await?;
    Ok(json!({"acknowledged": acknowledged}))
}
