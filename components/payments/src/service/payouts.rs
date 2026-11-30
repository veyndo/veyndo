//! Merchant payout reads: balances per currency, the payout list, one payout with its transactions and fee breakdown, and the reconciliation CSV. Observations only; no ledger state is written.
use crate::domain::payouts::{self, Balance, Payout, Transaction};
use crate::ports::Gateway;
use crate::service::account_rpc::{self, Bound};
use crate::store::payout_orders;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, State, bad, uid};
use veyndo_identity::{merchant, permit};

/// The account a payout read addresses and its paging.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Query {
    #[serde(deserialize_with = "lenient")]
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    channel: Option<String>,
    #[serde(deserialize_with = "lenient")]
    cursor: Option<String>,
    #[serde(deserialize_with = "lenient")]
    limit: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    created_from: Option<String>,
    #[serde(deserialize_with = "lenient")]
    created_to: Option<String>,
}

/// The provider's balances answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Balances {
    balances: Vec<Balance>,
}

/// The provider's payout list answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payouts {
    payouts: Vec<Payout>,
    #[serde(default)]
    next_cursor: Option<String>,
}

/// The provider's single payout answer with one page of its transactions.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    payout: Payout,
    transactions: Vec<Transaction>,
    #[serde(default)]
    next_cursor: Option<String>,
}

fn cursor(value: &Option<String>) -> Result<()> {
    if value
        .as_ref()
        .is_some_and(|c| c.is_empty() || c.len() > 500)
    {
        return Err(bad("Invalid cursor"));
    }
    Ok(())
}

fn limit(value: Option<i64>) -> Result<i64> {
    let n = value.unwrap_or(50);
    if !(1..=100).contains(&n) {
        return Err(bad("limit must be 1..100"));
    }
    Ok(n)
}

async fn accounts(a: &State, t: &str, q: &Query) -> Result<Vec<Bound>> {
    account_rpc::resolve(a, t, "payouts", q.provider.as_deref(), q.channel.as_deref()).await
}

/// The balances of every connected payout account (or the chosen one).
pub async fn balances(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let q: Query = view(input);
    let mut out = Vec::new();
    for b in accounts(a, &t, &q).await? {
        let entry = match account_rpc::call(
            gateway,
            &t,
            &b,
            "payments/account",
            "balances",
            &uid(),
            &json!({}),
        )
        .await
        {
            Ok(answer) => {
                let parsed: Balances =
                    serde_json::from_value(answer).map_err(|_| bad("Invalid provider balances"))?;
                if parsed.balances.len() > 32 {
                    return Err(bad("Too many balances"));
                }
                for balance in &parsed.balances {
                    balance.validate()?;
                }
                json!({"account":account_rpc::describe(&b),"status":"available","balances":parsed.balances})
            }
            Err(_) => {
                json!({"account":account_rpc::describe(&b),"status":"unavailable","balances":[]})
            }
        };
        out.push(entry);
    }
    Ok(json!({ "accounts": out }))
}

/// One page of payouts of one account.
pub async fn list(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let q: Query = view(input);
    cursor(&q.cursor)?;
    for time in [&q.created_from, &q.created_to].into_iter().flatten() {
        crate::domain::disputes::timestamp(time)?;
    }
    let b = account_rpc::one(
        a,
        &t,
        "payouts",
        q.provider.as_deref(),
        q.channel.as_deref(),
    )
    .await?;
    let answer = account_rpc::call(
        gateway,
        &t,
        &b,
        "payments/account",
        "payouts",
        &uid(),
        &json!({"limit":limit(q.limit)?,"cursor":q.cursor,"createdFrom":q.created_from,"createdTo":q.created_to}),
    )
    .await?;
    let page: Payouts =
        serde_json::from_value(answer).map_err(|_| bad("Invalid provider payouts"))?;
    if page.payouts.len() > 100 {
        return Err(bad("Too many payouts"));
    }
    for p in &page.payouts {
        p.validate()?;
    }
    cursor(&page.next_cursor)?;
    Ok(
        json!({"account":account_rpc::describe(&b),"payouts":page.payouts,"nextCursor":page.next_cursor}),
    )
}

/// The JSON fields of a payout detail read.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct DetailQuery {
    #[serde(deserialize_with = "lenient")]
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    channel: Option<String>,
    #[serde(deserialize_with = "lenient")]
    cursor: Option<String>,
    #[serde(deserialize_with = "lenient")]
    limit: Option<i64>,
}

async fn page(
    gateway: &dyn Gateway,
    t: &str,
    b: &Bound,
    id: &str,
    after: &Option<String>,
    size: i64,
) -> Result<Detail> {
    let answer = account_rpc::call(
        gateway,
        t,
        b,
        "payments/account",
        "payout",
        &uid(),
        &json!({"payoutId":id,"limit":size,"cursor":after}),
    )
    .await?;
    let detail: Detail =
        serde_json::from_value(answer).map_err(|_| bad("Invalid provider payout"))?;
    detail.payout.validate()?;
    if detail.payout.id != id || detail.transactions.len() > 100 {
        return Err(bad("Provider returned another payout"));
    }
    for r in &detail.transactions {
        r.validate(&detail.payout)?;
    }
    cursor(&detail.next_cursor)?;
    Ok(detail)
}

/// The shop's own attempts among the transactions, with their order numbers; a foreign attempt ID is dropped.
async fn orders(
    a: &State,
    t: &str,
    b: &Bound,
    rows: &[Transaction],
) -> Result<HashMap<String, (String, Option<String>)>> {
    let ids: Vec<String> = rows.iter().filter_map(|r| r.attempt_id.clone()).collect();
    let found = payout_orders::of_attempts(&a.db, t, &b.app, &ids).await?;
    Ok(found
        .into_iter()
        .map(|r| (r.id, (r.order_id, r.order_number)))
        .collect())
}

/// One payout with one page of its transactions, their totals and the shop's orders.
pub async fn detail(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    id: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let q: DetailQuery = view(input);
    if !crate::domain::disputes::opaque(id) {
        return Err(bad("Invalid payout id"));
    }
    cursor(&q.cursor)?;
    let b = account_rpc::one(
        a,
        &t,
        "payouts",
        q.provider.as_deref(),
        q.channel.as_deref(),
    )
    .await?;
    let d = page(gateway, &t, &b, id, &q.cursor, limit(q.limit)?).await?;
    let known = orders(a, &t, &b, &d.transactions).await?;
    let rows: Vec<Value> = d
        .transactions
        .iter()
        .map(|r| {
            let order = r.attempt_id.as_ref().and_then(|id| known.get(id));
            let mut v = json!(r);
            if let Some(fields) = v.as_object_mut() {
                fields.insert("orderId".into(), json!(order.map(|o| &o.0)));
                fields.insert(
                    "orderNumber".into(),
                    json!(order.and_then(|o| o.1.as_ref())),
                );
                if order.is_none() {
                    fields.remove("attemptId");
                }
            }
            v
        })
        .collect();
    Ok(
        json!({"account":account_rpc::describe(&b),"payout":d.payout,"transactions":rows,"totals":payouts::totals(&d.transactions),"nextCursor":d.next_cursor}),
    )
}

/// Pages a payout's transactions into the reconciliation CSV (at most 50 pages of 100).
pub async fn export(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    id: &str,
    input: &Value,
) -> Result<String> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let q: DetailQuery = view(input);
    if !crate::domain::disputes::opaque(id) {
        return Err(bad("Invalid payout id"));
    }
    let b = account_rpc::one(
        a,
        &t,
        "payouts",
        q.provider.as_deref(),
        q.channel.as_deref(),
    )
    .await?;
    let mut rows = Vec::new();
    let mut after = None;
    let mut payout = None;
    for _ in 0..50 {
        let d = page(gateway, &t, &b, id, &after, 100).await?;
        rows.extend(d.transactions);
        payout = Some(d.payout);
        after = d.next_cursor;
        if after.is_none() {
            break;
        }
    }
    if after.is_some() {
        return Err(bad(
            "Payout has more than 5000 transactions; export by date range",
        ));
    }
    let payout = payout.ok_or(bad("Payout not found"))?;
    let known = orders(a, &t, &b, &rows).await?;
    // An attempt ID the provider reports that is not this shop's own is not exported.
    for r in &mut rows {
        if r.attempt_id
            .as_ref()
            .is_some_and(|id| !known.contains_key(id))
        {
            r.attempt_id = None;
        }
    }
    Ok(payouts::csv(&payout, &rows, &|attempt| {
        known.get(attempt).and_then(|o| o.1.clone())
    }))
}
