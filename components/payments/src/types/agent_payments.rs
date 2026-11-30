//! Rows of agent payments the store returns: policy rows, the evidence of one agent purchase and merchant approvals.
use serde::Serialize;
use serde_json::Value;

/// One stored agent policy row.
pub struct PolicyRow {
    pub agent: String,
    pub allowed: bool,
    pub max_order_minor: Option<i64>,
    pub max_day_minor: Option<i64>,
    pub mandate_required: bool,
    pub approval_threshold_minor: Option<i64>,
    pub blocked_categories: Value,
    pub revision: i64,
}

/// The evidence of one agent purchase, with the payment state of its attempt.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPaymentRow {
    pub id: String,
    pub order_id: String,
    pub attempt_id: Option<String>,
    pub agent: String,
    pub identity: Option<Value>,
    pub protocol: String,
    pub amount_minor: i64,
    pub currency: String,
    pub credential_kind: Option<String>,
    pub credential_scheme: Option<String>,
    pub token_digest: Option<String>,
    pub constraints: Option<Value>,
    pub mandates: Option<Value>,
    pub approval_id: Option<String>,
    pub state: String,
    pub refusal: Option<String>,
    pub provider_ref: Option<String>,
    pub payment_state: Option<String>,
    /// Unix seconds.
    pub created_at: i64,
}

/// One merchant approval of an agent purchase.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRow {
    pub id: String,
    pub cart_id: String,
    pub cart_revision: i64,
    pub agent: String,
    pub amount_minor: i64,
    pub currency: String,
    pub reason: String,
    pub state: String,
    /// Unix seconds.
    pub requested_at: i64,
    pub decided_by: Option<String>,
    pub decided_at: Option<i64>,
}

/// A new agent purchase record.
pub struct NewAgentPayment<'a> {
    pub id: &'a str,
    pub cart_id: &'a str,
    pub order_id: &'a str,
    pub attempt_id: Option<&'a str>,
    pub agent: &'a str,
    pub identity: Option<Value>,
    pub protocol: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub credential: Option<(&'a str, &'a str, &'a str, Value)>,
    pub mandate_id: Option<&'a str>,
    pub mandates: Option<Value>,
    pub approval_id: Option<&'a str>,
}
