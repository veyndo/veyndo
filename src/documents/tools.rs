//! Knowledge workspace/source MCP tools delegate to the same authorized HTTP operations and schemas.
use super::{domain_search, ingest, lifecycle, preview, product_knowledge, publish};
use crate::foundation::App;
use axum::Json;
use axum::extract::Path;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
pub(crate) fn knowledge_schema(name: &str) -> Option<Value> {
    let props = match name {
        "knowledge.workspace" => {
            json!({"after":{"type":"string"},"query":{"type":"string","maxLength":200},"archived":{"type":"boolean"},"kind":{"type":"string"}})
        }
        "knowledge.preview" => {
            json!({"query":{"type":"string","minLength":1,"maxLength":2000},"audience":{"type":"string","enum":["customer","merchant"]},"productId":{"type":"string"}})
        }
        "knowledge.domain.search" => {
            json!({"domain":{"type":"string","enum":["enterprise","business_model","software_architecture","experience"]},"query":{"type":"string","minLength":1,"maxLength":2000}})
        }
        "knowledge.product" | "knowledge.source.detail" => json!({"id":{"type":"string"}}),
        "knowledge.source.create" | "knowledge.source.edit" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":1},"title":{"type":"string","maxLength":200},"content":{"type":"string","maxLength":100000},"productId":{"type":["string","null"]},"kind":{"type":"string","enum":["document","datasheet","manual","care","faq","shipping","returns","warranty","brand","guidance"]},"locale":{"type":"string"},"translations":{"type":"object","additionalProperties":{"type":"object","properties":{"title":{"type":["string","null"]},"content":{"type":["string","null"]}},"additionalProperties":false}}})
        }
        "knowledge.source.visibility" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":1},"visibility":{"type":"string","enum":["private","public"]},"approve":{"type":"boolean"}})
        }
        "knowledge.source.archive" => {
            json!({"id":{"type":"string"},"revision":{"type":"integer","minimum":1},"archived":{"type":"boolean"},"approve":{"type":"boolean"}})
        }
        _ => return None,
    };
    Some(json!({"type":"object","properties":props,"additionalProperties":false}))
}
/// The JSON fields `knowledge_invoke` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct KnowledgeInvokeInput {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

pub(crate) async fn knowledge_invoke(
    a: &App,
    h: &RequestContext,
    name: &str,
    v: &Value,
) -> Result<Value> {
    let input: KnowledgeInvokeInput = view(v);
    let id = || {
        input
            .id
            .as_deref()
            .map(String::from)
            .ok_or(bad("Source ID required"))
    };
    let Json(result) = match name {
        "knowledge.workspace" => {
            veyndo_intelligence::http::workspace::workspace(
                State(a.core.clone()),
                h.clone(),
                axum::extract::Query(
                    serde_json::from_value(v.clone())
                        .map_err(|_| bad("Invalid knowledge filter"))?,
                ),
            )
            .await?
        }
        "knowledge.preview" => {
            preview::preview(State(a.clone()), h.clone(), Json(v.clone())).await?
        }
        "knowledge.domain.search" => {
            domain_search::search(State(a.clone()), h.clone(), Json(v.clone())).await?
        }
        "knowledge.product" => {
            product_knowledge::product_knowledge(State(a.clone()), h.clone(), Path(id()?)).await?
        }
        "knowledge.source.detail" => {
            lifecycle::detail(State(a.clone()), h.clone(), Path(id()?)).await?
        }
        "knowledge.source.create" | "knowledge.source.edit" => {
            let mut data = v.clone();
            if let Some(o) = data.as_object_mut() {
                o.remove("id");
            }
            if name.ends_with("create") {
                ingest(State(a.core.clone()), h.clone(), Json(data)).await?
            } else {
                lifecycle::edit(State(a.clone()), h.clone(), Path(id()?), Json(data)).await?
            }
        }
        "knowledge.source.visibility" => {
            publish(
                State(a.core.clone()),
                h.clone(),
                Path(id()?),
                Json(v.clone()),
            )
            .await?
        }
        "knowledge.source.archive" => {
            lifecycle::lifecycle(State(a.clone()), h.clone(), Path(id()?), Json(v.clone())).await?
        }
        _ => return Err(bad("Unknown knowledge tool")),
    };
    Ok(result)
}
