//! Account reads behind `POST /v1/payments/account`: balances, payouts and the balance transactions of one payout, observation only.
use crate::client::Stripe;
use crate::config::Environment;
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::money;
use crate::store;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_connector_runtime::Store;

/// A signed Stripe amount in ISO minor units of its currency.
pub fn signed(value: &Value, currency: &str) -> Outcome<(i64, u32)> {
    let scale = money::iso_scale(currency);
    let n = value
        .as_i64()
        .ok_or(Failure::Rejected("Stripe amount missing"))?;
    let abs =
        money::from_stripe(n.unsigned_abs() as i64, currency, scale).map_err(Failure::Rejected)?;
    Ok((if n < 0 { -abs } else { abs }, scale))
}

/// Groups Stripe's available and pending balances by currency.
pub fn balances(balance: &Value) -> Outcome<Vec<Value>> {
    let mut by: BTreeMap<String, (i64, i64, u32)> = BTreeMap::new();
    for (field, slot) in [("available", 0), ("pending", 1)] {
        for b in balance[field].as_array().into_iter().flatten() {
            let currency = b["currency"].as_str().unwrap_or("").to_ascii_uppercase();
            let (amount, scale) = signed(&b["amount"], &currency)?;
            let e = by.entry(currency).or_insert((0, 0, scale));
            if slot == 0 {
                e.0 += amount
            } else {
                e.1 += amount
            }
        }
    }
    Ok(by.into_iter().take(32).map(|(c, (a, p, s))| json!({"currency":c,"currencyScale":s,"availableMinor":a,"pendingMinor":p,"reservedMinor":0})).collect())
}

fn date(v: &Value) -> Option<String> {
    v.as_i64()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339())
}

/// One Stripe payout as the core's `Payout`.
pub fn payout(p: &Value) -> Outcome<Value> {
    let currency = p["currency"].as_str().unwrap_or("").to_ascii_uppercase();
    let (amount, scale) = signed(&p["amount"], &currency)?;
    let status = match p["status"].as_str().unwrap_or("") {
        "canceled" => "cancelled",
        s @ ("pending" | "in_transit" | "paid" | "failed") => s,
        _ => "pending",
    };
    let mut v = json!({"id":p["id"],"amountMinor":amount,"currency":currency,"currencyScale":scale,"status":status,"createdAt":date(&p["created"]),"arrivalDate":p["arrival_date"].as_i64().and_then(|s| chrono::DateTime::from_timestamp(s,0)).map(|d| d.format("%Y-%m-%d").to_string()),"method":if p["method"]=="instant" {"instant"} else {"standard"},"automatic":p["automatic"]==true});
    if let Some(code) = p["failure_code"].as_str() {
        v["failureCode"] = json!(code.chars().take(64).collect::<String>());
    }
    Ok(v)
}

/// One balance transaction as the core's `Txn`; the attempt is resolved from the service's own intent records.
pub fn transaction(t: &Value, attempt: Option<&str>) -> Outcome<Value> {
    let currency = t["currency"].as_str().unwrap_or("").to_ascii_uppercase();
    let (amount, _) = signed(&t["amount"], &currency)?;
    let (fee, _) = signed(&t["fee"], &currency)?;
    let (net, _) = signed(&t["net"], &currency)?;
    if amount - fee != net {
        return Err(Failure::Rejected(
            "Stripe balance transaction does not add up",
        ));
    }
    let kind = match t["type"].as_str().unwrap_or("") {
        "charge" | "payment" => "charge",
        "refund" | "payment_refund" => "refund",
        "adjustment" if t["source"]["object"] == "dispute" => "dispute",
        "payment_failure_refund" | "dispute_reversal" => "dispute_reversal",
        "stripe_fee" | "application_fee" | "tax_fee" => "fee",
        "payout" => "payout",
        "adjustment" => "adjustment",
        _ => "other",
    };
    let mut fees = vec![];
    for d in t["fee_details"].as_array().into_iter().flatten() {
        let category = match d["type"].as_str().unwrap_or("") {
            "application_fee" => "platform",
            "tax" => "tax",
            _ => "provider",
        };
        fees.push(json!({"category":category,"amountMinor":signed(&d["amount"], &currency)?.0,"currency":currency}));
    }
    let mut v = json!({"id":t["id"],"type":kind,"amountMinor":amount,"feeMinor":fee,"netMinor":net,"currency":currency,"createdAt":date(&t["created"]),"fees":fees});
    if let Some(source) = t["source"]["id"].as_str().or(t["source"].as_str()) {
        v["sourceRef"] = json!(source);
    }
    if let Some(a) = attempt {
        v["attemptId"] = json!(a);
    }
    Ok(v)
}

fn page(input: &Value) -> Form {
    let mut q = Form::new();
    q.set(
        "limit",
        input["limit"]
            .as_u64()
            .filter(|n| (1..=100).contains(n))
            .unwrap_or(20),
    )
    .maybe(
        "starting_after",
        input["cursor"].as_str().filter(|c| c.len() <= 200),
    );
    q
}

fn cursor(list: &Value) -> Value {
    if list["has_more"] == true {
        list["data"]
            .as_array()
            .and_then(|a| a.last())
            .map_or(Value::Null, |l| l["id"].clone())
    } else {
        Value::Null
    }
}

/// Handles `POST /v1/payments/account` for one authenticated environment.
pub async fn handle(store: &Store, env: &Environment, body: &Value) -> Outcome<Value> {
    let t = body["tenant"].as_str().unwrap_or_default();
    let reference = body["accountRef"]
        .as_str()
        .ok_or(Failure::Rejected("accountRef required"))?;
    let mut tx = store.tx(t).await?;
    let account = store::account_by_ref(&mut tx, t, &env.name, reference)
        .await?
        .ok_or(Failure::Rejected("Unknown Stripe account for this shop"))?;
    drop(tx);
    let id = account
        .account_id
        .ok_or(Failure::Rejected("Account is not connected"))?;
    let stripe = Stripe::connected(env, &id);
    let input = &body["input"];
    let mut v = json!({"apiVersion":"1","provider":body["provider"],"adapterVersion":body["adapterVersion"],"tenant":t,"environment":env.name,"accountRef":reference});
    match body["operation"].as_str().unwrap_or("") {
        "balances" => {
            v["balances"] = json!(balances(&stripe.get("/v1/balance", &Form::new()).await?)?)
        }
        "payouts" => {
            let mut q = page(input);
            for (from, to) in [
                ("createdFrom", "created[gte]"),
                ("createdTo", "created[lte]"),
            ] {
                if let Some(s) = input[from]
                    .as_str()
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                {
                    q.set(to, s.timestamp());
                }
            }
            let list = stripe.get("/v1/payouts", &q).await?;
            let rows: Outcome<Vec<Value>> = list["data"]
                .as_array()
                .into_iter()
                .flatten()
                .map(payout)
                .collect();
            v["payouts"] = json!(rows?);
            v["nextCursor"] = cursor(&list);
        }
        "payout" => {
            let pid = input["payoutId"]
                .as_str()
                .filter(|s| s.starts_with("po_"))
                .ok_or(Failure::Rejected("payoutId required"))?;
            v["payout"] = payout(
                &stripe
                    .get(&format!("/v1/payouts/{pid}"), &Form::new())
                    .await?,
            )?;
            let mut q = page(input);
            q.set("payout", pid).list("expand", &["data.source"]);
            let list = stripe.get("/v1/balance_transactions", &q).await?;
            let mut rows = vec![];
            for row in list["data"].as_array().into_iter().flatten() {
                let intent = row["source"]["payment_intent"]
                    .as_str()
                    .or(row["source"]["charge"]["payment_intent"].as_str());
                let attempt = match intent {
                    Some(pi) => store::intent_by_remote(store, &env.name, pi)
                        .await?
                        .filter(|i| i.tenant == t)
                        .map(|i| i.attempt),
                    None => None,
                };
                rows.push(transaction(row, attempt.as_deref())?);
            }
            v["transactions"] = json!(rows);
            v["nextCursor"] = cursor(&list);
        }
        _ => return Err(Failure::Rejected("Unsupported account operation")),
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balances_group_currencies_and_keep_negative_available_amounts() {
        let b = json!({"available":[{"amount":120000,"currency":"eur"},{"amount":-500,"currency":"usd"}],"pending":[{"amount":3400,"currency":"eur"},{"amount":50000,"currency":"isk"}]});
        let v = balances(&b).unwrap();
        assert_eq!(
            v[0],
            json!({"currency":"EUR","currencyScale":2,"availableMinor":120000,"pendingMinor":3400,"reservedMinor":0})
        );
        assert_eq!(v[1]["pendingMinor"], 500);
        assert_eq!(v[1]["currencyScale"], 0);
        assert_eq!(v[2]["availableMinor"], -500);
    }

    #[test]
    fn payouts_and_transactions_follow_the_contract() {
        let p = payout(&json!({"id":"po_1","amount":118104,"currency":"eur","status":"canceled","created":1764410400,"arrival_date":1764547200,"method":"standard","automatic":true})).unwrap();
        assert_eq!(
            (p["status"].as_str(), p["arrivalDate"].as_str()),
            (Some("cancelled"), Some("2025-12-01"))
        );
        let t = transaction(&json!({"id":"txn_1","type":"charge","amount":1999,"fee":104,"net":1895,"currency":"eur","created":1764410400,"source":{"id":"ch_1","object":"charge"},"fee_details":[{"type":"stripe_fee","amount":54},{"type":"application_fee","amount":50}]}), Some("att1")).unwrap();
        assert_eq!(
            (
                t["type"].as_str(),
                t["attemptId"].as_str(),
                t["sourceRef"].as_str()
            ),
            (Some("charge"), Some("att1"), Some("ch_1"))
        );
        assert_eq!(t["fees"][1]["category"], "platform");
        assert!(
            transaction(
                &json!({"id":"txn_2","type":"charge","amount":10,"fee":1,"net":5,"currency":"eur"}),
                None
            )
            .is_err()
        );
    }
}
