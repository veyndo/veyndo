//! Agent-surface views, interruptible resumable runs, saved workspaces and host capability adaptation (H01–H04).
use crate::Check;
use crate::tasks::{ActionBinding, TaskSpec};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// H01: Interactive view generated in a conversation alongside a structured fallback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentView {
    pub task_id: String,
    pub state: String,
    pub pattern: String,
    pub preview: Value,
    pub allowed_actions: Vec<ActionBinding>,
    pub structured_summary: String,
}

impl AgentView {
    pub fn from_task(
        spec: &TaskSpec,
        state: &str,
        preview: Value,
        granted_permissions: &BTreeSet<String>,
    ) -> Check<Self> {
        spec.validate()?;
        if !spec.states.iter().any(|s| s == state) {
            return Err("unknown task state".into());
        }
        let allowed_actions: Vec<ActionBinding> = spec
            .allowed_actions_for(state, granted_permissions)
            .into_iter()
            .cloned()
            .collect();
        let action_names: Vec<&str> = allowed_actions.iter().map(|a| a.id.as_str()).collect();
        Ok(Self {
            task_id: spec.id.clone(),
            state: state.into(),
            pattern: spec.pattern.clone(),
            preview,
            structured_summary: format!(
                "task={} state={} actions=[{}]",
                spec.id,
                state,
                action_names.join(",")
            ),
            allowed_actions,
        })
    }
}

/// H02: Interruptible, resumable run preserving steps, inputs, approval and receipt across channel switches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumableRun {
    pub run_id: String,
    pub task_id: String,
    pub current_state: String,
    pub inputs: Value,
    pub approved_by: Option<String>,
    pub receipt_id: Option<String>,
}

/// Result returned by one action. Uncertain effects never advance the task or invite a retry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OperationResult {
    Ok {
        data: Value,
        next_state: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        receipt_id: Option<String>,
    },
    NeedsInput {
        code: String,
    },
    RequiresApproval {
        code: String,
    },
    AwaitingExternal {
        code: String,
    },
    Conflict {
        code: String,
    },
    Rejected {
        code: String,
    },
}

impl OperationResult {
    pub fn success(action: &ActionBinding, data: Value) -> Self {
        let receipt_id = data
            .get("receiptId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Self::Ok {
            data,
            next_state: action.to_state.clone(),
            receipt_id,
        }
    }
}

impl ResumableRun {
    /// Apply a verified owner result, retaining the current state across failures and pending effects.
    pub fn resume_transition(
        &mut self,
        spec: &TaskSpec,
        action_id: &str,
        granted_permissions: &BTreeSet<String>,
        result: &OperationResult,
    ) -> Check<String> {
        if spec.id != self.task_id {
            return Err("task instance changed".into());
        }
        let binding = spec
            .allowed_actions_for(&self.current_state, granted_permissions)
            .into_iter()
            .find(|action| action.id == action_id)
            .ok_or_else(|| format!("{action_id}: unavailable in this state or permission scope"))?;
        if let OperationResult::Ok {
            data,
            next_state,
            receipt_id,
        } = result
        {
            if binding.requires_approval
                && self
                    .approved_by
                    .as_deref()
                    .is_none_or(|id| id.trim().is_empty())
            {
                return Err(format!(
                    "action {action_id} requires explicit approval before execution"
                ));
            }
            if *next_state != binding.to_state
                || !data.is_object()
                || receipt_id.as_deref() != data.get("receiptId").and_then(Value::as_str)
            {
                return Err("result does not match the action".into());
            }
            self.current_state.clone_from(next_state);
            self.receipt_id.clone_from(receipt_id);
            self.approved_by = None;
        }
        Ok(self.current_state.clone())
    }
}

/// H03: Saved workspace promoted from a temporary query/view with layout, data query and role access separated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWorkspace {
    pub workspace_id: String,
    pub title: String,
    pub layout: Value,
    pub data_query: Value,
    pub required_roles: Vec<String>,
}

impl SavedWorkspace {
    pub fn can_open(&self, caller_roles: &BTreeSet<String>) -> bool {
        self.required_roles.is_empty()
            || self.required_roles.iter().any(|r| caller_roles.contains(r))
    }
}

/// H04: Runtime capabilities of the host rendering an agent surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostRenderMode {
    InteractiveCanvas,
    EmbeddedCard,
    StructuredTextOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptedAgentSurface {
    pub render_mode: HostRenderMode,
    pub task_id: String,
    pub state: String,
    pub operations: Vec<String>,
    pub fallback_text: String,
}

/// H04: Adapts the same AgentView to any host capability while preserving the exact same operations and states.
pub fn adapt_for_host(view: &AgentView, mode: HostRenderMode) -> AdaptedAgentSurface {
    AdaptedAgentSurface {
        render_mode: mode,
        task_id: view.task_id.clone(),
        state: view.state.clone(),
        operations: view
            .allowed_actions
            .iter()
            .map(|a| a.operation.clone())
            .collect(),
        fallback_text: view.structured_summary.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::BusinessModelProfile;
    use crate::tasks::{SurfaceChannel, compile_surface_plan};
    use serde_json::json;

    #[test]
    fn result_drives_next_state() {
        let plan = compile_surface_plan(
            &BusinessModelProfile::combined_messdienst(),
            SurfaceChannel::Agent,
            &[],
        )
        .unwrap();
        let pay_task = plan
            .tasks
            .iter()
            .find(|t| t.id == "checkout.select_payment_method")
            .unwrap();

        let customer = BTreeSet::new();
        let finance = BTreeSet::from(["payments.manage".into()]);

        let view =
            AgentView::from_task(pay_task, "ready", json!({"amountMinor": 12000}), &customer)
                .unwrap();
        let canvas = adapt_for_host(&view, HostRenderMode::InteractiveCanvas);
        let text = adapt_for_host(&view, HostRenderMode::StructuredTextOnly);
        assert_eq!(canvas.operations, text.operations);

        let mut run = ResumableRun {
            run_id: "run-99".into(),
            task_id: pay_task.id.clone(),
            current_state: "ready".into(),
            inputs: json!({"orderId": "ord-1"}),
            approved_by: None,
            receipt_id: None,
        };
        let select = "select_payment_method";
        for pending in [
            OperationResult::Conflict {
                code: "revision_conflict".into(),
            },
            OperationResult::NeedsInput {
                code: "validation_error".into(),
            },
            OperationResult::AwaitingExternal {
                code: "provider_unavailable".into(),
            },
            OperationResult::RequiresApproval {
                code: "confirmation_required".into(),
            },
            OperationResult::Rejected {
                code: "permission_denied".into(),
            },
        ] {
            assert_eq!(
                run.resume_transition(pay_task, select, &customer, &pending)
                    .unwrap(),
                "ready"
            );
            assert!(run.receipt_id.is_none());
        }
        let ok = OperationResult::success(&pay_task.actions[0], json!({"id":"cart-1"}));
        assert_eq!(
            run.resume_transition(pay_task, select, &customer, &ok)
                .unwrap(),
            "selected"
        );
        assert!(run.receipt_id.is_none());
        let pay_task = plan
            .tasks
            .iter()
            .find(|t| t.id == "payments.release_payout")
            .unwrap();
        run.task_id.clone_from(&pay_task.id);
        run.current_state.clone_from(&pay_task.initial_state);
        let release =
            OperationResult::success(&pay_task.actions[0], json!({"receiptId":"owner-1"}));
        assert!(
            run.resume_transition(pay_task, "release_payout", &customer, &release)
                .is_err()
        );
        assert!(
            run.resume_transition(pay_task, "release_payout", &finance, &release)
                .is_err()
        );
        run.approved_by = Some("fin-1".into());
        assert_eq!(
            run.resume_transition(pay_task, "release_payout", &finance, &release)
                .unwrap(),
            "released"
        );
        assert_eq!(run.receipt_id.as_deref(), Some("owner-1"));

        let ws = SavedWorkspace {
            workspace_id: "ws-1".into(),
            title: "Open Rentals".into(),
            layout: json!({"columns": ["device", "dueAt"]}),
            data_query: json!({"status": "active"}),
            required_roles: vec!["fleet_operator".into()],
        };
        assert!(!ws.can_open(&BTreeSet::from(["customer".into()])));
        assert!(ws.can_open(&BTreeSet::from(["fleet_operator".into()])));
    }
}
