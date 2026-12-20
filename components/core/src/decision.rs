//! Unified admission, business-policy and human-approval decision contract with concrete next-step continuations (B05/A07).
use serde::{Deserialize, Serialize};

/// High-level outcome returned by any public operation across HTTP, SDK, MCP, Flow and UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionStatus {
    Allowed,
    InputRequired,
    ApprovalRequired,
    PendingExternal,
    Denied,
}

/// Result of one independent gate (technical permission vs. business rule).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GateCheck {
    pub passed: bool,
    pub owner: String,
    pub reason: String,
}

/// Human approval required before an action at `expected_revision` may proceed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalRequirement {
    pub approver_role: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_epoch_secs: Option<i64>,
}

/// Concrete continuation referencing a registered public operation and its required inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NextStep {
    pub operation: String,
    pub required_fields: Vec<String>,
}

/// Combined B05 decision bound to a specific operation and state revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionRecord {
    pub operation: String,
    pub revision: u64,
    pub status: DecisionStatus,
    pub technical_permission: GateCheck,
    pub business_policy: GateCheck,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<ApprovalRequirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_step: Option<NextStep>,
}

impl DecisionRecord {
    /// Evaluate the three independent gates in strict order: technical permission, business policy, human approval.
    pub fn evaluate(
        operation: impl Into<String>,
        revision: u64,
        technical_permission: GateCheck,
        business_policy: GateCheck,
        approval: Option<ApprovalRequirement>,
        next_step: Option<NextStep>,
    ) -> Self {
        let status = if !technical_permission.passed || !business_policy.passed {
            DecisionStatus::Denied
        } else if approval.is_some() {
            DecisionStatus::ApprovalRequired
        } else {
            DecisionStatus::Allowed
        };
        Self {
            operation: operation.into(),
            revision,
            status,
            technical_permission,
            business_policy,
            approval,
            next_step,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_permission_business_policy_and_approval_stay_distinct() {
        let permitted = GateCheck {
            passed: true,
            owner: "identity".into(),
            reason: "role buyer.order granted".into(),
        };
        let policy_ok = GateCheck {
            passed: true,
            owner: "b2b".into(),
            reason: "within unit policy, exceeds direct threshold".into(),
        };
        let needs_approval = DecisionRecord::evaluate(
            "checkout.complete",
            7,
            permitted.clone(),
            policy_ok.clone(),
            Some(ApprovalRequirement {
                approver_role: "procurement.approver".into(),
                reason: "order exceeds 500 EUR self-approval limit".into(),
                expires_epoch_secs: Some(1_800_000_000),
            }),
            Some(NextStep {
                operation: "b2b.approval.request".into(),
                required_fields: vec!["cartId".into(), "justification".into()],
            }),
        );
        assert_eq!(needs_approval.status, DecisionStatus::ApprovalRequired);
        assert_eq!(needs_approval.revision, 7);

        // Missing technical permission denies even when business policy passes.
        let denied = DecisionRecord::evaluate(
            "checkout.complete",
            7,
            GateCheck {
                passed: false,
                owner: "identity".into(),
                reason: "missing scope checkout.write".into(),
            },
            policy_ok,
            None,
            None,
        );
        assert_eq!(denied.status, DecisionStatus::Denied);
    }
}
