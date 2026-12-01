//! Product feed endpoints: feed list and editor, item preview with validation, per-product decisions, delta/full export, publication trigger, URL rotation, reviewed enrichment and the signed public feed file.
use crate::service::feeds;
use crate::types::feeds::{FeedInput, ProductDecision};
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::{RequestContext, Result, State};
use veyndo_identity::{merchant, permit};

/// `GET /api/merchant/feeds`
pub async fn list(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    Ok(Json(feeds::list(&a, &merchant(&h)?).await?))
}

/// `POST /api/merchant/feeds`
pub async fn create(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(input): Json<FeedInput>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(feeds::save(&a, &merchant(&h)?, None, input).await?))
}

/// `GET /api/merchant/feeds/{id}`
pub async fn detail(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    Ok(Json(feeds::detail(&a, &merchant(&h)?, &id).await?))
}

/// `PUT /api/merchant/feeds/{id}`
pub async fn save(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<FeedInput>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(
        feeds::save(&a, &merchant(&h)?, Some(&id), input).await?,
    ))
}

/// The revision a deletion was made against.
#[derive(Deserialize)]
pub struct Revision {
    revision: i64,
}

/// `DELETE /api/merchant/feeds/{id}?revision=`
pub async fn remove(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<Revision>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    feeds::remove(&a, &merchant(&h)?, &id, q.revision).await?;
    Ok(Json(serde_json::json!({"deleted": true})))
}

/// Paging and filters of the item preview.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ItemQuery {
    cursor: String,
    problems: bool,
    search: String,
}

/// `GET /api/merchant/feeds/{id}/items?cursor=&problems=&search=`
pub async fn items(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<ItemQuery>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    if q.search.len() > 200 || q.cursor.len() > 200 {
        return Err(veyndo_core::bad("Search or cursor too long"));
    }
    Ok(Json(
        feeds::items(&a, &merchant(&h)?, &id, &q.cursor, q.problems, &q.search).await?,
    ))
}

/// Products whose decisions the editor reads.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ProductsQuery {
    ids: String,
}

/// `GET /api/merchant/feeds/{id}/products?ids=a,b`
pub async fn decisions(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<ProductsQuery>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    let ids = q
        .ids
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .take(100)
        .collect::<Vec<_>>();
    Ok(Json(feeds::decisions(&a, &merchant(&h)?, &id, &ids).await?))
}

/// Per-product decisions sent together.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionsInput {
    decisions: Vec<ProductDecision>,
}

/// `PUT /api/merchant/feeds/{id}/products`
pub async fn decide(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<DecisionsInput>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(
        feeds::decide(&a, &merchant(&h)?, &id, input.decisions).await?,
    ))
}

/// The sequence number a delta export continues after; 0 asks for a full export.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ExportQuery {
    since: i64,
}

/// `GET /api/merchant/feeds/{id}/export?since=`
pub async fn export(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<ExportQuery>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    Ok(Json(feeds::export(&a, &merchant(&h)?, &id, q.since).await?))
}

/// Whether a publication restarts in full.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SyncInput {
    full: bool,
}

/// `POST /api/merchant/feeds/{id}/sync`
pub async fn sync(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<SyncInput>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(
        feeds::sync(&a, &merchant(&h)?, &id, input.full).await?,
    ))
}

/// `POST /api/merchant/feeds/{id}/rotate`
pub async fn rotate(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(feeds::rotate(&a, &merchant(&h)?, &id).await?))
}

/// Products to enrich and the model choice (`{"provider": …, "model": …}`, optional).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnrichInput {
    product_ids: Vec<String>,
    #[serde(default)]
    inference: Value,
}

/// `POST /api/merchant/feeds/{id}/enrich`
pub async fn enrich(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<EnrichInput>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(
        feeds::enrich(&a, &merchant(&h)?, &id, input.product_ids, input.inference).await?,
    ))
}

/// `GET /api/merchant/feeds/{id}/suggestions`
pub async fn suggestions(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    Ok(Json(feeds::suggestions(&a, &merchant(&h)?, &id).await?))
}

/// One reviewed suggestion.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuggestionDecision {
    product_id: String,
    field: String,
    approve: bool,
}

/// `PUT /api/merchant/feeds/{id}/suggestions`
pub async fn decide_suggestion(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<SuggestionDecision>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    Ok(Json(
        feeds::decide_suggestion(
            &a,
            &merchant(&h)?,
            &id,
            &input.product_id,
            &input.field,
            input.approve,
        )
        .await?,
    ))
}

/// `GET /feeds/{tenant}/{id}/{token}`: the signed file a pulling surface fetches. The shop comes
/// from the path; every read runs in that shop's scope and the signature is checked first.
pub async fn file(
    Shared(a): Shared<State>,
    Path((tenant, id, token)): Path<(String, String, String)>,
) -> Response {
    let scope = veyndo_runtime::tenant_scope::Scope::Tenant(tenant.clone());
    let result = veyndo_runtime::tenant_scope::scoped(scope, async {
        feeds::file(&a, &tenant, &id, &token).await
    })
    .await;
    match result {
        Ok((content_type, body)) => (
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, "private, max-age=300".to_owned()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            ],
            body,
        )
            .into_response(),
        Err(e) => e.into_response(),
    }
}
