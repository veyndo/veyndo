//! Ledger operations on an existing PaymentIntent: manual, partial and multicapture, void and cancel, refunds with application fee refunds, read-only inspection, transfer instructions, saved-method revocation and incremental authorization.
use crate::failure::{Diagnostic, Failure, Outcome};
use crate::form::Form;
use crate::intents::{Call, observe, recorded, refunds, retrieve};
use crate::money::to_stripe;
use crate::receipts;
use crate::store;
use serde_json::{Value, json};

fn charge(pi: &Value) -> Option<&str> {
    pi["latest_charge"]["id"]
        .as_str()
        .or(pi["latest_charge"].as_str())
}

/// Whether the authorization accepts further partial captures.
pub fn multicapture(pi: &Value) -> bool {
    pi["latest_charge"]["payment_method_details"]["card"]["multicapture"]["status"] == "available"
}

/// Captures the requested part (or the rest) of an authorization under the core's request key.
pub async fn capture(c: &Call<'_>) -> Outcome<Value> {
    let pi = retrieve(c).await?;
    match pi["status"].as_str().unwrap_or("") {
        "requires_capture" => {}
        "processing" => {
            let mut v = c.inv.echo(pi["id"].as_str());
            v["status"] = json!("pending");
            v["capturePending"] = json!(true);
            return Ok(v);
        }
        "succeeded" | "canceled" => return observe(c, Some(pi)).await,
        _ => return Err(Failure::Conflict("Payment is not authorized yet")),
    }
    if let Ok(confirmed) = receipts::captures(&c.inv, &pi, &recorded(c).await?) {
        let confirmed: Vec<String> = confirmed.into_iter().map(|r| r.id).collect();
        let scope = (&*c.inv.tenant, &*c.env.name, &*c.inv.attempt);
        let mut tx = c.store.tx(&c.inv.tenant).await?;
        store::drop_missing_captures(&mut tx, scope, &confirmed).await?;
        tx.commit().await?;
    }
    // An earlier try of this same capture took nothing, or Stripe would not leave the amount open.
    let key = &c.inv.request_key;
    let done: i64 = recorded(c)
        .await?
        .iter()
        .filter(|r| r.request_key.as_ref() != Some(key))
        .map(|r| r.amount)
        .sum();
    let capturable = c.inv.core(&pi["amount_capturable"])?;
    let amount = c.input()["amountMinor"].as_i64().unwrap_or(capturable);
    if amount <= 0 || amount > capturable || done + amount > c.inv.amount {
        return Err(Failure::Rejected(
            "Capture amount exceeds the open authorization",
        ));
    }
    let multi = multicapture(&pi);
    let last = !multi
        || c.input()["finalCapture"]
            .as_bool()
            .unwrap_or(amount == capturable);
    let charge = charge(&pi)
        .ok_or(Failure::Rejected("Authorized charge missing"))?
        .to_owned();
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    store::reserve_operation(
        &mut tx,
        (&c.inv.tenant, &c.env.name, &c.inv.attempt),
        "capture",
        key,
        amount,
        &format!("{charge}.{{seq}}"),
    )
    .await?;
    tx.commit().await?;
    let mut f = Form::new();
    f.set(
        "amount_to_capture",
        to_stripe(amount, &c.inv.currency, c.inv.scale).map_err(Failure::Rejected)?,
    )
    .set("metadata[veyndo_request_key]", key);
    if multi {
        f.set("final_capture", last);
    }
    let id = c.intent_id()?;
    match c
        .stripe()
        .post(
            &format!("/v1/payment_intents/{id}/capture"),
            &f,
            &c.key("capture", key),
        )
        .await
    {
        // Captured: whatever fails now must not look like a refusal.
        Ok(_) => observe(c, None).await.map_err(|_| Failure::Uncertain),
        Err(e @ Failure::Stripe { .. }) => {
            let mut tx = c.store.tx(&c.inv.tenant).await?;
            store::delete_operation(
                &mut tx,
                &c.inv.tenant,
                &c.env.name,
                &c.inv.attempt,
                "capture",
                key,
            )
            .await?;
            tx.commit().await?;
            Err(e)
        }
        Err(e) => Err(e),
    }
}

/// Cancels an unpaid intent or voids an authorization; a captured payment is refunded instead.
pub async fn cancel(c: &Call<'_>) -> Outcome<Value> {
    let Some(stored) = &c.stored else {
        // Nothing was created at Stripe, so nothing can collect money for this attempt.
        let mut v = c.inv.echo(Some(&format!("unissued:{}", c.inv.attempt)));
        v["status"] = json!("cancelled");
        v["confirmed"] = json!(true);
        return Ok(v);
    };
    let pi = retrieve(c).await?;
    match pi["status"].as_str().unwrap_or("") {
        "requires_payment_method"
        | "requires_confirmation"
        | "requires_action"
        | "requires_capture" => {
            let mut f = Form::new();
            f.set(
                "cancellation_reason",
                if c.inv.operation == "void" {
                    "requested_by_customer"
                } else {
                    "abandoned"
                },
            );
            let pi = c
                .stripe()
                .post(
                    &format!("/v1/payment_intents/{}/cancel", stored.intent_id),
                    &f,
                    &c.key("cancel", ""),
                )
                .await?;
            observe(c, Some(pi)).await.map_err(|_| Failure::Uncertain)
        }
        "canceled" => observe(c, Some(pi)).await,
        "processing" => Err(Failure::Conflict("Stripe is still processing this payment")),
        _ => Err(Failure::Conflict(
            "A captured payment is refunded, not cancelled",
        )),
    }
}

/// Refunds part or all of a capture once per request key; a lost reply finds the original refund.
pub async fn refund(c: &Call<'_>) -> Outcome<Value> {
    let id = c.intent_id()?.to_owned();
    let amount = c.input()["amountMinor"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or(Failure::Rejected("Refund amount required"))?;
    let key = c.inv.request_key.clone();
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    let earlier = store::operations(
        &mut tx,
        &c.inv.tenant,
        &c.env.name,
        &c.inv.attempt,
        "refund",
    )
    .await?;
    drop(tx);
    if let Some(found) = earlier
        .iter()
        .find(|o| o.request_key == key && o.object_id.starts_with("re_"))
    {
        if found.amount != amount {
            return Err(Failure::Conflict("Request key reused with another amount"));
        }
        let r = c
            .stripe()
            .get(&format!("/v1/refunds/{}", found.object_id), &Form::new())
            .await?;
        return receipts::refund(&c.inv, &id, &r);
    }
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    store::reserve_operation(
        &mut tx,
        (&c.inv.tenant, &c.env.name, &c.inv.attempt),
        "refund",
        &key,
        amount,
        "pending",
    )
    .await?;
    tx.commit().await?;
    let mut f = Form::new();
    f.set("payment_intent", &id)
        .set(
            "amount",
            to_stripe(amount, &c.inv.currency, c.inv.scale).map_err(Failure::Rejected)?,
        )
        .set("metadata[veyndo_request_key]", &key)
        .set("metadata[veyndo_attempt]", &c.inv.attempt)
        .maybe("metadata[veyndo_capture]", c.input()["captureId"].as_str());
    let fee = &c.env.application_fee;
    if c.env.refund_application_fee
        && (fee.basis_points > 0 || fee.fixed_minor.values().any(|n| *n > 0))
    {
        f.set("refund_application_fee", "true");
    }
    if let Some(reason) = c.input()["reason"]
        .as_str()
        .filter(|r| ["duplicate", "fraudulent", "requested_by_customer"].contains(r))
    {
        f.set("reason", reason);
    }
    let r = match c
        .stripe()
        .post("/v1/refunds", &f, &c.key("refund", &key))
        .await
    {
        Ok(r) => r,
        Err(e @ Failure::Stripe { .. }) => {
            let mut tx = c.store.tx(&c.inv.tenant).await?;
            store::delete_operation(
                &mut tx,
                &c.inv.tenant,
                &c.env.name,
                &c.inv.attempt,
                "refund",
                &key,
            )
            .await?;
            tx.commit().await?;
            return Err(e);
        }
        Err(e) => return Err(e),
    };
    let object = r["id"].as_str().ok_or(Failure::Uncertain)?;
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    store::set_operation_object(
        &mut tx,
        &c.inv.tenant,
        &c.env.name,
        &c.inv.attempt,
        "refund",
        &key,
        object,
    )
    .await?;
    tx.commit().await?;
    receipts::refund(&c.inv, &id, &r).map_err(|_| Failure::Uncertain)
}

fn rfc3339(seconds: &Value) -> Option<String> {
    seconds
        .as_i64()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339())
}

fn entry(c: &Call<'_>, id: &str, status: &str, amount: i64, created: &Value) -> Value {
    json!({"id":id,"status":status.to_ascii_uppercase(),"amountMinor":amount,"currency":c.inv.currency,"currencyScale":c.inv.scale,"createdAt":rfc3339(created)})
}

/// Stripe fees of a balance transaction in the invoice currency (provider and platform parts).
pub fn fees(inv: &receipts::Invoice, bt: &Value) -> Option<(Vec<Value>, Value, Value)> {
    if !bt["currency"]
        .as_str()
        .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
    {
        return None;
    }
    let amount = |v: &Value| {
        inv.core(v)
            .ok()
            .map(|n| json!({"amountMinor":n,"currency":inv.currency,"currencyScale":inv.scale}))
    };
    let mut list = vec![];
    for d in bt["fee_details"].as_array()? {
        let kind = if d["type"] == "application_fee" {
            "platform"
        } else {
            "provider"
        };
        list.push(json!({"kind":kind,"amount":amount(&d["amount"])?}));
    }
    Some((list, amount(&bt["fee"])?, amount(&bt["net"])?))
}

/// Read-only transaction details: authorization, captures with Stripe fees, and refunds.
pub async fn inspect(c: &Call<'_>) -> Outcome<Value> {
    let pi = retrieve(c).await?;
    receipts::check_intent(&c.inv, &pi)?;
    let manual = pi["capture_method"] == "manual";
    let mut captures = vec![];
    for cap in receipts::captures(&c.inv, &pi, &recorded(c).await?)? {
        let mut e = entry(
            c,
            &cap.id,
            "completed",
            cap.amount,
            &pi["latest_charge"]["created"],
        );
        if !manual
            && let Some((list, fee, net)) =
                fees(&c.inv, &pi["latest_charge"]["balance_transaction"])
        {
            e["fees"] = json!(list);
            e["fee"] = fee;
            e["net"] = net;
        }
        captures.push(e);
    }
    let authorizations = if manual {
        let status = match pi["status"].as_str().unwrap_or("") {
            "requires_capture" => "authorized",
            "canceled" => "voided",
            "succeeded" => "captured",
            other => other,
        };
        vec![entry(
            c,
            pi["id"].as_str().unwrap_or_default(),
            status,
            c.inv.amount,
            &pi["created"],
        )]
    } else {
        vec![]
    };
    let mut list = vec![];
    for r in refunds(c, &pi).await? {
        list.push(entry(
            c,
            r["id"].as_str().unwrap_or_default(),
            r["status"].as_str().unwrap_or("unknown"),
            c.inv.core(&r["amount"])?,
            &r["created"],
        ));
    }
    let mut v = c.inv.echo(pi["id"].as_str());
    v["details"] = json!({"reference":pi["id"],"status":pi["status"].as_str().unwrap_or("unknown").to_ascii_uppercase(),"createdAt":rfc3339(&pi["created"]),"captures":captures,"authorizations":authorizations,"refunds":list});
    Ok(v)
}

/// Bank transfer instructions of a waiting customer-balance payment.
pub async fn instructions(c: &Call<'_>) -> Outcome<Value> {
    let receipt = observe(c, None).await?;
    let mut v = c.inv.echo(receipt["reference"].as_str());
    match receipt.get("instructions") {
        Some(i) => {
            v["status"] = json!("available");
            v["instructions"] = i.clone();
        }
        None => {
            v["status"] = json!("pending");
            v["instructions"] = Value::Null;
        }
    }
    Ok(v)
}

/// Detaches the Stripe payment method behind a saved-method handle.
pub async fn vault_revoke(c: &Call<'_>) -> Outcome<Value> {
    let reference = c.input()["reference"]
        .as_str()
        .ok_or(Failure::Rejected("Saved method reference required"))?;
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    let saved = store::instrument(&mut tx, &c.inv.tenant, &c.env.name, reference)
        .await?
        .ok_or(Failure::Diagnostic(Diagnostic::SavedMethodsUnavailable))?;
    drop(tx);
    if saved.account_id != c.account_id {
        return Err(Failure::Rejected("Saved method belongs to another account"));
    }
    if saved.state == "active" {
        match c
            .stripe()
            .post(
                &format!("/v1/payment_methods/{}/detach", saved.payment_method_id),
                &Form::new(),
                &c.key("detach", reference),
            )
            .await
        {
            // A method Stripe already detached is revoked as well.
            Ok(_) | Err(Failure::Stripe { .. }) => {}
            Err(e) => return Err(e),
        }
        let mut tx = c.store.tx(&c.inv.tenant).await?;
        store::revoke_instrument(&mut tx, &c.inv.tenant, &c.env.name, reference).await?;
        tx.commit().await?;
    }
    let mut v = c.inv.echo(c.stored.as_ref().map(|s| s.intent_id.as_str()));
    v["vaultRevoked"] = json!(true);
    v["vaultReference"] = json!(reference);
    Ok(v)
}

/// Raises an open card authorization to `input.amountMinor` (Stripe incremental authorization).
pub async fn increment(c: &Call<'_>) -> Outcome<Value> {
    let target = c.input()["amountMinor"]
        .as_i64()
        .filter(|n| *n > c.inv.amount)
        .ok_or(Failure::Rejected("Increment needs a higher amount"))?;
    let pi = retrieve(c).await?;
    if pi["status"] != "requires_capture"
        || pi["latest_charge"]["payment_method_details"]["card"]["incremental_authorization"]["status"]
            != "available"
    {
        return Err(Failure::Conflict(
            "Incremental authorization is not available for this payment",
        ));
    }
    let mut f = Form::new();
    f.set(
        "amount",
        to_stripe(target, &c.inv.currency, c.inv.scale).map_err(Failure::Rejected)?,
    );
    let id = c.intent_id()?;
    let pi = c
        .stripe()
        .post(
            &format!("/v1/payment_intents/{id}/increment_authorization"),
            &f,
            &c.key("increment", &c.inv.request_key),
        )
        .await?;
    let mut v = c.inv.echo(pi["id"].as_str());
    v["status"] = json!("authorized");
    v["confirmed"] = json!(pi["status"] == "requires_capture");
    v["authorizationId"] = pi["id"].clone();
    v["authorizedAmountMinor"] = json!(c.inv.core(&pi["amount"])?);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipts::tests::invoice;

    #[test]
    fn fees_split_provider_and_platform_parts_in_the_invoice_currency() {
        let bt = json!({"currency":"eur","fee":104,"net":1895,"fee_details":[{"type":"stripe_fee","amount":54},{"type":"application_fee","amount":50}]});
        let (list, fee, net) = fees(&invoice(), &bt).unwrap();
        assert_eq!(
            list,
            vec![
                json!({"kind":"provider","amount":{"amountMinor":54,"currency":"EUR","currencyScale":2}}),
                json!({"kind":"platform","amount":{"amountMinor":50,"currency":"EUR","currencyScale":2}})
            ]
        );
        assert_eq!(
            (fee["amountMinor"].as_i64(), net["amountMinor"].as_i64()),
            (Some(104), Some(1895))
        );
        assert!(
            fees(
                &invoice(),
                &json!({"currency":"usd","fee":1,"net":1,"fee_details":[]})
            )
            .is_none()
        );
    }

    #[test]
    fn multicapture_is_read_from_the_authorized_card() {
        assert!(multicapture(
            &json!({"latest_charge":{"payment_method_details":{"card":{"multicapture":{"status":"available"}}}}})
        ));
        assert!(!multicapture(&json!({"latest_charge":"ch_1"})));
    }
}
