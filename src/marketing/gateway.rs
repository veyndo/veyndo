//! MCP automation tools call the same tenant-bound handlers and validators as HTTP; no separate mutation semantics.
use super::{catalog, flow_policy, lifecycle, routes, rule_history};
use crate::auth;
use crate::foundation::App;
use crate::foundation::merchant;
use axum::Json;
use axum::extract::Path;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_marketing::domain::configuration_kinds;
/// Discovery admits exactly the domain scopes used by the invoked native handlers.
pub(crate) fn capability_visible(h: &RequestContext, name: &str) -> bool {
    let any = |scopes: &[&str]| scopes.iter().any(|scope| auth::allowed(h, scope));
    match name {
        "automation.compare_history" => rule_history::visible(h),
        "automation.catalog" | "automation.preview" => auth::allowed(h, "automation.read"),
        "automation.import" | "automation.validate_flow" => auth::allowed(h, "automation.manage"),
        "automation.list" | "automation.dependencies" => any(&["automation.read", "channels.read"]),
        "automation.save" | "automation.delete" => any(&["automation.manage", "channels.manage"]),
        _ => false,
    }
}
/// The arguments an automation capability takes from its call: the rule or flow kind and ID, or a condition. A listed
/// definition names its ID the same way.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AutomationArgs {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    condition: Value,
}
pub(crate) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    merchant(a, h)?;
    let args: AutomationArgs = view(v);
    let kind = || args.kind.clone().ok_or(bad("Kind required"));
    let id = || args.id.clone().ok_or(bad("ID required"));
    let Json(value) = match name {
        "automation.compare_history" => {
            rule_history::compare(State(a.clone()), h.clone(), Json(v.clone())).await?
        }
        "automation.catalog" => catalog::catalog(State(a.core.clone()), h.clone()).await?,
        "automation.list" => {
            let Json(all) = routes::list(State(a.clone()), h.clone()).await?;
            Json(narrowed(all, args.kind.as_deref(), args.id.as_deref())?)
        }
        "automation.validate_flow" => {
            flow_policy::validate_draft(State(a.clone()), h.clone(), Path(id()?), Json(v.clone()))
                .await?
        }
        "automation.save" => {
            routes::save(
                State(a.clone()),
                h.clone(),
                Path((kind()?, id()?)),
                Json(v.clone()),
            )
            .await?
        }
        "automation.dependencies" => {
            lifecycle::dependencies(State(a.core.clone()), h.clone(), Path((kind()?, id()?)))
                .await?
        }
        "automation.delete" => {
            lifecycle::delete(
                State(a.core.clone()),
                h.clone(),
                Path((kind()?, id()?)),
                Json(v.clone()),
            )
            .await?
        }
        "automation.preview" => {
            routes::preview(State(a.clone()), h.clone(), Json(v.clone())).await?
        }
        "automation.import" => catalog::import(h.clone(), Json(args.condition.clone())).await?,
        _ => return Err(bad("Unknown automation capability")),
    };
    Ok(value)
}
/// One kind of definitions or a single definition, so that a reader with a bounded view can see it whole.
fn narrowed(all: Value, kind: Option<&str>, id: Option<&str>) -> Result<Value> {
    let Some(kind) = kind else {
        return if id.is_some() {
            Err(bad("Kind required"))
        } else {
            Ok(all)
        };
    };
    configuration_kinds::document(kind)?;
    let rows = all.get(kind).and_then(Value::as_array);
    let chosen: Vec<&Value> = rows
        .into_iter()
        .flatten()
        .filter(|row| id.is_none() || view::<AutomationArgs>(row).id.as_deref() == id)
        .collect();
    Ok(json!({ kind: chosen }))
}
#[cfg(test)]
mod tests {
    use super::narrowed;
    use serde_json::json;

    #[test]
    fn a_list_is_narrowed_to_one_kind_or_one_definition() {
        let all = json!({"flows":[{"id":"a"},{"id":"b"}],"rules":[{"id":"a"}],"jobs":[{"id":"j"}]});
        let of = |kind, id| narrowed(all.clone(), kind, id);
        assert_eq!(of(None, None).unwrap(), all);
        assert_eq!(
            of(Some("flows"), None).unwrap(),
            json!({"flows":[{"id":"a"},{"id":"b"}]})
        );
        assert_eq!(
            of(Some("flows"), Some("b")).unwrap(),
            json!({"flows":[{"id":"b"}]})
        );
        assert_eq!(of(Some("rules"), Some("b")).unwrap(), json!({"rules":[]}));
        // An ID alone names no definition, and jobs are not definitions.
        assert!(of(None, Some("a")).is_err() && of(Some("jobs"), None).is_err());
    }
}
