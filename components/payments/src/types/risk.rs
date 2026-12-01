//! Rows of the risk layer the store returns: one assessment with its payment and order context, and the stored policy.
use serde::Serialize;
use serde_json::Value;

/// One stored risk assessment with the payment state and order number it belongs to.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentRow {
    pub id: String,
    pub attempt_id: String,
    pub order_id: String,
    pub order_number: Option<String>,
    pub status: String,
    pub decision: Option<String>,
    pub review: Option<String>,
    pub action: Option<String>,
    pub score: Option<i16>,
    pub reasons: Value,
    pub signals: Value,
    pub sources: Value,
    pub guarantee: Option<Value>,
    pub outcome: Option<String>,
    pub claim: Option<Value>,
    pub amount_minor: i64,
    pub currency: String,
    pub currency_scale: i16,
    pub agent_key: Option<String>,
    pub instrument_key: Option<String>,
    pub customer_key: Option<String>,
    pub held_operation: Option<String>,
    pub revision: i64,
    pub decided_by: Option<String>,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub payment_state: String,
    pub provider: String,
}

/// The stored policy document and its revision.
pub struct PolicyRow {
    pub data: Value,
    pub revision: i64,
}

/// The fleet-wide state of the risk layer an operator watches: decisions of the last 24 hours, the review backlog, payments the gate still holds, failed sources and risk jobs that need attention.
#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub approved_24h: i64,
    pub reviewed_24h: i64,
    pub declined_24h: i64,
    pub open_reviews: i64,
    pub oldest_open_review_seconds: Option<f64>,
    pub held_pending: i64,
    pub oldest_held_pending_seconds: Option<f64>,
    pub failed_sources_24h: i64,
    pub jobs_queued: i64,
    pub jobs_uncertain: i64,
    pub jobs_failed: i64,
}
