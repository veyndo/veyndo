//! Native operation permissions, contracts and dispatch.
use super::{
    App, Deserialize, DiscoverQuery, Json, Query, RequestContext, Result, State, Value, bad,
    decode, exec_bind_agreement, exec_compile_models, exec_create_rental, exec_discover_tools,
    exec_grant_entitlement, exec_rate_metering, exec_reconcile_order, exec_record_metering,
    exec_record_split, exec_refund_split, exec_release_capacity, exec_release_payout,
    exec_reserve_capacity, exec_settle_agreement, exec_transition_entitlement,
    exec_transition_rental, exec_upsert_pool, issue_quote, json, list_offers_http, live_surface,
    merchant, merchant_accept, merchant_actor, parse_channel, publish_offer,
    resolve_profile_for_tenant, store_accept_http, store_quote_http, store_receipt_http,
};

/// Native MCP and SDK operations exposed by modular commerce primitives.
pub(crate) const CAPABILITIES: &[(&str, &str)] = &[
    (
        "commerce.offers.list",
        "List the published offers for a business model",
    ),
    (
        "commerce.offers.request",
        "Price a published offer for the direct buyer",
    ),
    (
        "commerce.quotes.confirm",
        "Accept the direct buyer's quote using a stable idempotency key",
    ),
    (
        "commerce.quotes.receipt",
        "Recover the direct buyer's previous quote acceptance receipt",
    ),
    (
        "commerce.offers.publish",
        "Publish immutable external resource terms against an exact model lock",
    ),
    (
        "commerce.offers.quote",
        "Price an immutable offer and check availability for this principal",
    ),
    (
        "commerce.quotes.accept",
        "Accept this principal's unexpired quote once, reserving exact commitments",
    ),
    (
        "commerce.models.compile",
        "Compile versioned business-model definitions, reject dependency cycles, and persist them in PostgreSQL",
    ),
    (
        "commerce.agreements.bind",
        "Bind an immutable version-pinned commercial agreement in PostgreSQL",
    ),
    (
        "commerce.agreements.settle",
        "Settle one obligation on an open version-pinned commercial agreement using optimistic CAS",
    ),
    (
        "commerce.capacity.pool.save",
        "Create or update a divisible resource capacity pool in PostgreSQL",
    ),
    (
        "commerce.capacity.reserve",
        "Atomically reserve a non-overlapping time window capacity allocation with row locking",
    ),
    (
        "commerce.capacity.release",
        "Release a previously reserved capacity allocation idempotently",
    ),
    (
        "commerce.entitlements.grant",
        "Grant a time- or quota-bounded digital entitlement bound to an order and holder",
    ),
    (
        "commerce.entitlements.transition",
        "Transition an entitlement state (activate, redeem, renew, suspend, revoke) with optimistic CAS",
    ),
    (
        "commerce.rentals.create",
        "Create a rental handover record linked to an optional capacity allocation and deposit",
    ),
    (
        "commerce.rentals.transition",
        "Advance a rental handover (handover, record_damage, return_clean, close) and release capacity",
    ),
    (
        "commerce.metering.record",
        "Ingest an idempotent metered usage event with deduplication on externalEventId",
    ),
    (
        "commerce.metering.rate",
        "Rate unrated metered events in a period idempotently using a declared UsageTariff",
    ),
    (
        "commerce.splits.record",
        "Record a multi-party settlement split ledger entry in PostgreSQL",
    ),
    (
        "commerce.splits.release",
        "Release a party payout after verifying KYC/verification gating",
    ),
    (
        "commerce.splits.refund",
        "Record a proportional or party-targeted refund split against an order ledger",
    ),
    (
        "commerce.reconcile",
        "Reconcile an order's PostgreSQL rentals, entitlements and open payment balance into a settlement plan",
    ),
    (
        "commerce.tasks.plan",
        "Compile live UI/agent TaskSpecs from a business-model profile and target surface channel",
    ),
    (
        "commerce.tools.discover",
        "Discover goal-relevant permitted native commerce operations without loading all schemas",
    ),
];

pub(crate) fn buyer_operation(name: &str) -> bool {
    matches!(
        name,
        "commerce.offers.list"
            | "commerce.offers.request"
            | "commerce.quotes.confirm"
            | "commerce.quotes.receipt"
    )
}

/// Required merchant permission scope for each modular commerce native operation.
pub(crate) fn permission(name: &str) -> Option<&'static str> {
    Some(match name {
        "commerce.offers.publish" | "commerce.models.compile" | "commerce.capacity.pool.save" => {
            "settings.write"
        }
        "commerce.offers.quote"
        | "commerce.quotes.accept"
        | "commerce.agreements.bind"
        | "commerce.agreements.settle"
        | "commerce.capacity.reserve"
        | "commerce.capacity.release"
        | "commerce.entitlements.grant"
        | "commerce.entitlements.transition"
        | "commerce.rentals.create"
        | "commerce.rentals.transition"
        | "commerce.metering.record"
        | "commerce.metering.rate" => "orders.write",
        "commerce.splits.record" | "commerce.splits.release" | "commerce.splits.refund" => {
            "payments.manage"
        }
        "commerce.reconcile" => "orders.read",
        "commerce.tasks.plan" => "settings.read",
        "commerce.tools.discover" => "apps.read",
        _ => return None,
    })
}

/// JSON Schema input contract for modular commerce native operations.
pub(crate) fn schema(name: &str) -> Option<Value> {
    if !buyer_operation(name) {
        permission(name)?;
    }
    if name == "commerce.offers.list" {
        return Some(
            json!({"type":"object","properties":{"profileId":{"type":"string","minLength":1}},"required":["profileId"],"additionalProperties":false}),
        );
    }
    let name = match name {
        "commerce.offers.request" => "commerce.offers.quote",
        "commerce.quotes.confirm" | "commerce.quotes.receipt" => "commerce.quotes.accept",
        other => other,
    };
    Some(match name {
        "commerce.offers.publish" => json!({
            "type":"object","additionalProperties":false,
            "properties":{"offerId":{"type":"string","minLength":1},"offerVersion":{"type":"integer","minimum":1},
                "modelId":{"type":"string"},"modelVersion":{"type":"string"},"compiledDigest":{"type":"string"},
                "currency":{"type":"string"},"ttlSeconds":{"type":"integer","minimum":1,"maximum":86400},
                "lines":{"type":"array","items":{"type":"object"}}},
            "required":["offerId","offerVersion","modelId","modelVersion","compiledDigest","currency","ttlSeconds","lines"]
        }),
        "commerce.offers.quote" => json!({
            "type":"object","additionalProperties":false,
            "properties":{"offerId":{"type":"string"},"offerVersion":{"type":"integer","minimum":1},
                "quantity":{"type":"integer","minimum":1,"maximum":10000},"holds":{"type":"object","additionalProperties":{"type":"string"}}},
            "required":["offerId","offerVersion","quantity"]
        }),
        "commerce.quotes.accept" => json!({
            "type":"object","additionalProperties":false,
            "properties":{"quoteId":{"type":"string"},"idempotencyKey":{"type":"string","minLength":8,"maxLength":128}},
            "required":["quoteId","idempotencyKey"]
        }),
        "commerce.models.compile" => json!({
            "type": "object",
            "properties": {
                "rootId": {"type": "string", "minLength": 1},
                "versionReq": {"type": "string"},
                "definitions": {"type": "array", "items": {"type": "object"}}
            },
            "required": ["rootId", "definitions"]
        }),
        "commerce.agreements.bind" => json!({
            "type": "object",
            "properties": {
                "agreementId": {"type": "string"},
                "modelId": {"type": "string", "minLength": 1},
                "modelVersion": {"type": "string", "minLength": 1},
                "compiledDigest": {"type": "string", "minLength": 1},
                "openObligations": {"type": "integer", "minimum": 0}
            },
            "required": ["modelId", "modelVersion", "compiledDigest", "openObligations"]
        }),
        "commerce.agreements.settle" => json!({
            "type": "object",
            "properties": {
                "agreementId": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["agreementId", "revision"]
        }),
        "commerce.capacity.pool.save" => json!({
            "type": "object",
            "properties": {
                "resourceKey": {"type": "string", "minLength": 1},
                "totalCapacity": {"type": "integer", "minimum": 1},
                "unit": {"type": "string"}
            },
            "required": ["resourceKey", "totalCapacity"]
        }),
        "commerce.capacity.reserve" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "resourceKey": {"type": "string", "minLength": 1},
                "orderId": {"type": "string"},
                "startsAt": {"type": "integer"},
                "endsAt": {"type": "integer"},
                "quantity": {"type": "integer", "minimum": 1}
            },
            "required": ["resourceKey", "startsAt", "endsAt", "quantity"]
        }),
        "commerce.capacity.release" => json!({
            "type": "object",
            "properties": {"id": {"type": "string", "minLength": 1}},
            "required": ["id"]
        }),
        "commerce.entitlements.grant" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "subjectId": {"type": "string", "minLength": 1},
                "holderId": {"type": "string", "minLength": 1},
                "paid": {"type": "boolean"},
                "maxUses": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "subjectId", "holderId", "paid"]
        }),
        "commerce.entitlements.transition" | "commerce.rentals.transition" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "minLength": 1},
                "action": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["id", "action", "revision"]
        }),
        "commerce.rentals.create" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "resourceKey": {"type": "string", "minLength": 1},
                "allocationId": {"type": "string"},
                "depositMinor": {"type": "integer", "minimum": 0}
            },
            "required": ["orderId", "resourceKey", "depositMinor"]
        }),
        _ => return settlement_schema(name),
    })
}

fn settlement_schema(name: &str) -> Option<Value> {
    Some(match name {
        "commerce.metering.record" => json!({
            "type": "object",
            "properties": {
                "subscriptionId": {"type": "string", "minLength": 1},
                "externalEventId": {"type": "string", "minLength": 1},
                "source": {"type": "string", "minLength": 1},
                "meterUnit": {"type": "string", "minLength": 1},
                "quantity": {"type": "integer", "minimum": 0},
                "periodKey": {"type": "string", "minLength": 1}
            },
            "required": ["subscriptionId", "externalEventId", "source", "meterUnit", "quantity", "periodKey"]
        }),
        "commerce.metering.rate" => json!({
            "type": "object",
            "properties": {
                "subscriptionId": {"type": "string", "minLength": 1},
                "periodKey": {"type": "string", "minLength": 1},
                "tariffVersion": {"type": "string", "minLength": 1},
                "currency": {"type": "string", "minLength": 1},
                "meterUnit": {"type": "string", "minLength": 1},
                "tariff": {"type": "object"}
            },
            "required": ["subscriptionId", "periodKey", "tariffVersion", "currency", "meterUnit", "tariff"]
        }),
        "commerce.splits.record" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "split": {"type": "object"}
            },
            "required": ["orderId", "split"]
        }),
        "commerce.splits.release" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "partyId": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "partyId", "revision"]
        }),
        "commerce.splits.refund" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "refundMinor": {"type": "integer", "minimum": 0},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "refundMinor", "revision"]
        }),
        "commerce.reconcile" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "openBalanceMinor": {"type": "integer"}
            },
            "required": ["orderId"]
        }),
        "commerce.tasks.plan" => json!({
            "type": "object",
            "properties": {
                "profileId": {"type": "string", "minLength": 1},
                "channel": {"type": "string", "enum": ["agent", "storefront", "admin", "embed"]}
            },
            "required": ["profileId", "channel"]
        }),
        "commerce.tools.discover" => json!({
            "type": "object",
            "properties": {
                "q": {"type": "string", "maxLength":256},
                "profileId":{"type":"string","minLength":1},
                "taskId":{"type":"string","minLength":1},
                "state":{"type":"string","minLength":1},
                "channel":{"type":"string","enum":["agent","storefront","admin","embed"]},
                "includeSchema":{"type":"boolean"}
            },
            "additionalProperties": false
        }),
        _ => return None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TaskPlanReq {
    profile_id: String,
    channel: String,
}

/// Dispatch native MCP/SDK invocations to the same PostgreSQL stores as HTTP routes.
pub(crate) async fn invoke_capability(
    a: &App,
    h: &RequestContext,
    name: &str,
    v: &Value,
) -> Result<Value> {
    if buyer_operation(name) {
        let state = State(a.clone());
        let caller = h.clone();
        let Json(output) = match name {
            "commerce.offers.list" => {
                list_offers_http(state, caller, Query(decode(v.clone())?)).await?
            }
            "commerce.offers.request" => {
                store_quote_http(state, caller, Json(decode(v.clone())?)).await?
            }
            "commerce.quotes.confirm" => {
                store_accept_http(state, caller, Json(decode(v.clone())?)).await?
            }
            "commerce.quotes.receipt" => {
                store_receipt_http(state, caller, Json(decode(v.clone())?)).await?
            }
            _ => return Err(bad("Unknown buyer operation")),
        };
        return Ok(output);
    }
    let t = merchant(a, h)?;
    match name {
        "commerce.offers.publish" => publish_offer(a, h, &t, decode(v.clone())?).await,
        "commerce.offers.quote" => {
            issue_quote(a, h, &t, merchant_actor(h)?, decode(v.clone())?).await
        }
        "commerce.quotes.accept" => merchant_accept(a, h, &t, decode(v.clone())?).await,
        "commerce.models.compile" => exec_compile_models(a, &t, h, decode(v.clone())?).await,
        "commerce.agreements.bind" => exec_bind_agreement(a, &t, h, decode(v.clone())?).await,
        "commerce.agreements.settle" => exec_settle_agreement(a, &t, decode(v.clone())?).await,
        "commerce.capacity.pool.save" => exec_upsert_pool(a, &t, decode(v.clone())?).await,
        "commerce.capacity.reserve" => exec_reserve_capacity(a, &t, decode(v.clone())?).await,
        "commerce.capacity.release" => exec_release_capacity(a, &t, decode(v.clone())?).await,
        "commerce.entitlements.grant" => exec_grant_entitlement(a, &t, decode(v.clone())?).await,
        "commerce.entitlements.transition" => {
            exec_transition_entitlement(a, &t, decode(v.clone())?).await
        }
        "commerce.rentals.create" => exec_create_rental(a, &t, decode(v.clone())?).await,
        "commerce.rentals.transition" => exec_transition_rental(a, &t, decode(v.clone())?).await,
        "commerce.metering.record" => exec_record_metering(a, &t, decode(v.clone())?).await,
        "commerce.metering.rate" => exec_rate_metering(a, &t, decode(v.clone())?).await,
        "commerce.splits.record" => exec_record_split(a, &t, decode(v.clone())?).await,
        "commerce.splits.release" => exec_release_payout(a, &t, decode(v.clone())?).await,
        "commerce.splits.refund" => exec_refund_split(a, &t, decode(v.clone())?).await,
        "commerce.reconcile" => exec_reconcile_order(a, &t, decode(v.clone())?).await,
        "commerce.tasks.plan" => {
            let req: TaskPlanReq = decode(v.clone())?;
            let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
            let ch = parse_channel(&req.channel)?;
            let plan = live_surface(a, h, &profile, ch)?;
            serde_json::to_value(plan).map_err(|e| bad(e.to_string()))
        }
        "commerce.tools.discover" => {
            let q: DiscoverQuery = veyndo_core::document::view(v);
            exec_discover_tools(a, h, q).await
        }
        _ => Err(bad("Unknown modular commerce capability")),
    }
}
