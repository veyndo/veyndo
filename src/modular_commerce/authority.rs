//! The rule that rights, reservations, readings and payouts are written only on an agreement: whether it holds for a shop,
//! what stands in its way, and bringing what an earlier release stored into the kernel.
//!
//! New shops start with the rule. A shop from before switches it on once nothing is missing; `VEYNDO_STRICT_KERNEL_ONLY=1`
//! switches it on for every shop of a server.
use super::{internal, known_agreement};
use crate::foundation::{App, merchant};
use crate::ports::inventory::{self as stock_books, StockDifference};
use crate::ports::orders_kernel::capacity;
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_catalog::store::stock;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad, conflict};
use veyndo_inventory::store::{allocations as windows, reservations};
use veyndo_orders::store::write_authority as rule;
use veyndo_payments::store::split_list::splits_without_agreement;
use veyndo_payments::store::subscriptions;
use veyndo_pricing::store::usage_periods::subscriptions_without_agreement;

/// How many records of one kind the answer counts; more are shown as such.
const COUNTED: i64 = 100;
/// How many records of one kind one call brings into the kernel.
const TAKEN: i64 = 500;
/// How many orders or stock pools are compared at once.
const PAGE: i64 = 500;
const EXAMPLES: usize = 5;

const UNCOVERED: &str = "Nothing covers this record yet: place the order or bind an agreement with this reference first";
const INCOMPLETE: &str = "Some records of this shop have no agreement yet; take them over first";
const FORCED: &str = "This server writes on agreements only; a shop cannot switch that off";

/// What a shop can hold without the kernel knowing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Orders,
    Agreements,
    Access,
    Rentals,
    Reservations,
    Resources,
    Usage,
    Payouts,
    Stock,
    StockLevels,
}

/// The kinds whose records name an order or an agreement.
const REFERENCES: [Kind; 6] = [
    Kind::Orders,
    Kind::Agreements,
    Kind::Access,
    Kind::Rentals,
    Kind::Reservations,
    Kind::Payouts,
];

/// Records of one kind the kernel does not know.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Missing {
    kind: Kind,
    count: usize,
    /// Whether there are more than were counted.
    more: bool,
    examples: Vec<String>,
}

fn missing(kind: Kind, found: Vec<String>) -> Option<Missing> {
    let counted = usize::try_from(COUNTED).unwrap_or(usize::MAX);
    (!found.is_empty()).then(|| Missing {
        kind,
        count: found.len().min(counted),
        more: found.len() > counted,
        examples: found.into_iter().take(EXAMPLES).collect(),
    })
}

fn forced_by(raw: Option<&str>) -> bool {
    raw.is_some_and(|raw| ["1", "true", "yes"].contains(&raw.trim().to_ascii_lowercase().as_str()))
}

/// Whether the server applies the rule to every shop.
fn forced() -> bool {
    forced_by(std::env::var("VEYNDO_STRICT_KERNEL_ONLY").ok().as_deref())
}

/// Refuse a write that no agreement covers when the shop writes on agreements only.
pub(super) async fn require(conn: &mut PgConnection, tenant: &str, covered: bool) -> Result<()> {
    if covered || !(forced() || rule::hold(conn, tenant).await?) {
        return Ok(());
    }
    Err(conflict(UNCOVERED))
}

async fn references(
    conn: &mut PgConnection,
    tenant: &str,
    kind: Kind,
    limit: i64,
) -> Result<Vec<String>> {
    match kind {
        Kind::Orders => rule::orders_without_agreement(conn, tenant, limit).await,
        Kind::Agreements => rule::agreements_without_kernel(conn, tenant, limit).await,
        Kind::Access => rule::entitlements_without_agreement(conn, tenant, limit).await,
        Kind::Rentals => rule::rentals_without_agreement(conn, tenant, limit).await,
        Kind::Reservations => windows::windows_without_agreement(conn, tenant, limit).await,
        Kind::Resources => windows::resources_outside_kernel(conn, tenant, limit).await,
        Kind::Usage => subscriptions_without_agreement(conn, tenant, limit).await,
        Kind::Payouts => splits_without_agreement(conn, tenant, limit).await,
        Kind::Stock => orders_with_other_stock(conn, tenant, limit).await,
        Kind::StockLevels => Ok(Vec::new()),
    }
}

/// Orders whose goods the kernel does not hold as they do: those that still run and hold stock without an allocation, and
/// those that gave stock back and still have one.
async fn orders_with_other_stock(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    let limit = usize::try_from(limit).map_err(internal)?;
    let mut found = BTreeSet::new();
    for running in [true, false] {
        let mut after = String::new();
        while found.len() < limit {
            let orders = if running {
                rule::running_orders(&mut *conn, tenant, &after, PAGE).await?
            } else {
                reservations::orders_with_returns(&mut *conn, tenant, &after, PAGE).await?
            };
            let Some(last) = orders.last().cloned() else {
                break;
            };
            let lines = if running {
                stock_books::unallocated(&mut *conn, tenant, &orders).await?
            } else {
                stock_books::given_back(&mut *conn, tenant, &orders).await?
            };
            found.extend(lines.into_iter().map(|line| line.order));
            after = last;
        }
    }
    Ok(found.into_iter().take(limit).collect())
}

/// Every product whose pool and row differ, and how many were compared. Each page is its own transaction.
async fn stock_differences(a: &App, tenant: &str) -> Result<(Vec<StockDifference>, usize)> {
    let (mut found, mut compared, mut after) = (Vec::new(), 0, String::new());
    loop {
        let mut tx = a.core.db.begin().await?;
        let (differing, count, last) = stock_books::compare(&mut tx, tenant, &after, PAGE).await?;
        tx.commit().await?;
        found.extend(differing);
        compared += count;
        match last {
            Some(last) => after = last,
            None => return Ok((found, compared)),
        }
    }
}

/// The rule of the shop and everything that is not in the kernel yet.
pub(super) async fn check(a: &App, tenant: &str) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let strict = rule::strict(&mut tx, tenant).await?;
    let mut open = Vec::new();
    for kind in REFERENCES
        .into_iter()
        .chain([Kind::Resources, Kind::Usage, Kind::Stock])
    {
        let found = references(&mut tx, tenant, kind, COUNTED + 1).await?;
        open.extend(missing(kind, found));
    }
    tx.commit().await?;
    let (differing, compared) = stock_differences(a, tenant).await?;
    let products = differing.iter().map(|one| one.product.clone()).collect();
    open.extend(missing(Kind::StockLevels, products));
    Ok(json!({
        "strict": strict || forced(),
        "forced": forced(),
        "complete": open.is_empty(),
        "missing": open,
        "stock": {
            "compared": compared,
            "differing": differing.into_iter().take(EXAMPLES).collect::<Vec<_>>(),
        },
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Switch {
    strict: bool,
}

/// Switch the rule on or off for the shop. Switching it on waits for the writes that began without it and then needs the list to
/// be empty. Stock is compared before: a product keeps its place in line with the kernel whether the rule holds or not, and an
/// order that waits for the switch may hold the product.
pub(super) async fn switch(a: &App, tenant: &str, req: Switch) -> Result<Value> {
    if !req.strict && forced() {
        return Err(conflict(FORCED));
    }
    if req.strict && !stock_differences(a, tenant).await?.0.is_empty() {
        return Err(conflict(INCOMPLETE));
    }
    let mut tx = a.core.db.begin().await?;
    rule::set(&mut tx, tenant, req.strict).await?;
    if req.strict {
        for kind in REFERENCES
            .into_iter()
            .chain([Kind::Resources, Kind::Usage, Kind::Stock])
        {
            if !references(&mut tx, tenant, kind, 1).await?.is_empty() {
                return Err(conflict(INCOMPLETE));
            }
        }
    }
    tx.commit().await?;
    check(a, tenant).await
}

/// Bring one record into the kernel. False when nothing the shop stored says what was agreed.
async fn take(a: &App, tenant: &str, kind: Kind, name: &str) -> Result<bool> {
    let mut tx = a.core.db.begin().await?;
    let covered = match kind {
        Kind::Resources => {
            capacity::adopt(&mut tx, tenant, name).await?;
            true
        }
        Kind::Stock => {
            let covered = known_agreement(&mut tx, tenant, name).await?.is_some();
            stock_books::adopt(&mut tx, tenant, name, covered).await? > 0
        }
        Kind::Usage => match subscriptions::lock(&mut tx, tenant, name, None).await? {
            Some(signed_up) => known_agreement(&mut tx, tenant, &signed_up.initial_order_id)
                .await?
                .is_some(),
            None => known_agreement(&mut tx, tenant, name).await?.is_some(),
        },
        _ => known_agreement(&mut tx, tenant, name).await?.is_some(),
    };
    tx.commit().await?;
    Ok(covered)
}

/// Give everything an order explains its agreement and its allocations, and settle stock that differs. What names neither an
/// order nor an agreement stays on the list: only the merchant knows what was agreed.
pub(super) async fn take_over(a: &App, tenant: &str) -> Result<Value> {
    let (mut taken, mut refused) = (0_usize, Vec::new());
    // Orders come first: their agreements cover most other records, and stock is allocated to an agreement.
    for kind in REFERENCES
        .into_iter()
        .chain([Kind::Resources, Kind::Usage, Kind::Stock])
    {
        let mut tx = a.core.db.begin().await?;
        let names = references(&mut tx, tenant, kind, TAKEN).await?;
        tx.commit().await?;
        for name in names {
            match take(a, tenant, kind, &name).await {
                Ok(true) => taken += 1,
                Ok(false) => {}
                Err(error) if error.0.is_client_error() => {
                    refused.push(json!({"kind": kind, "record": name, "reason": error.1}));
                }
                Err(error) => return Err(error),
            }
        }
    }
    let (differing, _) = stock_differences(a, tenant).await?;
    let products: Vec<String> = differing.into_iter().map(|one| one.product).collect();
    if !products.is_empty() {
        let mut tx = a.core.db.begin().await?;
        let levels = stock::lock_levels(&mut tx, tenant, &products).await?;
        stock::recount(&mut tx, tenant, &levels).await?;
        tx.commit().await?;
        taken += levels.len();
    }
    let mut answer = check(a, tenant).await?;
    if let Some(fields) = answer.as_object_mut() {
        fields.insert("taken".into(), json!(taken));
        fields.insert("refused".into(), json!(refused));
    }
    Ok(answer)
}

pub(super) async fn check_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(check(&a, &t).await?))
}

pub(super) async fn switch_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Switch>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(switch(&a, &t, req).await?))
}

pub(super) async fn take_over_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(take_over(&a, &t).await?))
}

/// The input of the native operations of the rule.
pub(super) fn schema(name: &str) -> Option<Value> {
    Some(match name {
        "commerce.authority.check" | "commerce.authority.take_over" => json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }),
        "commerce.authority.switch" => json!({
            "type": "object",
            "properties": {
                "strict": {"type": "boolean", "description": "true needs an empty list in commerce.authority.check."}
            },
            "required": ["strict"],
            "additionalProperties": false
        }),
        _ => return None,
    })
}

/// Runs a native operation of the rule on the same functions as its route.
pub(super) async fn invoke(a: &App, t: &str, name: &str, v: &Value) -> Result<Value> {
    match name {
        "commerce.authority.check" => check(a, t).await,
        "commerce.authority.take_over" => take_over(a, t).await,
        "commerce.authority.switch" => {
            let req = serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?;
            switch(a, t, req).await
        }
        _ => Err(bad("Unknown modular commerce capability")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_applies_the_rule_only_when_it_is_told_to() {
        for on in ["1", "true", "TRUE", " yes "] {
            assert!(forced_by(Some(on)), "{on}");
        }
        for off in [None, Some(""), Some("0"), Some("false"), Some("on?")] {
            assert!(!forced_by(off), "{off:?}");
        }
    }

    #[test]
    fn an_answer_counts_up_to_a_limit_and_says_when_there_is_more() {
        assert!(missing(Kind::Orders, Vec::new()).is_none());
        let names = |count: i64| (0..count).map(|n| n.to_string()).collect::<Vec<_>>();
        let all = missing(Kind::Orders, names(COUNTED)).unwrap();
        assert_eq!((all.count, all.more, all.examples.len()), (100, false, 5));
        let some = missing(Kind::Orders, names(COUNTED + 1)).unwrap();
        assert_eq!((some.count, some.more), (100, true));
    }
}
