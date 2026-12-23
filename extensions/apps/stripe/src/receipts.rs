//! Pure mapping of Stripe PaymentIntents, charges and refunds to the provider-neutral receipts the core admits; a mismatch of attempt, amount or currency is refused, never reported.
use crate::failure::{Failure, Outcome};
use crate::money::{from_stripe, to_stripe};
use serde_json::{Map, Value, json};

/// The immutable invoice and identity of one execute request.
#[derive(Clone, Debug)]
pub struct Invoice {
    pub provider: String,
    pub adapter_version: String,
    pub tenant: String,
    pub attempt: String,
    pub order: String,
    pub environment: String,
    pub account_ref: String,
    pub amount: i64,
    pub currency: String,
    pub scale: u32,
    pub intent: String,
    pub method: String,
    pub channel: String,
    pub operation: String,
    pub request_key: String,
    pub reference: Option<String>,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn bounded_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-:.".contains(&b))
}

impl Invoice {
    /// Reads the execute body; every identity field is required and bounded.
    pub fn parse(body: &Value) -> Outcome<Self> {
        let req = |k: &str| text(body, k).filter(|s| !s.is_empty() && s.len() <= 200);
        let ctx = &body["context"];
        let invoice = Self {
            provider: req("provider").ok_or(Failure::Rejected("provider required"))?,
            adapter_version: req("adapterVersion")
                .ok_or(Failure::Rejected("adapterVersion required"))?,
            tenant: req("tenant").ok_or(Failure::Rejected("tenant required"))?,
            attempt: req("attemptId")
                .filter(|s| bounded_id(s))
                .ok_or(Failure::Rejected("attemptId required"))?,
            order: req("orderId").ok_or(Failure::Rejected("orderId required"))?,
            environment: req("environment").ok_or(Failure::Rejected("environment required"))?,
            account_ref: req("accountRef").ok_or(Failure::Rejected("accountRef required"))?,
            amount: body["amountMinor"]
                .as_i64()
                .filter(|n| *n > 0)
                .ok_or(Failure::Rejected("Positive amountMinor required"))?,
            currency: req("currency")
                .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
                .ok_or(Failure::Rejected("ISO currency required"))?,
            scale: body["currencyScale"]
                .as_u64()
                .filter(|n| *n <= 4)
                .ok_or(Failure::Rejected("currencyScale required"))? as u32,
            intent: text(body, "intent")
                .or_else(|| text(ctx, "intent"))
                .unwrap_or_else(|| "capture".into()),
            method: text(body, "method")
                .or_else(|| text(ctx, "method"))
                .ok_or(Failure::Rejected("method required"))?,
            channel: text(ctx, "channel").unwrap_or_else(|| "default".into()),
            operation: req("operation").ok_or(Failure::Rejected("operation required"))?,
            request_key: req("requestKey").ok_or(Failure::Rejected("requestKey required"))?,
            reference: text(body, "reference").filter(|s| !s.is_empty()),
        };
        if text(body, "apiVersion").as_deref() != Some("1") {
            return Err(Failure::Rejected("Unsupported payment API version"));
        }
        if !["capture", "authorize"].contains(&invoice.intent.as_str()) {
            return Err(Failure::Rejected("Unsupported payment intent"));
        }
        Ok(invoice)
    }

    /// The invoice amount in Stripe's unit for this currency.
    pub fn stripe_amount(&self) -> Outcome<i64> {
        to_stripe(self.amount, &self.currency, self.scale).map_err(Failure::Rejected)
    }

    /// Core minor units of a Stripe amount of this invoice's currency.
    pub fn core(&self, stripe: &Value) -> Outcome<i64> {
        from_stripe(
            stripe
                .as_i64()
                .ok_or(Failure::Rejected("Stripe amount missing"))?,
            &self.currency,
            self.scale,
        )
        .map_err(Failure::Rejected)
    }

    /// The identity block every reply echoes.
    pub fn echo(&self, reference: Option<&str>) -> Value {
        let mut v = json!({"apiVersion":"1","provider":self.provider,"adapterVersion":self.adapter_version,"tenant":self.tenant,"attemptId":self.attempt,"orderId":self.order,"environment":self.environment,"accountRef":self.account_ref,"amountMinor":self.amount,"currency":self.currency,"currencyScale":self.scale});
        if let Some(r) = reference.or(self.reference.as_deref()) {
            v["reference"] = json!(r);
        }
        v
    }
}

/// One capture the service performed, in core minor units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub id: String,
    pub amount: i64,
    pub request_key: Option<String>,
}

/// Refuses a PaymentIntent that belongs to another attempt, tenant, amount or currency.
pub fn check_intent(inv: &Invoice, pi: &Value) -> Outcome<()> {
    if pi["object"] != "payment_intent" || !pi["id"].as_str().is_some_and(bounded_id) {
        return Err(Failure::Rejected("Not a Stripe PaymentIntent"));
    }
    if pi["metadata"]["veyndo_attempt"].as_str() != Some(inv.attempt.as_str())
        || pi["metadata"]["veyndo_tenant"].as_str() != Some(inv.tenant.as_str())
    {
        return Err(Failure::Rejected(
            "PaymentIntent belongs to another attempt",
        ));
    }
    if !pi["currency"]
        .as_str()
        .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
        || inv.core(&pi["amount"])? != inv.amount
    {
        return Err(Failure::Rejected(
            "Stripe amount or currency differs from the invoice",
        ));
    }
    if inv.reference.as_deref().is_some_and(|r| r != pi["id"]) {
        return Err(Failure::Rejected(
            "PaymentIntent differs from the attempt reference",
        ));
    }
    Ok(())
}

fn charge_id(pi: &Value) -> Option<String> {
    pi["latest_charge"]
        .as_str()
        .or_else(|| pi["latest_charge"]["id"].as_str())
        .map(str::to_owned)
}

/// The capture collection Stripe's captured total supports: the recorded captures, or one external capture.
pub fn captures(inv: &Invoice, pi: &Value, recorded: &[Capture]) -> Outcome<Vec<Capture>> {
    let received = inv.core(&pi["amount_received"])?;
    let mut total = 0;
    let mut confirmed = vec![];
    for c in recorded {
        if total + c.amount > received {
            break;
        }
        total += c.amount;
        confirmed.push(c.clone());
    }
    if total == received {
        return Ok(confirmed);
    }
    if recorded.is_empty() && received > 0 {
        let id = charge_id(pi).ok_or(Failure::Rejected("Captured charge missing"))?;
        return Ok(vec![Capture {
            id,
            amount: received,
            request_key: None,
        }]);
    }
    Err(Failure::Conflict(
        "Stripe captured total differs from the recorded captures; review in Stripe",
    ))
}

/// The completed refunds of the PaymentIntent, as the optional `refunds` collection of a captured receipt.
pub fn completed_refunds(inv: &Invoice, refunds: &[Value]) -> Outcome<Vec<Value>> {
    let mut out = vec![];
    for r in refunds.iter().filter(|r| r["status"] == "succeeded") {
        if !r["currency"]
            .as_str()
            .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
        {
            return Err(Failure::Rejected(
                "Refund currency differs from the invoice",
            ));
        }
        let mut entry =
            json!({"id":r["id"],"amountMinor":inv.core(&r["amount"])?,"currency":inv.currency});
        if let Some(key) = r["metadata"]["veyndo_request_key"].as_str() {
            entry["requestKey"] = json!(key);
        }
        if let Some(capture) = r["metadata"]["veyndo_capture"].as_str() {
            entry["captureId"] = json!(capture);
        }
        out.push(entry);
    }
    Ok(out)
}

fn capture_list(inv: &Invoice, list: &[Capture]) -> Vec<Value> {
    list.iter()
        .map(|c| {
            let mut v = json!({"id":c.id,"amountMinor":c.amount,"currency":inv.currency});
            if let Some(k) = &c.request_key {
                v["requestKey"] = json!(k);
            }
            v
        })
        .collect()
}

/// Bank transfer instructions in the core's typed shape, when Stripe supplied an IBAN address.
fn instructions(next: &Value) -> Option<Value> {
    let t = &next["display_bank_transfer_instructions"];
    let reference = t["reference"].as_str()?;
    let iban = t["financial_addresses"]
        .as_array()?
        .iter()
        .find(|a| a["type"] == "iban")?;
    let iban = &iban["iban"];
    Some(json!({
        "kind":"bank_transfer",
        "paymentReference":reference,
        "iban":iban["iban"].as_str()?.replace(' ', ""),
        "bic":iban["bic"].as_str()?,
        "bankName":iban["bank_name"].as_str().unwrap_or("Stripe Payments Europe"),
        "accountHolderName":iban["account_holder_name"].as_str()?,
    }))
}

/// Stripe Radar's verdict on the PaymentIntent's latest charge as the core's receipt `risk` signals (docs/risk.md):
/// `outcome.risk_score` (Radar for Fraud Teams) as the score, the risk level and Radar rule as reasons, a
/// manual-review outcome as `review` and a Radar block as `decline`, the card fingerprint as the instrument key.
/// `None` while the charge has no outcome yet; nothing about the cardholder is copied.
pub fn radar(pi: &Value) -> Option<Value> {
    let charge = &pi["latest_charge"];
    let outcome = charge.get("outcome").filter(|o| o.is_object())?;
    let code = |s: &str| {
        s.chars()
            .map(|c| c.to_ascii_lowercase())
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(40)
            .collect::<String>()
    };
    let mut reasons = vec![];
    if let Some(level) = outcome["risk_level"].as_str().filter(|l| !l.is_empty()) {
        reasons.push(format!("radar_level_{}", code(level)));
    }
    if let Some(reason) = outcome["reason"].as_str().filter(|r| !r.is_empty()) {
        reasons.push(format!("radar_{}", code(reason)));
    }
    let mut risk = Map::new();
    if let Some(score) = outcome["risk_score"].as_u64().filter(|s| *s <= 100) {
        risk.insert("score".into(), json!(score));
    }
    match outcome["type"].as_str() {
        Some("manual_review") => {
            risk.insert("decision".into(), json!("review"));
        }
        Some("blocked") => {
            risk.insert("decision".into(), json!("decline"));
        }
        _ => {}
    }
    if risk.is_empty() && reasons.is_empty() {
        return None;
    }
    risk.insert("reasons".into(), json!(reasons));
    if let Some(id) = charge["id"].as_str().filter(|s| s.len() <= 200) {
        risk.insert("reference".into(), json!(id));
    }
    if let Some(fp) = charge["payment_method_details"]["card"]["fingerprint"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 200)
    {
        risk.insert("instrumentFingerprint".into(), json!(fp));
    }
    Some(Value::Object(risk))
}

/// The receipt for the current PaymentIntent state.
pub fn financial(
    inv: &Invoice,
    pi: &Value,
    recorded: &[Capture],
    refunds: &[Value],
    approval_url: Option<&str>,
) -> Outcome<Value> {
    check_intent(inv, pi)?;
    let reference = pi["id"].as_str().unwrap_or_default();
    let mut v = inv.echo(Some(reference));
    let manual = pi["capture_method"] == "manual";
    let status = pi["status"].as_str().unwrap_or("");
    let authorization = |v: &mut Value| {
        v["authorizationId"] = json!(reference);
        v["authorizedAmountMinor"] = json!(inv.amount);
    };
    match status {
        "requires_payment_method" | "requires_confirmation" | "requires_action" => {
            let next = &pi["next_action"];
            if let Some(i) = instructions(next) {
                v["status"] = json!("pending");
                v["instructions"] = i;
            } else {
                v["status"] = json!("ready");
            }
            if status == "requires_action" && pi["setup_future_usage"] == "off_session" {
                v["authenticationRequired"] = json!(pi["off_session"] == true);
            }
            if let Some(url) = approval_url {
                v["approvalUrl"] = json!(url);
            }
        }
        "processing" => {
            v["status"] = json!("pending");
        }
        "requires_capture" => {
            let list = captures(inv, pi, recorded)?;
            v["confirmed"] = json!(true);
            authorization(&mut v);
            if list.is_empty() {
                v["status"] = json!("authorized");
            } else {
                let settled: i64 = list.iter().map(|c| c.amount).sum();
                v["status"] = json!("partially_captured");
                v["captures"] = json!(capture_list(inv, &list));
                v["settledAmountMinor"] = json!(settled);
                v["captureClosed"] = json!(false);
            }
        }
        "succeeded" => {
            v["confirmed"] = json!(true);
            if manual {
                let list = captures(inv, pi, recorded)?;
                let settled: i64 = list.iter().map(|c| c.amount).sum();
                authorization(&mut v);
                v["status"] = json!(if settled == inv.amount {
                    "captured"
                } else {
                    "partially_captured"
                });
                v["captures"] = json!(capture_list(inv, &list));
                v["settledAmountMinor"] = json!(settled);
                v["captureClosed"] = json!(true);
            } else {
                if inv.core(&pi["amount_received"])? != inv.amount {
                    return Err(Failure::Rejected(
                        "Automatic capture differs from the invoice",
                    ));
                }
                v["status"] = json!("captured");
                v["captureId"] =
                    json!(charge_id(pi).ok_or(Failure::Rejected("Captured charge missing"))?);
                v["settledAmountMinor"] = json!(inv.amount);
            }
            let done = completed_refunds(inv, refunds)?;
            if !done.is_empty() {
                v["refunds"] = json!(done);
            }
        }
        "canceled" => {
            let list = captures(inv, pi, recorded)?;
            v["confirmed"] = json!(true);
            if !list.is_empty() {
                // Releasing the rest of a partially captured authorization keeps the captured money.
                let settled: i64 = list.iter().map(|c| c.amount).sum();
                authorization(&mut v);
                v["status"] = json!(if settled == inv.amount {
                    "captured"
                } else {
                    "partially_captured"
                });
                v["captures"] = json!(capture_list(inv, &list));
                v["settledAmountMinor"] = json!(settled);
                v["captureClosed"] = json!(true);
            } else if manual && charge_id(pi).is_some() && pi["latest_charge"]["status"] != "failed"
            {
                v["status"] = json!("voided");
            } else {
                v["status"] = json!("cancelled");
            }
        }
        _ => return Err(Failure::Rejected("Unknown PaymentIntent status")),
    }
    if let Some(risk) = radar(pi) {
        v["risk"] = risk;
    }
    Ok(v)
}

/// The receipt of one refund operation: refunded with exact evidence, or pending.
pub fn refund(inv: &Invoice, reference: &str, refund: &Value) -> Outcome<Value> {
    if refund["object"] != "refund"
        || refund["payment_intent"].as_str() != Some(reference)
        || !refund["currency"]
            .as_str()
            .is_some_and(|c| c.eq_ignore_ascii_case(&inv.currency))
    {
        return Err(Failure::Rejected("Refund belongs to another payment"));
    }
    let mut v = inv.echo(Some(reference));
    match refund["status"].as_str().unwrap_or("") {
        "succeeded" => {
            v["status"] = json!("refunded");
            v["confirmed"] = json!(true);
            let mut r = Map::new();
            r.insert("id".into(), refund["id"].clone());
            r.insert("amountMinor".into(), json!(inv.core(&refund["amount"])?));
            r.insert("currency".into(), json!(inv.currency));
            if let Some(c) = refund["metadata"]["veyndo_capture"].as_str() {
                r.insert("captureId".into(), json!(c));
            }
            v["refund"] = Value::Object(r);
        }
        "pending" | "requires_action" => v["status"] = json!("refund_pending"),
        _ => return Err(Failure::Conflict("Stripe refund failed or was canceled")),
    }
    Ok(v)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn body() -> Value {
        json!({"apiVersion":"1","provider":"stripe","adapterVersion":"1.0.0","tenant":"workshop","attemptId":"att1","orderId":"ord1","environment":"sandbox","accountRef":"sa_ref","method":"card","intent":"capture","amountMinor":1999,"currency":"EUR","currencyScale":2,"reference":null,"context":{"channel":"default"},"operation":"reconcile","requestKey":"job-1"})
    }
    pub fn invoice() -> Invoice {
        Invoice::parse(&body()).unwrap()
    }
    pub fn intent(status: &str) -> Value {
        json!({"id":"pi_1","object":"payment_intent","amount":1999,"amount_received":0,"currency":"eur","status":status,"capture_method":"automatic_async","latest_charge":null,"metadata":{"veyndo_attempt":"att1","veyndo_tenant":"workshop"}})
    }

    #[test]
    fn radar_outcomes_become_bounded_risk_signals() {
        // Recorded shape of a Stripe test-mode charge reviewed by Radar for Fraud Teams.
        let mut pi = intent("succeeded");
        pi["amount_received"] = json!(1999);
        pi["latest_charge"] = json!({"id":"ch_1","outcome":{"type":"manual_review","risk_level":"elevated","risk_score":72,"reason":"elevated_risk_level","network_status":"approved_by_network"},
            "payment_method_details":{"card":{"brand":"visa","last4":"4242","fingerprint":"Xt5EWLLDS7FJjR1c"}},"billing_details":{"email":"buyer@example.test"}});
        let v = financial(&invoice(), &pi, &[], &[], None).unwrap();
        assert_eq!(
            v["risk"],
            json!({"score":72,"decision":"review","reasons":["radar_level_elevated","radar_elevated_risk_level"],"reference":"ch_1","instrumentFingerprint":"Xt5EWLLDS7FJjR1c"})
        );
        assert!(
            !v["risk"].to_string().contains("buyer@"),
            "no cardholder data"
        );
        // Standard Radar: level only, no score; a block is a decline.
        let blocked = json!({"latest_charge":{"id":"ch_2","outcome":{"type":"blocked","risk_level":"highest","reason":"highest_risk_level"}}});
        let r = radar(&blocked).unwrap();
        assert_eq!((r.get("score"), &r["decision"]), (None, &json!("decline")));
        // No outcome yet (or an unexpanded charge ID): no signals.
        assert!(radar(&json!({"latest_charge":"ch_3"})).is_none());
        assert!(radar(&json!({"latest_charge":{"id":"ch_4"}})).is_none());
        // An out-of-range score is dropped, never forwarded.
        let odd = json!({"latest_charge":{"outcome":{"risk_score":250,"risk_level":"normal"}}});
        assert!(radar(&odd).unwrap().get("score").is_none());
    }

    #[test]
    fn the_echo_repeats_the_exact_identity_and_invoice() {
        let v = invoice().echo(Some("pi_1"));
        for (k, e) in [
            ("tenant", json!("workshop")),
            ("attemptId", json!("att1")),
            ("orderId", json!("ord1")),
            ("accountRef", json!("sa_ref")),
            ("amountMinor", json!(1999)),
            ("currency", json!("EUR")),
            ("currencyScale", json!(2)),
            ("reference", json!("pi_1")),
        ] {
            assert_eq!(v[k], e, "{k}");
        }
    }

    #[test]
    fn incomplete_or_foreign_bodies_are_refused() {
        for (k, bad) in [
            ("apiVersion", json!("2")),
            ("amountMinor", json!(0)),
            ("currency", json!("eur")),
            ("currencyScale", json!(9)),
            ("attemptId", json!("../x")),
            ("intent", json!("sale")),
        ] {
            let mut b = body();
            b[k] = bad;
            assert!(Invoice::parse(&b).is_err(), "{k}");
        }
    }

    #[test]
    fn open_states_are_ready_and_carry_the_approval_link() {
        for s in [
            "requires_payment_method",
            "requires_confirmation",
            "requires_action",
        ] {
            let v = financial(
                &invoice(),
                &intent(s),
                &[],
                &[],
                Some("https://pay.example.test/go/x"),
            )
            .unwrap();
            assert_eq!(v["status"], "ready");
            assert!(v.get("confirmed").is_none());
            assert_eq!(v["approvalUrl"], "https://pay.example.test/go/x");
        }
        assert_eq!(
            financial(&invoice(), &intent("processing"), &[], &[], None).unwrap()["status"],
            "pending"
        );
    }

    #[test]
    fn automatic_capture_reports_the_full_invoice_with_the_charge() {
        let mut pi = intent("succeeded");
        pi["amount_received"] = json!(1999);
        pi["latest_charge"] = json!("ch_1");
        let refunds = vec![
            json!({"id":"re_1","status":"succeeded","amount":500,"currency":"eur","metadata":{"veyndo_request_key":"job-r"}}),
            json!({"id":"re_2","status":"pending","amount":100,"currency":"eur","metadata":{}}),
        ];
        let v = financial(&invoice(), &pi, &[], &refunds, None).unwrap();
        assert_eq!(
            (
                v["status"].as_str(),
                v["captureId"].as_str(),
                v["settledAmountMinor"].as_i64(),
                v["confirmed"].as_bool()
            ),
            (Some("captured"), Some("ch_1"), Some(1999), Some(true))
        );
        assert_eq!(
            v["refunds"],
            json!([{"id":"re_1","amountMinor":500,"currency":"EUR","requestKey":"job-r"}])
        );
    }

    #[test]
    fn negative_controls_wrong_amount_currency_attempt_and_reference() {
        let inv = invoice();
        let mut wrong = intent("succeeded");
        wrong["amount"] = json!(2000);
        assert!(financial(&inv, &wrong, &[], &[], None).is_err());
        let mut wrong = intent("succeeded");
        wrong["currency"] = json!("usd");
        assert!(financial(&inv, &wrong, &[], &[], None).is_err());
        let mut wrong = intent("succeeded");
        wrong["metadata"]["veyndo_attempt"] = json!("other");
        assert!(financial(&inv, &wrong, &[], &[], None).is_err());
        let mut wrong = intent("succeeded");
        wrong["metadata"]["veyndo_tenant"] = json!("atelier");
        assert!(financial(&inv, &wrong, &[], &[], None).is_err());
        let mut b = body();
        b["reference"] = json!("pi_other");
        assert!(
            financial(
                &Invoice::parse(&b).unwrap(),
                &intent("processing"),
                &[],
                &[],
                None
            )
            .is_err()
        );
        let mut partial = intent("succeeded");
        partial["amount_received"] = json!(1000);
        partial["latest_charge"] = json!("ch_1");
        assert!(financial(&inv, &partial, &[], &[], None).is_err());
    }

    #[test]
    fn manual_capture_authorizes_then_reports_capture_collections() {
        let mut b = body();
        b["intent"] = json!("authorize");
        let inv = Invoice::parse(&b).unwrap();
        let mut pi = intent("requires_capture");
        pi["capture_method"] = json!("manual");
        pi["latest_charge"] = json!("ch_9");
        let v = financial(&inv, &pi, &[], &[], None).unwrap();
        assert_eq!(
            (
                v["status"].as_str(),
                v["authorizationId"].as_str(),
                v["authorizedAmountMinor"].as_i64()
            ),
            (Some("authorized"), Some("pi_1"), Some(1999))
        );
        let first = Capture {
            id: "ch_9.1".into(),
            amount: 1000,
            request_key: Some("job-c1".into()),
        };
        pi["amount_received"] = json!(1000);
        let v = financial(&inv, &pi, std::slice::from_ref(&first), &[], None).unwrap();
        assert_eq!(v["status"], "partially_captured");
        assert_eq!(
            v["captures"],
            json!([{"id":"ch_9.1","amountMinor":1000,"currency":"EUR","requestKey":"job-c1"}])
        );
        assert_eq!(
            (
                v["settledAmountMinor"].as_i64(),
                v["captureClosed"].as_bool()
            ),
            (Some(1000), Some(false))
        );
        let second = Capture {
            id: "ch_9.2".into(),
            amount: 999,
            request_key: Some("job-c2".into()),
        };
        pi["status"] = json!("succeeded");
        pi["amount_received"] = json!(1999);
        let v = financial(&inv, &pi, &[first.clone(), second], &[], None).unwrap();
        assert_eq!(
            (
                v["status"].as_str(),
                v["settledAmountMinor"].as_i64(),
                v["captureClosed"].as_bool()
            ),
            (Some("captured"), Some(1999), Some(true))
        );
        // A final partial capture closes the authorization with the captured part only.
        pi["amount_received"] = json!(1000);
        let v = financial(&inv, &pi, &[first], &[], None).unwrap();
        assert_eq!(
            (v["status"].as_str(), v["captureClosed"].as_bool()),
            (Some("partially_captured"), Some(true))
        );
    }

    #[test]
    fn a_dashboard_capture_without_records_is_one_external_capture_and_a_gap_is_a_conflict() {
        let mut b = body();
        b["intent"] = json!("authorize");
        let inv = Invoice::parse(&b).unwrap();
        let mut pi = intent("succeeded");
        pi["capture_method"] = json!("manual");
        pi["latest_charge"] = json!("ch_7");
        pi["amount_received"] = json!(1999);
        assert_eq!(
            financial(&inv, &pi, &[], &[], None).unwrap()["captures"][0]["id"],
            "ch_7"
        );
        let recorded = [Capture {
            id: "ch_7.1".into(),
            amount: 500,
            request_key: None,
        }];
        assert!(matches!(
            financial(&inv, &pi, &recorded, &[], None),
            Err(Failure::Conflict(_))
        ));
    }

    #[test]
    fn cancellation_distinguishes_void_release_and_never_paid() {
        let inv = invoice();
        assert_eq!(
            financial(&inv, &intent("canceled"), &[], &[], None).unwrap()["status"],
            "cancelled"
        );
        let mut pi = intent("canceled");
        pi["capture_method"] = json!("manual");
        pi["latest_charge"] = json!("ch_2");
        assert_eq!(
            financial(&inv, &pi, &[], &[], None).unwrap()["status"],
            "voided"
        );
        pi["amount_received"] = json!(700);
        let v = financial(
            &inv,
            &pi,
            &[Capture {
                id: "ch_2.1".into(),
                amount: 700,
                request_key: None,
            }],
            &[],
            None,
        )
        .unwrap();
        assert_eq!(
            (v["status"].as_str(), v["captureClosed"].as_bool()),
            (Some("partially_captured"), Some(true))
        );
    }

    #[test]
    fn bank_transfer_instructions_become_typed_pending_evidence() {
        let mut pi = intent("requires_action");
        pi["next_action"] = json!({"type":"display_bank_transfer_instructions","display_bank_transfer_instructions":{"reference":"REF123","financial_addresses":[{"type":"iban","iban":{"iban":"DE89 3704 0044 0532 0130 00","bic":"COBADEFFXXX","account_holder_name":"Stripe Technology Europe","country":"DE"}}]}});
        let v = financial(&invoice(), &pi, &[], &[], None).unwrap();
        assert_eq!(v["status"], "pending");
        assert_eq!(v["instructions"]["iban"], "DE89370400440532013000");
        assert_eq!(v["instructions"]["paymentReference"], "REF123");
    }

    #[test]
    fn three_decimal_and_zero_decimal_invoices_convert_exactly() {
        let mut b = body();
        b["currency"] = json!("KWD");
        b["currencyScale"] = json!(3);
        b["amountMinor"] = json!(7120);
        let inv = Invoice::parse(&b).unwrap();
        let mut pi = intent("processing");
        pi["currency"] = json!("kwd");
        pi["amount"] = json!(7120);
        assert!(financial(&inv, &pi, &[], &[], None).is_ok());
        b["currency"] = json!("JPY");
        b["currencyScale"] = json!(0);
        b["amountMinor"] = json!(7123);
        let inv = Invoice::parse(&b).unwrap();
        pi["currency"] = json!("jpy");
        pi["amount"] = json!(7123);
        assert!(financial(&inv, &pi, &[], &[], None).is_ok());
    }

    #[test]
    fn refunds_are_exact_pending_or_refused() {
        let inv = invoice();
        let r = json!({"id":"re_1","object":"refund","payment_intent":"pi_1","amount":500,"currency":"eur","status":"succeeded","metadata":{}});
        let v = refund(&inv, "pi_1", &r).unwrap();
        assert_eq!(
            v["refund"],
            json!({"id":"re_1","amountMinor":500,"currency":"EUR"})
        );
        assert_eq!(v["status"], "refunded");
        let mut pending = r.clone();
        pending["status"] = json!("pending");
        assert_eq!(
            refund(&inv, "pi_1", &pending).unwrap()["status"],
            "refund_pending"
        );
        let mut failed = r.clone();
        failed["status"] = json!("failed");
        assert!(refund(&inv, "pi_1", &failed).is_err());
        assert!(refund(&inv, "pi_other", &r).is_err());
        let mut usd = r;
        usd["currency"] = json!("usd");
        assert!(refund(&inv, "pi_1", &usd).is_err());
    }
}
