//! The personal workspace and the saved views live in the studio component; the server registers their routes and lends them the catalogue and the state of its AI.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad};
use veyndo_studio::domain::saved_view::Page;
use veyndo_studio::http::workspace::{read, save, work};
use veyndo_studio::http::{saved_views, workspace};
use veyndo_studio::service::saved_views::Views;

/// The input of an operation of the workspace or its views.
pub(crate) fn schema(name: &str) -> Option<Value> {
    veyndo_studio::domain::workspace::schema(name).or_else(|| saved_views::schema(name))
}

/// Runs an operation of the workspace or its views.
pub(crate) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    if !saved_views::owns(name) {
        return workspace::invoke(a, h, name, v).await;
    }
    let catalog = axum::extract::FromRef::from_ref(a);
    let views = Views {
        catalog: &catalog,
        ai: a.models().inference.is_connected().await,
    };
    saved_views::invoke(&views, h, name, v).await
}

async fn answer(a: &App, h: &RequestContext, name: &str, v: Value) -> Result<Json<Value>> {
    Ok(Json(invoke(a, h, name, &v).await?))
}

/// The input of an operation with the id its path names.
fn named(id: String, fields: Value) -> Result<Value> {
    let Value::Object(mut fields) = fields else {
        return Err(bad("Invalid view"));
    };
    fields.insert("id".into(), id.into());
    Ok(fields.into())
}

/// `GET /api/studio/views`
async fn views(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    answer(&a, &h, "studio.workspace.views", json!({})).await
}

/// `GET /api/studio/views/sources`
async fn sources(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    answer(&a, &h, "studio.workspace.view.sources", json!({})).await
}

/// `GET /api/studio/views/{id}`: the view and one page of what it shows.
async fn view(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(page): Query<Page>,
) -> Result<Json<Value>> {
    let mut fields = Map::from_iter([
        ("zone".to_owned(), json!(page.zone)),
        ("after".to_owned(), json!(page.after)),
    ]);
    if let Some(limit) = page.limit {
        fields.insert("limit".into(), json!(limit));
    }
    let input = named(id, fields.into())?;
    answer(&a, &h, "studio.workspace.view.read", input).await
}

/// `POST /api/studio/views/preview`
async fn preview(
    State(a): State<App>,
    h: RequestContext,
    Json(draft): Json<Value>,
) -> Result<Json<Value>> {
    answer(&a, &h, "studio.workspace.view.preview", draft).await
}

/// `PUT /api/studio/views/{id}`
async fn keep(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(saved): Json<Value>,
) -> Result<Json<Value>> {
    answer(&a, &h, "studio.workspace.view.save", named(id, saved)?).await
}

/// The revision a view is removed at.
#[derive(Deserialize)]
struct Removal {
    revision: i64,
}

/// `DELETE /api/studio/views/{id}`
async fn remove(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(removal): Query<Removal>,
) -> Result<Json<Value>> {
    let input = named(id, json!({"revision": removal.revision}))?;
    answer(&a, &h, "studio.workspace.view.delete", input).await
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route("/api/studio/work", &[("GET", "read")], get(work))
        .secure_route(
            "/api/studio/workspace",
            &[("GET", "read"), ("PUT", "read")],
            get(read).put(save),
        )
        .secure_route("/api/studio/views", &[("GET", "read")], get(views))
        .secure_route(
            "/api/studio/views/sources",
            &[("GET", "read")],
            get(sources),
        )
        .secure_route(
            "/api/studio/views/preview",
            &[("POST", "read")],
            post(preview),
        )
        .secure_route(
            "/api/studio/views/{id}",
            &[("GET", "read"), ("PUT", "read"), ("DELETE", "read")],
            get(view).put(keep).delete(remove),
        )
}
