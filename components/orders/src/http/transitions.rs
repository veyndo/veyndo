//! Order transition transport: permissions, idempotent replay and the response with the actions that are open next.
use crate::domain::open_obligations::describe;
use crate::domain::order_patches::{Workflowed, strip_cart_token};
use crate::domain::order_workflow::{may_change, settles_payment, workflow};
use crate::service::kernel_lifecycle::still_open;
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

/// Moves an order, its payment or one delivery to a new state under the accepted lifecycle.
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
    let request_key = header(&h, "idempotency-key").or(input.request_key.as_deref());
    let fingerprint = hash(&json!({"orderId":id,"body":v}).to_string());
    if let Some(key) = request_key
        && let Some(response) = order_mutation::replay(&mut tx, &t, key, &fingerprint).await?
    {
        return Ok(Json(response));
    }
    let applied = apply(&mut tx, &h, (&t, &id), &v, request_key).await?;
    let mut response = applied.order;
    strip_cart_token(&mut response)?;
    let mut workflow = workflow(&response, &applied.machine, applied.machine_revision, &h);
    let open = still_open(&mut tx, &t, &id, &response).await?;
    describe(
        &mut workflow,
        &open,
        settles_payment(&response),
        may_change(&h),
    );
    merge(&mut response, Workflowed { workflow })?;
    if let Some(key) = request_key {
        order_mutation::remember(&mut tx, &t, &id, key, &fingerprint, &response).await?;
    }
    tx.commit().await?;
    Ok(Json(response))
}
