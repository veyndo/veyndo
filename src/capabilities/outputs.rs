//! Result contracts shared by cart projections and planner operations. Owners may enrich cart fields.
use super::planner;
use crate::apps;
use serde_json::{Value, json};
use veyndo_core::{Error, Result};

pub(super) fn schema(name: &str) -> Option<Value> {
    match name {
        "cart.create" | "cart.quote" | "cart.replace" | "checkout.select" => Some(cart()),
        "checkout.complete" => Some(checkout_complete()),
        planner::LIST => Some(list()),
        planner::CHECK => Some(check()),
        _ => None,
    }
}

fn strings() -> Value {
    json!({"type":"array","items":{"type":"string"}})
}

fn cart() -> Value {
    // All four operations project the same cart. Historical frozen carts can lack locale or minor totals.
    let amount = json!({"type":"object","properties":{
        "totalPrice":{"type":"number"},"currency":{"type":"string"},"currencyScale":{"type":"integer"},
        "totalMinor":{"type":"string"},"unitPrice":{"type":"number"}
    },"required":["totalPrice"]});
    let line = json!({"type":"object","properties":{
        "id":{"type":"string"},"quantity":{"type":"integer","minimum":1},"price":amount
    },"required":["id","quantity","price"]});
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"revision":{"type":"integer","minimum":0},
        "lineItems":{"type":"array","items":line},"price":amount,
        "selectionNeedsConfirmation":{"type":"boolean"}
    },"required":["id","status","revision","lineItems","price"]})
}

fn checkout_complete() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},
        "orderNumber":{"type":"string"},
        "state":{"type":"string"},
        "cart":{"type":"object"},
        "payment":{"type":"object"},
        "obligations":{"type":"array","items":{"type":"object"}},
        "approvalRequired":{"type":"boolean"},
        "approvalId":{"type":"string"},
        "status":{"type":"string"}
    }})
}

fn list() -> Value {
    let facts = json!({"type":"object","properties":{
        "audience":{"type":"string","enum":["shopper","merchant"]},"writes":{"type":"boolean"},
        "permissions":strings(),"requires":strings(),"risk":{"type":"string","enum":["low","medium","high"]},
        "effects":strings(),"conditions":strings()
    },"required":["audience","writes","permissions","requires","risk","effects","conditions"]});
    let operation = json!({"type":"object","properties":{
        "name":{"type":"string"},"admitted":{"type":"boolean"},"readOnly":{"type":"boolean"},
        "requiresApproval":{"type":"boolean"},"facts":facts,"ucp":strings(),"cost":{"type":"string"}
    },"required":["name","admitted","readOnly","requiresApproval","facts","ucp","cost"]});
    let flow = json!({"type":"object","properties":{
        "name":{"type":"string"},"admitted":{"type":"boolean"},"requiresApproval":{"type":"boolean"},
        "facts":facts,"cost":{"type":"string"}
    },"required":["name","admitted","requiresApproval","facts","cost"]});
    let ucp = json!({"type":"object","properties":{
        "id":{"type":"string"},"version":{"type":"string"},"operations":strings(),
        "requiresApproval":{"type":"boolean"}
    },"required":["id","version","operations","requiresApproval"]});
    json!({"type":"object","properties":{
        "version":{"type":"integer","enum":[1]},"operations":{"type":"array","items":operation},
        "flowActions":{"type":"array","items":flow},"ucpCapabilities":{"type":"array","items":ucp}
    },"required":["version","operations","flowActions","ucpCapabilities"],"additionalProperties":false})
}

fn check() -> Value {
    let step = json!({"type":"object","properties":{
        "index":{"type":"integer","minimum":0},"name":{"type":"string"},
        "verdict":{"type":"string","enum":["allowed","approval","blocked","unknown"]},
        "reasons":strings(),"unmetRequires":strings(),"compensation":{"type":"string"},
        "argumentError":{"type":"string"}
    },"required":["index","name","verdict","reasons","unmetRequires"],"additionalProperties":false});
    json!({"type":"object","properties":{
        "steps":{"type":"array","items":step,"minItems":1,"maxItems":50},
        "approvalRequired":{"type":"boolean"},"executable":{"type":"boolean"}
    },"required":["steps","approvalRequired","executable"],"additionalProperties":false})
}

/// Requests keep the native 64 KiB budget. A full catalogue can exceed it. Check the entire
/// envelope and every member of unconstrained collections separately, never a sample.
pub(super) fn validate(schema: &Value, value: &Value) -> Result<()> {
    if apps::validate_native_input(schema, value).is_ok() {
        return Ok(());
    }
    let bytes = value.to_string().len();
    if !(65_537..=1_048_576).contains(&bytes) {
        return Err(Error::output_contract());
    }
    let mut envelope = value.clone();
    check_collections(schema, &mut envelope)?;
    apps::validate_native_input(schema, &envelope).map_err(|_| Error::output_contract())
}

fn check_collections(schema: &Value, value: &mut Value) -> Result<()> {
    // Only descend through declared records. A parent enum or array-level constraint
    // (length, uniqueness, etc.) must always be checked on the original value.
    if schema.get("enum").is_some() {
        return Ok(());
    }
    if let (Some(fields), Some(properties)) = (
        value.as_object_mut(),
        schema.get("properties").and_then(Value::as_object),
    ) {
        for (key, field) in fields {
            if let Some(child) = properties.get(key) {
                check_collections(child, field)?;
            }
        }
    } else if let Some(items) = value.as_array_mut()
        && schema.as_object().is_some_and(|s| s.len() == 2)
        && schema.get("type").and_then(Value::as_str) == Some("array")
        && let Some(item) = schema.get("items").filter(|item| item.is_object())
    {
        if items.len() > 1000 {
            return Err(Error::output_contract());
        }
        let wrapper = json!({"type":"object","properties":{"item":item}});
        for member in items.drain(..) {
            let wrapped = Value::Object([("item".into(), member)].into_iter().collect());
            apps::validate_native_input(&wrapper, &wrapped)
                .map_err(|_| Error::output_contract())?;
        }
    }
    Ok(())
}
