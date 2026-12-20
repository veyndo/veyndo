//! Executable fulfilment obligations derived from offer lines, supporting independent progress and reversal per line (B08).
use serde::{Deserialize, Serialize};
use veyndo_core::{Result, bad};
use veyndo_pricing::cart::Item;
use veyndo_pricing::offer::{CommitmentKind, SubjectRef, TermWindow};

/// Concrete fulfilment mechanism chosen from the line's commitment without hardcoding business model names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FulfilmentKind {
    Shipment,
    Entitlement,
    CapacityReservation,
    RentalHandover,
    MeteredSettlement,
    Extension { code: String },
}

impl From<&CommitmentKind> for FulfilmentKind {
    fn from(commitment: &CommitmentKind) -> Self {
        match commitment {
            CommitmentKind::Deliver => Self::Shipment,
            CommitmentKind::GrantAccess => Self::Entitlement,
            CommitmentKind::ReserveWindow => Self::CapacityReservation,
            CommitmentKind::LoanAndReturn => Self::RentalHandover,
            CommitmentKind::ProcessUsage => Self::MeteredSettlement,
            CommitmentKind::Custom { code } => Self::Extension { code: code.clone() },
        }
    }
}

/// Lifecycle state of an individual obligation, independent of sibling lines and payment settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObligationState {
    Pending,
    Active,
    PartiallyFulfilled,
    Fulfilled,
    Cancelled,
    Reversed,
}

/// One executable fulfilment obligation belonging to an order or agreement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Obligation {
    pub id: String,
    pub order_id: String,
    pub line_id: String,
    pub subject: SubjectRef,
    pub fulfilment: FulfilmentKind,
    pub quantity: u32,
    pub fulfilled_quantity: u32,
    pub state: ObligationState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<TermWindow>,
}

impl Obligation {
    /// Derive executable obligations from cart/order items; legacy items map to physical shipments.
    pub fn from_items(tenant: &str, order_id: &str, items: &[Item]) -> Vec<Self> {
        items
            .iter()
            .enumerate()
            .map(|(idx, item)| match &item.offer {
                Some(offer) => Self {
                    id: format!("{order_id}:{}", offer.line_id),
                    order_id: order_id.into(),
                    line_id: offer.line_id.clone(),
                    subject: offer.subject.clone(),
                    fulfilment: FulfilmentKind::from(&offer.commitment),
                    quantity: item.quantity,
                    fulfilled_quantity: 0,
                    state: ObligationState::Pending,
                    term: offer.term,
                },
                None => Self {
                    id: format!("{order_id}:line-{}", idx + 1),
                    order_id: order_id.into(),
                    line_id: format!("line-{}", idx + 1),
                    subject: item.resolved_subject(tenant),
                    fulfilment: FulfilmentKind::Shipment,
                    quantity: item.quantity,
                    fulfilled_quantity: 0,
                    state: ObligationState::Pending,
                    term: None,
                },
            })
            .collect()
    }

    pub fn remaining_quantity(&self) -> u32 {
        self.quantity.saturating_sub(self.fulfilled_quantity)
    }

    /// Record partial or complete fulfilment of this obligation without affecting sibling lines.
    pub fn record_fulfilment(&mut self, units: u32) -> Result<()> {
        if matches!(
            self.state,
            ObligationState::Fulfilled | ObligationState::Cancelled | ObligationState::Reversed
        ) {
            return Err(bad("Obligation is already closed"));
        }
        if units == 0 || units > self.remaining_quantity() {
            return Err(bad("Fulfilment units exceed remaining obligation quantity"));
        }
        self.fulfilled_quantity += units;
        self.state = if self.fulfilled_quantity == self.quantity {
            ObligationState::Fulfilled
        } else {
            ObligationState::PartiallyFulfilled
        };
        Ok(())
    }

    /// Cancel an unfulfilled obligation or reverse a fulfilled one as an explicit follow-up state.
    pub fn cancel_or_reverse(&mut self) -> Result<()> {
        match self.state {
            ObligationState::Pending | ObligationState::Active => {
                self.state = ObligationState::Cancelled;
                Ok(())
            }
            ObligationState::PartiallyFulfilled | ObligationState::Fulfilled => {
                self.state = ObligationState::Reversed;
                Ok(())
            }
            ObligationState::Cancelled | ObligationState::Reversed => {
                Err(bad("Obligation is already cancelled or reversed"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_pricing::offer::{ChargeKind, ChargeTiming, OfferLineRef};

    #[test]
    fn combined_order_produces_independent_obligations_across_models() {
        let items = vec![
            Item {
                id: "sensor-01".into(),
                quantity: 2,
                offer: Some(OfferLineRef {
                    line_id: "device".into(),
                    offer_id: "messdienst".into(),
                    offer_version: 3,
                    subject: SubjectRef::catalog_product("atelier", "sensor-01", "7").unwrap(),
                    commitment: CommitmentKind::Deliver,
                    charge: ChargeKind::Once,
                    term: None,
                }),
            },
            Item {
                id: "bike-09".into(),
                quantity: 1,
                offer: Some(OfferLineRef {
                    line_id: "rental".into(),
                    offer_id: "fleet-rental".into(),
                    offer_version: 1,
                    subject: SubjectRef::external(
                        "atelier",
                        "external:fleet-app",
                        "vehicle",
                        "bike-09",
                        "3",
                    )
                    .unwrap(),
                    commitment: CommitmentKind::LoanAndReturn,
                    charge: ChargeKind::Once,
                    term: Some(TermWindow {
                        start_epoch_secs: 1_766_000_000,
                        end_epoch_secs: 1_766_172_800,
                    }),
                }),
            },
            Item {
                id: "analytics".into(),
                quantity: 1,
                offer: Some(OfferLineRef {
                    line_id: "access".into(),
                    offer_id: "messdienst".into(),
                    offer_version: 3,
                    subject: SubjectRef::external("atelier", "app:analytics", "plan", "pro", "2")
                        .unwrap(),
                    commitment: CommitmentKind::GrantAccess,
                    charge: ChargeKind::Recurring {
                        period: "month".into(),
                        timing: ChargeTiming::Advance,
                    },
                    term: None,
                }),
            },
        ];

        let mut obligations = Obligation::from_items("atelier", "ord-1", &items);
        assert_eq!(obligations.len(), 3);
        assert_eq!(obligations[0].fulfilment, FulfilmentKind::Shipment);
        assert_eq!(obligations[1].fulfilment, FulfilmentKind::RentalHandover);
        assert_eq!(obligations[2].fulfilment, FulfilmentKind::Entitlement);

        // Partial fulfilment on shipment leaves rental and entitlement untouched.
        obligations[0].record_fulfilment(1).unwrap();
        assert_eq!(obligations[0].state, ObligationState::PartiallyFulfilled);
        assert_eq!(obligations[0].remaining_quantity(), 1);
        assert_eq!(obligations[1].state, ObligationState::Pending);

        // Cancel rental independently while completing shipment.
        obligations[1].cancel_or_reverse().unwrap();
        assert_eq!(obligations[1].state, ObligationState::Cancelled);
        obligations[0].record_fulfilment(1).unwrap();
        assert_eq!(obligations[0].state, ObligationState::Fulfilled);
        assert!(obligations[0].record_fulfilment(1).is_err());

        // Reverse fulfilled shipment.
        obligations[0].cancel_or_reverse().unwrap();
        assert_eq!(obligations[0].state, ObligationState::Reversed);
    }
}
