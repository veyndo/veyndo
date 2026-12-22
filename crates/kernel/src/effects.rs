//! Atom 7 (Effect & Attestation): Strict outbox boundary outside DB TX, Unknown reconciliation, and immutable proofs.
use crate::traits::{KernelError, PortRuntimeKind, VersionedPortId, canonical_sha256};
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
        matches!(
            self,
            Self::Dispatched | Self::AwaitingReconciliation | Self::Unknown
        )
    }
}

/// Asynchronous external outcome returned by `EffectAdapterPort`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum EffectOutcome {
    Confirmed { external_ref: String },
    Failed { reason: String, retryable: bool },
    Unknown { detail: String },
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

/// What an attestation does to its obligation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttestationMode {
    /// The obligation must be ready; it becomes satisfied now.
    Settle,
    /// Settles a ready obligation now and a pending one as soon as its preconditions are satisfied,
    /// for facts that happen out of order (goods shipped on invoice before the payment arrives).
    SettleWhenReady,
    /// Evidence about an obligation (a revocation, a damage report, goods that arrive after a cancellation); its state stays.
    Evidence,
}

/// A stored attestation: whether it settles its obligation or only documents an event on it, and when it was recorded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedAttestation {
    #[serde(flatten)]
    pub attestation: Attestation,
    pub satisfies: bool,
    pub recorded_at: String,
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

/// Deterministic built-in `EffectAdapterPort` for verified local/webhook outbox confirmation & reconciliation.
#[derive(Clone, Debug)]
pub struct DeterministicEffectAdapter {
    id: VersionedPortId,
}

impl DeterministicEffectAdapter {
    pub fn new(port_id: &str, version: &str) -> Self {
        let digest = canonical_sha256(&(port_id, version, "deterministic-effect-adapter"))
            .unwrap_or_else(|_| "0".repeat(64));
        Self {
            id: VersionedPortId {
                port_id: port_id.to_string(),
                version: version.to_string(),
                runtime_kind: PortRuntimeKind::NativeRust,
                digest,
            },
        }
    }

    pub fn port_id(&self) -> &VersionedPortId {
        &self.id
    }
}

#[cfg(feature = "async-runtime")]
#[async_trait::async_trait]
impl crate::traits::EffectAdapterPort for DeterministicEffectAdapter {
    fn adapter_id(&self) -> &VersionedPortId {
        &self.id
    }

    async fn dispatch(&self, effect: &OutboxEffect) -> EffectOutcome {
        let sig = canonical_sha256(&(&self.id.port_id, &effect.idempotency_key, &effect.action))
            .unwrap_or_else(|_| effect.id.clone());
        EffectOutcome::Confirmed {
            external_ref: format!("ext:{}", &sig[..16.min(sig.len())]),
        }
    }

    async fn reconcile(&self, effect: &OutboxEffect) -> EffectOutcome {
        if let Some(existing) = &effect.external_ref {
            return EffectOutcome::Confirmed {
                external_ref: existing.clone(),
            };
        }
        let sig = canonical_sha256(&(&self.id.port_id, &effect.idempotency_key, &effect.action))
            .unwrap_or_else(|_| effect.id.clone());
        EffectOutcome::Confirmed {
            external_ref: format!("ext:{}", &sig[..16.min(sig.len())]),
        }
    }
}
