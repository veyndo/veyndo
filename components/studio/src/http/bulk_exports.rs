//! Bulk export API: create an NDJSON or CSV job for a resource (optionally narrowed by an indexed custom-field filter), list and read its progress, cancel it and stream its committed chunks once completed. Rights are checked at creation, before every batch and at download.
use crate::service::bulk_export::{MAX_ACTIVE, RESOURCES, custom_resource, permitted, rights};
use crate::store::bulk_exports::{self as jobs, Export, New};
use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::shop_scope::header as context_header;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, uid};
use veyndo_identity::{merchant, permit};
use veyndo_runtime::tenant_scope::{self, current};

/// An export request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportRequest {
    pub resource: String,
    #[serde(default = "ndjson")]
    pub format: String,
    #[serde(default)]
    pub custom_type: Option<String>,
    /// `[{"field","value"}]` on indexed fields of `customType`.
    #[serde(default)]
    pub custom_filter: Option<Value>,
}
fn ndjson() -> String {
    "ndjson".into()
}

fn view(e: &Export) -> Value {
    json!({"id": e.id, "resource": e.resource, "format": e.format, "state": e.state, "createdBy": e.actor,
        "filter": e.filter, "rowsWritten": e.rows_written, "chunks": e.chunks, "bytes": e.bytes, "error": e.error,
        "createdAt": e.created_at, "updatedAt": e.updated_at, "finishedAt": e.finished_at, "expiresAt": e.expires_at,
        "download": (e.state == "completed").then(|| format!("/api/merchant/exports/{}/download", e.id))})
}

fn allowed(h: &RequestContext, resource: &str) -> Result<()> {
    for r in rights(resource) {
        permit(h, r).map_err(|_| {
            Error(
                StatusCode::FORBIDDEN,
                format!("Exporting {resource} requires {r}"),
            )
        })?;
    }
    Ok(())
}

fn not_found() -> Error {
    Error(StatusCode::NOT_FOUND, "Export not found".into())
}

pub async fn create(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Json(input): Json<ExportRequest>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let actor = context_header(&h, "x-rac-user")
        .filter(|u| *u != "bootstrap")
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "A member account is required for exports".into(),
        ))?
        .to_owned();
    if !RESOURCES.contains(&input.resource.as_str()) {
        return Err(bad(format!(
            "Unknown export resource; use one of {}",
            RESOURCES.join(", ")
        )));
    }
    if !["ndjson", "csv"].contains(&input.format.as_str()) {
        return Err(bad("Export format must be ndjson or csv"));
    }
    allowed(&h, &input.resource)?;
    let mut tx = a.db.begin().await?;
    let filter = match (&input.custom_type, &input.custom_filter) {
        (Some(ty), Some(f)) => {
            let doc = veyndo_core::store::custom_types::admit_filter(
                &mut tx,
                &t,
                custom_resource(&input.resource),
                ty,
                &f.to_string(),
            )
            .await?;
            json!({"customType": ty, "customFilter": f, "custom": doc})
        }
        (None, None) => json!({}),
        _ => return Err(bad("customType and customFilter go together")),
    };
    veyndo_core::store::tenants::lock(&mut *tx, &t).await?;
    if jobs::active(&mut tx, &t).await? >= MAX_ACTIVE {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            format!("At most {MAX_ACTIVE} exports may run at once"),
        ));
    }
    let id = format!("ex_{}", uid());
    jobs::insert(
        &mut tx,
        New {
            tenant: &t,
            id: &id,
            resource: &input.resource,
            format: &input.format,
            actor: &actor,
            filter: &filter,
        },
    )
    .await?;
    let e = jobs::get(&mut tx, &t, &id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(Json(view(&e)))
}

pub async fn list(State(a): State<veyndo_core::State>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    let rows = jobs::list(&mut tx, &t).await?;
    Ok(Json(
        json!({"elements": rows.iter().filter(|e| allowed(&h, &e.resource).is_ok()).map(view).collect::<Vec<_>>()}),
    ))
}

pub async fn detail(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    let e = jobs::get(&mut tx, &t, &id).await?.ok_or_else(not_found)?;
    allowed(&h, &e.resource)?;
    Ok(Json(view(&e)))
}

pub async fn cancel(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    let e = jobs::get(&mut tx, &t, &id).await?.ok_or_else(not_found)?;
    allowed(&h, &e.resource)?;
    let cancelled = jobs::cancel(&mut tx, &t, &id).await?;
    tx.commit().await?;
    Ok(Json(json!({"cancelled": cancelled})))
}

/// Streams the chunks of a completed export in order, twenty per database read, in the request's shop scope.
pub async fn download(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Response> {
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    let e = jobs::get(&mut tx, &t, &id).await?.ok_or_else(not_found)?;
    allowed(&h, &e.resource)?;
    // The creator's current rights gate the download too, not only the caller's.
    if !permitted(&mut tx, &t, &e.actor, &e.resource).await? {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "The export's creator no longer holds the rights to read this resource".into(),
        ));
    }
    if e.state != "completed" {
        return Err(conflict("Export is not completed"));
    }
    drop(tx);
    let scope = current();
    let stream = futures_util::stream::unfold(Some(-1i32), move |after| {
        let (a, t, id, scope) = (a.clone(), t.clone(), id.clone(), scope.clone());
        async move {
            let after = after?;
            let read = tenant_scope::scoped(scope, async {
                let mut tx = a.db.begin().await?;
                jobs::chunks(&mut tx, &t, &id, after, 20).await
            })
            .await;
            match read {
                Ok(rows) if rows.is_empty() => None,
                Ok(rows) => {
                    let last = rows.last().map(|(s, _)| *s);
                    let body: String = rows.into_iter().map(|(_, b)| b).collect();
                    Some((Ok::<_, std::io::Error>(body), last))
                }
                Err(_) => Some((
                    Err(std::io::Error::other("Export stream interrupted")),
                    None,
                )),
            }
        }
    });
    let mut r = Body::from_stream(stream).into_response();
    let (kind, ext) = if e.format == "csv" {
        ("text/csv; charset=utf-8", "csv")
    } else {
        ("application/x-ndjson", "ndjson")
    };
    let headers = r.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"{}-{}.{ext}\"",
        e.resource, e.id
    )) {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(r)
}
