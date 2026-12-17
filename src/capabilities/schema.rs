//! Native operation input contracts; transports consume this owner instead of maintaining their own schemas.
use crate::categories;
use crate::{
    agent_runs, apps, assets, auth, b2b, cognition, commerce, currencies, documents, history,
    legal, marketing, operations, pos, studio,
};
use serde_json::Value;
use serde_json::json;
use veyndo_core::document::merge;
/// Stable cart projection used by native callers. A completed quote can be a
/// frozen order snapshot without a bearer token. Keep app and channel fields open.
fn cart_output(frozen_allowed: bool) -> Value {
    let mut required = vec!["id", "revision", "status", "price"];
    if !frozen_allowed {
        required.push("token");
    }
    json!({
        "type":"object",
        "properties":{
            "id":{"type":"string","minLength":1},
            "token":{"type":"string","minLength":1,"description":"Cart credential. Keep private and scoped to the same shop and shopper."},
            "revision":{"type":"integer","minimum":0},
            "status":{"type":"string","minLength":1},
            "price":{
                "type":"object",
                "properties":{
                    "currency":{"type":"string","minLength":1},
                    "currencyScale":{"type":"integer","minimum":0},
                    "totalMinor":{"type":"string","minLength":1}
                },
                "required":["currency","currencyScale","totalMinor"],
                "additionalProperties":true
            },
            "lineItems":{"type":"array","items":{"type":"object","properties":{},"additionalProperties":true}}
        },
        "required":required,
        "additionalProperties":true
    })
}

/// Only require fields shared by all successful paths, including replay.
/// The projection leaves private and channel-specific response fields untouched.
fn record(fields: &[(&str, &str)]) -> Value {
    let properties = fields
        .iter()
        .map(|(key, ty)| (key.to_string(), json!({"type":ty})))
        .collect::<serde_json::Map<_, _>>();
    let required = properties.keys().collect::<Vec<_>>();
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":true})
}

/// Start with operations whose domain owners guarantee a stable result shape.
pub(super) fn output(name: &str) -> Option<Value> {
    match name {
        "cart.create" | "cart.replace" | "checkout.select" => return Some(cart_output(false)),
        "cart.quote" => return Some(cart_output(true)),
        "pos.replace" | "pos.select" => return Some(cart_output(false)),
        "pos.create" => {
            return Some(
                json!({"type":"object","properties":{"cart":cart_output(false)},"required":["cart"],"additionalProperties":true}),
            );
        }
        "merchant.run.create"
        | "merchant.run.status"
        | "merchant.run.cancel"
        | "merchant.run.resume" => {
            return Some(record(&[
                ("taskId", "string"),
                ("revision", "integer"),
                ("state", "string"),
                ("approvalRequired", "boolean"),
            ]));
        }
        "b2b.quote.request"
        | "b2b.quote.get"
        | "b2b.quote.offer"
        | "b2b.quote.transition"
        | "b2b.quote.message"
        | "b2b.quote.reject"
        | "b2b.quote.accept"
        | "b2b.quote.release"
        | "b2b.approval.request"
        | "b2b.approval.decide"
        | "merchant.order" => {
            return Some(record(&[
                ("id", "string"),
                ("state", "string"),
                ("revision", "integer"),
            ]));
        }
        "merchant.order.note" => return Some(record(&[("saved", "boolean")])),
        "knowledge.source.detail" => {
            return Some(record(&[
                ("id", "string"),
                ("revision", "integer"),
                ("kind", "string"),
                ("visibility", "string"),
                ("title", "string"),
            ]));
        }
        "merchant.product.content" | "merchant.product.save" => {
            return Some(record(&[
                ("id", "string"),
                ("revision", "integer"),
                ("contentRevision", "integer"),
            ]));
        }
        "merchant.agents.status" => {
            return Some(record(&[("stopped", "boolean"), ("revision", "integer")]));
        }
        "knowledge.autonomy.status" => {
            return Some(record(&[
                ("area", "string"),
                ("level", "integer"),
                ("enabled", "boolean"),
                ("settingsRevision", "integer"),
            ]));
        }
        "merchant.scenario.create" => {
            return Some(record(&[
                ("id", "string"),
                ("private", "boolean"),
                ("synthetic", "boolean"),
            ]));
        }
        "merchant.scenario.readiness" => {
            return Some(record(&[
                ("currency", "string"),
                ("ready", "boolean"),
                ("synthetic", "boolean"),
            ]));
        }
        "cart.offer" => {
            return Some(record(&[
                ("payloadBase64", "string"),
                ("signature", "string"),
                ("algorithm", "string"),
                ("keyId", "string"),
            ]));
        }
        "offer.verify" => return Some(record(&[("valid", "boolean")])),
        name if name == marketing::DRAFT_CAPABILITY.0 => {}
        _ => return None,
    }
    Some(json!({
        "type":"object",
        "properties":{
            "valid":{"type":"boolean","enum":[true]},
            "saved":{"type":"boolean","enum":[false]},
            "revision":{"type":"integer","minimum":0}
        },
        "required":["valid","saved","revision"],
        "additionalProperties":false
    }))
}

/// Schemas that the owning module of an operation publishes itself.
fn owned(name: &str) -> Option<Value> {
    if let Some(schema) = crate::agent_gateway::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = super::planner::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = studio::reports::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = assets::caption_schema(name) {
        return Some(schema);
    }
    if let Some(schema) = apps::discovery::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = operations::imports::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = agent_runs::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = studio::personal::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = apps::site_builder::design_agent::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = apps::record_history::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = auth::roles::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = b2b::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = cognition::contracts::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = currencies::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = legal::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = history::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = documents::knowledge_schema(name) {
        return Some(schema);
    }
    if let Some(schema) = pos::schema(name) {
        return Some(schema);
    }
    if let Some(schema) = operations::creation_schema(name) {
        return Some(schema);
    }
    if let Some(schema) = commerce::catalog_intake::schema(name) {
        return Some(schema);
    }
    None
}

/// Input properties of the merchant operations on catalogue, customers, orders and automation.
fn merchant_properties(name: &str) -> Option<Value> {
    Some(match name {
        "merchant.grid.plan" => {
            json!({"entity":{"type":"string","enum":["orders","products","customers"]},"instruction":{"type":"string","minLength":1,"maxLength":2000},"locale":{"type":"string","maxLength":35}})
        }
        "merchant.delivery.split" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":1},"deliveryIndex":{"type":"integer","minimum":0},"requestKey":{"type":"string","minLength":8,"maxLength":128},"positions":{"type":"array","minItems":1,"maxItems":100,"items":{"type":"object","required":["id","quantity"],"additionalProperties":false,"properties":{"id":{"type":"string"},"quantity":{"type":"integer","minimum":1}}}}})
        }
        "merchant.customer.lookup" => {
            json!({"query":{"type":"string","maxLength":200},"limit":{"type":"integer","minimum":1,"maximum":100},"after":{"type":"string"}})
        }
        "merchant.company" => json!({"channelId":{"type":"string"}}),
        "merchant.company.save" => {
            json!({"channelId":{"type":"string"},"revision":{"type":"integer","minimum":0},"baseRevision":{"type":"integer","minimum":0},"data":{"type":"object"}})
        }
        "merchant.commerce.read" => {
            json!({"channelId":{"type":"string"},"area":{"type":"string","enum":["aiPolicy"]},"afterProductId":{"type":"string","maxLength":160}})
        }
        "merchant.commerce.save" => {
            json!({"channelId":{"type":"string"},"baseRevision":{"type":"integer","minimum":0},"revision":{"type":"integer","minimum":0},"data":{"type":"object"}})
        }
        "merchant.commerce.dependencies" => {
            json!({"area":{"type":"string","enum":["shipping","payments"]},"methodId":{"type":"string"}})
        }
        "merchant.media.list" => json!({"productId":{"type":"string"}}),
        "merchant.media.create" => {
            json!({"productId":{"type":"string"},"revision":{"type":"integer","minimum":1},"mode":{"type":"string","enum":["generate","optimize"]},"sourceId":{"type":["string","null"]},"prompt":{"type":"string","minLength":1,"maxLength":2000}})
        }
        "merchant.media.detail" => json!({"id":{"type":"string"}}),
        "merchant.media.apply" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":1}})
        }
        "merchant.translations.create" => {
            json!({"productIds":{"type":"array","minItems":1,"maxItems":1000,"uniqueItems":true,"items":{"type":"string","minLength":1,"maxLength":160}},"targetLocale":{"type":"string"},"overwrite":{"type":"boolean"},"inference":{"type":"object","properties":{"provider":{"type":"string","enum":["platform","ollama","openai","anthropic"]},"model":{"type":["string","null"]}},"additionalProperties":false}})
        }
        "merchant.translations.detail" => {
            json!({"id":{"type":"string"},"cursor":{"type":"string"}})
        }
        "merchant.translations.control" => {
            json!({"id":{"type":"string"},"action":{"type":"string","enum":["resume","cancel"]}})
        }
        "merchant.translations.apply" => {
            json!({"id":{"type":"string"},"productId":{"type":"string"}})
        }
        "merchant.products" => {
            let mut p = operations::grid_fields("products").unwrap();
            merge(
                &mut p,
                json!({"preparation":{"type":"boolean"},"after":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}}),
            )
            .expect("Grid fields are an object");
            p
        }
        "merchant.categories" => {
            json!({"parentId":{"type":"string","description":"One level: the children of this category; empty for the top categories"},"after":{"type":"string","description":"Cursor of the next page of a level (nextCursor)"},"limit":{"type":"integer","minimum":1,"maximum":200},"search":{"type":"string","minLength":2,"maxLength":200,"description":"Categories whose name contains this text in any content language"},"ids":{"type":"string","description":"Comma-separated category IDs"},"pathOf":{"type":"string","description":"The breadcrumb from the top category down to this one"}})
        }
        "merchant.product.create" => json!({"product":{"type":"object"}}),
        "merchant.category.create" => json!({"category":categories::input_schema(true)}),
        "merchant.category.save" => {
            json!({"id":{"type":"string"},"category":categories::input_schema(false)})
        }
        "automation.validate_flow" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":0},"data":{"type":"object"}})
        }
        "automation.save" => {
            json!({"kind":{"type":"string","enum":["rules","flows","promotions","channels"]},"id":{"type":"string"},"revision":{"type":"integer","minimum":0},"validateOnly":{"type":"boolean"},"data":{"type":"object"}})
        }
        "automation.delete" => {
            json!({"kind":{"type":"string","enum":["rules","flows","promotions","channels"]},"id":{"type":"string"},"revision":{"type":"integer","minimum":1}})
        }
        "automation.dependencies" => {
            json!({"kind":{"type":"string","enum":["rules","flows","promotions","channels"]},"id":{"type":"string"}})
        }
        "automation.preview" | "automation.import" => json!({"condition":{"type":"object"}}),
        "automation.compare_history" => {
            json!({"ruleId":{"type":"string","maxLength":32},"revision":{"type":"integer","minimum":1},"flowId":{"type":"string","maxLength":32},"condition":{"type":"object"},"limit":{"type":"integer","minimum":1,"maximum":50}})
        }
        "merchant.customer.addresses" => json!({"id":{"type":"string"}}),
        "merchant.customer.address.save" => {
            json!({"id":{"type":"string"},"addressId":{"type":"string"},"revision":{"type":"integer"},"address":{"type":"object"},"defaultBilling":{"type":"boolean"},"defaultShipping":{"type":"boolean"}})
        }
        "merchant.customer.address.delete" => {
            json!({"id":{"type":"string"},"addressId":{"type":"string"},"revision":{"type":"integer"}})
        }
        "merchant.workflow.save" => json!({"revision":{"type":"integer"},"data":{"type":"object"}}),
        "merchant.product.content" | "merchant.product.assets" => json!({"id":{"type":"string"}}),
        "merchant.product.save" => json!({"id":{"type":"string"},"product":{"type":"object"}}),
        "merchant.asset.publish" => {
            json!({"id":{"type":"string"},"digest":{"type":"string"},"public":{"type":"boolean"}})
        }
        "merchant.customers" | "merchant.orders" => {
            let mut p = operations::grid_fields(if name == "merchant.orders" {
                "orders"
            } else {
                "customers"
            })
            .unwrap();
            merge(
                &mut p,
                json!({"after":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}}),
            )
            .expect("Grid fields are an object");
            p
        }
        "merchant.customer" | "merchant.order" | "merchant.receipts" => {
            json!({"id":{"type":"string"}})
        }
        "merchant.customer.save" => json!({"id":{"type":"string"},"customer":{"type":"object"}}),
        "merchant.order.transition" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer"},"kind":{"type":"string","enum":["order","payment","delivery"]},"state":{"type":"string"},"trackingCode":{"type":"string"},"trackingUrl":{"type":"string","format":"uri"},"requestKey":{"type":"string"},"action":{"type":"string"},"deliveryIndex":{"type":"integer","minimum":0}})
        }
        "merchant.order.note" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer"},"text":{"type":"string","maxLength":4000}})
        }
        "merchant.receipt.create" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer"},"kind":{"type":"string","enum":["invoice","delivery_note","cancellation"]},"locale":{"type":"string","enum":["en","de","fr","es"]},"requestKey":{"type":"string"},"referenceId":{"type":"string"},"deliveryIndex":{"type":"integer","minimum":0}})
        }
        _ => return None,
    })
}

/// Input properties of payment, developer, storefront and agent operations.
fn other_properties(name: &str) -> Value {
    match name {
        "merchant.payment.details"
        | "merchant.payment.instructions"
        | "checkout.payment.instructions" => json!({"id":{"type":"string"}}),
        "checkout.payment.method.revoke" => {
            json!({"id":{"type":"string"},"requestKey":{"type":"string"},"approve":{"type":"boolean"}})
        }
        "merchant.payment.onboarding" => {
            json!({"id":{"type":"string"},"operation":{"type":"string","enum":["start","status","disconnect"]},"channel":{"type":"string"},"environment":{"type":"string","enum":["sandbox","live","simulation","contract-fixture"]},"country":{"type":"string"},"requestKey":{"type":"string"},"approve":{"type":"boolean"}})
        }
        "merchant.payment" => {
            json!({"id":{"type":"string"},"operation":{"type":"string","enum":["capture","authorize","void","refund","reconcile","cancel"]},"amountMinor":{"type":"integer","minimum":1},"captureId":{"type":"string"},"finalCapture":{"type":"boolean"},"requestKey":{"type":"string"},"approve":{"type":"boolean"}})
        }
        "merchant.custom.types" => {
            json!({"resource":{"type":"string","enum":["product","variant","category","customer","cart","order","line-item"]}})
        }
        "merchant.custom.type.save" => {
            json!({"id":{"type":"string","maxLength":63},"definition":{"type":"object"},"revision":{"type":"integer","minimum":1}})
        }
        "merchant.custom.values" => {
            json!({"resource":{"type":"string","enum":["product","variant","category","customer","cart","order"]},"id":{"type":"string","maxLength":200}})
        }
        "merchant.custom.values.set" => {
            json!({"resource":{"type":"string","enum":["product","variant","category","customer","cart","order"]},"id":{"type":"string","maxLength":200},"lineItem":{"type":"string","maxLength":200},"type":{"type":["string","null"],"maxLength":63},"fields":{"type":"object"},"revision":{"type":"integer","minimum":0}})
        }
        "merchant.custom.search" => {
            json!({"resource":{"type":"string","enum":["product","variant","category","customer","cart","order"]},"type":{"type":"string","maxLength":63},"filter":{"type":"array","maxItems":4,"items":{"type":"object","properties":{"field":{"type":"string"},"value":{}},"required":["field","value"]}},"after":{"type":"string","maxLength":254},"limit":{"type":"integer","minimum":1,"maximum":200}})
        }
        "developer.archive" => {
            json!({"app":{"type":"string"},"archived":{"type":"boolean"},"approve":{"type":"boolean"}})
        }
        "developer.import" => {
            json!({"environment":{"type":"string"},"prompt":{"type":"string"},"summary":{"type":"object"},"manifest":{"type":"object"}})
        }
        "developer.stage" => {
            json!({"buildId":{"type":"string"},"digest":{"type":"string"},"approve":{"type":"boolean"}})
        }
        "developer.task" => {
            json!({"environment":{"type":"string"},"prompt":{"type":"string","maxLength":8000},"agent":{"type":"string"},"manifest":{"type":"object"},"context":{"type":"object","properties":{"view":{"type":"string"},"selected":{"type":"string"},"language":{"type":"string"},"channel":{"type":"string","enum":["*"]}},"required":["view","selected","language","channel"],"additionalProperties":false},"references":{"type":"object","properties":{"urls":{"type":"array","maxItems":3,"items":{"type":"string","maxLength":2000}},"images":{"type":"array","maxItems":2,"items":{"type":"string","maxLength":1400000}}},"additionalProperties":false}})
        }
        "catalog.search" => {
            json!({"query":{"type":"string","maxLength":200},"search":{"type":"string","maxLength":200},"category":{"type":"string","maxLength":100},"categoryId":{"type":"string","maxLength":100},"ids":{"type":"array","maxItems":500,"items":{"type":"string","minLength":1,"maxLength":200}},"after":{"type":"string","maxLength":200},"limit":{"type":"integer","minimum":1,"maximum":100}})
        }
        "knowledge.search" | "knowledge.external" => json!({"query":{"type":"string"}}),
        "cart.create" => json!({"session":{"type":"string"}}),
        "catalog.detail" => {
            json!({"productId":{"type":"string"},"after":{"type":"string","maxLength":200},"limit":{"type":"integer","minimum":1,"maximum":100}})
        }
        "checkout.select" => {
            json!({"revision":{"type":"integer"},"checkout":{"type":"object","properties":{"country":{"type":"string"},"shippingMethodId":{"type":"string"},"paymentMethodId":{"type":"string"},"customerEmail":{"type":["string","null"]},"address":{"type":["object","null"]},"billingAddress":{"type":["object","null"]},"billingAddressId":{"type":["string","null"]},"shippingAddressId":{"type":["string","null"]}},"additionalProperties":false}})
        }
        "cart.replace" => {
            json!({"revision":{"type":"integer"},"items":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"quantity":{"type":"integer","minimum":1}},"required":["id","quantity"]}}})
        }
        "checkout.complete" => json!({"idempotency_key":{"type":"string"}}),
        "offer.verify" => {
            json!({"payloadBase64":{"type":"string","maxLength":65536},"signature":{"type":"string","maxLength":256}})
        }
        "merchant.plan" => json!({"instruction":{"type":"string"}}),
        "merchant.apply" => json!({"task_id":{"type":"string"},"approve":{"type":"boolean"}}),
        _ => json!({}),
    }
}

/// The fields an operation cannot run without.
fn required(name: &str) -> Vec<&'static str> {
    match name {
        "merchant.delivery.split" => {
            vec!["id", "revision", "deliveryIndex", "positions", "requestKey"]
        }
        "merchant.company.save" => vec!["revision", "data"],
        "merchant.commerce.save" => vec!["revision", "data"],
        "merchant.commerce.dependencies" => vec!["area", "methodId"],
        "merchant.media.list" => vec!["productId"],
        "merchant.media.create" => vec!["productId", "revision", "mode", "prompt"],
        "merchant.media.detail" => vec!["id"],
        "merchant.media.apply" => vec!["id", "revision"],
        "merchant.translations.create" => vec!["targetLocale"],
        "merchant.translations.control" => vec!["id", "action"],
        "merchant.translations.apply" | "merchant.translations.detail" => vec!["id"],
        "merchant.product.create" => vec!["product"],
        "merchant.category.create" => vec!["category"],
        "merchant.category.save" => vec!["id", "category"],
        "automation.delete" => vec!["kind", "id", "revision"],
        "automation.dependencies" => vec!["kind", "id"],
        "automation.validate_flow" => vec!["id", "revision", "data"],
        "automation.save" => vec!["kind", "id", "revision", "data"],
        "automation.preview" | "automation.import" => vec!["condition"],
        "automation.compare_history" => vec!["ruleId", "revision", "flowId", "condition", "limit"],
        "merchant.customer.addresses" => vec!["id"],
        "merchant.customer.address.save" => vec!["id", "address"],
        "merchant.customer.address.delete" => vec!["id", "addressId", "revision"],
        "merchant.workflow.save" => vec!["revision", "data"],
        "merchant.product.content" | "merchant.product.assets" => vec!["id"],
        "merchant.product.save" => vec!["id", "product"],
        "merchant.asset.publish" => vec!["id", "digest", "public"],
        "merchant.customer" | "merchant.order" | "merchant.receipts" => vec!["id"],
        "merchant.customer.save" => vec!["id", "customer"],
        "merchant.order.transition" => vec!["id", "revision", "kind", "state"],
        "merchant.order.note" => vec!["id", "revision", "text"],
        "merchant.receipt.create" => vec!["id", "revision", "kind", "locale", "requestKey"],
        "merchant.payment.details"
        | "merchant.payment.instructions"
        | "checkout.payment.instructions" => vec!["id"],
        "checkout.payment.method.revoke" => vec!["id", "requestKey", "approve"],
        "merchant.payment" => vec!["id", "operation", "requestKey", "approve"],
        "merchant.custom.type.save" => vec!["definition"],
        "merchant.custom.values" => vec!["resource", "id"],
        "merchant.custom.values.set" => vec!["resource", "id", "type"],
        "merchant.custom.search" => vec!["resource", "type", "filter"],
        "developer.archive" => vec!["app", "archived", "approve"],
        "developer.import" => vec!["environment", "prompt", "summary", "manifest"],
        "developer.stage" => vec!["buildId", "digest", "approve"],
        "developer.task" => vec!["environment", "prompt", "agent"],
        "cart.replace" => vec!["revision", "items"],
        "offer.verify" => vec!["payloadBase64", "signature"],
        "catalog.detail" => vec!["productId"],
        "checkout.select" => vec!["revision", "checkout"],
        "checkout.complete" => vec!["idempotency_key"],
        "merchant.grid.plan" => vec!["entity", "instruction", "locale"],
        "merchant.plan" => vec!["instruction"],
        "merchant.apply" => vec!["task_id", "approve"],
        _ => vec![],
    }
}

pub(crate) fn input(name: &str) -> Value {
    if let Some(schema) = owned(name) {
        return schema;
    }
    let mut props = merchant_properties(name).unwrap_or_else(|| other_properties(name));
    // Cart tools also take the cart token as an argument for MCP clients without custom headers.
    if crate::agent_gateway::CART_TOOLS.contains(&name)
        && let Some(map) = props.as_object_mut()
    {
        map.insert(
            "cartToken".into(),
            crate::agent_gateway::cart_token_property(),
        );
    }
    let required = required(name);
    json!({"type":"object","properties":props,"required":required,"additionalProperties":false})
}
