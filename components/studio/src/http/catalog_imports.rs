//! Staged catalogue import transport: create a job, upload rows in chunks, start validation, approve publication, cancel, and read progress and the error report of the owning shop.
use crate::service::catalog_import::UPLOAD_LIMIT;
use crate::store::catalog_imports::{self as db, Job};
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, uid};
use veyndo_identity::{merchant, permit};

fn view(j: &Job) -> Value {
    json!({"id":j.id,"state":j.state,"source":j.source,"rows":{"total":j.rows_total,"valid":j.rows_valid,"invalid":j.rows_invalid,"published":j.rows_published},"error":j.error,"createdAt":j.created_at,"updatedAt":j.updated_at,"finishedAt":j.finished_at,"approvedBy":j.approved_by})
}

fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "Import unavailable".into())
}

async fn current(a: &State, t: &str, id: &str) -> Result<Json<Value>> {
    let job = db::get(a, t, id).await?.ok_or_else(missing)?;
    Ok(Json(view(&job)))
}

/// A new import job.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct NewImport {
    source: Option<String>,
}

/// Creates an empty import job that accepts rows.
pub async fn create(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<NewImport>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    let t = merchant(&h)?;
    if v.source.as_ref().is_some_and(|s| s.len() > 200) {
        return Err(bad("Import source name exceeds 200 characters"));
    }
    let id = uid();
    db::create(
        &a,
        &t,
        &id,
        v.source.as_deref(),
        h.principal.user.as_deref(),
    )
    .await?;
    current(&a, &t, &id).await
}

/// The shop's newest imports and the row limit of one import.
pub async fn list(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    let t = merchant(&h)?;
    let jobs = db::recent(&a, &t).await?;
    let limit = veyndo_core::store::resource_limits::import_rows(&a.db, &t).await?;
    Ok(Json(
        json!({"elements":jobs.iter().map(view).collect::<Vec<_>>(),"rowLimit":limit,"uploadChunk":UPLOAD_LIMIT}),
    ))
}

/// One import with its progress.
pub async fn get(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    let t = merchant(&h)?;
    current(&a, &t, &id).await
}

/// A chunk of rows: product editor documents numbered from `offset`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chunk {
    offset: i32,
    rows: Vec<Value>,
}

/// Stages a chunk of rows; uploading the same row number again replaces it.
pub async fn rows(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(chunk): Json<Chunk>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    let t = merchant(&h)?;
    if chunk.offset < 0 || chunk.rows.is_empty() || chunk.rows.len() > UPLOAD_LIMIT {
        return Err(bad("Upload 1 to 1000 rows from a non-negative offset"));
    }
    let limit = veyndo_core::store::resource_limits::import_rows(&a.db, &t).await?;
    if chunk
        .offset
        .checked_add(chunk.rows.len() as i32)
        .is_none_or(|end| i64::from(end) > limit)
    {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("This shop's imports hold at most {limit} rows"),
        ));
    }
    let mut staged = Vec::with_capacity(chunk.rows.len());
    for (i, row) in chunk.rows.into_iter().enumerate() {
        if !row.is_object() || row.to_string().len() > 64 * 1024 {
            return Err(bad("Each row must be a product object of at most 64 KiB"));
        }
        let text = |pointer: &str| {
            row.pointer(pointer)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        staged.push(json!({"row_no":chunk.offset+i as i32,"product_id":text("/id"),"product_number":text("/catalog/productNumber"),"parent_id":text("/catalog/parentId"),"payload":row}));
    }
    db::stage(&a, &t, &id, &json!(staged))
        .await?
        .ok_or_else(|| conflict("Rows can only be added while the import is uploading"))?;
    current(&a, &t, &id).await
}

/// Starts validating the uploaded rows.
pub async fn validate(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    let t = merchant(&h)?;
    db::get(&a, &t, &id).await?.ok_or_else(missing)?;
    if !db::transition(&a, &t, &id, &["uploading"], "validating", None).await? {
        return Err(conflict(
            "Only an uploading import with rows can be validated",
        ));
    }
    current(&a, &t, &id).await
}

/// An explicit approval to publish the valid rows.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct PublishApproval {
    approve: bool,
}

/// Publishes the valid rows of a prepared import; invalid rows stay in the error report.
pub async fn publish(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<PublishApproval>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    let t = merchant(&h)?;
    if !v.approve {
        return Err(bad(
            "Review the validation result and explicitly approve the import",
        ));
    }
    db::get(&a, &t, &id).await?.ok_or_else(missing)?;
    let user = h.principal.user.clone();
    if !db::transition(&a, &t, &id, &["prepared"], "publishing", user.as_deref()).await? {
        return Err(conflict("Only a validated import can be published"));
    }
    current(&a, &t, &id).await
}

/// Stops an unfinished import; rows published before stay.
pub async fn cancel(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.write")?;
    let t = merchant(&h)?;
    db::get(&a, &t, &id).await?.ok_or_else(missing)?;
    if !db::transition(
        &a,
        &t,
        &id,
        &["uploading", "validating", "prepared", "publishing"],
        "cancelled",
        None,
    )
    .await?
    {
        return Err(conflict("The import already finished"));
    }
    current(&a, &t, &id).await
}

/// Where an error report page continues.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct After {
    after: Option<i32>,
}

/// Up to 100 rejected rows with their errors, by row number.
pub async fn errors(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(p): Query<After>,
) -> Result<Json<Value>> {
    permit(&h, "catalog.read")?;
    let t = merchant(&h)?;
    db::get(&a, &t, &id).await?.ok_or_else(missing)?;
    let rows = db::rejected(&a, &t, &id, p.after.unwrap_or(-1)).await?;
    let next = (rows.len() == 100)
        .then(|| rows.last().map(|r| r.row_no))
        .flatten();
    Ok(Json(
        json!({"elements":rows.iter().map(|r|json!({"row":r.row_no,"productId":r.product_id,"productNumber":r.product_number,"errors":r.errors})).collect::<Vec<_>>(),"nextCursor":next}),
    ))
}
