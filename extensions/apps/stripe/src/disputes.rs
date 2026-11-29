//! Stripe disputes of an attempt in the core's dispute contract: status, reason, withdrawn and reinstated funds, fees, and evidence submission or acceptance.
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::intents::Call;
use crate::receipts::Invoice;
use serde_json::{Value, json};

const REASONS: &[&str] = &[
    "fraudulent",
    "duplicate",
    "product_not_received",
    "product_unacceptable",
    "subscription_canceled",
    "credit_not_processed",
    "unrecognized",
    "general",
];
const STATES: &[&str] = &[
    "warning_needs_response",
    "warning_under_review",
    "warning_closed",
    "needs_response",
    "under_review",
    "won",
    "lost",
];

fn rfc3339(v: &Value) -> Option<String> {
    v.as_i64()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339())
}

/// One Stripe dispute as the core's `Dispute` object.
pub fn map(inv: &Invoice, d: &Value) -> Outcome<Value> {
    if d["object"] != "dispute"
        || !d["currency"]
            .as_str()
            .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
    {
        return Err(Failure::Rejected("Dispute belongs to another payment"));
    }
    let amount = inv.core(&d["amount"])?;
    let status = d["status"].as_str().unwrap_or("");
    let status = if status == "prevented" {
        "warning_closed"
    } else if STATES.contains(&status) {
        status
    } else {
        "under_review"
    };
    let reason = d["reason"]
        .as_str()
        .filter(|r| REASONS.contains(r))
        .unwrap_or("general");
    let transactions = d["balance_transactions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let withdrawn = if transactions
        .iter()
        .any(|t| t["amount"].as_i64().unwrap_or(0) < 0)
    {
        amount
    } else {
        0
    };
    let reinstated = if transactions
        .iter()
        .any(|t| t["amount"].as_i64().unwrap_or(0) > 0)
    {
        withdrawn
    } else {
        0
    };
    let mut fees = vec![];
    for t in &transactions {
        if t["fee"].as_i64().unwrap_or(0) > 0
            && t["currency"]
                .as_str()
                .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
        {
            fees.push(json!({"category":"provider","amountMinor":inv.core(&t["fee"])?,"currency":inv.currency}));
        }
    }
    let mut v = json!({"id":d["id"],"status":status,"reason":reason,"amountMinor":amount,"currency":inv.currency,"fundsWithdrawnMinor":withdrawn,"fundsReinstatedMinor":reinstated,"createdAt":rfc3339(&d["created"]),"fees":fees});
    if ["warning_needs_response", "needs_response"].contains(&status) {
        v["evidenceDueBy"] = json!(rfc3339(&d["evidence_details"]["due_by"]));
    }
    if let Some(code) = d["network_reason_code"].as_str().filter(|c| c.len() <= 16) {
        v["networkReasonCode"] = json!(code);
    }
    Ok(v)
}

/// The disputes of the attempt's PaymentIntent (at most 20).
pub async fn list(c: &Call<'_>, pi: &Value) -> Outcome<Vec<Value>> {
    let mut q = Form::new();
    q.set("payment_intent", pi["id"].as_str().unwrap_or_default())
        .set("limit", 20);
    let found = c.stripe().get("/v1/disputes", &q).await?;
    found["data"]
        .as_array()
        .map(|a| a.iter().map(|d| map(&c.inv, d)).collect())
        .unwrap_or(Ok(vec![]))
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Stripe's evidence fields for the contract's evidence; file-only texts are kept as labelled uncategorized text.
pub fn evidence(e: &Value, submit: bool) -> Form {
    let mut f = Form::new();
    let text = |k: &str| e[k].as_str().filter(|s| !s.trim().is_empty());
    for (from, to, limit) in [
        ("productDescription", "product_description", 20_000),
        ("refundPolicyDisclosure", "refund_policy_disclosure", 2_000),
        ("cancellationRebuttal", "cancellation_rebuttal", 2_000),
        (
            "duplicateChargeExplanation",
            "duplicate_charge_explanation",
            2_000,
        ),
    ] {
        if let Some(s) = text(from) {
            f.set(format!("evidence[{to}]"), clip(s, limit));
        }
    }
    if let Some(d) = text("serviceDate") {
        f.set("evidence[service_date]", clip(d, 10));
    }
    let shipping = &e["shipping"];
    for (from, to) in [
        ("carrier", "shipping_carrier"),
        ("trackingNumber", "shipping_tracking_number"),
        ("shippedAt", "shipping_date"),
    ] {
        if let Some(s) = shipping[from].as_str().filter(|s| !s.is_empty()) {
            f.set(format!("evidence[{to}]"), clip(s, 200));
        }
    }
    let mut sections = vec![];
    for (label, value) in [
        ("Customer communication", text("customerCommunication")),
        ("Refund policy", text("refundPolicy")),
        ("Cancellation policy", text("cancellationPolicy")),
        ("Shipping documentation", shipping["documentation"].as_str()),
        ("Order reference", text("orderReference")),
    ] {
        if let Some(v) = value {
            sections.push(format!("{label}:\n{v}"));
        }
    }
    for d in e["documents"].as_array().into_iter().flatten() {
        if let (Some(kind), Some(body)) = (d["kind"].as_str(), d["text"].as_str()) {
            sections.push(format!(
                "{kind} ({}):\n{body}",
                d["name"].as_str().unwrap_or("document")
            ));
        }
    }
    if let Some(u) = text("uncategorizedText") {
        sections.insert(0, u.to_owned());
    }
    if !sections.is_empty() {
        f.set(
            "evidence[uncategorized_text]",
            clip(&sections.join("\n\n"), 20_000),
        );
    }
    f.set("submit", submit);
    f
}

async fn owned(c: &Call<'_>, id: &str) -> Outcome<Value> {
    let d = c
        .stripe()
        .get(&format!("/v1/disputes/{id}"), &Form::new())
        .await?;
    if d["payment_intent"].as_str() != Some(c.intent_id()?) {
        return Err(Failure::Rejected("Dispute belongs to another payment"));
    }
    Ok(d)
}

/// `dispute_sync`, `dispute_evidence` and `dispute_accept` on execute.
pub async fn handle(c: &Call<'_>) -> Outcome<Value> {
    let mut v = c.inv.echo(c.stored.as_ref().map(|s| s.intent_id.as_str()));
    if c.inv.operation == "dispute_sync" {
        let pi = json!({"id":c.intent_id()?});
        v["disputes"] = json!(list(c, &pi).await?);
        return Ok(v);
    }
    let id = c.input()["disputeId"]
        .as_str()
        .filter(|s| s.starts_with("dp_") || s.starts_with("du_"))
        .ok_or(Failure::Rejected("disputeId required"))?;
    let current = owned(c, id).await?;
    let updated = if c.inv.operation == "dispute_accept" {
        c.stripe()
            .post(
                &format!("/v1/disputes/{id}/close"),
                &Form::new(),
                &c.key("dispute_close", id),
            )
            .await?
    } else {
        if !["needs_response", "warning_needs_response"]
            .contains(&current["status"].as_str().unwrap_or(""))
        {
            return Err(Failure::Conflict("Dispute no longer accepts evidence"));
        }
        let submit = c.input()["submit"].as_bool().unwrap_or(false);
        let f = evidence(&c.input()["evidence"], submit);
        c.stripe()
            .post(
                &format!("/v1/disputes/{id}"),
                &f,
                &c.key("dispute_evidence", &c.inv.request_key),
            )
            .await?
    };
    let mut d = map(&c.inv, &updated)?;
    if c.inv.operation == "dispute_evidence" && c.input()["submit"] == true {
        d["evidenceSubmittedAt"] = json!(chrono::Utc::now().to_rfc3339());
    }
    v["dispute"] = d;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipts::tests::invoice;

    #[test]
    fn a_lost_and_a_won_dispute_report_withdrawn_and_reinstated_funds() {
        let open = json!({"id":"dp_1","object":"dispute","amount":1999,"currency":"eur","status":"needs_response","reason":"fraudulent","created":1764410400,"evidence_details":{"due_by":1765497599},"balance_transactions":[{"amount":-1999,"fee":1500,"currency":"eur"}],"network_reason_code":"10.4"});
        let v = map(&invoice(), &open).unwrap();
        assert_eq!(
            (
                v["fundsWithdrawnMinor"].as_i64(),
                v["fundsReinstatedMinor"].as_i64()
            ),
            (Some(1999), Some(0))
        );
        assert_eq!(
            v["fees"],
            json!([{"category":"provider","amountMinor":1500,"currency":"EUR"}])
        );
        assert!(v["evidenceDueBy"].is_string());
        let mut won = open.clone();
        won["status"] = json!("won");
        won["balance_transactions"] = json!([{"amount":-1999,"fee":1500,"currency":"eur"},{"amount":1999,"fee":0,"currency":"eur"}]);
        let v = map(&invoice(), &won).unwrap();
        assert_eq!(v["fundsReinstatedMinor"], 1999);
        assert!(v.get("evidenceDueBy").is_none());
    }

    #[test]
    fn unknown_reasons_and_foreign_currencies_follow_the_contract() {
        let d = json!({"id":"dp_2","object":"dispute","amount":100,"currency":"eur","status":"warning_needs_response","reason":"bank_cannot_process","balance_transactions":[]});
        assert_eq!(map(&invoice(), &d).unwrap()["reason"], "general");
        let mut usd = d;
        usd["currency"] = json!("usd");
        assert!(map(&invoice(), &usd).is_err());
    }

    #[test]
    fn evidence_maps_text_fields_and_keeps_file_only_texts_labelled() {
        let f = evidence(
            &json!({"productDescription":"Notebook","shipping":{"carrier":"DHL","trackingNumber":"00340","shippedAt":"2026-11-21"},"customerCommunication":"Mail from buyer","documents":[{"kind":"invoice","name":"invoice.txt","text":"Total 19.99"}]}),
            true,
        );
        assert_eq!(f.get("evidence[product_description]"), Some("Notebook"));
        assert_eq!(f.get("evidence[shipping_tracking_number]"), Some("00340"));
        let text = f.get("evidence[uncategorized_text]").unwrap();
        assert!(
            text.contains("Customer communication:\nMail from buyer")
                && text.contains("invoice (invoice.txt):\nTotal 19.99")
        );
        assert_eq!(f.get("submit"), Some("true"));
    }
}
