//! Atom 2 (Scarcity & Allocation): Capacity/slot/window pools, logical-TTL holds without workers, and conservation invariant.
use crate::references::impersonal;
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};

/// Address of any scarce economic resource (physical inventory, device, seat, timeslot, API quota).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceRef {
    pub owner: String,
    pub kind: String,
    pub id: String,
    pub rev: i64,
}

impl ResourceRef {
    pub fn validate(&self) -> Result<(), KernelError> {
        if self.owner.trim().is_empty() || self.kind.trim().is_empty() || self.id.trim().is_empty()
        {
            return Err(KernelError::validation(
                "ResourceRef requires non-empty owner, kind, and id",
            ));
        }
        impersonal("resource owner", &self.owner)?;
        impersonal("resource kind", &self.kind)?;
        impersonal("resource id", &self.id)
    }
}

/// The last second of the year 9999.
const LAST_BOOKABLE: i64 = 253_402_300_799;

/// Optional exclusive or overlapping interval `[start_epoch_secs, end_epoch_secs)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeWindow {
    pub start_epoch_secs: i64,
    pub end_epoch_secs: i64,
}

impl TimeWindow {
    pub fn new(start_epoch_secs: i64, end_epoch_secs: i64) -> Result<Self, KernelError> {
        if end_epoch_secs <= start_epoch_secs {
            return Err(KernelError::validation(
                "time window end must be strictly greater than start",
            ));
        }
        Ok(Self {
            start_epoch_secs,
            end_epoch_secs,
        })
    }

    /// A window somebody asks for. It lies in the years people book in, so that every clock and calendar can show it; a window
    /// that is stored already is read with [`TimeWindow::new`].
    pub fn bookable(start_epoch_secs: i64, end_epoch_secs: i64) -> Result<Self, KernelError> {
        if start_epoch_secs < 0 || end_epoch_secs > LAST_BOOKABLE {
            return Err(KernelError::validation(
                "A time must lie between the years 1970 and 9999, given in seconds",
            ));
        }
        Self::new(start_epoch_secs, end_epoch_secs)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_epoch_secs < other.end_epoch_secs && other.start_epoch_secs < self.end_epoch_secs
    }
}

/// Lifecycle state of an atomic allocation record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AllocationState {
    Held,
    Committed,
    Released,
}

impl AllocationState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Committed => "committed",
            Self::Released => "released",
        }
    }
}

/// Authoritative pool capacity definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePool {
    pub tenant: String,
    pub id: String,
    pub resource: ResourceRef,
    pub capacity: i64,
    pub unit: String,
}

impl ResourcePool {
    /// Admits a pool to be stored: a complete resource, and names without contact data.
    pub fn admit(&self) -> Result<(), KernelError> {
        self.resource.validate()?;
        impersonal("pool id", &self.id)?;
        impersonal("pool unit", &self.unit)
    }
}

/// Single allocation record on a ResourcePool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub tenant: String,
    pub id: String,
    pub pool_id: String,
    pub holder_principal_id: String,
    pub agreement_id: Option<String>,
    pub state: AllocationState,
    pub quantity: i64,
    pub window: Option<TimeWindow>,
    pub idempotency_key: String,
    pub expires_at_epoch_secs: Option<i64>,
    pub revision: i64,
}

impl Allocation {
    /// Holds expire logically at `expires_at` without requiring any background worker cleanup.
    pub fn is_active_at(&self, now_epoch_secs: i64) -> bool {
        match self.state {
            AllocationState::Committed => true,
            AllocationState::Held => self
                .expires_at_epoch_secs
                .map(|exp| exp > now_epoch_secs)
                .unwrap_or(true),
            AllocationState::Released => false,
        }
    }
}

/// Pure scarcity-conservation check (used in-memory, property tests, and pre-commit assertions).
pub fn active_used_quantity(
    allocations: &[Allocation],
    window: Option<TimeWindow>,
    now_epoch_secs: i64,
) -> i64 {
    allocations
        .iter()
        .filter(|a| a.is_active_at(now_epoch_secs))
        .filter(|a| match (window, a.window) {
            (Some(req_w), Some(existing_w)) => req_w.overlaps(&existing_w),
            _ => true,
        })
        .map(|a| a.quantity)
        .sum()
}

/// Verify scarcity invariant and admit a new reservation without exceeding pool capacity.
#[allow(clippy::too_many_arguments)]
pub fn try_reserve_allocation(
    pool: &ResourcePool,
    existing: &[Allocation],
    holder_principal_id: String,
    quantity: i64,
    window: Option<TimeWindow>,
    ttl_seconds: Option<i64>,
    now_epoch_secs: i64,
    idempotency_key: String,
) -> Result<Allocation, KernelError> {
    pool.resource.validate()?;
    if quantity <= 0 {
        return Err(KernelError::validation(
            "allocation quantity must be positive",
        ));
    }
    if let Some(dup) = existing
        .iter()
        .find(|a| a.idempotency_key == idempotency_key)
    {
        return Ok(dup.clone());
    }
    let used = active_used_quantity(existing, window, now_epoch_secs);
    if used.saturating_add(quantity) > pool.capacity {
        return Err(KernelError::conflict(format!(
            "insufficient scarcity capacity on pool '{}': used={used}, requested={quantity}, capacity={}",
            pool.id, pool.capacity
        )));
    }
    Ok(Allocation {
        tenant: pool.tenant.clone(),
        id: uuid::Uuid::new_v4().to_string(),
        pool_id: pool.id.clone(),
        holder_principal_id,
        agreement_id: None,
        state: AllocationState::Held,
        quantity,
        window,
        idempotency_key,
        expires_at_epoch_secs: ttl_seconds.map(|t| now_epoch_secs.saturating_add(t.max(1))),
        revision: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_booked_within_the_years_a_calendar_shows() {
        assert!(TimeWindow::bookable(0, 1).is_ok());
        assert!(TimeWindow::bookable(LAST_BOOKABLE - 1, LAST_BOOKABLE).is_ok());
        for (start, end) in [
            (-1, 1),
            (i64::MIN, 0),
            (0, LAST_BOOKABLE + 1),
            (0, i64::MAX),
            (2, 2),
            (2, 1),
        ] {
            let refused = TimeWindow::bookable(start, end).unwrap_err();
            assert_eq!(refused.code, "validation_error", "{start} {end}");
        }
    }
}
