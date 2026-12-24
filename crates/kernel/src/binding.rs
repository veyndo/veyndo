//! Atom 4 (Binding): ModelLock, OfferVersion, Quote, immutable Agreement, and Amendment snapshots.
use crate::effects::{OutboxEffect, RecordedAttestation};
use crate::ledger::LedgerAccount;
use crate::obligation_dag::{ObligationEdge, ObligationNode};
use crate::terms::AgreedTerms;
use crate::traits::{KernelError, canonical_sha256};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Declarative model specification compiled against a ProjectLock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDefinition {
    pub model_id: String,
    pub version: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub parameters: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub obligations: Vec<ObligationNode>,
    #[serde(default)]
    pub edges: Vec<ObligationEdge>,
}

/// Content-addressed compiled model blueprint; immutable once published.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelLock {
    pub id: String,
    pub model_id: String,
    pub version: String,
    pub project_lock_digest: String,
    pub digest: String,
    pub definition: ModelDefinition,
}

/// Versioned commercial offer bound to a compiled ModelLock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferVersion {
    pub tenant: String,
    pub id: String,
    pub model_lock_id: String,
    pub offer_version: i32,
    pub digest: String,
    pub parameters: BTreeMap<String, serde_json::Value>,
    pub active: bool,
}

impl ModelLock {
    /// Whether the model is a composition: its lines are bought together as one offer named after this version of it.
    pub fn is_composition(&self) -> bool {
        self.definition.parameters.contains_key("composedOf")
    }
}

impl OfferVersion {
    /// Whether the offer only stands behind an agreement on its model and was never put on sale: it carries the name of one
    /// model version that is no composition.
    pub fn records_only(&self, lock: &ModelLock) -> bool {
        !lock.is_composition() && self.id == format!("offer:{}", lock.id)
    }
}

/// Time-limited server-computed Quote bound to OfferVersion + ValuationPort digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub tenant: String,
    pub id: String,
    pub offer_id: String,
    pub offer_version: i32,
    pub principal_id: String,
    pub digest: String,
    pub valuation_output: serde_json::Value,
    pub currency: String,
    pub total_minor: i64,
    pub expires_at_epoch_secs: i64,
    pub consumed: bool,
}

/// Immutable economic commitment freezing OfferVersion, ModelLock, Quote, and provider digests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agreement {
    pub tenant: String,
    pub id: String,
    pub quote_id: String,
    pub offer_id: String,
    pub offer_version: i32,
    pub offer_digest: String,
    pub model_lock_id: String,
    pub model_lock_digest: String,
    pub quote_digest: String,
    pub pinned_provider_digests: BTreeMap<String, String>,
    pub agreement_digest: String,
    pub parties: Vec<String>,
    pub state: String,
    pub idempotency_key: String,
    pub revision: i64,
}

/// The side a merchant account acts for: the seller, whichever of the shop's people signs in.
pub const SELLER_PARTY: &str = "merchant";

/// Append-only change proposal / executed amendment on an active Agreement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Amendment {
    pub tenant: String,
    pub id: String,
    pub agreement_id: String,
    pub amendment_seq: i32,
    pub delta_dag: serde_json::Value,
    pub delta_ledger: serde_json::Value,
    pub state: String,
    pub proposer_principal_id: String,
    /// The side that proposed; only another party accepts. Missing on proposals from before the rule.
    #[serde(default)]
    pub proposer_party: Option<String>,
    pub approved_by_principal_id: Option<String>,
    /// What an acceptance names: the stored change with its place in the agreement and its proposing side.
    pub digest: String,
    pub idempotency_key: String,
}

impl Amendment {
    /// The digest of the change as stored.
    pub fn proposal_digest(&self) -> Result<String, KernelError> {
        canonical_sha256(&serde_json::json!({
            "tenant": self.tenant,
            "amendmentId": self.id,
            "agreementId": self.agreement_id,
            "amendmentSeq": self.amendment_seq,
            "proposerParty": self.proposer_party,
            "deltaDag": self.delta_dag,
            "deltaLedger": self.delta_ledger,
        }))
        .map_err(KernelError::internal)
    }
}

/// Compute cryptographic Agreement digest binding (OfferVersionDigest, ModelLockDigest, QuoteDigest, PinnedProviderDigests).
pub fn compute_agreement_digest(
    offer_digest: &str,
    model_lock_digest: &str,
    quote_digest: &str,
    pinned_provider_digests: &BTreeMap<String, String>,
) -> Result<String, KernelError> {
    canonical_sha256(&(
        offer_digest,
        model_lock_digest,
        quote_digest,
        pinned_provider_digests,
    ))
    .map_err(KernelError::internal)
}

/// Bind an unconsumed non-expired Quote into an immutable Agreement.
pub fn freeze_agreement(
    quote: &Quote,
    offer: &OfferVersion,
    model_lock: &ModelLock,
    pinned_provider_digests: BTreeMap<String, String>,
    parties: Vec<String>,
    idempotency_key: String,
    now_epoch_secs: i64,
) -> Result<Agreement, KernelError> {
    if quote.tenant != offer.tenant {
        return Err(KernelError::unauthorized(
            "tenant mismatch between quote and offer",
        ));
    }
    if quote.consumed {
        return Err(KernelError::conflict(
            "quote has already been committed into an agreement",
        ));
    }
    if now_epoch_secs >= quote.expires_at_epoch_secs {
        return Err(KernelError::conflict(
            "quote expired; request a fresh quote",
        ));
    }
    let agreement_digest = compute_agreement_digest(
        &offer.digest,
        &model_lock.digest,
        &quote.digest,
        &pinned_provider_digests,
    )?;
    Ok(Agreement {
        tenant: quote.tenant.clone(),
        id: uuid::Uuid::new_v4().to_string(),
        quote_id: quote.id.clone(),
        offer_id: offer.id.clone(),
        offer_version: offer.offer_version,
        offer_digest: offer.digest.clone(),
        model_lock_id: model_lock.id.clone(),
        model_lock_digest: model_lock.digest.clone(),
        quote_digest: quote.digest.clone(),
        pinned_provider_digests,
        agreement_digest,
        parties,
        state: "active".into(),
        idempotency_key,
        revision: 1,
    })
}

/// Rebuildable Ring-2/Userland projection assembled strictly from authoritative kernel atoms.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgreementProjection {
    pub agreement: Agreement,
    pub obligations: Vec<(String, ObligationNode)>,
    pub edges: Vec<ObligationEdge>,
    pub ledger_accounts: Vec<LedgerAccount>,
    pub outbox_effects: Vec<OutboxEffect>,
    #[serde(default)]
    pub attestations: Vec<RecordedAttestation>,
    /// The terms both sides agreed on and when the obligations are due.
    #[serde(default)]
    pub agreed: AgreedTerms,
}
