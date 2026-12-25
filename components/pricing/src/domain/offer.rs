//! Versioned commercial offer references binding native or foreign subjects to pricing, time windows and fulfilment commitments (B02).
use crate::ValidationError;
use serde::{Deserialize, Serialize};
/// What usage of a metered line costs, in the terms an agreement keeps.
pub use veyndo_kernel::terms::UsageTariff;
pub use veyndo_kernel::valuation::TaxBasis;

/// Stable reference to a native catalog product or an external foreign application object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubjectRef {
    pub tenant: String,
    /// Origin namespace, e.g. `"catalog"`, `"app:analytics"`, or `"external:fleet-app"`.
    pub source: String,
    /// Domain resource kind, e.g. `"product"`, `"vehicle"`, `"room"`, `"seat"`.
    pub resource_type: String,
    pub id: String,
    pub version: String,
}

impl SubjectRef {
    /// Construct a validated reference to a native catalog product.
    pub fn catalog_product(
        tenant: impl Into<String>,
        id: impl Into<String>,
        version: impl Into<String>,
    ) -> Result<Self, ValidationError> {
        let subject = Self {
            tenant: tenant.into(),
            source: "catalog".into(),
            resource_type: "product".into(),
            id: id.into(),
            version: version.into(),
        };
        subject.validate()?;
        Ok(subject)
    }

    /// Construct a validated reference to an object owned by an external application.
    pub fn external(
        tenant: impl Into<String>,
        source: impl Into<String>,
        resource_type: impl Into<String>,
        id: impl Into<String>,
        version: impl Into<String>,
    ) -> Result<Self, ValidationError> {
        let subject = Self {
            tenant: tenant.into(),
            source: source.into(),
            resource_type: resource_type.into(),
            id: id.into(),
            version: version.into(),
        };
        subject.validate()?;
        Ok(subject)
    }

    pub fn is_external(&self) -> bool {
        self.source != "catalog"
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        for value in [
            self.tenant.as_str(),
            self.source.as_str(),
            self.resource_type.as_str(),
            self.id.as_str(),
            self.version.as_str(),
        ] {
            if value.trim().is_empty() || value.len() > 160 {
                return Err(ValidationError::new(
                    "offer subject fields must be 1..=160 non-empty characters",
                ));
            }
        }
        Ok(())
    }
}

/// Fulfilment obligation shape attached to an offer line, independent of pricing and payment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommitmentKind {
    /// Physical goods delivery bound to stock reservation.
    Deliver,
    /// Digital entitlement or access grant without stock or shipping.
    GrantAccess,
    /// Time-bound capacity or booking reservation.
    ReserveWindow,
    /// Reusable resource handover, timed usage, return and optional deposit settlement.
    LoanAndReturn,
    /// Metered usage processing settled in arrears against verified measurements.
    ProcessUsage,
    /// Extension-defined commitment without central host branching.
    Custom { code: String },
}

impl CommitmentKind {
    pub fn requires_stock_reservation(&self) -> bool {
        matches!(self, Self::Deliver)
    }

    pub fn requires_term_window(&self) -> bool {
        matches!(self, Self::ReserveWindow | Self::LoanAndReturn)
    }

    /// Whether something of it changes hands: sold and lent goods do, access, a booked place, usage and services do not.
    pub fn travels(&self) -> bool {
        matches!(self, Self::Deliver | Self::LoanAndReturn)
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        if let Self::Custom { code } = self
            && (code.trim().is_empty() || code.len() > 80)
        {
            return Err(ValidationError::new(
                "custom commitment code must be 1..=80 non-empty characters",
            ));
        }
        Ok(())
    }
}

/// Billing timing for recurring or metered charges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeTiming {
    Advance,
    Arrears,
}

/// Pricing model attached to an offer line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChargeKind {
    Once,
    Recurring {
        period: String,
        timing: ChargeTiming,
    },
    Metered {
        unit: String,
        included: u64,
        timing: ChargeTiming,
    },
    Milestone {
        schedule: String,
    },
}

impl ChargeKind {
    pub fn validate(&self) -> Result<(), ValidationError> {
        match self {
            Self::Once => Ok(()),
            Self::Recurring { period, .. } if period.trim().is_empty() => {
                Err(ValidationError::new("recurring charge requires a period"))
            }
            Self::Metered { unit, .. } if unit.trim().is_empty() => {
                Err(ValidationError::new("metered charge requires a unit"))
            }
            Self::Milestone { schedule } if schedule.trim().is_empty() => {
                Err(ValidationError::new("milestone charge requires a schedule"))
            }
            _ => Ok(()),
        }
    }
}

/// Closed-open UTC time interval `[start_epoch_secs, end_epoch_secs)` for bookings, rentals and terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TermWindow {
    pub start_epoch_secs: i64,
    pub end_epoch_secs: i64,
}

impl TermWindow {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.end_epoch_secs <= self.start_epoch_secs {
            return Err(ValidationError::new(
                "term window endEpochSecs must be strictly greater than startEpochSecs",
            ));
        }
        Ok(())
    }

    pub fn duration_secs(&self) -> i64 {
        self.end_epoch_secs - self.start_epoch_secs
    }
}

/// Immutable, versioned commercial offer line attached to a cart item or standalone agreement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OfferLineRef {
    pub line_id: String,
    pub offer_id: String,
    pub offer_version: u32,
    pub subject: SubjectRef,
    pub commitment: CommitmentKind,
    pub charge: ChargeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<TermWindow>,
}

impl OfferLineRef {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.line_id.trim().is_empty() || self.offer_id.trim().is_empty() {
            return Err(ValidationError::new(
                "offer lineId and offerId must not be empty",
            ));
        }
        if self.offer_version == 0 {
            return Err(ValidationError::new("offerVersion must be >= 1"));
        }
        self.subject.validate()?;
        self.commitment.validate()?;
        self.charge.validate()?;
        if let Some(term) = &self.term {
            term.validate()?;
        } else if self.commitment.requires_term_window() {
            return Err(ValidationError::new(
                "time-bound commitment requires a valid term window",
            ));
        }
        Ok(())
    }

    pub fn requires_stock_reservation(&self) -> bool {
        self.commitment.requires_stock_reservation()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cart::Item;

    #[test]
    fn physical_goods_and_legacy_items_require_stock_reservation() {
        let legacy = Item {
            id: "blazer".into(),
            quantity: 2,
            offer: None,
        };
        assert!(legacy.requires_stock_reservation());
        assert_eq!(
            legacy.resolved_subject("atelier"),
            SubjectRef::catalog_product("atelier", "blazer", "legacy").unwrap()
        );

        let physical = OfferLineRef {
            line_id: "device".into(),
            offer_id: "messdienst".into(),
            offer_version: 3,
            subject: SubjectRef::catalog_product("atelier", "sensor-01", "7").unwrap(),
            commitment: CommitmentKind::Deliver,
            charge: ChargeKind::Once,
            term: None,
        };
        physical.validate().unwrap();
        assert!(physical.requires_stock_reservation());
        assert!(!physical.subject.is_external());
    }

    #[test]
    fn second_consumer_foreign_app_rental_requires_no_catalog_or_stock() {
        let rental = OfferLineRef {
            line_id: "ebike-weekend".into(),
            offer_id: "fleet-rental".into(),
            offer_version: 1,
            subject: SubjectRef::external(
                "mobility-co",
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
        };
        rental.validate().unwrap();
        assert!(rental.subject.is_external());
        assert!(!rental.requires_stock_reservation());
        assert_eq!(rental.term.unwrap().duration_secs(), 172_800);

        let item = Item {
            id: "bike-09".into(),
            quantity: 1,
            offer: Some(rental),
        };
        assert!(!item.requires_stock_reservation());
    }

    #[test]
    fn combined_model_lines_and_negative_controls() {
        let access = OfferLineRef {
            line_id: "access".into(),
            offer_id: "messdienst".into(),
            offer_version: 3,
            subject: SubjectRef::external("atelier", "app:analytics", "plan", "pro", "2").unwrap(),
            commitment: CommitmentKind::GrantAccess,
            charge: ChargeKind::Recurring {
                period: "month".into(),
                timing: ChargeTiming::Advance,
            },
            term: None,
        };
        let metered = OfferLineRef {
            line_id: "data".into(),
            offer_id: "messdienst".into(),
            offer_version: 3,
            subject: SubjectRef::external("atelier", "app:measurements", "meter", "readings", "1")
                .unwrap(),
            commitment: CommitmentKind::ProcessUsage,
            charge: ChargeKind::Metered {
                unit: "reading".into(),
                included: 1000,
                timing: ChargeTiming::Arrears,
            },
            term: None,
        };
        access.validate().unwrap();
        metered.validate().unwrap();
        assert!(!access.requires_stock_reservation());
        assert!(!metered.requires_stock_reservation());

        // Negative controls: reversed window, missing window for rental, zero offer version.
        let bad_window = TermWindow {
            start_epoch_secs: 200,
            end_epoch_secs: 200,
        };
        assert!(bad_window.validate().is_err());

        let missing_window = OfferLineRef {
            line_id: "rental".into(),
            offer_id: "fleet".into(),
            offer_version: 1,
            subject: SubjectRef::external("t", "external:app", "room", "r1", "1").unwrap(),
            commitment: CommitmentKind::ReserveWindow,
            charge: ChargeKind::Once,
            term: None,
        };
        assert!(missing_window.validate().is_err());

        let milestone = ChargeKind::Milestone {
            schedule: "acceptance".into(),
        };
        milestone.validate().unwrap();
        let encoded = serde_json::to_value(&milestone).unwrap();
        assert_eq!(encoded["kind"], "milestone");
        assert_eq!(encoded["schedule"], "acceptance");
        assert!(
            ChargeKind::Milestone {
                schedule: "  ".into()
            }
            .validate()
            .is_err()
        );
    }
}
