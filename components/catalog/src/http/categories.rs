//! Merchant category tree (list, save) and the public navigation.
use crate::ports::Catalog;
use crate::service::{categories, navigation as public};
use crate::types::category::{NavigationQuery, TreeQuery};
use axum::Json;
use axum::extract::{Path, Query, State};
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result};

/// The merchant tree: a bounded part (`parentId`, `search`, `ids`, `pathOf`) or, without any,
/// the whole tree of a shop within the interactive limit (`complete: true`).
pub async fn list(
    State(c): State<Catalog>,
    h: RequestContext,
    Query(query): Query<TreeQuery>,
) -> Result<Json<Value>> {
    if let Some((main, nodes, next)) = categories::read(&c, &h, query).await? {
        return Ok(Json(
            json!({"mainLocale":main,"elements":nodes,"nextCursor":next,"complete":false}),
        ));
    }
    let (main, tree) = categories::list(&c, &h).await?;
    Ok(Json(
        json!({"mainLocale":main,"elements":tree,"complete":true}),
    ))
}

pub async fn save(
    State(c): State<Catalog>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(categories::write(&c, &h, &id, v, false).await?))
}

/// The storefront navigation of the visitor's sales channel and language.
pub async fn navigation(
    State(c): State<Catalog>,
    h: RequestContext,
    Query(query): Query<NavigationQuery>,
) -> Result<Json<Value>> {
    Ok(Json(public::list(&c, &h, query).await?))
}
