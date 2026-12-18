//! Atom 1 (Principal & Mandate): External-ID-first identities, delegated mandates, budget caps, and approval ceilings.
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// External or internal party reference; no local shop/customer account table required.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyRef {
    pub party_ref: String,
    pub display_kind: String,
}

/// Authenticated actor identity within a tenant scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Principal {
    pub tenant: String,
    pub id: String,
    pub party_ref: String,
    pub display_kind: String,
    pub active: bool,
    pub revision: i64,
}

/// Explicit revocable authorization policy attached to a Principal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mandate {
    pub tenant: String,
    pub id: String,
    pub principal_id: String,
    pub role: String,
    pub allowed_actions: BTreeSet<String>,
    pub delegated_from: Option<String>,
    pub approval_threshold_minor: Option<i64>,
    pub budget_ceiling_minor: Option<i64>,
    pub budget_unit: Option<String>,
    pub spent_minor: i64,
    pub expires_at_epoch_secs: Option<i64>,
    pub active: bool,
    pub revision: i64,
}

impl Mandate {
    /// Authorize an action + optional financial amount against mandate scope, expiry, ceiling, and budget.
    pub fn authorize(
        &self,
        principal: &Principal,
        action: &str,
        amount_minor: Option<(i64, &str)>,
        now_epoch_secs: i64,
        explicitly_approved: bool,
    ) -> Result<(), KernelError> {
        if principal.tenant != self.tenant || principal.id != self.principal_id {
            return Err(KernelError::unauthorized(
                "mandate does not belong to authenticated principal",
            ));
        }
        if !principal.active || !self.active {
            return Err(KernelError::unauthorized(
                "principal or mandate has been revoked/deactivated",
            ));
        }
        if let Some(exp) = self.expires_at_epoch_secs
            && now_epoch_secs >= exp
        {
            return Err(KernelError::unauthorized("mandate expired"));
        }
        if !self.allowed_actions.contains("*") && !self.allowed_actions.contains(action) {
            return Err(KernelError::unauthorized(format!(
                "mandate '{}' lacks action permission '{action}'",
                self.id
            )));
        }
        if let Some((amt, unit)) = amount_minor {
            if amt < 0 {
                return Err(KernelError::validation("amount_minor must be non-negative"));
            }
            if let Some(threshold) = self.approval_threshold_minor
                && amt > threshold
                && !explicitly_approved
            {
                return Err(KernelError::unauthorized(format!(
                    "amount {amt} exceeds mandate approval threshold {threshold}; approve_mandate_action required"
                )));
            }
            if let Some(ceiling) = self.budget_ceiling_minor {
                if let Some(ref bu) = self.budget_unit
                    && bu != unit
                {
                    return Err(KernelError::validation(format!(
                        "mandate budget unit mismatch: expected '{bu}', got '{unit}'"
                    )));
                }
                let next_spent = self.spent_minor.saturating_add(amt);
                if next_spent > ceiling {
                    return Err(KernelError::unauthorized(format!(
                        "mandate budget ceiling exceeded ({next_spent} > {ceiling})"
                    )));
                }
            }
        }
        Ok(())
    }
}
