//! Idempotent metered usage ledger of a billing period (C04). What the usage costs is decided by the terms of its agreement in the kernel.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_measurements_never_change_the_units_of_a_period() {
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
    }
}
