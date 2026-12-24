//! The releases of the live shop for MCP. An agent reads which releases there were and what taking one back would do, and explains it; a person takes it back.
use super::Releases;
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::{RequestContext, Result, bad};
use veyndo_studio::service::staging;

const LIST: &str = "merchant.release.list";
const REVIEW: &str = "merchant.release.review_take_back";

pub(crate) const OPERATIONS: [(&str, &str); 2] = [
    (
        LIST,
        "List the recent releases of the live shop, newest first: what each one changed, who released it and whether it was taken back",
    ),
    (
        REVIEW,
        "Read what taking a release of the live shop back would do: what returns, what somebody changed since and has to decide, what is switched off, what stays and what it means for buyers. Writes nothing; a person takes the release back in Studio",
    ),
];

pub(crate) fn permission(name: &str) -> Option<&'static str> {
    [LIST, REVIEW]
        .contains(&name)
        .then_some("environments.manage")
}

pub(crate) fn schema(name: &str) -> Option<Value> {
    let (properties, required) = match name {
        LIST => (json!({}), json!([])),
        REVIEW => (
            json!({
                "id": {"type": "string", "minLength": 1, "maxLength": 100, "description": "The release."},
                "keep": {
                    "type": "array", "maxItems": 1000, "items": {"type": "string", "maxLength": 200},
                    "description": "Units that stay as they are now."
                },
                "decisions": {
                    "type": "object",
                    "description": "For units that were changed again since: `{unit: {revision: 0, decisions: {pointer: \"mine\" or \"ai\"}}}`. `mine` keeps what the shop has now, `ai` takes what it had before the release.",
                    "additionalProperties": {"type": "object"}
                },
                "apps": {
                    "type": "object",
                    "description": "Apps whose earlier version does not know every value: `back` deletes these values, `stay` keeps the app.",
                    "additionalProperties": {"type": "string", "enum": ["back", "stay"]}
                }
            }),
            json!(["id"]),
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
    if name == LIST {
        let live = staging::live(a, h).await?;
        // A release names the person who made it, and people belong to no shop.
        let releases = scoped(Scope::System, staging::history(a, h, &live)).await?;
        return Ok(json!({ "releases": releases }));
    }
    #[derive(Deserialize)]
    struct Named {
        id: String,
        #[serde(flatten)]
        ask: Map<String, Value>,
    }
    let named: Named = serde_json::from_value(v.clone()).map_err(|_| bad("Release required"))?;
    let ask = Value::Object(named.ask);
    staging::review_take_back(&Releases(a), h.clone(), named.id, ask).await
}
