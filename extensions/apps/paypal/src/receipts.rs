//! PayPal receipt interpretation; shared payment storage owns order and inventory effects.
use crate::compatibility as paypal;
use crate::refunds;
use axum::http::StatusCode;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::conflict;
use veyndo_core::document_slot::field;
use veyndo_payments::domain::attempt::Attempt;
use veyndo_payments::domain::receipt_guard::receipt_matches;
use veyndo_payments::domain::state;
use veyndo_payments::ports::Host;
use veyndo_payments::store::attempts;
use veyndo_payments::store::jobs::enqueue_tx;
use veyndo_payments::store::order_ledger::update_order;
use veyndo_payments::store::refund_receipts;

/// Admits PayPal evidence for an attempt and applies the ledger transition, order state and follow-up jobs in the worker transaction.
pub async fn persist(
    host: &dyn Host,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
    op: &str,
    input: &Value,
    v: &Value,
) -> Result<()> {
    let mut from = p.state.clone();
    let mut state = p.state.clone();
    let mut capture = p.capture.clone();
    let mut provider_order = p.provider_order.clone();
    let mut url: Option<String> = None;
    let mut refunded = p.refunded;
    let mut context = p.context.clone();
    if op == "refund" {
        let amount = input["amountMinor"]
            .as_i64()
            .ok_or(bad("Refund amount missing"))?;
        if v["status"] == "PENDING" {
            return Err(Error(
                StatusCode::ACCEPTED,
                "Provider refund pending".into(),
            ));
        }
        if !receipt_matches(
            amount,
            &v["amount"],
            &p.currency,
            v["status"] == "COMPLETED",
        )? {
            return Err(bad("Refund receipt does not confirm the requested amount"));
        }
        let id = v["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or(bad("Refund receipt does not confirm the requested amount"))?;
        if !remember_refund(p, &mut context, id, amount)? {
            return Ok(());
        }
        refunded = refunded
            .checked_add(amount)
            .filter(|v| *v <= p.amount)
            .ok_or(bad("Refund exceeds payment"))?;
        state = refund_state(p, refunded).into();
    } else {
        paypal::validate_order(p, v)?;
        provider_order = Some(
            v["id"]
                .as_str()
                .ok_or(bad("Provider order ID missing"))?
                .into(),
        );
        if v["status"] == "COMPLETED" {
            let captures = v["purchase_units"][0]["payments"]["captures"]
                .as_array()
                .filter(|c| c.len() == 1)
                .ok_or(bad("Expected one capture receipt"))?;
            let c = &captures[0];
            match c["status"].as_str() {
                Some("PENDING") if op == "capture" => {
                    return Err(Error(
                        StatusCode::ACCEPTED,
                        "Provider capture pending".into(),
                    ));
                }
                Some("DECLINED" | "FAILED") if op == "capture" => {
                    return Err(bad("PayPal declined the capture"));
                }
                // No money came, so nothing changes; the answer about the capture says how it stands.
                Some("PENDING" | "DECLINED" | "FAILED") => return Ok(()),
                _ => {}
            }
            if !receipt_matches(
                p.amount,
                &c["amount"],
                &p.currency,
                refunds::captured(&c["status"]),
            )? {
                return Err(bad("Capture receipt does not match payment"));
            }
            capture = Some(
                c["id"]
                    .as_str()
                    .filter(|s| s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
                    .ok_or(bad("Capture ID missing"))?
                    .into(),
            );
            if ["pending", "ready", "approved"].contains(&state.as_str()) {
                state = "captured".into();
            } else if ["cancelled", "expired"].contains(&state.as_str()) {
                state = "captured_late".into();
            }
            let back = went_back(tx, p, &mut context, v).await?;
            if back > 0 {
                state::transition(&from, &state)?;
                from = state;
                refunded = refunded
                    .checked_add(back)
                    .filter(|v| *v <= p.amount)
                    .ok_or(bad("Refund exceeds payment"))?;
                state = refund_state(p, refunded).into();
            }
        } else if ["pending", "ready", "approved"].contains(&state.as_str()) {
            state = if v["status"] == "APPROVED" || state == "approved" {
                "approved"
            } else {
                "ready"
            }
            .into();
            url = v["links"]
                .as_array()
                .and_then(|ls| {
                    ls.iter().find(|l| {
                        ["payer-action", "approve"].contains(&l["rel"].as_str().unwrap_or(""))
                    })
                })
                .and_then(|l| l["href"].as_str())
                .map(str::to_string);
            if let Some(s) = &url {
                let parsed =
                    reqwest::Url::parse(s).map_err(|_| bad("Invalid provider approval URL"))?;
                if parsed.scheme() != "https"
                    || !parsed.host_str().is_some_and(|h| {
                        if p.environment == "live" {
                            h == "paypal.com" || h == "www.paypal.com"
                        } else {
                            h == "sandbox.paypal.com" || h.ends_with(".sandbox.paypal.com")
                        }
                    })
                {
                    return Err(bad("Approval URL must belong to PayPal Sandbox"));
                }
            }
        }
    }
    let transitioned = state != p.state;
    state::transition(&from, &state)?;
    sqlx::query("UPDATE payment_attempts SET state=$1,provider_order=coalesce($2,provider_order),approval_url=coalesce($3,approval_url),capture_id=$4,refunded_minor=$5,revision=revision+1 WHERE tenant=$6 AND id=$7").bind(&state).bind(provider_order).bind(url).bind(capture).bind(refunded).bind(&p.tenant).bind(&p.id).execute(&mut **tx).await?;
    if transitioned && state == "approved" {
        // Approval is verified by the provider adapter, never by a browser return URL.
        enqueue_tx(
            tx,
            &p.tenant,
            &p.id,
            "capture",
            &format!("approved:{}", p.id),
            &json!({}),
        )
        .await?;
    }
    if refunded != p.refunded {
        attempts::set_context(tx, p, &context).await?;
    }
    // A second partial refund keeps the state and still moves money.
    if transitioned || refunded != p.refunded {
        update_order(host, tx, p, &state).await?;
    }
    Ok(())
}

fn refund_state(p: &Attempt, refunded: i64) -> &'static str {
    if refunded == p.amount {
        "refunded"
    } else {
        "partially_refunded"
    }
}

/// Admits the refunds the order lists and returns what of them is new. A refund of the shop also finishes its job,
/// found by its request key or by the reference PayPal gave for it.
async fn went_back(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
    context: &mut Value,
    order: &Value,
) -> Result<i64> {
    let mut new = 0_i64;
    for refund in refunds::completed(order, &p.currency)? {
        let amount = refund.amount_minor;
        let job = refund_receipts::native_job(tx, p, refund.key, refund.id).await?;
        if let Some((job, requested)) = job {
            if requested != Some(amount) {
                return Err(bad("Provider refund does not match its native job"));
            }
            let capture = p.capture.as_deref().unwrap_or("");
            refund_receipts::finish_native(tx, p, &job, refund.id, amount, capture).await?;
        }
        if remember_refund(p, context, refund.id, amount)? {
            new = new
                .checked_add(amount)
                .ok_or(bad("Refund exceeds payment"))?;
        }
    }
    Ok(new)
}

/// Keeps the refund receipt with the attempt. Returns whether it is new; a known one moved its money already.
fn remember_refund(p: &Attempt, context: &mut Value, id: &str, amount: i64) -> Result<bool> {
    let refunds = field(context, "providerRefunds")?;
    if !refunds.is_object() {
        *refunds = json!({});
    }
    if let Some(known) = refunds.get(id) {
        return if known["amountMinor"] == amount {
            Ok(false)
        } else {
            Err(conflict("Provider refund receipt amount changed"))
        };
    }
    *field(refunds, id)? = json!({"amountMinor": amount, "captureId": p.capture});
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::remember_refund;
    use serde_json::json;
    use veyndo_payments::domain::attempt::Attempt;

    #[test]
    fn a_refund_receipt_counts_once() {
        let p = Attempt {
            id: "a".into(),
            provider: "paypal".into(),
            context: json!({}),
            tenant: "shop".into(),
            order: "o".into(),
            amount: 1000,
            currency: "EUR".into(),
            currency_scale: 2,
            state: "captured".into(),
            provider_order: None,
            capture: Some("CAP-1".into()),
            refunded: 0,
            adapter_version: "1".into(),
            environment: "sandbox".into(),
            bn_code: String::new(),
        };
        let mut context = json!({"method":"paypal"});
        assert!(remember_refund(&p, &mut context, "R-1", 300).unwrap());
        assert!(!remember_refund(&p, &mut context, "R-1", 300).unwrap());
        assert!(remember_refund(&p, &mut context, "R-1", 200).is_err());
        assert!(remember_refund(&p, &mut context, "R-2", 200).unwrap());
        assert_eq!(
            context["providerRefunds"],
            json!({"R-1":{"amountMinor":300,"captureId":"CAP-1"},"R-2":{"amountMinor":200,"captureId":"CAP-1"}})
        );
    }
}
