//! Derive executable buyer journeys from the same priced offers that a merchant reviewed.
use super::business::Release;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Journey {
    pub program: Value,
    pub expected: Option<Expected>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Expected {
    product: String,
    quantity: u64,
    currency: String,
    scale: u8,
    gross_minor: String,
}

impl Expected {
    /// Compare a fresh quote exactly, preserving minor units as strings through all clients.
    pub fn compare(&self, cart: &Value) -> Result<Value, &'static str> {
        let price = cart.get("price").ok_or("Missing cart price")?;
        let amount = price
            .get("totalMinor")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 24 && s.bytes().all(|c| c.is_ascii_digit()))
            .ok_or("Invalid quote amount")?;
        let currency = price
            .get("currency")
            .and_then(Value::as_str)
            .filter(|s| s.len() == 3 && s.bytes().all(|c| c.is_ascii_uppercase()))
            .ok_or("Invalid currency")?;
        let scale = price
            .get("currencyScale")
            .and_then(Value::as_u64)
            .ok_or("Invalid currency scale")?;
        let line_matches = cart
            .get("lineItems")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items.len() == 1
                    && items[0].get("id").and_then(Value::as_str) == Some(&self.product)
                    && items[0].get("quantity").and_then(Value::as_u64) == Some(self.quantity)
            });
        let passed = line_matches
            && amount == self.gross_minor
            && currency == self.currency
            && scale == u64::from(self.scale);
        Ok(
            json!({"expected":self,"actual":{"grossMinor":amount,"currency":currency,"scale":scale,"lineMatches":line_matches},"passed":passed}),
        )
    }
}

pub fn from_release(scope: &str, release: &Release) -> Result<Vec<Journey>, &'static str> {
    if scope.trim().is_empty() || !release.gaps.is_empty() {
        return Err("Resolve business gaps and select a sandbox");
    }
    release
        .offers
        .iter()
        .map(|offer| {
            let product = offer
                .product
                .get("id")
                .and_then(Value::as_str)
                .ok_or("Missing product")?;
            let price = &offer.price_probe;
            let quantity = price
                .get("quantity")
                .and_then(Value::as_u64)
                .filter(|q| *q > 0)
                .ok_or("Missing minimum quantity")?;
            let expected = Expected {
                product: product.into(),
                quantity,
                currency: release.currency.clone(),
                scale: price
                    .get("scale")
                    .and_then(Value::as_u64)
                    .and_then(|v| v.try_into().ok())
                    .ok_or("Invalid scale")?,
                gross_minor: price
                    .get("grossMinor")
                    .and_then(Value::as_u64)
                    .ok_or("Missing gross amount")?
                    .to_string(),
            };
            let program = basket(scope, json!([{"id":product,"quantity":quantity}]));
            Ok(Journey {
                program,
                expected: Some(expected),
            })
        })
        .collect()
}

/// Quote an exact set of lines with a fresh cart and its own revision and session.
pub fn basket(scope: &str, items: Value) -> Value {
    json!({"version":1,"scope":scope,"maxCalls":3,"steps":[
        {"name":"cart.create","arguments":{}},
        {"name":"cart.replace","arguments":{"items":items},"bindings":[
            {"from":0,"source":"/token","target":"/cartToken"},{"from":0,"source":"/revision","target":"/revision"}]},
        {"name":"cart.quote","arguments":{},"bindings":[{"from":1,"source":"/token","target":"/cartToken"}]}
    ]})
}
