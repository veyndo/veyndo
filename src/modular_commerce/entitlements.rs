//! Grant, renew, suspend and read buyer-scoped rights.
use super::{
    App, CycleOutcome, Deserialize, Error, Json, Path, RequestContext, Result, Router,
    SecureRoutes, State, StatusCode, Value, bad, entitlement_directive, get, json, merchant,
    offers, order_store, post, tenant, uid,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GrantEntitlementReq {
    id: Option<String>,
    order_id: String,
    subject_id: String,
    holder_id: String,
    #[serde(default)]
    paid: bool,
    valid_from: Option<i64>,
    valid_until: Option<i64>,
    max_uses: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TransitionEntitlementReq {
    id: String,
    action: String,
    revision: i64,
    new_valid_until: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CycleDriveReq {
    entitlement_id: String,
    revision: i64,
    subscription_status: String,
    cycle_outcome: String,
    new_valid_until: Option<i64>,
}

pub(super) async fn exec_grant_entitlement(
    a: &App,
    t: &str,
    req: GrantEntitlementReq,
) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::grant_entitlement(
        &mut tx,
        t,
        &id,
        &req.order_id,
        &req.subject_id,
        &req.holder_id,
        req.paid,
        req.valid_from,
        req.valid_until,
        req.max_uses,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn grant_entitlement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<GrantEntitlementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_grant_entitlement(&a, &t, req).await?))
}

pub(super) async fn exec_transition_entitlement(
    a: &App,
    t: &str,
    req: TransitionEntitlementReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::transition_entitlement(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.new_valid_until,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn transition_entitlement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<TransitionEntitlementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_transition_entitlement(&a, &t, req).await?))
}

async fn drive_entitlement_from_cycle(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CycleDriveReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let outcome = match req.cycle_outcome.as_str() {
        "paid" => CycleOutcome::Paid,
        "declined" => CycleOutcome::Declined,
        "action_required" => CycleOutcome::ActionRequired,
        "pending" => CycleOutcome::Pending,
        _ => return Err(bad("Unknown subscription cycle outcome")),
    };
    let directive = entitlement_directive(&req.subscription_status, outcome);
    let mut tx = a.core.db.begin().await?;
    let updated = match directive {
        veyndo_payments::domain::subscriptions::EntitlementDirective::Renew => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "renew",
                req.revision,
                req.new_valid_until,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::Suspend => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "suspend",
                req.revision,
                None,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::Revoke => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "revoke",
                req.revision,
                None,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::NoChange => None,
    };
    tx.commit().await?;
    Ok(Json(
        json!({"directive": directive, "entitlement": updated}),
    ))
}

async fn list_holder_entitlements(
    State(a): State<App>,
    h: RequestContext,
    Path(holder): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    if holder != "me" {
        return Err(Error(StatusCode::NOT_FOUND, "Holder not found".into()));
    }
    let actor = offers::entitlement_holder(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    let rows = order_store::list_entitlements_for_holder(&mut tx, &t, &actor).await?;
    tx.commit().await?;
    let public: Vec<_> = rows
        .into_iter()
        .map(|ent| {
            json!({
                "id": ent.id, "subjectId": ent.subject_id, "state": ent.state,
                "validFrom": ent.valid_from, "validUntil": ent.valid_until,
                "maxUses": ent.max_uses, "usedCount": ent.used_count
            })
        })
        .collect();
    Ok(Json(json!({"entitlements": public})))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/entitlements",
            &[("POST", "orders.write")],
            post(grant_entitlement),
        )
        .secure_route(
            "/api/merchant/commerce/entitlements/transition",
            &[("POST", "orders.write")],
            post(transition_entitlement),
        )
        .secure_route(
            "/api/merchant/commerce/entitlements/cycle",
            &[("POST", "orders.write")],
            post(drive_entitlement_from_cycle),
        )
        .route(
            "/store-api/commerce/entitlements/{holder}",
            get(list_holder_entitlements),
        )
}
