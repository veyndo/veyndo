//! Entry points of category writes for capabilities, imports and history; the rules and storage are owned by the catalog component.
use crate::apps;
use crate::foundation::App;
use axum::Json;
use axum::extract::FromRef;
use axum::extract::Path;
use axum::extract::State;
use serde_json::Value;
use uuid::Uuid;
use veyndo_catalog::ports::Catalog;
use veyndo_catalog::service::categories as service;
use veyndo_catalog::types::category::TreeQuery;
pub(crate) use veyndo_catalog::types::category::input_schema;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;

/// The merchant tree for capabilities and agents; the arguments are the bounded read of the HTTP list.
pub(crate) async fn list(
    State(a): State<App>,
    h: RequestContext,
    query: TreeQuery,
) -> Result<Json<Value>> {
    veyndo_catalog::http::categories::list(
        State(Catalog::from_ref(&a)),
        h,
        axum::extract::Query(query),
    )
    .await
}
pub(crate) async fn import(a: App, h: RequestContext, id: String, v: Value) -> Result<Json<Value>> {
    Ok(Json(
        service::write(&Catalog::from_ref(&a), &h, &id, v, true).await?,
    ))
}
pub(crate) async fn create(
    State(a): State<App>,
    h: RequestContext,
    Json(mut v): Json<Value>,
) -> Result<Json<Value>> {
    let id = match v.get("id") {
        None | Some(Value::Null) => Uuid::new_v4().to_string(),
        Some(Value::String(id)) if apps::identifier(id) || Uuid::parse_str(id).is_ok() => {
            id.clone()
        }
        _ => return Err(bad("Invalid category ID")),
    };
    v.as_object_mut()
        .ok_or(bad("Invalid category edit"))?
        .remove("id");
    import(a, h, id, v).await
}
pub(crate) async fn save(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    veyndo_catalog::http::categories::save(State(Catalog::from_ref(&a)), h, Path(id), Json(v)).await
}
