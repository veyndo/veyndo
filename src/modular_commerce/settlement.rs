//! Split payments, refunds and order reconciliation.
use super::{
    App, Deserialize, FulfilmentKind, Json, Obligation, ObligationState, ReconciliationPlan,
    RequestContext, Result, Router, SecureRoutes, SettlementSplit, State, SubjectRef, Value, bad,
    json, merchant, order_store, post, split_store,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RecordSplitReq {
    order_id: String,
    split: SettlementSplit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReleasePayoutReq {
    order_id: String,
    party_id: String,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefundSplitReq {
    order_id: String,
    refund_minor: i64,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReconcileReq {
    order_id: String,
    #[serde(default)]
    open_balance_minor: i64,
}

pub(super) async fn exec_record_split(a: &App, t: &str, req: RecordSplitReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let stored = split_store::record_split(&mut tx, t, &req.order_id, &req.split).await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn record_split(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RecordSplitReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_record_split(&a, &t, req).await?))
}

pub(super) async fn exec_release_payout(a: &App, t: &str, req: ReleasePayoutReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let released_minor =
        split_store::release_party_payout(&mut tx, t, &req.order_id, &req.party_id, req.revision)
            .await?;
    tx.commit().await?;
    Ok(json!({"orderId": req.order_id, "partyId": req.party_id, "releasedMinor": released_minor}))
}

async fn release_payout(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleasePayoutReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_release_payout(&a, &t, req).await?))
}

pub(super) async fn exec_refund_split(a: &App, t: &str, req: RefundSplitReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let parts =
        split_store::record_refund_split(&mut tx, t, &req.order_id, req.refund_minor, req.revision)
            .await?;
    tx.commit().await?;
    Ok(json!({"orderId": req.order_id, "refundMinor": req.refund_minor, "parts": parts}))
}

async fn refund_split(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RefundSplitReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_refund_split(&a, &t, req).await?))
}

pub(super) async fn exec_reconcile_order(a: &App, t: &str, req: ReconcileReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let rentals = order_store::list_rentals_for_order(&mut tx, t, &req.order_id).await?;
    let mut entitlements =
        order_store::list_entitlements_for_order(&mut tx, t, &req.order_id).await?;
    if entitlements.is_empty() {
        entitlements = order_store::list_entitlements_for_holder(&mut tx, t, &req.order_id).await?;
    }
    tx.commit().await?;

    let mut obligations = Vec::new();
    for r in rentals {
        let state = if matches!(r.state.as_str(), "closed" | "returned") {
            ObligationState::Fulfilled
        } else if r.state == "handed_over" {
            ObligationState::Active
        } else {
            ObligationState::Pending
        };
        obligations.push(Obligation {
            id: r.id,
            order_id: r.order_id,
            line_id: r.resource_key.clone(),
            subject: SubjectRef {
                tenant: t.into(),
                source: "inventory".into(),
                resource_type: "rental".into(),
                id: r.resource_key,
                version: "1".into(),
            },
            fulfilment: FulfilmentKind::RentalHandover,
            quantity: 1,
            fulfilled_quantity: u32::from(state == ObligationState::Fulfilled),
            state,
            term: None,
        });
    }
    for e in entitlements {
        let state = match e.state.as_str() {
            "active" => ObligationState::Active,
            "revoked" => ObligationState::Cancelled,
            "expired" => ObligationState::Fulfilled,
            _ => ObligationState::Pending,
        };
        obligations.push(Obligation {
            id: e.id,
            order_id: e.order_id,
            line_id: e.subject_id.clone(),
            subject: SubjectRef {
                tenant: t.into(),
                source: "orders".into(),
                resource_type: "entitlement".into(),
                id: e.subject_id,
                version: "1".into(),
            },
            fulfilment: FulfilmentKind::Entitlement,
            quantity: 1,
            fulfilled_quantity: 0,
            state,
            term: None,
        });
    }
    let plan = ReconciliationPlan::evaluate(&obligations, req.open_balance_minor);
    serde_json::to_value(plan).map_err(|e| bad(e.to_string()))
}

async fn reconcile_order(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReconcileReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_reconcile_order(&a, &t, req).await?))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/splits",
            &[("POST", "payments.manage")],
            post(record_split),
        )
        .secure_route(
            "/api/merchant/commerce/splits/release",
            &[("POST", "payments.manage")],
            post(release_payout),
        )
        .secure_route(
            "/api/merchant/commerce/splits/refund",
            &[("POST", "payments.manage")],
            post(refund_split),
        )
        .secure_route(
            "/api/merchant/commerce/reconcile",
            &[("POST", "orders.read")],
            post(reconcile_order),
        )
}
