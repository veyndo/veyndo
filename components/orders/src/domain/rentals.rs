//! Reusable resource handover, timed possession, return inspection and deposit settlement lifecycle (C02).
use serde::{Deserialize, Serialize};
use veyndo_core::{Result, bad, conflict};
use veyndo_pricing::offer::{SubjectRef, TermWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RentalState {
    Reserved,
    HandedOver,
    Returned,
    Released,
    Disputed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RentalLifecycle {
    pub id: String,
    pub order_id: String,
    pub subject: SubjectRef,
    pub term: TermWindow,
    pub deposit_minor: i64,
    pub deduction_minor: i64,
    pub state: RentalState,
}

impl RentalLifecycle {
    pub fn new(
        id: impl Into<String>,
        order_id: impl Into<String>,
        subject: SubjectRef,
        term: TermWindow,
        deposit_minor: i64,
    ) -> Result<Self> {
        term.validate().map_err(|e| bad(e.to_string()))?;
        if deposit_minor < 0 {
            return Err(bad("Deposit must be non-negative"));
        }
        Ok(Self {
            id: id.into(),
            order_id: order_id.into(),
            subject,
            term,
            deposit_minor,
            deduction_minor: 0,
            state: RentalState::Reserved,
        })
    }

    pub fn hand_over(&mut self) -> Result<()> {
        if self.state != RentalState::Reserved {
            return Err(conflict("Rental must be reserved before handover"));
        }
        self.state = RentalState::HandedOver;
        Ok(())
    }

    pub fn record_return(&mut self) -> Result<()> {
        if self.state != RentalState::HandedOver {
            return Err(conflict("Rental must be handed over before return"));
        }
        self.state = RentalState::Returned;
        Ok(())
    }

    /// Inspect returned resource, apply optional bounded damage deduction and release resource + remaining deposit.
    pub fn inspect_and_release(&mut self, deduction_minor: i64) -> Result<i64> {
        if self.state != RentalState::Returned {
            return Err(conflict("Rental must be returned before inspection"));
        }
        if deduction_minor < 0 || deduction_minor > self.deposit_minor {
            return Err(bad("Deposit deduction must be within 0..=depositMinor"));
        }
        self.deduction_minor = deduction_minor;
        self.state = RentalState::Released;
        Ok(self.deposit_minor - self.deduction_minor)
    }

    pub fn resource_available(&self) -> bool {
        self.state == RentalState::Released
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rental_handover_return_and_deposit_release_keep_resource_and_money_separate() {
        let mut rental = RentalLifecycle::new(
            "rent-1",
            "ord-9",
            SubjectRef::external(
                "mobility-co",
                "external:fleet-app",
                "vehicle",
                "bike-09",
                "3",
            )
            .unwrap(),
            TermWindow {
                start_epoch_secs: 1000,
                end_epoch_secs: 5000,
            },
            20_000,
        )
        .unwrap();
        assert!(!rental.resource_available());
        rental.hand_over().unwrap();
        rental.record_return().unwrap();
        assert!(rental.inspect_and_release(25_000).is_err());
        let released = rental.inspect_and_release(2_500).unwrap();
        assert_eq!(released, 17_500);
        assert!(rental.resource_available());
    }
}
