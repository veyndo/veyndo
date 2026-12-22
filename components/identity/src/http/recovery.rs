//! The public end of password recovery by mail: the link's token and a new password.
use crate::domain::credentials::password;
use crate::service::recovery;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};

/// The fields of a password link's completion.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CompletionInput {
    #[serde(deserialize_with = "lenient")]
    token: Option<String>,
}

/// `POST /api/auth/recovery/complete`: sets the password a mailed link admits. It signs nobody in.
pub async fn complete(
    State(a): State<veyndo_core::State>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: CompletionInput = view(&v);
    let token = input.token.ok_or(bad("Password link required"))?;
    recovery::complete(&a, &token, password(&v)?).await?;
    Ok(Json(json!({"changed":true})))
}
