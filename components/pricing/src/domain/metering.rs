//! Idempotent metered usage ledger, quota allowances and tiered tariff rating for variable billing (C04/C05).
use crate::ValidationError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One verified measurement event from a registered source; duplicate `event_id` values are idempotently ignored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageMeasurement {
    pub event_id: String,
    pub source: String,
    pub agreement_id: String,
    pub period_id: String,
    pub unit: String,
    /// Signed quantity (negative entries represent explicit counter-bookings / corrections).
    pub quantity: i64,
}

/// Auditable per-period usage accumulator deduplicating by `event_id`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePeriodLedger {
    pub agreement_id: String,
    pub period_id: String,
    pub unit: String,
    pub seen_events: BTreeSet<String>,
    pub total_quantity: i64,
    pub closed: bool,
}

impl UsagePeriodLedger {
    pub fn new(
        agreement_id: impl Into<String>,
        period_id: impl Into<String>,
        unit: impl Into<String>,
    ) -> Self {
        Self {
            agreement_id: agreement_id.into(),
            period_id: period_id.into(),
            unit: unit.into(),
            seen_events: BTreeSet::new(),
            total_quantity: 0,
            closed: false,
        }
    }

    /// Record a verified measurement. Returns `Ok(true)` if newly applied, `Ok(false)` on idempotent duplicate.
    pub fn record(&mut self, m: &UsageMeasurement) -> Result<bool, ValidationError> {
        if self.closed {
            return Err(ValidationError::new("usage period is already closed"));
        }
        if m.event_id.trim().is_empty() || m.source.trim().is_empty() {
            return Err(ValidationError::new(
                "measurement requires eventId and source",
            ));
        }
        if m.agreement_id != self.agreement_id
            || m.period_id != self.period_id
            || m.unit != self.unit
        {
            return Err(ValidationError::new(
                "measurement agreement, period or unit does not match ledger",
            ));
        }
        if !self.seen_events.insert(m.event_id.clone()) {
            return Ok(false);
        }
        self.total_quantity = self
            .total_quantity
            .checked_add(m.quantity)
            .ok_or_else(|| ValidationError::new("usage quantity overflow"))?;
        Ok(true)
    }

    pub fn close(&mut self) -> u64 {
        self.closed = true;
        self.total_quantity.max(0) as u64
    }
}

/// Tariff combining base fee, included allowance and per-unit overage rate with optional cap (C05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageTariff {
    pub base_minor: i64,
    pub included_units: u64,
    pub minor_per_unit: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_minor: Option<i64>,
}

/// Breakdown of rated base + overage charges for one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatedPeriod {
    pub base_minor: i64,
    pub billable_units: u64,
    pub overage_minor: i64,
    pub total_minor: i64,
}

impl UsageTariff {
    pub fn rate(&self, measured_units: u64) -> Result<RatedPeriod, ValidationError> {
        if self.base_minor < 0 || self.minor_per_unit < 0 {
            return Err(ValidationError::new("tariff amounts must be non-negative"));
        }
        let billable_units = measured_units.saturating_sub(self.included_units);
        let billable_i64 = i64::try_from(billable_units)
            .map_err(|_| ValidationError::new("billable units overflow"))?;
        let overage_minor = billable_i64
            .checked_mul(self.minor_per_unit)
            .ok_or_else(|| ValidationError::new("overage amount overflow"))?;
        let raw_total = self
            .base_minor
            .checked_add(overage_minor)
            .ok_or_else(|| ValidationError::new("tariff total overflow"))?;
        let total_minor = match self.cap_minor {
            Some(cap) if cap >= 0 => raw_total.min(cap),
            Some(_) => return Err(ValidationError::new("tariff cap must be non-negative")),
            None => raw_total,
        };
        Ok(RatedPeriod {
            base_minor: self.base_minor,
            billable_units,
            overage_minor,
            total_minor,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_measurements_never_change_the_rated_invoice_and_overage_matches_messdienst_example()
     {
        let mut ledger = UsagePeriodLedger::new("agr-1", "2026-12", "reading");
        let m1 = UsageMeasurement {
            event_id: "evt-1".into(),
            source: "sensor-gw".into(),
            agreement_id: "agr-1".into(),
            period_id: "2026-12".into(),
            unit: "reading".into(),
            quantity: 800,
        };
        let m2 = UsageMeasurement {
            event_id: "evt-2".into(),
            source: "sensor-gw".into(),
            agreement_id: "agr-1".into(),
            period_id: "2026-12".into(),
            unit: "reading".into(),
            quantity: 500,
        };
        assert!(ledger.record(&m1).unwrap());
        // Duplicate delivery is ignored idempotently.
        assert!(!ledger.record(&m1).unwrap());
        assert!(ledger.record(&m2).unwrap());
        let units = ledger.close();
        assert_eq!(units, 1300);

        // Matches UMBAUPLAN messdienst example: 1000 included, 2 cents/unit -> 300 * 2 = 600 minor (6 EUR).
        let tariff = UsageTariff {
            base_minor: 2900,
            included_units: 1000,
            minor_per_unit: 2,
            cap_minor: None,
        };
        let rated = tariff.rate(units).unwrap();
        assert_eq!(rated.billable_units, 300);
        assert_eq!(rated.overage_minor, 600);
        assert_eq!(rated.total_minor, 3500);
    }
}
