//! Native condition metadata, app action/event discovery and source-compatible condition import.
use crate::domain::condition_import::normalize;
use crate::domain::flow_actions;
use crate::domain::rule_fields::FIELDS;
use crate::domain::rules::Condition;
use crate::store::catalog;
use axum::Json;
use axum::extract::State as Shared;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_automation::rules as automation_rules;
use veyndo_core::document::view;
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_flow_graph::catalog as builtin;
use veyndo_identity::{merchant, permit};

/// The native conditions, rule references and rule fields.
fn conditions() -> Value {
    json!([
        "andContainer",
        "orContainer",
        "notContainer",
        "alwaysValid",
        "cartCartAmount",
        "cartLineItemCount",
        "customerGroup",
        "shippingCountry",
        "salesChannel",
        "lineItemId",
        "customerLoggedIn",
        "orderState",
        "paymentState",
        "deliveryState",
        "contextField",
        "eventField",
        "shippingMethod",
        "paymentMethod",
        "customerEmail",
        "customerBillingCountry",
        "customerShippingCountry",
        "cartLineItem",
        "ruleReference"
    ])
}

/// `GET /api/automation/catalog`: conditions, events, actions and the installed apps a flow can use.
pub async fn catalog(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "automation.read")?;
    let t = merchant(&h)?;
    let rows = catalog::active_apps(&a, &t).await?;
    let rules = catalog::active_rules(&a, &t).await?;
    let source: SourceCatalog = view(automation_rules::catalog());
    Ok(Json(
        json!({"upstream":"shopware/core 6.7.14.2","conditions":conditions(),"fields":FIELDS,"events":builtin::EVENTS,"apps":rows.iter().map(|r|json!({"id":r.id,"manifest":r.manifest})).collect::<Vec<_>>(),"completeUpstreamConditionCatalog":false,"rules":rules.iter().map(|r|json!({"id":r.id,"name":r.name,"revision":r.revision})).collect::<Vec<_>>(),"sourceConditions":source.conditions,"actions":builtin::PIPELINE_ACTIONS,"actionFacts":action_facts(),"sourceActions":source.actions,"flowCatalogVersion":builtin::VERSION,"kernelLifecycleEvents":kernel_lifecycle_events(),"kernelBridge":{"mandatoryAuthority":"veyndo_kernel","flowsCanBypassObligations":false},"pipelineContract":{"nodes":["condition","action","delay","stop"],"maxNodes":veyndo_flow_graph::MAX_NODES,"maxDelaySeconds":2592000,"cyclicGraphs":false}}),
    ))
}

/// Read-only lifecycle triggers derived directly from the 14 canonical kernel EIS verbs (V5 ADM3).
/// Flows and Rules can react to committed kernel transitions, never bypass mandatory obligations.
pub fn kernel_lifecycle_events() -> Vec<Value> {
    veyndo_kernel::eis::all_eis_verbs()
        .into_iter()
        .map(|d| {
            json!({
                "event": format!("kernel.eis.{}", d.verb),
                "verb": d.verb,
                "group": d.group,
                "mutating": d.mutating,
                "riskLevel": d.risk_level,
                "requiresConfirmation": d.requires_confirmation,
                "mandatoryAuthority": true,
                "flowsCanBypassObligations": false,
                "automationRole": if d.mutating { "post_commit_reaction_only" } else { "read_condition_only" },
            })
        })
        .collect()
}

/// The typed facts of every built-in action, generated from the one declaration that also admits them.
fn action_facts() -> Vec<Value> {
    flow_actions::ACTIONS
        .iter()
        .map(|(name, facts)| {
            json!({"name":name,"facts":facts,"cost":facts.cost(),"requiresApproval":facts.requires_approval()})
        })
        .collect()
}

/// `POST /api/automation/import-condition`: normalizes a source condition and checks it, without saving it.
pub async fn import(h: RequestContext, Json(v): Json<Value>) -> Result<Json<Value>> {
    permit(&h, "automation.manage")?;
    let normalized = normalize(&v, 0)?;
    let c: Condition = serde_json::from_value(normalized.clone())
        .map_err(|_| bad("Unsupported Shopware condition"))?;
    c.validate(0)?;
    Ok(Json(json!({"condition":normalized,"saved":false})))
}

/// The upstream condition and action catalogue of the automation rules.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SourceCatalog {
    conditions: Value,
    actions: Value,
}

#[cfg(test)]
mod tests {
    use super::kernel_lifecycle_events;

    #[test]
    fn kernel_lifecycle_events_cover_all_eis_verbs_without_bypass() {
        let events = kernel_lifecycle_events();
        assert_eq!(events.len(), 14);
        assert!(events.iter().all(|e| {
            e["flowsCanBypassObligations"] == false
                && e["mandatoryAuthority"] == true
                && e["event"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("kernel.eis."))
        }));
        assert!(events.iter().any(|e| e["verb"] == "commit_agreement"
            && e["automationRole"] == "post_commit_reaction_only"));
        assert!(
            events.iter().any(|e| e["verb"] == "inspect_action_space"
                && e["automationRole"] == "read_condition_only")
        );
    }
}
