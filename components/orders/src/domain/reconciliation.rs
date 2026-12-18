//! Cross-model fulfilment and settlement reconciliation (C10): maps every obligation to its required follow-up action, caller role and settlement status.
use crate::domain::obligations::{FulfilmentKind, Obligation, ObligationState};
use serde::{Deserialize, Serialize};

/// One required follow-up action the host exposes for an open obligation or open money balance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationAction {
    pub obligation_id: String,
    pub action: String,
    pub caller_role: String,
    pub blocking: bool,
}

/// Complete reconciliation snapshot across obligations (physical, digital, rental, subscription, usage) and money balance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationPlan {
    pub settled: bool,
    pub open_obligations: usize,
    pub open_balance_minor: i64,
    pub next_actions: Vec<ReconciliationAction>,
}

impl ReconciliationPlan {
    pub fn evaluate(obligations: &[Obligation], open_balance_minor: i64) -> Self {
        let mut next_actions = Vec::new();
        let mut open_obligations = 0usize;

        if open_balance_minor > 0 {
            next_actions.push(ReconciliationAction {
                obligation_id: "settlement".into(),
                action: "payments.capture_or_settle".into(),
                caller_role: "finance_operator".into(),
                blocking: true,
            });
        } else if open_balance_minor < 0 {
            next_actions.push(ReconciliationAction {
                obligation_id: "settlement".into(),
                action: "payments.refund_or_release_deposit".into(),
                caller_role: "finance_operator".into(),
                blocking: true,
            });
        }

        for ob in obligations {
            if matches!(
                ob.state,
                ObligationState::Fulfilled | ObligationState::Cancelled | ObligationState::Reversed
            ) {
                continue;
            }
            open_obligations += 1;
            let (action, role) = match (&ob.fulfilment, ob.state) {
                (FulfilmentKind::Shipment, _) => ("fulfilment.ship_parcel", "warehouse_operator"),
                (FulfilmentKind::Entitlement, ObligationState::Pending) => {
                    ("entitlements.activate", "system_or_operator")
                }
                (FulfilmentKind::Entitlement, _) => {
                    ("entitlements.monitor_or_renew", "customer_or_operator")
                }
                (FulfilmentKind::CapacityReservation, _) => {
                    ("allocations.confirm_or_release", "capacity_operator")
                }
                (FulfilmentKind::RentalHandover, ObligationState::Pending) => {
                    ("rentals.handover", "fleet_operator")
                }
                (FulfilmentKind::RentalHandover, _) => {
                    ("rentals.complete_return", "fleet_operator")
                }
                (FulfilmentKind::MeteredSettlement, _) => {
                    ("metering.close_and_rate_period", "billing_operator")
                }
                (FulfilmentKind::Extension { .. }, _) => {
                    ("extension.advance_continuation", "external_app")
                }
            };
            next_actions.push(ReconciliationAction {
                obligation_id: ob.id.clone(),
                action: action.into(),
                caller_role: role.into(),
                blocking: true,
            });
        }

        Self {
            settled: open_obligations == 0 && open_balance_minor == 0,
            open_obligations,
            open_balance_minor,
            next_actions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_pricing::offer::SubjectRef;

    fn ob(id: &str, fulfilment: FulfilmentKind, state: ObligationState) -> Obligation {
        Obligation {
            id: id.into(),
            order_id: "ord-1".into(),
            line_id: id.into(),
            subject: SubjectRef {
                tenant: "t1".into(),
                source: "test".into(),
                resource_type: "item".into(),
                id: id.into(),
                version: "1".into(),
            },
            fulfilment,
            quantity: 1,
            fulfilled_quantity: 0,
            state,
            term: None,
        }
    }

    #[test]
    fn reconciliation_tracks_mixed_models_and_closes_only_when_obligations_and_money_settle() {
        let mut obligations = vec![
            ob(
                "ob-ship",
                FulfilmentKind::Shipment,
                ObligationState::Pending,
            ),
            ob(
                "ob-rent",
                FulfilmentKind::RentalHandover,
                ObligationState::Active,
            ),
            ob(
                "ob-meter",
                FulfilmentKind::MeteredSettlement,
                ObligationState::Active,
            ),
        ];

        let open = ReconciliationPlan::evaluate(&obligations, 15000);
        assert!(!open.settled);
        assert_eq!(open.open_obligations, 3);
        assert_eq!(open.next_actions.len(), 4);
        assert!(
            open.next_actions
                .iter()
                .any(|a| a.action == "rentals.complete_return")
        );
        assert!(
            open.next_actions
                .iter()
                .any(|a| a.action == "metering.close_and_rate_period")
        );

        for o in &mut obligations {
            o.state = ObligationState::Fulfilled;
        }
        let still_owed = ReconciliationPlan::evaluate(&obligations, 15000);
        assert!(!still_owed.settled);

        let closed = ReconciliationPlan::evaluate(&obligations, 0);
        assert!(closed.settled);
        assert!(closed.next_actions.is_empty());
    }
}
