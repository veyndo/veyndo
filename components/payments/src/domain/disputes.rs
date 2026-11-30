//! Provider-neutral disputes: the typed provider record, its monotonic state machine, the funds the bank holds back and the merchant's bounded evidence.
use crate::domain::attempt::Attempt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::{Result, bad, conflict};

/// Every dispute state a provider may report.
pub const STATES: [&str; 7] = [
    "warning_needs_response",
    "warning_under_review",
    "warning_closed",
    "needs_response",
    "under_review",
    "won",
    "lost",
];

/// The closed set of dispute reasons; anything else is recorded as `general`.
pub const REASONS: [&str; 8] = [
    "fraudulent",
    "duplicate",
    "product_not_received",
    "product_unacceptable",
    "subscription_canceled",
    "credit_not_processed",
    "unrecognized",
    "general",
];

/// A dispute fee the provider charged the merchant.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fee {
    pub category: String,
    pub amount_minor: i64,
    pub currency: String,
}

/// One dispute as a provider reports it; unknown fields are refused.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reported {
    pub id: String,
    pub status: String,
    pub reason: String,
    pub amount_minor: i64,
    pub currency: String,
    #[serde(default)]
    pub capture_id: Option<String>,
    #[serde(default)]
    pub funds_withdrawn_minor: i64,
    #[serde(default)]
    pub funds_reinstated_minor: i64,
    #[serde(default)]
    pub evidence_due_by: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub network_reason_code: Option<String>,
    #[serde(default)]
    pub fees: Vec<Fee>,
    #[serde(default)]
    pub evidence_submitted_at: Option<String>,
}

/// An opaque provider identifier: 1..=200 characters of letters, digits and `_-:.`.
pub fn opaque(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-:.".contains(&b))
}

/// A parsed RFC 3339 timestamp.
pub fn timestamp(value: &str) -> Result<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|t| t.with_timezone(&chrono::Utc))
        .map_err(|_| bad("Dispute timestamp must be RFC 3339"))
}

/// Whether the state ends the dispute.
pub fn terminal(status: &str) -> bool {
    ["won", "lost", "warning_closed"].contains(&status)
}

/// Whether the merchant can still respond with evidence.
pub fn needs_response(status: &str) -> bool {
    ["needs_response", "warning_needs_response"].contains(&status)
}

/// The order of a state: an inquiry can become a chargeback, review follows a response, and a
/// terminal state never regresses or changes into another terminal state.
fn rank(status: &str) -> Option<u8> {
    Some(match status {
        "warning_needs_response" => 0,
        "warning_under_review" => 1,
        "needs_response" => 2,
        "under_review" => 3,
        "warning_closed" | "won" | "lost" => 4,
        _ => return None,
    })
}

/// A reported state may follow the stored one.
pub fn transition(current: &str, next: &str) -> Result<()> {
    let (Some(from), Some(to)) = (rank(current), rank(next)) else {
        return Err(bad("Unknown dispute state"));
    };
    if current == next || (!terminal(current) && to >= from) {
        Ok(())
    } else {
        Err(conflict("Invalid dispute transition"))
    }
}

/// The money the bank holds back for one dispute: withdrawn and not yet reinstated.
pub fn held(withdrawn: i64, reinstated: i64) -> i64 {
    withdrawn.saturating_sub(reinstated).max(0)
}

/// The refundable balance of a captured payment once dispute holds are deducted.
pub fn refundable(captured: i64, refunded: i64, held: i64) -> i64 {
    captured
        .saturating_sub(refunded)
        .saturating_sub(held)
        .max(0)
}

impl Reported {
    /// Validates the report against the attempt it belongs to and returns the normalized reason.
    pub fn validate(&self, p: &Attempt, captured: i64) -> Result<&'static str> {
        if !opaque(&self.id) || !STATES.contains(&self.status.as_str()) {
            return Err(bad("Invalid dispute identity or state"));
        }
        if self.currency != p.currency
            || self.amount_minor <= 0
            || self.amount_minor > captured
            || self.funds_withdrawn_minor < 0
            || self.funds_reinstated_minor < 0
            || self.funds_reinstated_minor > self.funds_withdrawn_minor
            || self.funds_withdrawn_minor > self.amount_minor
        {
            return Err(bad("Dispute amounts do not match the captured payment"));
        }
        if self.status == "won" && self.funds_reinstated_minor != self.funds_withdrawn_minor {
            return Err(bad("A won dispute reinstates every withdrawn amount"));
        }
        if self.status.starts_with("warning_") && self.funds_withdrawn_minor != 0 {
            return Err(bad("An inquiry does not withdraw funds"));
        }
        if needs_response(&self.status) && self.evidence_due_by.is_none() {
            return Err(bad("An open dispute needs its evidence deadline"));
        }
        for value in [&self.evidence_due_by, &self.evidence_submitted_at]
            .into_iter()
            .flatten()
            .chain([&self.created_at])
        {
            timestamp(value)?;
        }
        if self
            .network_reason_code
            .as_ref()
            .is_some_and(|c| c.is_empty() || c.len() > 16)
            || self.capture_id.as_ref().is_some_and(|c| !opaque(c))
            || self.fees.len() > 8
            || self.fees.iter().any(|f| {
                !["provider", "platform", "tax"].contains(&f.category.as_str())
                    || f.amount_minor < 0
                    || f.currency.len() != 3
            })
        {
            return Err(bad("Invalid dispute details"));
        }
        Ok(REASONS
            .iter()
            .find(|r| **r == self.reason)
            .copied()
            .unwrap_or("general"))
    }
}

/// Longest text the core accepts for one long evidence field, and for a short explanation.
const LONG: usize = 20_000;
const SHORT: usize = 2_000;

/// Shipping evidence: the carrier, tracking number and shipment date.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shipping {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipped_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
}

/// One text document attached to the evidence.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceDocument {
    pub kind: String,
    pub name: String,
    pub content_type: String,
    pub text: String,
}

/// The evidence a merchant collects for one dispute; every field is optional text.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_communication: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_policy_disclosure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancellation_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancellation_rebuttal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipping: Option<Shipping>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate_charge_explanation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncategorized_text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<EvidenceDocument>,
}

/// The document kinds the provider contract names.
pub const DOCUMENT_KINDS: [&str; 7] = [
    "refund_policy",
    "terms",
    "invoice",
    "receipt",
    "shipping_label",
    "customer_communication",
    "other",
];

fn within(value: &Option<String>, limit: usize) -> bool {
    value.as_ref().is_none_or(|v| v.chars().count() <= limit)
}

fn date(value: &Option<String>) -> bool {
    value
        .as_ref()
        .is_none_or(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok())
}

impl Evidence {
    /// Bounds every field, the document kinds and the serialized size the provider request allows.
    pub fn validate(&self) -> Result<()> {
        let shipping = self.shipping.clone().unwrap_or_default();
        let fits = [
            (&self.product_description, LONG),
            (&self.customer_communication, LONG),
            (&self.refund_policy, LONG),
            (&self.refund_policy_disclosure, SHORT),
            (&self.cancellation_policy, LONG),
            (&self.cancellation_rebuttal, SHORT),
            (&self.duplicate_charge_explanation, SHORT),
            (&self.uncategorized_text, LONG),
            (&shipping.carrier, 100),
            (&shipping.tracking_number, 100),
            (&shipping.documentation, SHORT),
        ]
        .iter()
        .all(|(value, limit)| within(value, *limit));
        if !fits
            || !date(&self.service_date)
            || !date(&shipping.shipped_at)
            || self.documents.len() > 8
            || self.documents.iter().any(|d| {
                !DOCUMENT_KINDS.contains(&d.kind.as_str())
                    || d.name.is_empty()
                    || d.name.chars().count() > 100
                    || d.content_type != "text/plain"
                    || d.text.chars().count() > LONG
            })
        {
            return Err(bad("Dispute evidence exceeds its limits"));
        }
        // The whole provider request is bounded at 64 KiB; evidence keeps room for the envelope.
        if serde_json::to_vec(self).map_or(usize::MAX, |b| b.len()) > 56 * 1024 {
            return Err(bad("Dispute evidence exceeds 56 KiB"));
        }
        Ok(())
    }

    /// Whether the merchant supplied anything at all.
    pub fn is_empty(&self) -> bool {
        self == &Evidence::default()
    }
}

/// Reads the reported disputes of a provider answer; absent means none were reported.
pub fn reported(answer: &Value) -> Result<Vec<Reported>> {
    match answer.get("disputes") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(list) => {
            let list: Vec<Reported> = serde_json::from_value(list.clone())
                .map_err(|_| bad("Invalid provider dispute report"))?;
            if list.len() > 20 {
                return Err(bad("Too many disputes in one report"));
            }
            Ok(list)
        }
    }
}

/// The single dispute a dispute operation answers with.
pub fn answered(answer: &Value) -> Result<Reported> {
    serde_json::from_value(answer.get("dispute").cloned().unwrap_or(Value::Null))
        .map_err(|_| bad("Provider did not return the dispute"))
}

/// The event kind a stored change publishes: a new dispute, a terminal outcome or an update.
pub fn event_kind(previous: Option<&str>, next: &str) -> Option<&'static str> {
    match (previous, next) {
        (None, _) => Some("payment.dispute.created"),
        (Some(old), new) if old == new => None,
        (_, "won") => Some("payment.dispute.won"),
        (_, "lost") => Some("payment.dispute.lost"),
        _ => Some("payment.dispute.updated"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attempt::sample;
    use serde_json::json;

    fn report(status: &str, withdrawn: i64, reinstated: i64) -> Reported {
        serde_json::from_value(json!({"id":"dp_1","status":status,"reason":"fraudulent","amountMinor":1000,"currency":"EUR","fundsWithdrawnMinor":withdrawn,"fundsReinstatedMinor":reinstated,"evidenceDueBy":"2026-12-12T23:59:59Z","createdAt":"2026-11-29T10:00:00Z"})).unwrap()
    }

    #[test]
    fn disputes_never_regress_and_terminal_outcomes_are_final() {
        assert!(transition("warning_needs_response", "needs_response").is_ok());
        assert!(transition("needs_response", "under_review").is_ok());
        assert!(transition("under_review", "won").is_ok());
        assert!(transition("under_review", "needs_response").is_err());
        assert!(transition("won", "lost").is_err());
        assert!(transition("lost", "won").is_err());
        assert!(transition("lost", "lost").is_ok());
        assert!(transition("warning_closed", "needs_response").is_err());
        assert!(transition("bogus", "won").is_err());
    }

    #[test]
    fn reports_are_bound_to_the_captured_amount_and_their_state() {
        let p = sample();
        assert_eq!(
            report("needs_response", 1000, 0)
                .validate(&p, 1000)
                .unwrap(),
            "fraudulent"
        );
        assert!(report("needs_response", 1000, 0).validate(&p, 999).is_err());
        assert!(report("won", 1000, 0).validate(&p, 1000).is_err());
        assert!(report("won", 1000, 1000).validate(&p, 1000).is_ok());
        assert!(
            report("warning_needs_response", 10, 0)
                .validate(&p, 1000)
                .is_err()
        );
        assert!(report("lost", 10, 20).validate(&p, 1000).is_err());
        let mut unknown = report("lost", 1000, 0);
        unknown.reason = "aliens".into();
        assert_eq!(unknown.validate(&p, 1000).unwrap(), "general");
        let mut foreign = report("lost", 1000, 0);
        foreign.currency = "USD".into();
        assert!(foreign.validate(&p, 1000).is_err());
        assert!(
            serde_json::from_value::<Reported>(json!({"id":"x","status":"lost","reason":"general","amountMinor":1,"currency":"EUR","createdAt":"2026-11-29T10:00:00Z","cardNumber":"4242"}))
                .is_err()
        );
    }

    #[test]
    fn evidence_is_bounded_and_text_only() {
        let mut e = Evidence {
            product_description: Some("Notebook".into()),
            service_date: Some("2026-11-20".into()),
            ..Evidence::default()
        };
        assert!(e.validate().is_ok());
        e.service_date = Some("20.11.2026".into());
        assert!(e.validate().is_err());
        e.service_date = None;
        e.documents.push(EvidenceDocument {
            kind: "terms".into(),
            name: "terms.pdf".into(),
            content_type: "application/pdf".into(),
            text: "x".into(),
        });
        assert!(e.validate().is_err());
        e.documents[0].content_type = "text/plain".into();
        assert!(e.validate().is_ok());
        e.uncategorized_text = Some("x".repeat(LONG + 1));
        assert!(e.validate().is_err());
    }

    #[test]
    fn events_follow_the_stored_change() {
        assert_eq!(
            event_kind(None, "needs_response"),
            Some("payment.dispute.created")
        );
        assert_eq!(
            event_kind(Some("under_review"), "won"),
            Some("payment.dispute.won")
        );
        assert_eq!(
            event_kind(Some("under_review"), "lost"),
            Some("payment.dispute.lost")
        );
        assert_eq!(
            event_kind(Some("needs_response"), "under_review"),
            Some("payment.dispute.updated")
        );
        assert_eq!(event_kind(Some("lost"), "lost"), None);
    }
}
