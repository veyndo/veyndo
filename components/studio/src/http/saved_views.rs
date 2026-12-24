//! Saved Studio views over HTTP and MCP: one personal session, one resolution of the rights for every operation.
use super::workspace::identity;
use crate::service::saved_views::{Person, Views};
use serde_json::{Value, json};
use veyndo_core::store::environments;
use veyndo_core::{RequestContext, Result};

/// The operations a view is listed, read, changed and removed with.
pub const OPERATIONS: [(&str, &str); 6] = [
    (
        "studio.workspace.views",
        "List the saved views of the person and those shared with their role",
    ),
    (
        "studio.workspace.view.sources",
        "Read the lists, filters, columns, orders and steps the person can put into a saved view",
    ),
    (
        "studio.workspace.view.read",
        "Open a saved view: its records with the steps the person may take, and every part that is lost with its reason",
    ),
    (
        "studio.workspace.view.preview",
        "Read what a view definition would show, without saving it",
    ),
    (
        "studio.workspace.view.save",
        "Save a view of a list for the person, or share it with a role",
    ),
    ("studio.workspace.view.delete", "Remove a saved view"),
];

/// Whether an operation is one of the saved views.
pub fn owns(name: &str) -> bool {
    OPERATIONS.iter().any(|(operation, _)| *operation == name)
}

/// Runs one operation for the person of the session.
pub async fn invoke(views: &Views<'_>, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    let a = &views.catalog.core;
    let (tenant, user) = identity(a, h).await?;
    let live = environments::parent(a, &tenant).await?;
    let person = Person {
        h,
        tenant: &tenant,
        home: live.as_deref().unwrap_or(&tenant),
        user: &user,
    };
    views.invoke(&person, name, v).await
}

/// The input of an operation.
pub fn schema(name: &str) -> Option<Value> {
    let page = json!({
        "zone": {"type": "string", "maxLength": 60, "description": "The IANA time zone whose days the view counts; UTC without one."},
        "after": {"type": "string", "maxLength": 400, "description": "The nextCursor of the page before."},
        "limit": {"type": "integer", "minimum": 1, "maximum": 100}
    });
    let with_page = |mut fields: Value| {
        if let (Some(fields), Some(page)) = (fields.as_object_mut(), page.as_object()) {
            fields.extend(page.clone());
        }
        fields
    };
    let id = json!({"type": "string", "minLength": 1, "maxLength": 63});
    let (properties, required): (Value, &[&str]) = match name {
        "studio.workspace.views" | "studio.workspace.view.sources" => (json!({}), &[]),
        "studio.workspace.view.read" => (with_page(json!({"id": id})), &["id"]),
        "studio.workspace.view.preview" => (
            with_page(json!({"definition": definition()})),
            &["definition"],
        ),
        "studio.workspace.view.save" => (
            json!({
                "id": id,
                "revision": {"type": "integer", "minimum": 0, "description": "0 for a new view, otherwise the revision it was read at."},
                "titles": {"type": "object", "additionalProperties": {"type": "string", "maxLength": 120}, "description": "The title in one or more content languages of the shop."},
                "definition": definition(),
                "sharedRole": {"type": ["string", "null"], "maxLength": 63, "description": "The role that sees the view too; needs team.manage."}
            }),
            &["id", "revision", "titles", "definition"],
        ),
        "studio.workspace.view.delete" => (
            json!({"id": id, "revision": {"type": "integer", "minimum": 1}}),
            &["id", "revision"],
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

/// A definition as it is saved; the names are those `studio.workspace.view.sources` offers.
fn definition() -> Value {
    let names =
        json!({"type": "array", "maxItems": 24, "items": {"type": "string", "maxLength": 200}});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["source", "columns"],
        "properties": {
            "source": {"type": "string", "maxLength": 63},
            "filter": {"type": "object"},
            "columns": names,
            "order": {
                "type": "object",
                "additionalProperties": false,
                "required": ["by"],
                "properties": {
                    "by": {"type": "string", "maxLength": 63},
                    "direction": {"type": "string", "enum": ["asc", "desc"]}
                }
            },
            "actions": names
        }
    })
}
