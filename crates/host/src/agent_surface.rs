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

impl ResumableRun {
    /// Resume the run in any channel, re-checking the caller's currently active permissions.
    pub fn resume_transition(
        &mut self,
        spec: &TaskSpec,
        action_id: &str,
        granted_permissions: &BTreeSet<String>,
        actor: &str,
    ) -> Check<String> {
        let allowed = spec.allowed_actions_for(&self.current_state, granted_permissions);
        let binding = allowed
            .into_iter()
            .find(|a| a.id == action_id)
            .ok_or_else(|| {
                format!(
                    "action {action_id} not permitted for state {} under current permissions",
                    self.current_state
                )
            })?;
        if binding.requires_approval && self.approved_by.is_none() {
            return Err(format!(
                "action {action_id} requires explicit approval before execution"
            ));
        }
        self.current_state = binding.to_state.clone();
        self.receipt_id = Some(format!("rcpt:{}:{}:{}", self.run_id, action_id, actor));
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
    use crate::resolved_plan::tests::resolve;
    use crate::tasks::SurfaceChannel;
    use serde_json::json;

    #[test]
    fn resumable_run_switches_channels_rechecks_permissions_and_adapts_across_hosts() {
        let plan =
            resolve(&BusinessModelProfile::combined_messdienst()).surface(SurfaceChannel::Agent);
        let pay_task = plan
            .tasks
            .iter()
            .find(|t| t.id == "contract.payments.settlement")
            .unwrap();

        let customer = BTreeSet::new();
        let finance = BTreeSet::from(["payments.manage".into()]);

        let view = AgentView::from_task(
            pay_task,
            "approved",
            json!({"amountMinor": 12000}),
            &customer,
        )
        .unwrap();
        let canvas = adapt_for_host(&view, HostRenderMode::InteractiveCanvas);
        let text = adapt_for_host(&view, HostRenderMode::StructuredTextOnly);
        assert_eq!(canvas.operations, text.operations);

        let mut run = ResumableRun {
            run_id: "run-99".into(),
            task_id: pay_task.id.clone(),
            current_state: "approved".into(),
            inputs: json!({"orderId": "ord-1"}),
            approved_by: None,
            receipt_id: None,
        };
        assert_eq!(
            run.resume_transition(pay_task, "authorize", &finance, "fin-1")
                .unwrap(),
            "authorized"
        );
        // Channel switch: a customer cannot capture; the finance operator resumes and captures.
        assert!(
            run.resume_transition(pay_task, "capture", &customer, "cust-1")
                .is_err()
        );
        assert_eq!(
            run.resume_transition(pay_task, "capture", &finance, "fin-1")
                .unwrap(),
            "captured"
        );
        assert!(run.receipt_id.is_some());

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
