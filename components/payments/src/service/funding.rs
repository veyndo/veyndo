//! Account-authorized funding choice, immutable consent with the plan it was given for, and saved-instrument admission; cart possession is insufficient.
use crate::domain::attempt::Attempt;
use crate::domain::subscriptions::AGREED_PLAN;
use crate::ports::Buyers;
use crate::store::attempts;
use crate::store::funding;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash, uid};
use veyndo_shop::types::cart::StoredCart;
/// The provider payment an order names.
#[derive(Deserialize, Default)]
#[serde(default)]
struct FundedOrder {
    #[serde(deserialize_with = "lenient")]
    payment: FundedPayment,
}

/// The attempt of an order's provider payment.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct FundedPayment {
    attempt_id: Value,
}

/// The saved instrument a funding choice reuses.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedFunding<'a> {
    reference: &'a str,
    instrument_id: &'a str,
}

pub async fn prepare(
    buyers: &dyn Buyers,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    h: &RequestContext,
    c: &StoredCart,
    o: &Value,
) -> Result<()> {
    let choice = c
        .data
        .checkout
        .as_ref()
        .and_then(|s| s.payment_funding.as_ref());
    // Plan products are only sold with a saved method and consent to future merchant-initiated charges.
    let products: Vec<String> = c.data.items.iter().map(|i| i.id.clone()).collect();
    let off_session = choice.is_some_and(|f| f.save && f.off_session);
    if choice.is_some_and(|f| f.off_session && !f.save) {
        return Err(bad(
            "Consent to future charges requires saving the payment method",
        ));
    }
    let agreed = {
        let order: FundedOrder = view(o);
        let recurring = match order.payment.attempt_id.as_str() {
            Some(id) => {
                let ctx = attempts::get(&mut **tx, &c.tenant, id).await?.ctx();
                ctx.can("recurring") && ctx.can("vault")
            }
            None => false,
        };
        crate::service::subscriptions::admit_checkout(
            tx,
            &c.tenant,
            &products,
            off_session,
            recurring,
        )
        .await?
    };
    let Some(choice) = choice else {
        return Ok(());
    };
    if !choice.save && choice.id.is_none() {
        return Ok(());
    }
    if choice.save && choice.id.is_some() {
        return Err(bad(
            "Choose an existing payment method or consent to saving a new one",
        ));
    }
    let token = header(h, "x-customer-token").ok_or(Error(
        StatusCode::UNAUTHORIZED,
        "Customer login required to save or use a payment method".into(),
    ))?;
    let customer = buyers.session_customer(tx, &c.tenant, &hash(token)).await?;
    let customer = customer
        .filter(|id| Some(id) == c.data.customer_id.as_ref())
        .ok_or(Error(
            StatusCode::UNAUTHORIZED,
            "Payment method needs the current owning customer session".into(),
        ))?;
    let order: FundedOrder = view(o);
    let id = order
        .payment
        .attempt_id
        .as_str()
        .ok_or(bad("Saved payment requires a provider payment"))?;
    let p = attempts::get(&mut **tx, &c.tenant, id).await?;
    let ctx = p.ctx();
    if !ctx.can("vault") {
        return Err(bad(
            "This payment method does not support saved instruments",
        ));
    }
    let mut funding = if off_session {
        json!({"customerId":customer,"save":true,"consentId":uid(),"consentVersion":"save-payment-off-session@1","consentScope":"off_session","setupFutureUsage":"off_session",AGREED_PLAN:agreed})
    } else {
        json!({"customerId":customer,"save":choice.save,"consentId":uid(),"consentVersion":"save-payment@1"})
    };
    if let Some(saved) = &choice.id {
        let r = funding::share_instrument(tx, &c.tenant, &customer, saved)
            .await?
            .ok_or(Error(
                StatusCode::NOT_FOUND,
                "Saved payment method unavailable".into(),
            ))?;
        if r.provider != p.provider
            || r.method != ctx.method
            || r.account_ref != ctx.account_ref
            || r.environment != p.environment
        {
            return Err(bad(
                "Saved payment method belongs to another payment account or method",
            ));
        }
        merge(
            &mut funding,
            SavedFunding {
                reference: &r.reference,
                instrument_id: saved,
            },
        )?;
    }
    funding::bind(tx, &c.tenant, id, &funding).await?;
    Ok(())
}
/// A revoked instrument cannot start another queued provider operation. Already submitted financial effects still reconcile.
pub async fn dispatch_check(a: &State, p: &Attempt, op: &str) -> Result<()> {
    if op != "create" {
        return Ok(());
    }
    let funding = p.ctx().funding;
    if let Some(id) = funding.instrument_id.as_str() {
        let active = funding::instrument_active(
            &a.db,
            &p.tenant,
            id,
            funding.customer_id.as_str().unwrap_or(""),
        )
        .await?;
        if !active {
            return Err(conflict("Saved payment method has been revoked"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::SavedFunding;
    use serde_json::json;
    use veyndo_core::document::merge;

    /// The typed saved-instrument patch writes exactly the funding the indexed assignments wrote.
    #[test]
    fn the_typed_saved_funding_matches_the_indexed_write() {
        let base = json!({"customerId":"c1","save":false,"consentId":"x","consentVersion":"save-payment@1"});
        let mut indexed = base.clone();
        indexed["reference"] = json!("ref-1");
        indexed["instrumentId"] = json!("i1");
        let mut typed = base.clone();
        merge(
            &mut typed,
            SavedFunding {
                reference: "ref-1",
                instrument_id: "i1",
            },
        )
        .unwrap();
        assert_eq!(typed, indexed);
    }
}
