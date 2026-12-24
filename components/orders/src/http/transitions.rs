//! Order transition transport: permissions, idempotent replay and the response with the actions that are open next.
use crate::domain::order_patches::{Workflowed, strip_cart_token};
use crate::service::next_steps::next_steps;
use crate::service::transitions::{TransitionRequest, apply};
use crate::store::order_mutation;
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde_json::{Value, json};
use veyndo_core::document::{merge, view};
use veyndo_core::{
    RequestContext, Result, State, hash, shop_scope::header, store::history_context,
};
use veyndo_identity::{merchant, permit};

/// Moves an order, its payment, one delivery or a return to a new state under the accepted lifecycle.
pub async fn transition_order(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "orders.write")?;
    permit(&h, "customers.pii")?;
    let mut tx = a.db.begin().await?;
    history_context::context(&mut tx, &h, "merchant").await?;
    let input: TransitionRequest = view(&v);
    let preview = input.is_preview()?;
    let request_key = header(&h, "idempotency-key")
        .or(input.request_key.as_deref())
        .filter(|_| !preview);
    let fingerprint = hash(&json!({"orderId":id,"body":v}).to_string());
    if let Some(key) = request_key
        && let Some(response) = order_mutation::replay(&mut tx, &t, key, &fingerprint).await?
    {
        return Ok(Json(response));
    }
    let applied = apply(&mut tx, &h, (&t, &id), &v, request_key).await?;
    let mut response = applied.order;
    strip_cart_token(&mut response)?;
    let workflow = next_steps(
        &mut tx,
        &h,
        (&t, &id),
        &response,
        (&applied.machine, applied.machine_revision),
    )
    .await?;
    merge(&mut response, Workflowed { workflow })?;
    // A preview takes the same way as the step and is rolled back, so it says what really would happen.
    if preview {
        tx.rollback().await?;
        return Ok(Json(response));
    }
    if let Some(key) = request_key {
        order_mutation::remember(&mut tx, &t, &id, key, &fingerprint, &response).await?;
    }
    tx.commit().await?;
    Ok(Json(response))
}
