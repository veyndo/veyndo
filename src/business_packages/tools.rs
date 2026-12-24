//! The operations of business packages for MCP. An agent reads what would leave or arrive; whoever exports or imports has
//! the right to manage private environments and states the digest that was looked at.
use super::{export, import, review};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result, bad};

const PREVIEW: &str = "merchant.package.preview";
const EXPORT: &str = "merchant.package.export";
const REVIEW: &str = "merchant.package.review";
const IMPORT: &str = "merchant.package.import";

pub(crate) const OPERATIONS: [(&str, &str); 4] = [
    (
        PREVIEW,
        "Read what would leave this shop when its business is packed for another installation: every unit with the fields that wait for a decision, the inputs the other shop states and what stays",
    ),
    (
        EXPORT,
        "Pack the business of this shop as readable files after the preview with this digest was approved; the publisher signs them outside the server",
    ),
    (
        REVIEW,
        "Check a signed business package against a private environment: what arrives, what the shop changed since the version it has, every place that waits for a choice, every permission, price, address, statement of an app contract and page source to approve, the inputs to state and every reason against it. Writes nothing",
    ),
    (
        IMPORT,
        "Import a reviewed business package, the first or a later version, into a private environment with the approved permissions, prices, addresses, contract statements and page sources and the choice of a person at every place that waits; the live shop changes only with a release",
    ),
];

pub(crate) fn owns(name: &str) -> bool {
    OPERATIONS.iter().any(|(operation, _)| *operation == name)
}

pub(crate) fn permission(name: &str) -> Option<&'static str> {
    owns(name).then_some("environments.manage")
}

pub(crate) fn schema(name: &str) -> Option<Value> {
    let texts =
        json!({"type": "array", "maxItems": 2000, "items": {"type": "string", "maxLength": 200}});
    let digest = json!({"type": "string", "minLength": 64, "maxLength": 64});
    let locales =
        json!({"type": "object", "additionalProperties": {"type": "string", "maxLength": 160}});
    let business = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["publisher", "name"],
        "properties": {
            "publisher": {"type": "string", "maxLength": 64},
            "name": {"type": "string", "maxLength": 64},
            "version": {"type": "string", "maxLength": 64},
            "card": {
                "type": "object",
                "additionalProperties": false,
                "required": ["title", "license"],
                "properties": {"title": locales, "description": locales, "license": {"type": "string", "maxLength": 60}}
            },
            "with": texts,
            "without": texts,
            "together": {"type": "array", "maxItems": 2, "items": {"type": "string", "enum": ["freeText", "terms"]}},
            "decisions": {
                "type": "object",
                "description": "The decisions about single places by unit key, each with the pointer and reason of a finding.",
                "additionalProperties": {"type": "array", "items": {"type": "object"}}
            }
        }
    });
    let files = json!({
        "type": "object",
        "description": "The files of the package by their path inside it.",
        "additionalProperties": {"type": "string"}
    });
    let id = json!({"type": "string", "minLength": 1, "maxLength": 100, "description": "The private environment."});
    let approve = json!({"type": "boolean"});
    let inputs =
        json!({"type": "object", "additionalProperties": {"type": "string", "maxLength": 1000}});
    let decisions = json!({
        "type": "object",
        "description": "The choice of a person for units that wait: `{unit: {revision: 0, decisions: {pointer: \"mine\" or \"ai\"}}}`. `mine` keeps what the shop has, `ai` takes what the publisher signed.",
        "additionalProperties": {"type": "object"}
    });
    let keep = json!({
        "type": "array", "maxItems": 2000, "items": {"type": "string", "maxLength": 200},
        "description": "Units that stay as they are in the shop."
    });
    let (properties, required) = match name {
        PREVIEW => (json!({"business": business}), json!(["business"])),
        EXPORT => (
            json!({"business": business, "digest": digest, "approve": approve}),
            json!(["business", "digest", "approve"]),
        ),
        REVIEW => (
            json!({"id": id, "files": files, "inputs": inputs, "decisions": decisions, "keep": keep}),
            json!(["id", "files"]),
        ),
        IMPORT => (
            json!({
                "id": id, "files": files, "digest": digest, "approve": approve,
                "approved": {"type": "array", "items": digest, "description": "The ids of the permissions, prices, addresses, contract statements and page sources that were approved."},
                "inputs": inputs,
                "upgrade": {"type": "string", "minLength": 64, "maxLength": 64, "description": "`upgrade.digest` of the review with the same choices, needed when the shop has something the package meets."},
                "decisions": decisions, "keep": keep
            }),
            json!(["id", "files", "digest", "approve"]),
        ),
        _ => return None,
    };
    Some(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
        "required": required
    }))
}

pub(crate) async fn call(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    struct Placed {
        id: String,
        #[serde(flatten)]
        rest: serde_json::Map<String, Value>,
    }
    let placed = || -> Result<(String, Value)> {
        let placed: Placed =
            serde_json::from_value(v.clone()).map_err(|_| bad("Environment required"))?;
        Ok((placed.id, Value::Object(placed.rest)))
    };
    match name {
        PREVIEW => {
            let business = v.get("business").cloned().unwrap_or_default();
            export::preview_of(a, h, business).await
        }
        EXPORT => export::export_of(a, h, v.clone()).await,
        REVIEW => {
            let (id, rest) = placed()?;
            review::review_of(a, h, &id, rest).await
        }
        IMPORT => {
            let (id, rest) = placed()?;
            import::import_of(a, h, &id, rest).await
        }
        _ => Err(bad("Unknown operation")),
    }
}
