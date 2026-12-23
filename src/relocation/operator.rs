//! What the operator of an installation does with shops that arrive: hand out its key, take an archive, open or discard the shop.
use super::arrive::{self, Announced};
use super::report::{Shown, shown};
use super::target_key;
use crate::foundation::App;
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::shop_moves as moves;
use veyndo_core::{Result, bad};
use veyndo_shop::http::operator::actor;

/// The key of this installation and the latest moves in both directions.
pub(super) async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    actor(&h)?;
    let mut tx = a.db.begin_privileged().await?;
    let all = moves::all(&mut tx).await?;
    let mut rows: Vec<Shown> = all.iter().map(shown).collect();
    for (m, row) in all.iter().zip(&mut rows) {
        if m.state == "receiving" {
            row.pieces = Some(moves::received(&mut tx, m).await?.0);
        }
    }
    tx.commit().await?;
    Ok(Json(
        json!({"targetKey": target_key()?.public(), "moves": rows}),
    ))
}

/// The first line of the archive, its size, the fingerprint the source shows, and who owns the shop here.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NewArrival {
    #[serde(deserialize_with = "lenient")]
    header: Option<String>,
    #[serde(deserialize_with = "lenient")]
    size: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    digest: Option<String>,
    owner_email: Value,
}

pub(super) async fn announce(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Shown>> {
    let operator = actor(&h)?;
    let input: NewArrival = view(&v);
    let named = input
        .owner_email
        .as_str()
        .is_some_and(|s| !s.trim().is_empty());
    let owner = if named {
        crate::store::platform::account_id_by_email(
            &a.db,
            &crate::auth::email(&json!({"email": input.owner_email}))?,
        )
        .await?
        .ok_or_else(|| bad("Owner must have an existing personal merchant account"))?
    } else {
        operator.to_owned()
    };
    let m = arrive::announce(
        &a,
        Announced {
            operator,
            owner: &owner,
            header: input.header.as_deref().unwrap_or(""),
            size: input.size.unwrap_or(0),
            digest: input.digest.as_deref().unwrap_or(""),
        },
    )
    .await?;
    let mut tx = a.db.begin_privileged().await?;
    let (pieces, _) = moves::received(&mut tx, &m).await?;
    tx.commit().await?;
    let mut row = shown(&m);
    row.pieces = Some(pieces);
    Ok(Json(row))
}

pub(super) async fn receive(
    State(a): State<App>,
    h: RequestContext,
    Path((shop, id, seq)): Path<(String, String, i32)>,
    piece: Bytes,
) -> Result<Json<Value>> {
    actor(&h)?;
    arrive::receive(&a, &shop, &id, seq, &piece).await?;
    Ok(Json(json!({"piece": seq})))
}

pub(super) async fn check(
    State(a): State<App>,
    h: RequestContext,
    Path((shop, id)): Path<(String, String)>,
) -> Result<Json<Value>> {
    actor(&h)?;
    arrive::check(&a, &shop, &id).await?;
    Ok(Json(json!({"shop": shop, "id": id, "state": "checking"})))
}

/// The code of the source, or the shop ID that confirms a deletion.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Decision {
    #[serde(deserialize_with = "lenient")]
    opening_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    confirm_shop_id: Option<String>,
}

pub(super) async fn open(
    State(a): State<App>,
    h: RequestContext,
    Path((shop, id)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let operator = actor(&h)?;
    let input: Decision = view(&v);
    let code = input.opening_code.as_deref().unwrap_or("");
    arrive::open(&a, operator, &shop, &id, code).await?;
    Ok(Json(
        json!({"shop": shop, "id": id, "state": "open", "urls": crate::shop_domains::links(&shop)}),
    ))
}

pub(super) async fn discard(
    State(a): State<App>,
    h: RequestContext,
    Path((shop, id)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let operator = actor(&h)?;
    let input: Decision = view(&v);
    arrive::discard(&a, operator, &shop, &id, input.confirm_shop_id.as_deref()).await?;
    Ok(Json(json!({"shop": shop, "id": id, "state": "discarded"})))
}
