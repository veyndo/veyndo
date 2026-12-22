//! What an observed friction suggests to change, and the decision after an experiment inside the mandate the merchant gave.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// OPT1: Categories of observed business friction feeding autonomous optimization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrictionKind {
    NoAvailableSlot,
    QuoteAbandoned,
    TariffConfusing,
    ConfigStepDropoff,
    AgentTaskFailure,
    RepeatedManualAction,
}

/// OPT1: One recorded operational friction event tied to a capability and tenant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FrictionEvent {
    pub event_id: String,
    pub tenant_id: String,
    pub kind: FrictionKind,
    pub capability_id: String,
    pub step: String,
    pub count: u64,
    pub estimated_loss_minor: u64,
}

/// OPT1: Aggregated, business-impact-ranked friction signal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrictionSignal {
    pub kind: FrictionKind,
    pub capability_id: String,
    pub step: String,
    pub total_count: u64,
    pub total_estimated_loss_minor: u64,
}

/// OPT1: Aggregate raw friction events by `(kind, capability_id, step)` and rank by loss descending.
pub fn aggregate_friction(events: &[FrictionEvent]) -> Vec<FrictionSignal> {
    let mut grouped: BTreeMap<(FrictionKind, String, String), (u64, u64)> = BTreeMap::new();
    for ev in events {
        let entry = grouped
            .entry((ev.kind, ev.capability_id.clone(), ev.step.clone()))
            .or_default();
        entry.0 = entry.0.saturating_add(ev.count);
        entry.1 = entry.1.saturating_add(ev.estimated_loss_minor);
    }
    let mut signals: Vec<FrictionSignal> = grouped
        .into_iter()
        .map(
            |((kind, capability_id, step), (total_count, total_estimated_loss_minor))| {
                FrictionSignal {
                    kind,
                    capability_id,
                    step,
                    total_count,
                    total_estimated_loss_minor,
                }
            },
        )
        .collect();
    signals.sort_by(|a, b| {
        b.total_estimated_loss_minor
            .cmp(&a.total_estimated_loss_minor)
            .then_with(|| b.total_count.cmp(&a.total_count))
            .then_with(|| a.capability_id.cmp(&b.capability_id))
    });
    signals
}

/// OPT2: Actionable change categories proposed from aggregated friction signals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationChangeKind {
    AlternativeUiPattern,
    SelfServiceExplanation,
    RuleAutomation,
    IntegrationGap,
    TariffComparison,
    ReusableModuleProposal,
}

/// OPT2: Concrete, reviewable optimization hypothesis bounded by an explicit budget ceiling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizationHypothesis {
    pub hypothesis_id: String,
    pub source_kind: FrictionKind,
    pub target_capability: String,
    pub change_kind: OptimizationChangeKind,
    pub proposed_change: String,
    pub estimated_cost_minor: u64,
    pub requires_approval: bool,
}

/// OPT2: Map ranked friction signals to bounded, non-destructive optimization hypotheses.
pub fn generate_hypotheses(
    signals: &[FrictionSignal],
    auto_budget_limit_minor: u64,
) -> Vec<OptimizationHypothesis> {
    signals
        .iter()
        .enumerate()
        .map(|(idx, sig)| {
            let (change_kind, proposed_change, cost) = match sig.kind {
                FrictionKind::NoAvailableSlot => (
                    OptimizationChangeKind::AlternativeUiPattern,
                    "Surface adjacent available windows and waitlist fallback".into(),
                    4_000,
                ),
                FrictionKind::QuoteAbandoned => (
                    OptimizationChangeKind::SelfServiceExplanation,
                    "Add itemized price preview and cancellation clarity before commit".into(),
                    3_500,
                ),
                FrictionKind::TariffConfusing => (
                    OptimizationChangeKind::TariffComparison,
                    "Render side-by-side tariff comparison with projected usage tiers".into(),
                    5_000,
                ),
                FrictionKind::ConfigStepDropoff => (
                    OptimizationChangeKind::AlternativeUiPattern,
                    "Simplify dependent step inputs with safe prefilled defaults".into(),
                    4_500,
                ),
                FrictionKind::AgentTaskFailure => (
                    OptimizationChangeKind::IntegrationGap,
                    "Propose typed fallback capability or connector binding".into(),
                    12_000,
                ),
                FrictionKind::RepeatedManualAction => (
                    OptimizationChangeKind::RuleAutomation,
                    "Propose bounded rule automation within existing mandate limits".into(),
                    6_000,
                ),
            };
            OptimizationHypothesis {
                hypothesis_id: format!("hyp-{}-{idx}", sig.capability_id.replace('.', "-")),
                source_kind: sig.kind,
                target_capability: sig.capability_id.clone(),
                change_kind,
                proposed_change,
                estimated_cost_minor: cost,
                requires_approval: cost > auto_budget_limit_minor
                    || matches!(
                        change_kind,
                        OptimizationChangeKind::IntegrationGap
                            | OptimizationChangeKind::ReusableModuleProposal
                    ),
            }
        })
        .collect()
}

/// OPT3: Measured economic outcomes comparing baseline against an experiment variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExperimentMetrics {
    pub contribution_margin_minor: i64,
    pub conversion_rate_bps: u32,
    pub cost_per_tx_minor: u64,
    pub return_rate_bps: u32,
    pub satisfaction_bps: u32,
    pub repeat_rate_bps: u32,
    pub hours_saved: u32,
    pub sample_size: u64,
}

/// OPT3: Merchant-configured mandate bounding autonomous promotion and safety guardrails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OptimizationMandate {
    pub autonomous_promotion_authorized: bool,
    pub min_sample_size: u64,
    pub max_return_rate_bps: u32,
    pub min_satisfaction_bps: u32,
    pub max_cost_increase_minor: u64,
}

/// OPT3: Deterministic experiment decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentVerdict {
    Promote,
    Rollback,
    KeepCurrentInconclusive,
}

/// OPT3: Outcome of evaluating a controlled economy experiment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentOutcome {
    pub verdict: ExperimentVerdict,
    pub margin_delta_minor: i64,
    pub unauthorized_change_blocked: bool,
    pub rationale: String,
}

/// OPT3: Promote only on statistically sufficient positive margin inside mandate guardrails; rollback regressions.
pub fn evaluate_experiment(
    baseline: &ExperimentMetrics,
    variant: &ExperimentMetrics,
    mandate: &OptimizationMandate,
) -> ExperimentOutcome {
    let margin_delta = variant
        .contribution_margin_minor
        .saturating_sub(baseline.contribution_margin_minor);
    let cost_increase = variant
        .cost_per_tx_minor
        .saturating_sub(baseline.cost_per_tx_minor);
    if variant.return_rate_bps > mandate.max_return_rate_bps
        || variant.satisfaction_bps < mandate.min_satisfaction_bps
        || cost_increase > mandate.max_cost_increase_minor
        || (variant.sample_size >= mandate.min_sample_size && margin_delta < 0)
    {
        return ExperimentOutcome {
            verdict: ExperimentVerdict::Rollback,
            margin_delta_minor: margin_delta,
            unauthorized_change_blocked: false,
            rationale: "variant violated return, satisfaction, cost or margin guardrails".into(),
        };
    }
    if variant.sample_size < mandate.min_sample_size {
        return ExperimentOutcome {
            verdict: ExperimentVerdict::KeepCurrentInconclusive,
            margin_delta_minor: margin_delta,
            unauthorized_change_blocked: false,
            rationale: "insufficient sample size; retaining baseline".into(),
        };
    }
    if margin_delta > 0 {
        if !mandate.autonomous_promotion_authorized {
            return ExperimentOutcome {
                verdict: ExperimentVerdict::KeepCurrentInconclusive,
                margin_delta_minor: margin_delta,
                unauthorized_change_blocked: true,
                rationale: "positive result requires merchant mandate approval before promotion"
                    .into(),
            };
        }
        return ExperimentOutcome {
            verdict: ExperimentVerdict::Promote,
            margin_delta_minor: margin_delta,
            unauthorized_change_blocked: false,
            rationale: "variant improved contribution margin within authorized guardrails".into(),
        };
    }
    ExperimentOutcome {
        verdict: ExperimentVerdict::KeepCurrentInconclusive,
        margin_delta_minor: margin_delta,
        unauthorized_change_blocked: false,
        rationale: "no material margin improvement over baseline".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt1_opt2_opt3_rank_friction_generate_hypotheses_and_enforce_mandate() {
        let signals = aggregate_friction(&[
            FrictionEvent {
                event_id: "e1".into(),
                tenant_id: "t1".into(),
                kind: FrictionKind::QuoteAbandoned,
                capability_id: "valuation.quote".into(),
                step: "confirm".into(),
                count: 4,
                estimated_loss_minor: 20_000,
            },
            FrictionEvent {
                event_id: "e2".into(),
                tenant_id: "t1".into(),
                kind: FrictionKind::AgentTaskFailure,
                capability_id: "allocation.window".into(),
                step: "reserve".into(),
                count: 2,
                estimated_loss_minor: 50_000,
            },
        ]);
        assert_eq!(signals[0].kind, FrictionKind::AgentTaskFailure);
        let hyps = generate_hypotheses(&signals, 5_000);
        assert!(hyps[0].requires_approval);
        assert!(!hyps[1].requires_approval);

        let base = ExperimentMetrics {
            contribution_margin_minor: 100_000,
            conversion_rate_bps: 300,
            cost_per_tx_minor: 50,
            return_rate_bps: 300,
            satisfaction_bps: 8_800,
            repeat_rate_bps: 4_000,
            hours_saved: 0,
            sample_size: 500,
        };
        let win = ExperimentMetrics {
            contribution_margin_minor: 125_000,
            conversion_rate_bps: 360,
            return_rate_bps: 350,
            satisfaction_bps: 9_000,
            hours_saved: 12,
            ..base.clone()
        };
        let mandate_locked = OptimizationMandate {
            autonomous_promotion_authorized: false,
            min_sample_size: 200,
            max_return_rate_bps: 500,
            min_satisfaction_bps: 8_500,
            max_cost_increase_minor: 20,
        };
        assert!(evaluate_experiment(&base, &win, &mandate_locked).unauthorized_change_blocked);
        let mandate_open = OptimizationMandate {
            autonomous_promotion_authorized: true,
            ..mandate_locked
        };
        assert_eq!(
            evaluate_experiment(&base, &win, &mandate_open).verdict,
            ExperimentVerdict::Promote
        );
        let high_return = ExperimentMetrics {
            return_rate_bps: 900,
            ..win
        };
        assert_eq!(
            evaluate_experiment(&base, &high_return, &mandate_open).verdict,
            ExperimentVerdict::Rollback
        );
    }
}
