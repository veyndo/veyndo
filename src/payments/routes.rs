//! Customer payment status/capture and merchant refund operations share the durable command API.
use super::{customer, enqueue, onboarding_route, provider_webhooks, providers_route, sessions};
use crate::auth;
use crate::auth::SecureRoutes;
use crate::foundation::App;
use crate::foundation::merchant;
use axum::Json;
use axum::Router;
use axum::extract::Path;
use axum::extract::State;
use axum::routing::get;
use axum::routing::post;
use axum::routing::put;
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::shop_scope::tenant;
/// The intent of a stored payment, compared exactly as stored.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymentIntent {
    intent: Value,
}

pub(crate) fn payment_router() -> Router<App> {
    Router::new()
        .route(
            "/store-api/account/payment-methods",
            get(super::instruments::route_list),
        )
        .route(
            "/store-api/account/payment-methods/{id}/revoke",
            post(super::instruments::route_revoke),
        )
        .route(
            "/store-api/payment-providers/{id}/webhooks",
            post(provider_webhooks::webhook),
        )
        .secure_route(
            "/api/payment-providers",
            &[("GET", "payments.read")],
            get(providers_route),
        )
        .secure_route(
            "/api/payment-providers/{id}/onboarding",
            &[("POST", "payments.manage")],
            post(onboarding_route),
        )
        .secure_route(
            "/api/payments/balances",
            &[("GET", "payments.read")],
            get(super::payouts::balances),
        )
        .secure_route(
            "/api/payments/payouts",
            &[("GET", "payments.read")],
            get(super::payouts::list),
        )
        .secure_route(
            "/api/payments/payouts/{id}",
            &[("GET", "payments.read")],
            get(super::payouts::detail),
        )
        .secure_route(
            "/api/payments/payouts/{id}/export",
            &[("GET", "payments.read")],
            get(super::payouts::export),
        )
        .secure_route(
            "/api/payments/disputes",
            &[("GET", "payments.read")],
            get(super::disputes::list),
        )
        .secure_route(
            "/api/payments/disputes/{id}",
            &[("GET", "payments.read")],
            get(super::disputes::read),
        )
        .secure_route(
            "/api/payments/disputes/{id}/evidence",
            &[("PUT", "payments.manage")],
            put(super::disputes::save),
        )
        .secure_route(
            "/api/payments/disputes/{id}/{operation}",
            &[("POST", "payments.manage")],
            post(super::disputes::command),
        )
        .secure_route(
            "/api/payments/{id}/details",
            &[("GET", "payments.read")],
            get(super::details::route),
        )
        .secure_route("/api/payments", &[("GET", "payments.read")], get(status))
        .secure_route(
            "/api/agent-payments",
            &[("GET", "payments.read")],
            get(veyndo_payments::http::agent_payments::overview),
        )
        .secure_route(
            "/api/agent-payments/policies/{agent}",
            &[("PUT", "payments.manage"), ("DELETE", "payments.manage")],
            axum::routing::put(veyndo_payments::http::agent_payments::save_policy)
                .delete(veyndo_payments::http::agent_payments::delete_policy),
        )
        .secure_route(
            "/api/agent-payments/agents",
            &[("PUT", "payments.manage")],
            axum::routing::put(veyndo_payments::http::agent_payments::save_agent),
        )
        .secure_route(
            "/api/agent-payments/approvals/{id}",
            &[("POST", "payments.manage")],
            post(veyndo_payments::http::agent_payments::decide),
        )
        .secure_route(
            "/api/payments/jobs/{id}",
            &[("GET", "payments.read")],
            get(veyndo_payments::http::status::job_status),
        )
        .secure_route(
            "/api/payments/unclear",
            &[("GET", "payments.read")],
            get(veyndo_payments::http::status::unclear),
        )
        .secure_route(
            "/api/payments/unclear/{id}",
            &[("POST", "payments.manage")],
            post(veyndo_payments::http::status::clarify),
        )
        .secure_route(
            "/api/payments/{id}/instructions",
            &[("GET", "payments.read")],
            get(super::instructions::merchant_route),
        )
        .route(
            "/store-api/payments/{id}/instructions",
            get(super::instructions::customer_route),
        )
        .route("/store-api/payments/{id}", get(customer_status))
        .route("/store-api/payments/{id}/session", get(sessions::session))
        .route(
            "/store-api/payments/{id}/{operation}",
            post(customer_command),
        )
        .secure_route(
            "/api/payments/{id}/{operation}",
            &[("POST", "payments.manage")],
            post(merchant_command),
        )
        .route(
            "/store-api/payments/paypal/webhooks",
            post(veyndo_paypal::webhooks::webhook),
        )
        .merge(subscription_routes())
        .merge(super::risk::routes())
}

/// Subscriptions of customers and the plans of the shop.
fn subscription_routes() -> Router<App> {
    Router::new()
        .route(
            "/store-api/account/subscriptions",
            get(super::subscriptions::customer_list),
        )
        .route(
            "/store-api/account/subscriptions/{id}/{operation}",
            post(super::subscriptions::customer_command),
        )
        .secure_route(
            "/api/payments/subscriptions",
            &[("GET", "payments.read")],
            get(super::subscriptions::merchant_list),
        )
        .secure_route(
            "/api/payments/subscriptions/{id}/{operation}",
            &[("POST", "payments.manage")],
            post(super::subscriptions::merchant_command),
        )
        .secure_route(
            "/api/payments/subscription-plans",
            &[("GET", "payments.read")],
            get(super::subscriptions::plans),
        )
        .secure_route(
            "/api/payments/subscription-plans/{id}",
            &[("PUT", "payments.manage")],
            put(super::subscriptions::save_plan),
        )
}

pub(crate) async fn status(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(
        veyndo_payments::service::providers::status(&super::host::Gateway(&a), &a, &h).await?,
    ))
}
async fn customer_status(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    customer(&a, &h, &id).await?;
    Ok(Json(read(&a, &tenant(&h)?, &id).await?))
}
/// The JSON fields `customer_command` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CustomerCommandInput {
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
}

async fn customer_command(
    State(a): State<App>,
    h: RequestContext,
    Path((id, op)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: CustomerCommandInput = view(&v);
    customer(&a, &h, &id).await?;
    if !["capture", "reconcile", "cancel"].contains(&op.as_str()) {
        return Err(bad("Unsupported customer payment operation"));
    }
    if ["amountMinor", "captureId", "finalCapture"]
        .iter()
        .any(|k| v.get(k).is_some())
    {
        return Err(bad(
            "Customer payment commands cannot change capture or refund allocations",
        ));
    }
    let status = read(&a, &tenant(&h)?, &id).await?;
    let op = if op == "capture" && view::<PaymentIntent>(&status).intent == "authorize" {
        "authorize"
    } else {
        &op
    };
    Ok(Json(
        enqueue(
            &a,
            &h,
            &id,
            op,
            header(&h, "idempotency-key")
                .or(input.request_key.as_deref())
                .ok_or(bad("Idempotency-Key required"))?,
            &v,
        )
        .await?,
    ))
}
/// The JSON fields `merchant_command` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MerchantCommandInput {
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
}

async fn merchant_command(
    State(a): State<App>,
    h: RequestContext,
    Path((id, op)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: MerchantCommandInput = view(&v);
    merchant(&a, &h)?;
    auth::permit(&h, "payments.manage")?;
    if !veyndo_payments::service::merchant_operations::admitted(&op, &v) {
        return Err(bad("Supported payment operation and approve=true required"));
    }
    Ok(Json(
        enqueue(
            &a,
            &h,
            &id,
            &op,
            header(&h, "idempotency-key")
                .or(input.request_key.as_deref())
                .ok_or(bad("Idempotency-Key required"))?,
            &v,
        )
        .await?,
    ))
}

pub(crate) use veyndo_payments::http::status::read;
