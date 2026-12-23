//! Native PayPal Orders v2 sandbox wire adapter; credentials never enter prompts or browser responses.
use crate::adapter::{account, base, environment};
use crate::refunds;
use axum::http::StatusCode;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::State;
use veyndo_core::bad;
use veyndo_core::conflict;
use veyndo_core::hash;
use veyndo_core::http_limits;
use veyndo_payments::domain::amounts::{format_amount, parse_amount};
use veyndo_payments::domain::attempt::Attempt;
use veyndo_payments::domain::return_urls::urls;

async fn access(a: &State, t: &str) -> Result<String> {
    let c = account(t)?;
    let r = a
        .http
        .post(format!("{}/v1/oauth2/token", base()?))
        .timeout(std::time::Duration::from_secs(10))
        .basic_auth(c.client, Some(c.secret))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "PayPal authentication unavailable".into(),
            )
        })?;
    let v: Value = r
        .json()
        .await
        .map_err(|_| bad("Invalid PayPal authentication response"))?;
    v["access_token"].as_str().map(str::to_string).ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "PayPal credentials rejected".into(),
    ))
}
/// One attributed, idempotent PayPal API call with a fresh access token.
pub async fn wire(
    a: &State,
    t: &str,
    method: reqwest::Method,
    path: &str,
    key: &str,
    body: Option<&Value>,
) -> Result<Value> {
    let bn = account(t)?.bn_code;
    if bn.is_empty()
        || bn.len() > 100
        || !bn.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err(bad("Invalid PayPal BN code"));
    }
    let auth = access(a, t).await?;
    let mut req = a
        .http
        .request(method, format!("{}{path}", base()?))
        .timeout(std::time::Duration::from_secs(10))
        .bearer_auth(auth)
        .header("PayPal-Request-Id", &hash(key)[..38])
        .header("Prefer", "return=representation")
        .header("PayPal-Partner-Attribution-Id", bn);
    if let Some(body) = body {
        req = req.json(body);
    }
    let r = req.send().await.map_err(|e| {
        // Without a connection the request never left the shop.
        let status = if e.is_connect() {
            StatusCode::SERVICE_UNAVAILABLE
        } else {
            StatusCode::BAD_GATEWAY
        };
        Error(
            status,
            "PayPal request uncertain; the worker asks PayPal about it".into(),
        )
    })?;
    let status = r.status();
    if !status.is_success() {
        return Err(Error(
            refusal(status),
            format!("PayPal rejected operation ({})", status.as_u16()),
        ));
    }
    // The operation can have taken place even when its answer is unreadable.
    http_limits::json_body(r)
        .await
        .map_err(|e| Error(StatusCode::BAD_GATEWAY, e.1))
}

/// What a PayPal status says about the operation: refused, not accepted for processing, or unknown. A conflict means
/// that the same request is still being processed.
fn refusal(status: StatusCode) -> StatusCode {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            StatusCode::SERVICE_UNAVAILABLE
        }
        StatusCode::REQUEST_TIMEOUT | StatusCode::CONFLICT => StatusCode::BAD_GATEWAY,
        status if status.is_client_error() => StatusCode::UNPROCESSABLE_ENTITY,
        _ => StatusCode::BAD_GATEWAY,
    }
}

/// A failed look before the operation: the operation itself was not sent.
fn before(e: Error) -> Error {
    if e.0 == StatusCode::BAD_GATEWAY {
        Error(StatusCode::SERVICE_UNAVAILABLE, e.1)
    } else {
        e
    }
}
/// Executes a payment operation on the PayPal Orders API and returns its evidence.
pub async fn execute(a: &State, p: &Attempt, op: &str, key: &str, input: &Value) -> Result<Value> {
    match op {
        "create" => {
            let channel: Option<String> = sqlx::query_scalar(
                "SELECT c.data->>'sales_channel' FROM orders o JOIN carts c ON c.tenant=o.tenant AND c.id=o.cart_id WHERE o.tenant=$1 AND o.id=$2",
            )
            .bind(&p.tenant)
            .bind(&p.order)
            .fetch_one(&a.db)
            .await?;
            let (return_url, cancel_url) = urls(
                &p.tenant,
                channel.as_deref().unwrap_or("default"),
                &p.id,
                environment() == "live",
            )?;
            let body = json!({"intent":"CAPTURE","purchase_units":[{"reference_id":p.id,"custom_id":p.id,"invoice_id":p.order,"amount":{"currency_code":p.currency,"value":format_amount(p.amount,&p.currency)?}}],"payment_source":{"paypal":{"experience_context":{"user_action":"PAY_NOW","return_url":return_url,"cancel_url":cancel_url}}}});
            wire(
                a,
                &p.tenant,
                reqwest::Method::POST,
                "/v2/checkout/orders",
                key,
                Some(&body),
            )
            .await
        }
        "capture" | "reconcile" => {
            let id = p
                .provider_order
                .as_deref()
                .ok_or(conflict("Payment session is not ready"))?;
            if !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
                return Err(bad("Invalid provider order ID"));
            }
            let path = format!("/v2/checkout/orders/{id}");
            let current = wire(a, &p.tenant, reqwest::Method::GET, &path, key, None)
                .await
                .map_err(before)?;
            if op == "reconcile" {
                return Ok(refunds::answered(current, &input["effect"]));
            }
            if current["status"] == "COMPLETED" {
                return Ok(current);
            }
            if current["status"] != "APPROVED" {
                return Err(conflict("Customer must approve payment at PayPal first"));
            }
            wire(
                a,
                &p.tenant,
                reqwest::Method::POST,
                &format!("{path}/capture"),
                key,
                Some(&json!({})),
            )
            .await
        }
        "refund" => {
            if let Some(id) = sqlx::query_scalar::<_, String>(
                "SELECT provider_id FROM payment_refunds WHERE tenant=$1 AND job_id=$2",
            )
            .bind(&p.tenant)
            .bind(key)
            .fetch_optional(&a.db)
            .await?
            {
                return wire(
                    a,
                    &p.tenant,
                    reqwest::Method::GET,
                    &format!("/v2/payments/refunds/{id}"),
                    key,
                    None,
                )
                .await;
            }
            let id = p
                .capture
                .as_deref()
                .ok_or(conflict("No captured payment"))?;
            let amount = input["amountMinor"]
                .as_i64()
                .ok_or(bad("Refund amount required"))?;
            wire(
                a,
                &p.tenant,
                reqwest::Method::POST,
                &format!("/v2/payments/captures/{id}/refund"),
                key,
                // The custom ID names this refund in every later answer of PayPal.
                Some(&json!({"amount":{"currency_code":p.currency,"value":format_amount(amount,&p.currency)?},"custom_id":key})),
            )
            .await
        }
        _ => Err(bad("Unsupported provider operation")),
    }
}
/// Checks that PayPal order evidence belongs to the attempt and permits its state.
pub fn validate_order(p: &Attempt, v: &Value) -> Result<()> {
    let units = v["purchase_units"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or(bad("Provider purchase units do not match"))?;
    let u = &units[0];
    if u["custom_id"] != p.id
        || u["invoice_id"] != p.order
        || u["amount"]["currency_code"] != p.currency
        || parse_amount(u["amount"]["value"].as_str().unwrap_or(""), &p.currency)? != p.amount
        || p.provider_order.as_ref().is_some_and(|id| v["id"] != *id)
    {
        return Err(bad("Provider order/amount/currency binding mismatch"));
    }
    if let Some(expected) = account(&p.tenant)?.merchant
        && u["payee"]["merchant_id"] != expected
    {
        return Err(bad("Provider merchant account mismatch"));
    }
    Ok(())
}
