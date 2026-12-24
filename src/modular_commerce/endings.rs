//! The merchant ends one part of a composed order, or asks first what that would do: what goes with it, what stays, which
//! money goes back and what that changes for the partners who share it.
use super::internal;
use super::listing::Kind;
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::parts::standing;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::history_context;
use veyndo_orders::domain::returns::price_left;
use veyndo_orders::ports::{EndingPart, kernel};
use veyndo_orders::service::kernel_lifecycle::price;
use veyndo_orders::service::withdrawals::{Ended, end_part};
use veyndo_payments::service::subscriptions;
use veyndo_payments::store::settlement_splits::after_refund;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EndPartReq {
    order_id: String,
    part: String,
    revision: u64,
    /// Only say what would happen.
    #[serde(default)]
    preview: bool,
}

/// What the tool takes.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "orderId": {"type": "string", "minLength": 1},
            "part": {"type": "string", "minLength": 1, "description": "The name of the part in the composition the order was sold as."},
            "revision": {"type": "integer", "minimum": 1, "description": "The revision of the order the merchant saw."},
            "preview": {"type": "boolean", "description": "true changes nothing and returns the same answer: the parts that end, the parts that stay, the money that goes back, what each partner has less once it is refunded, and in `renews` whether the subscription of the order goes on and charges every part again with its next period."}
        },
        "required": ["orderId", "part", "revision"],
        "additionalProperties": false
    })
}

fn described(order: &Value, one: &EndingPart) -> Result<Value> {
    Ok(json!({
        "part": one.part,
        "effect": if one.refunded { "withdrawn" } else { "ended" },
        "because": one.because,
        "started": one.started,
        "amountMinor": if one.refunded { price_left(order, &one.articles)? } else { 0 },
    }))
}

/// The parts the order still has.
async fn left(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<Vec<String>> {
    let Some(agreement) = kernel()?.find_agreement(&mut *conn, tenant, order).await? else {
        return Ok(Vec::new());
    };
    Ok((standing(conn, tenant, &agreement).await?.into_iter())
        .filter(|one| !matches!(one.state, "ended" | "withdrawn"))
        .map(|one| one.part)
        .collect())
}

/// End a part in one transaction. A preview takes the same way and is rolled back, so it says what really would happen.
pub(super) async fn exec_end_part(
    a: &App,
    h: &RequestContext,
    t: &str,
    req: EndPartReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    history_context::context(&mut tx, h, "merchant").await?;
    let ended = Ended {
        part: &req.part,
        revision: req.revision,
        by: h.principal.user.as_deref().unwrap_or("merchant"),
    };
    let done = end_part(&mut tx, h, (t, &req.order_id), ended).await?;
    subscriptions::end_with_order(&mut tx, t, &req.order_id).await?;
    let renews = subscriptions::goes_on(&mut tx, t, &done.order).await?;
    let (_, currency) = price(&done.order)?;
    let parts = (done.parts.iter())
        .map(|one| described(&done.before, one))
        .collect::<Result<Vec<Value>>>()?;
    let stays = left(&mut tx, t, &req.order_id).await?;
    let partners = if Kind::Splits.readable(h) {
        after_refund(&mut tx, t, &req.order_id, done.entry.refund_minor).await?
    } else {
        Vec::new()
    };
    let answer = json!({
        "orderId": req.order_id,
        "part": req.part,
        "preview": req.preview,
        "parts": parts,
        "stays": stays,
        "partners": partners,
        "refundMinor": done.entry.refund_minor,
        "creditMinor": done.entry.credit_minor,
        "currency": currency,
        "whole": done.entry.whole,
        "renews": renews,
        "coming": serde_json::to_value(&done.entry.coming).map_err(internal)?,
    });
    if req.preview {
        tx.rollback().await?;
    } else {
        tx.commit().await?;
    }
    Ok(answer)
}

pub(super) async fn end_part_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EndPartReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_end_part(&a, &h, &t, req).await?))
}
