//! Atom 1 (Principal & Mandate): External-ID-first identities, delegated mandates, budget caps, and approval ceilings.
use crate::traits::{KernelError, canonical_sha256};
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
    /// The most a single action may bind, in `budget_unit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_ceiling_minor: Option<i64>,
    /// The period the budget counts in, one of [`BUDGET_PERIODS`]; without one it counts for the whole life of the mandate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_period: Option<String>,
    /// What it has bound: with a period only in the current one, less what was given back.
    pub spent_minor: i64,
    pub expires_at_epoch_secs: Option<i64>,
    pub active: bool,
    pub revision: i64,
}

/// The periods a budget can count in. Each starts at its UTC boundary on the clock of the shop.
pub const BUDGET_PERIODS: [&str; 5] = ["day", "week", "month", "quarter", "year"];

impl Mandate {
    /// Whether the holder may use `action` under this mandate now. What it may bind is a question for [`Self::cover`].
    pub fn permit(
        &self,
        principal: &Principal,
        action: &str,
        now_epoch_secs: i64,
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
        Ok(())
    }

    /// Whether what the mandate has left covers a positive amount of `unit`.
    pub fn cover(&self, amount_minor: i64, unit: &str) -> Result<(), KernelError> {
        let limited = self.budget_ceiling_minor.is_some();
        if (limited || self.action_ceiling_minor.is_some())
            && self.budget_unit.as_deref() != Some(unit)
        {
            return Err(KernelError::validation(format!(
                "mandate budget unit mismatch: expected '{}', got '{unit}'",
                self.budget_unit.as_deref().unwrap_or("none")
            )));
        }
        if let Some(most) = self
            .action_ceiling_minor
            .filter(|most| amount_minor > *most)
        {
            return Err(KernelError::unauthorized(format!(
                "mandate allows at most {most} {unit} in one action: {amount_minor} requested"
            )));
        }
        // A negative ceiling allows nothing; a negative amount binds nothing and never passes.
        let minor = |value: i64| u64::try_from(value).unwrap_or(0);
        if !crate::verified_kernel::mandate_budget_admissible(
            limited,
            minor(self.budget_ceiling_minor.unwrap_or(0)),
            minor(self.spent_minor),
            minor(amount_minor),
        ) {
            return Err(KernelError::unauthorized(format!(
                "mandate budget ceiling exceeded: {amount_minor} {unit} requested, {} of {} already bound",
                self.spent_minor,
                self.budget_ceiling_minor.unwrap_or(0)
            )));
        }
        Ok(())
    }

    /// The first term in which `next` lets its holder do more than this mandate does, if there is one.
    ///
    /// No limit is wider than any limit. A limit in another unit or period and another origin cannot be compared, so
    /// they count as wider.
    pub fn widened_by(&self, next: &Self) -> Option<&'static str> {
        let above = |before: Option<i64>, after: Option<i64>| match (before, after) {
            (Some(before), Some(after)) => after > before,
            (Some(_), None) => true,
            (None, _) => false,
        };
        let everything = self.allowed_actions.contains("*");
        if next.active && !self.active {
            Some("active")
        } else if !everything && !next.allowed_actions.is_subset(&self.allowed_actions) {
            Some("allowedActions")
        } else if above(self.budget_ceiling_minor, next.budget_ceiling_minor)
            || (self.budget_ceiling_minor.is_some() && self.budget_unit != next.budget_unit)
        {
            Some("budgetCeilingMinor")
        } else if self.budget_ceiling_minor.is_some() && self.budget_period != next.budget_period {
            Some("budgetPeriod")
        } else if above(self.action_ceiling_minor, next.action_ceiling_minor)
            || (self.action_ceiling_minor.is_some() && self.budget_unit != next.budget_unit)
        {
            Some("actionCeilingMinor")
        } else if above(self.approval_threshold_minor, next.approval_threshold_minor) {
            Some("approvalThresholdMinor")
        } else if above(self.expires_at_epoch_secs, next.expires_at_epoch_secs) {
            Some("expiresAtEpochSecs")
        } else if self.delegated_from.is_some() && self.delegated_from != next.delegated_from {
            Some("delegatedFrom")
        } else {
            None
        }
    }

    /// The threshold this amount exceeds, if another person has to approve it.
    pub fn exceeded_threshold(&self, amount_minor: i64) -> Option<i64> {
        self.approval_threshold_minor
            .filter(|threshold| amount_minor > *threshold)
    }
}

/// One action that binds money: what an approval covers and what a mandate's sum counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingAction<'a> {
    pub tenant: &'a str,
    pub mandate_id: &'a str,
    pub verb: &'a str,
    /// What the action is about, by reference: a quote, a stored proposal, an effect or a billing period.
    pub subject: &'a str,
    pub amount_minor: i64,
    pub unit: &'a str,
}

impl BindingAction<'_> {
    /// The value a person approves. Only the kernel computes it, from what the action would do.
    pub fn digest(&self) -> Result<String, KernelError> {
        canonical_sha256(self).map_err(KernelError::internal)
    }
}

/// How long a granted approval may be used unless the approver chose another time.
pub const APPROVAL_SECS: i64 = 24 * 3600;
/// The longest time an approver may leave an approval open.
pub const APPROVAL_SECS_MAX: i64 = 7 * 24 * 3600;

/// An action above an approval threshold, as a refusal names it and as the people who may approve it see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub mandate_id: String,
    pub holder_principal_id: String,
    pub verb: String,
    pub subject: String,
    pub amount_minor: i64,
    pub unit: String,
    pub approval_digest: String,
    /// `requested`, or `approved` once another person granted it and until the action uses it.
    pub state: String,
    pub expires_at_epoch_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approver_principal_id: Option<String>,
}

impl ApprovalRequest {
    /// Shows a granted approval as open again, because the person who gave it may no longer give it.
    pub(crate) fn await_approver(&mut self) {
        self.state = "requested".into();
        self.approver_principal_id = None;
    }
}

/// An open request with what the reader may do about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenApproval {
    #[serde(flatten)]
    pub request: ApprovalRequest,
    /// Whether the reader may approve it; its holder never may.
    pub can_approve: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mandate(ceiling: Option<i64>, unit: Option<&str>, spent: i64) -> Mandate {
        Mandate {
            tenant: "shop".into(),
            id: "m".into(),
            principal_id: "p".into(),
            role: "merchant".into(),
            allowed_actions: BTreeSet::from(["commit_agreement".into()]),
            delegated_from: None,
            approval_threshold_minor: Some(100),
            budget_ceiling_minor: ceiling,
            budget_unit: unit.map(Into::into),
            action_ceiling_minor: None,
            budget_period: None,
            spent_minor: spent,
            expires_at_epoch_secs: Some(10),
            active: true,
            revision: 1,
        }
    }

    #[test]
    fn a_limited_mandate_covers_what_is_left_in_its_own_unit() {
        let limited = mandate(Some(50_000), Some("EUR"), 40_000);
        assert!(limited.cover(10_000, "EUR").is_ok());
        assert_eq!(
            limited.cover(10_001, "EUR").unwrap_err().code,
            "unauthorized"
        );
        assert!(limited.cover(1, "USD").is_err());
        assert!(limited.cover(0, "EUR").is_err() && limited.cover(-1, "EUR").is_err());
        assert!(limited.cover(i64::MAX, "EUR").is_err());
        // A ceiling without a unit limits nothing it could name, so it covers nothing.
        assert!(
            mandate(Some(50_000), None, 0)
                .cover(1, "EUR")
                .unwrap_err()
                .message
                .contains("none")
        );
        assert!(mandate(None, None, 0).cover(i64::MAX, "USD").is_ok());
        let one = Mandate {
            action_ceiling_minor: Some(500),
            ..mandate(None, Some("EUR"), 0)
        };
        assert!(one.cover(500, "EUR").is_ok() && one.cover(500, "USD").is_err());
        assert!(one.cover(501, "EUR").unwrap_err().message.contains("500"));
    }

    #[test]
    fn a_mandate_permits_its_holder_the_named_actions_until_it_expires() {
        let holder = |id: &str, active| Principal {
            tenant: "shop".into(),
            id: id.into(),
            party_ref: id.into(),
            display_kind: "external".into(),
            active,
            revision: 1,
        };
        let m = mandate(None, None, 0);
        assert!(m.permit(&holder("p", true), "commit_agreement", 9).is_ok());
        for (who, action, now) in [
            (holder("p", true), "commit_agreement", 10),
            (holder("p", true), "accept_amendment", 9),
            (holder("p", false), "commit_agreement", 9),
            (holder("q", true), "commit_agreement", 9),
        ] {
            assert!(m.permit(&who, action, now).is_err());
        }
        assert_eq!(m.exceeded_threshold(100), None);
        assert_eq!(m.exceeded_threshold(101), Some(100));
    }

    #[test]
    fn a_mandate_is_widened_by_every_term_that_permits_more_and_by_none_that_permits_less() {
        type Change = dyn Fn(&mut Mandate);
        let before = Mandate {
            delegated_from: Some("origin".into()),
            action_ceiling_minor: Some(9_000),
            budget_period: Some("month".into()),
            ..mandate(Some(50_000), Some("EUR"), 40_000)
        };
        let widened = |change: &Change| {
            let mut next = before.clone();
            change(&mut next);
            before.widened_by(&next)
        };
        let narrower: [&Change; 8] = [
            &|_| {},
            &|m| m.budget_ceiling_minor = Some(0),
            &|m| m.action_ceiling_minor = Some(8_999),
            &|m| m.approval_threshold_minor = Some(99),
            &|m| m.expires_at_epoch_secs = Some(9),
            &|m| m.active = false,
            &|m| m.allowed_actions.clear(),
            &|m| m.spent_minor = 0,
        ];
        for change in narrower {
            assert_eq!(widened(change), None);
        }
        let wider: [(&str, &Change); 11] = [
            ("budgetCeilingMinor", &|m| {
                m.budget_ceiling_minor = Some(50_001);
            }),
            ("budgetCeilingMinor", &|m| m.budget_ceiling_minor = None),
            ("budgetCeilingMinor", &|m| {
                m.budget_unit = Some("JPY".into())
            }),
            ("budgetPeriod", &|m| m.budget_period = Some("day".into())),
            ("actionCeilingMinor", &|m| m.action_ceiling_minor = None),
            ("approvalThresholdMinor", &|m| {
                m.approval_threshold_minor = Some(101);
            }),
            ("approvalThresholdMinor", &|m| {
                m.approval_threshold_minor = None;
            }),
            ("expiresAtEpochSecs", &|m| m.expires_at_epoch_secs = None),
            ("allowedActions", &|m| {
                m.allowed_actions.insert("accept_amendment".into());
            }),
            ("allowedActions", &|m| {
                m.allowed_actions = BTreeSet::from(["*".into()]);
            }),
            ("delegatedFrom", &|m| m.delegated_from = None),
        ];
        for (term, change) in wider {
            assert_eq!(widened(change), Some(term));
        }
        let revoked = Mandate {
            active: false,
            ..before.clone()
        };
        assert_eq!(revoked.widened_by(&before), Some("active"));
        let unlimited = Mandate {
            allowed_actions: BTreeSet::from(["*".into()]),
            approval_threshold_minor: None,
            expires_at_epoch_secs: None,
            ..mandate(None, None, 0)
        };
        assert_eq!(unlimited.widened_by(&before), None);
        assert_eq!(before.widened_by(&unlimited), Some("allowedActions"));
    }

    #[test]
    fn a_digest_names_one_action_only() {
        let action = BindingAction {
            tenant: "shop",
            mandate_id: "m",
            verb: "commit_agreement",
            subject: "quote:q",
            amount_minor: 1,
            unit: "EUR",
        };
        let digest = action.digest().unwrap();
        for other in [
            BindingAction {
                tenant: "other",
                ..action
            },
            BindingAction {
                mandate_id: "n",
                ..action
            },
            BindingAction {
                verb: "accept_amendment",
                ..action
            },
            BindingAction {
                subject: "quote:r",
                ..action
            },
            BindingAction {
                amount_minor: 2,
                ..action
            },
            BindingAction {
                unit: "USD",
                ..action
            },
        ] {
            assert_ne!(digest, other.digest().unwrap());
        }
    }
}
