//! What the owner of a leaving shop does, and what the merchants of an arrived shop still have to connect.
use super::leave::{self, Start};
use super::report::{Shown, shown};
use crate::foundation::App;
use crate::store::move_rows as rows;
use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::tenant;
use veyndo_core::store::shop_moves::{self as moves, IN, Move, OUT};
use veyndo_core::{Error, Result, bad, conflict};
use veyndo_identity::http::mfa;

/// The shop and the person, when it is its owner in a session of their own.
async fn owner(a: &App, h: &RequestContext) -> Result<(String, String)> {
    let shop = tenant(h)?;
    let user = mfa::personal(&a.core, h).await?.to_owned();
    if h.principal.role.as_deref() != Some("owner") {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Only the owner of the shop can move it".into(),
        ));
    }
    Ok((shop, user))
}

/// What people see only with the right that shows them the team, its keys and its mandates.
const OF_THE_TEAM: [&str; 4] = ["person", "key", "client", "mandate"];

/// A leaving shop as its people see it; the owner also gets the code for the target.
fn leaving(m: &Move, owns: bool, team: bool) -> Result<Shown> {
    let mut row = shown(m);
    if let Some(access) = row.access.as_mut().filter(|_| !team) {
        access.retain(|one| !OF_THE_TEAM.contains(&one.kind.as_str()));
    }
    if owns {
        row.opening_code = leave::opening_code(m)?;
    }
    Ok(row)
}

/// The moves of this shop, and what is still open when it arrived from another installation.
pub(super) async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let shop = tenant(&h)?;
    let owns = h.principal.role.as_deref() == Some("owner");
    let team = crate::auth::allowed(&h, "team.manage");
    let mut tx = a.db.begin().await?;
    let out = moves::of_shop(&mut tx, &shop, OUT).await?;
    let arrived = moves::of_shop(&mut tx, &shop, IN)
        .await?
        .into_iter()
        .find(|m| m.state == "open");
    let mut steps = if arrived.is_some() {
        rows::steps(&mut tx, &shop).await?
    } else {
        Vec::new()
    };
    steps.retain(|step| team || !OF_THE_TEAM.contains(&step.kind.as_str()));
    let pages = moves::pages(&mut tx, &shop).await?.is_some();
    let status = veyndo_core::store::tenants::status(&mut *tx, &shop).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "status": status,
        "owner": owns,
        "moves": out.iter().map(|m| leaving(m, owns, team)).collect::<Result<Vec<_>>>()?,
        "arrival": arrived.map(|m| json!({
            "id": m.id, "openedAt": m.opened_at, "steps": steps, "pages": pages,
        })),
    })))
}

/// The start of a move: the key of the target, how long the locked copy stays here, and the second factor of the owner.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NewMove {
    #[serde(deserialize_with = "lenient")]
    target_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    retention_days: Option<i32>,
    #[serde(deserialize_with = "lenient")]
    code: Option<String>,
}

pub(super) async fn start(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let (shop, user) = owner(&a, &h).await?;
    let input: NewMove = view(&v);
    let retention_days = input.retention_days.unwrap_or(30);
    if !(1..=365).contains(&retention_days) {
        return Err(bad("The locked copy stays for 1 to 365 days"));
    }
    let code = input
        .code
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| {
            Error(
                StatusCode::FORBIDDEN,
                "Enter the code of your second factor".into(),
            )
        })?;
    veyndo::tenant_scope::scoped(
        veyndo::tenant_scope::Scope::System,
        mfa::step_up(&a.core, &user, code),
    )
    .await?;
    let id = leave::start(
        &a,
        Start {
            shop: &shop,
            owner: &user,
            target_key: input.target_key.as_deref().unwrap_or(""),
            retention_days,
        },
    )
    .await?;
    Ok(Json(json!({"id": id, "state": "freezing"})))
}

pub(super) async fn cancel(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let (shop, user) = owner(&a, &h).await?;
    leave::cancel(&a, &shop, &user, &id).await?;
    Ok(Json(json!({"id": id, "state": "cancelled"})))
}

/// The code the target shows once the shop has arrived.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Arrival {
    #[serde(deserialize_with = "lenient")]
    arrival_code: Option<String>,
}

pub(super) async fn confirm(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Shown>> {
    let (shop, user) = owner(&a, &h).await?;
    let input: Arrival = view(&v);
    leave::confirm(
        &a,
        &shop,
        &user,
        &id,
        input.arrival_code.as_deref().unwrap_or(""),
    )
    .await?;
    let mut tx = a.db.begin().await?;
    let m = moves::of_shop(&mut tx, &shop, OUT)
        .await?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| conflict("Move not found"))?;
    tx.commit().await?;
    Ok(Json(leaving(&m, true, true)?))
}

/// The sealed file, piece by piece out of the database.
pub(super) async fn download(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Response> {
    let (shop, _) = owner(&a, &h).await?;
    let mut tx = a.db.begin().await?;
    let m = moves::of_shop(&mut tx, &shop, OUT)
        .await?
        .into_iter()
        .find(|m| m.id == id && m.state == "ready")
        .ok_or_else(|| conflict("The archive is not ready, or it has been handed over"))?;
    tx.commit().await?;
    let size = m.size;
    let name = format!("{}-{}.veyndo-move", m.tenant, &m.id[..8]);
    let pieces = async_stream::try_stream! {
        let mut seq = 0;
        loop {
            let mut tx = a.db.begin_privileged().await.map_err(std::io::Error::other)?;
            let part = moves::part(&mut tx, &m.tenant, &m.id, OUT, seq)
                .await
                .map_err(|e| std::io::Error::other(e.1))?;
            tx.commit().await.map_err(std::io::Error::other)?;
            let Some(part) = part else { break };
            yield axum::body::Bytes::from(part);
            seq += 1;
        }
    };
    let pieces: std::pin::Pin<
        Box<dyn futures_util::Stream<Item = std::io::Result<axum::body::Bytes>> + Send>,
    > = Box::pin(pieces);
    Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, size)
        .header(header::CACHE_CONTROL, "no-store")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        )
        .body(Body::from_stream(pieces))
        .map_err(|e| Error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}
