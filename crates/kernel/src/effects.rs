//! Atom 7 (Effect & Attestation): Strict outbox boundary outside DB TX, Unknown reconciliation, and immutable proofs.
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};

/// Durable state of an external side-effect in `kernel_outbox_effects`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectState {
    Pending,
    Dispatched,
    Confirmed,
    Failed,
    AwaitingReconciliation,
    Unknown,
}

impl EffectState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Dispatched => "dispatched",
            Self::Confirmed => "confirmed",
            Self::Failed => "failed",
            Self::AwaitingReconciliation => "awaiting_reconciliation",
            Self::Unknown => "unknown",
        }
    }

    pub fn requires_reconciliation(&self) -> bool {
        matches!(self, Self::Dispatched | Self::AwaitingReconciliation | Self::Unknown)
    }
}

/// Asynchronous external outcome returned by `EffectAdapterPort`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum EffectOutcome {
    Confirmed {
        external_ref: String,
    },
    Failed {
        reason: String,
        retryable: bool,
    },
    Unknown {
        detail: String,
    },
}

/// Committed local outbox record to execute asynchronously outside any PostgreSQL TX.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxEffect {
    pub tenant: String,
    pub id: String,
    pub agreement_id: Option<String>,
    pub obligation_id: Option<String>,
    pub adapter_id: String,
    pub action: String,
    pub payload: serde_json::Value,
    pub idempotency_key: String,
    pub state: EffectState,
    pub external_ref: Option<String>,
    pub attempts: i32,
    pub last_error: Option<String>,
}

impl OutboxEffect {
    /// Formal Invariant #5: Never blindly re-dispatch an effect in Unknown/Dispatched/AwaitingReconciliation state!
    pub fn admit_direct_dispatch(&self) -> Result<(), KernelError> {
        if self.state == EffectState::Confirmed {
            return Err(KernelError::conflict("effect already confirmed externally"));
        }
        if self.state.requires_reconciliation() {
            return Err(KernelError::reconciliation_required(format!(
                "effect '{}' is in state {:?}; reconcile against adapter before retry",
                self.id, self.state
            )));
        }
        Ok(())
    }
}

/// Signed immutable fulfillment/delivery/handover/capture proof ingested into `kernel_attestations`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attestation {
    pub tenant: String,
    pub id: String,
    pub agreement_id: String,
    pub obligation_id: String,
    pub attester_principal_id: String,
    pub attestation_type: String,
    pub proof_digest: String,
    pub evidence: serde_json::Value,
    pub idempotency_key: String,
}

/// Idempotent usage counter reading ingested into `kernel_meter_readings`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterReading {
    pub tenant: String,
    pub id: String,
    pub agreement_id: String,
    pub period_key: String,
    pub meter_key: String,
    pub quantity: i64,
    pub unit: String,
    pub idempotency_key: String,
    pub period_closed: bool,
}
