//! The onX tool catalogue: the published onX 1.0.0 input schemas, partner capabilities, argument validation, onX results and errors, and replay of repeated writes.
use super::Partner;
use super::mapping::Issue;
use crate::foundation::App;
use crate::mcp::protocol::RpcError;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;
use veyndo_app_platform::domain::onx_partner;
use veyndo_app_platform::store::onx_partners;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, conflict, hash};

/// One onX tool: its published name and input schema, whether Veyndo implements it, and its effect.
struct Tool {
    name: &'static str,
    description: &'static str,
    schema: &'static str,
    implemented: bool,
    read_only: bool,
}

/// The input schema of the Veyndo extension tool that hands out queued events.
const GET_EVENTS: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100}},"additionalProperties":false}"#;
/// The input schema of the Veyndo extension tool that acknowledges handled events.
const ACK_EVENTS: &str = r#"{"type":"object","properties":{"eventIds":{"type":"array","minItems":1,"maxItems":100,"items":{"type":"string","minLength":1,"maxLength":20}}},"required":["eventIds"],"additionalProperties":false}"#;

/// The 12 onX 1.0.0 tools and the two Veyndo event extensions.
const TOOLS: [Tool; 14] = [
    Tool {
        name: "create-sales-order",
        description: "Capture an order a selling channel already took payment for into a native Veyndo order (marketplace sales channel, native stock, money and tax checks). Replaying the same externalId returns the same order.",
        schema: include_str!(
            "../../fixtures/onx/1.0.0/schemas/tool-inputs/create-sales-order.json"
        ),
        implemented: true,
        read_only: false,
    },
    Tool {
        name: "update-order",
        description: "Not supported: Veyndo orders keep immutable amounts and buyer snapshots.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/update-order.json"),
        implemented: false,
        read_only: false,
    },
    Tool {
        name: "cancel-order",
        description: "Cancel a whole order through the native order workflow; paid or shipped orders are refused there.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/cancel-order.json"),
        implemented: true,
        read_only: false,
    },
    Tool {
        name: "fulfill-order",
        description: "Record one shipped parcel: the listed SKU quantities leave an open package of the order (split off when it holds more) and are marked shipped with one tracking number.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/fulfill-order.json"),
        implemented: true,
        read_only: false,
    },
    Tool {
        name: "create-return",
        description: "Open a return case for shipped quantities in the shop's Returns workspace app; refunds and restocking stay with the merchant.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/create-return.json"),
        implemented: true,
        read_only: false,
    },
    Tool {
        name: "get-orders",
        description: "Read the shop's orders by ID, external ID, status, number and time, with offset paging.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-orders.json"),
        implemented: true,
        read_only: true,
    },
    Tool {
        name: "get-customers",
        description: "Not supported: the order carries its buyer snapshot.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-customers.json"),
        implemented: false,
        read_only: true,
    },
    Tool {
        name: "get-products",
        description: "Not supported: use the shop's catalog API.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-products.json"),
        implemented: false,
        read_only: true,
    },
    Tool {
        name: "get-product-variants",
        description: "Not supported: use the shop's catalog API.",
        schema: include_str!(
            "../../fixtures/onx/1.0.0/schemas/tool-inputs/get-product-variants.json"
        ),
        implemented: false,
        read_only: true,
    },
    Tool {
        name: "get-inventory",
        description: "Read available stock by SKU; Veyndo keeps one stock figure per product (location `default`).",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-inventory.json"),
        implemented: true,
        read_only: true,
    },
    Tool {
        name: "get-fulfillments",
        description: "Read the shipped and delivered packages of the shop's orders.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-fulfillments.json"),
        implemented: true,
        read_only: true,
    },
    Tool {
        name: "get-returns",
        description: "Read return cases of the shop's Returns workspace app.",
        schema: include_str!("../../fixtures/onx/1.0.0/schemas/tool-inputs/get-returns.json"),
        implemented: true,
        read_only: true,
    },
    Tool {
        name: "x-veyndo-get-events",
        description: "Veyndo extension (onX 1.0.0 defines no events): hand out this partner's subscribed order events, oldest first. An event stays queued until acknowledged.",
        schema: GET_EVENTS,
        implemented: true,
        read_only: false,
    },
    Tool {
        name: "x-veyndo-ack-events",
        description: "Veyndo extension: acknowledge handled events so they are not handed out again.",
        schema: ACK_EVENTS,
        implemented: true,
        read_only: false,
    },
];

static SCHEMAS: LazyLock<HashMap<&'static str, Value>> = LazyLock::new(|| {
    TOOLS
        .iter()
        .map(|t| {
            let mut schema: Value = serde_json::from_str(t.schema).expect("Vendored onX schema");
            if let Value::Object(map) = &mut schema {
                map.remove("$schema");
            }
            (t.name, schema)
        })
        .collect()
});

/// The capability a tool needs, if Veyndo implements it.
fn capability(name: &str) -> Option<&'static str> {
    onx_partner::CAPABILITIES
        .into_iter()
        .find(|c| onx_partner::tools(c).contains(&name))
}

/// Every onX tool with its published schema; the description says what the partner may call.
pub(super) fn list(partner: &Partner) -> Vec<Value> {
    TOOLS
        .iter()
        .map(|t| {
            let callable = t.implemented && capability(t.name).is_some_and(|c| partner.may(c));
            let note = match (t.implemented, callable) {
                (false, _) => "",
                (true, true) => "",
                (true, false) => " (not enabled for this partner)",
            };
            json!({
                "name": t.name,
                "description": format!("{}{note}", t.description),
                "inputSchema": SCHEMAS[t.name],
                "annotations": {"readOnlyHint": t.read_only, "idempotentHint": true, "openWorldHint": false},
            })
        })
        .collect()
}

/// The `tools/call` parameters.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CallParams {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    arguments: Value,
}

/// A successful onX tool result (`FulfillmentToolResult` with `success: true`).
pub(super) fn success(mut body: Value) -> Value {
    if let Value::Object(map) = &mut body {
        map.insert("success".into(), json!(true));
    }
    json!({"content":[{"type":"text","text":body.to_string()}],"structuredContent":body,"isError":false})
}

/// A failed onX tool result in the onX error model.
fn failure(code: u16, message: &str, retryable: bool, details: Value) -> Value {
    let body = json!({"success":false,"error":{"code":code,"message":message,"retryable":retryable,"details":details}});
    json!({"content":[{"type":"text","text":body.to_string()}],"structuredContent":body,"isError":true})
}

/// A native error in the onX error model: validation 2001, rate limit 3001, refused or conflicting 4001, unavailable 4002.
fn from_error(e: &Error) -> Value {
    let (code, retryable, reason) = match e.0 {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            (2001, false, "VALIDATION_ERROR")
        }
        StatusCode::NOT_FOUND => (4001, false, "NOT_FOUND"),
        StatusCode::CONFLICT => (4001, false, "CONFLICT"),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => (4001, false, "FORBIDDEN"),
        StatusCode::TOO_MANY_REQUESTS => (3001, true, "RATE_LIMIT_EXCEEDED"),
        StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT => {
            (4002, true, "BACKEND_UNAVAILABLE")
        }
        _ => (4001, true, "INTERNAL"),
    };
    failure(code, &e.1, retryable, json!({"originalError":reason}))
}

/// A mapping issue as an onX validation error naming the onX field.
pub(super) fn invalid(i: Issue) -> Error {
    Error(
        StatusCode::BAD_REQUEST,
        format!("{}: {}", i.field, i.message),
    )
}

/// Runs one tool for the admitted partner.
pub(super) async fn call(
    a: &App,
    h: &RequestContext,
    partner: &Partner,
    params: &Value,
) -> std::result::Result<Value, RpcError> {
    let p: CallParams = view(params);
    let name = p.name.unwrap_or_default();
    let Some(tool) = TOOLS.iter().find(|t| t.name == name) else {
        return Err(RpcError::invalid("Unknown onX tool"));
    };
    let args = if p.arguments.is_null() {
        json!({})
    } else {
        p.arguments
    };
    if let Err(error) = crate::apps::validate_native_input(&SCHEMAS[tool.name], &args) {
        return Err(RpcError::invalid(&error.1));
    }
    if !tool.implemented {
        return Ok(failure(
            5001,
            &format!("{name} is not implemented by Veyndo; see the onX coverage in the handbook"),
            false,
            json!({"reason":"NOT_IMPLEMENTED"}),
        ));
    }
    if !capability(tool.name).is_some_and(|c| partner.may(c)) {
        return Ok(failure(
            4001,
            "This partner may not call this tool",
            false,
            json!({"originalError":"FORBIDDEN"}),
        ));
    }
    let started = std::time::Instant::now();
    let result = match tool.name {
        "create-sales-order" => super::inbound::create_sales_order(a, h, partner, &args).await,
        "cancel-order" => super::inbound::cancel_order(a, h, partner, &args).await,
        "fulfill-order" => super::inbound::fulfill_order(a, h, partner, &args).await,
        "create-return" => super::inbound::create_return(a, h, partner, &args).await,
        "get-orders" => super::outbound::get_orders(a, h, partner, &args).await,
        "get-fulfillments" => super::outbound::get_fulfillments(a, h, partner, &args).await,
        "get-returns" => super::outbound::get_returns(a, h, partner, &args).await,
        "get-inventory" => super::outbound::get_inventory(a, h, partner, &args).await,
        "x-veyndo-get-events" => super::outbound::get_events(a, partner, &args).await,
        "x-veyndo-ack-events" => super::outbound::ack_events(a, partner, &args).await,
        _ => unreachable!("every implemented tool has a handler"),
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;
    // One structured line per call: tool, partner, outcome code and duration; never arguments or PII.
    Ok(match result {
        Ok(body) => {
            tracing::info!(target: "onx", tool = name, partner = %partner.id, code = 0, elapsed_ms, "onx tool call");
            success(body)
        }
        Err(error) => {
            let status = error.0.as_u16();
            if status >= 500 {
                tracing::warn!(target: "onx", tool = name, partner = %partner.id, status, elapsed_ms, "onx tool call failed");
            } else {
                tracing::info!(target: "onx", tool = name, partner = %partner.id, status, elapsed_ms, "onx tool call refused");
            }
            from_error(&error)
        }
    })
}

/// Runs a write once per partner request key: a repeat with the same arguments returns the stored
/// result, a repeat with other arguments is refused. The native operation keys its own effect too.
pub(super) async fn once<F>(
    a: &App,
    partner: &Partner,
    (tool, key): (&str, &str),
    args: &Value,
    write: F,
) -> Result<Value>
where
    F: std::future::Future<Output = Result<Value>>,
{
    let fingerprint = hash(&args.to_string());
    if let Some(r) = onx_partners::receipt(&a.core, &partner.tenant, &partner.id, tool, key).await?
    {
        return if r.fingerprint == fingerprint {
            Ok(r.response)
        } else {
            Err(conflict("This request key was used with other arguments"))
        };
    }
    let response = write.await?;
    let stored = onx_partners::remember(
        &a.core,
        &partner.tenant,
        &partner.id,
        (tool, key),
        &fingerprint,
        &response,
    )
    .await?;
    if stored.fingerprint != fingerprint {
        return Err(conflict("This request key was used with other arguments"));
    }
    Ok(stored.response)
}

/// A stable native request key for one partner write: at most 64 hexadecimal characters.
pub(super) fn request_key(partner: &Partner, purpose: &str, args: &Value) -> String {
    let digest = hash(&format!(
        "{}:{}:{purpose}:{args}",
        partner.tenant, partner.id
    ));
    format!("onx-{purpose}-{}", &digest[..digest.len().min(48)])
}

#[cfg(test)]
mod tests {
    use super::{
        Error, Partner, SCHEMAS, StatusCode, TOOLS, capability, from_error, request_key, success,
    };
    use serde_json::json;

    #[test]
    fn every_tool_publishes_its_vendored_onx_schema() {
        let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        for standard in [
            "create-sales-order",
            "update-order",
            "cancel-order",
            "fulfill-order",
            "create-return",
            "get-orders",
            "get-customers",
            "get-products",
            "get-product-variants",
            "get-inventory",
            "get-fulfillments",
            "get-returns",
        ] {
            assert!(names.contains(&standard), "{standard}");
            assert_eq!(
                SCHEMAS[standard]["title"], standard,
                "{standard} schema title"
            );
        }
        for t in &TOOLS {
            assert_eq!(t.implemented, capability(t.name).is_some(), "{}", t.name);
        }
    }

    #[test]
    fn onx_errors_follow_the_onx_error_model() {
        let code = |status| {
            from_error(&Error(status, "x".into()))["structuredContent"]["error"]["code"].clone()
        };
        assert_eq!(code(StatusCode::BAD_REQUEST), 2001);
        assert_eq!(code(StatusCode::CONFLICT), 4001);
        assert_eq!(code(StatusCode::TOO_MANY_REQUESTS), 3001);
        assert_eq!(code(StatusCode::SERVICE_UNAVAILABLE), 4002);
        let ok = success(json!({"orders":[]}));
        assert_eq!(ok["structuredContent"]["success"], true);
        assert_eq!(ok["isError"], false);
    }

    #[test]
    fn request_keys_are_stable_bounded_and_partner_bound() {
        let partner = |id: &str| Partner {
            tenant: "shop".into(),
            id: id.into(),
            capabilities: vec![],
            sales_channel_id: None,
            locale: None,
        };
        let args = json!({"orderId":"o1"});
        let key = request_key(&partner("p1"), "ship", &args);
        assert_eq!(key, request_key(&partner("p1"), "ship", &args));
        assert_ne!(key, request_key(&partner("p2"), "ship", &args));
        assert!((8..=128).contains(&key.len()));
    }
}
