//! Unified reservation state machine for discrete stock, time windows and divisible capacity (B03).
use serde::{Deserialize, Serialize};
use veyndo_core::{Result, bad, conflict};
use veyndo_pricing::offer::TermWindow;

/// Shared lifecycle for every scarce resource allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocationState {
    Tentative,
    Committed,
    Consumed,
    Released,
}

/// One time-bound capacity reservation on a shared resource.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowAllocation {
    pub id: String,
    pub window: TermWindow,
    pub units: u64,
    pub state: AllocationState,
}

/// Divisible time-window capacity pool preventing over-allocation across overlapping intervals.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CapacityPool {
    pub total_capacity: u64,
    pub allocations: Vec<WindowAllocation>,
}

impl CapacityPool {
    pub fn new(total_capacity: u64) -> Self {
        Self {
            total_capacity,
            allocations: Vec::new(),
        }
    }

    /// Available capacity during `window`, counting all active (non-released) overlapping bookings.
    pub fn available_for(&self, window: TermWindow) -> u64 {
        let used: u64 = self
            .allocations
            .iter()
            .filter(|a| {
                a.state != AllocationState::Released
                    && a.window.start_epoch_secs < window.end_epoch_secs
                    && window.start_epoch_secs < a.window.end_epoch_secs
            })
            .map(|a| a.units)
            .sum();
        self.total_capacity.saturating_sub(used)
    }

    pub fn reserve(
        &mut self,
        id: impl Into<String>,
        window: TermWindow,
        units: u64,
    ) -> Result<()> {
        window.validate().map_err(|e| bad(e.to_string()))?;
        if units == 0 {
            return Err(bad("Reservation units must be positive"));
        }
        if units > self.available_for(window) {
            return Err(conflict("Insufficient capacity for requested time window"));
        }
        self.allocations.push(WindowAllocation {
            id: id.into(),
            window,
            units,
            state: AllocationState::Tentative,
        });
        Ok(())
    }

    pub fn transition(&mut self, id: &str, target: AllocationState) -> Result<()> {
        let alloc = self
            .allocations
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| bad("Unknown allocation"))?;
        let ok = matches!(
            (alloc.state, target),
            (AllocationState::Tentative, AllocationState::Committed | AllocationState::Released)
                | (AllocationState::Committed, AllocationState::Consumed | AllocationState::Released)
        );
        if !ok {
            return Err(conflict("Invalid allocation state transition"));
        }
        alloc.state = target;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_windows_prevent_double_booking_while_adjacent_slots_and_releases_succeed() {
        let mut pool = CapacityPool::new(2);
        let slot1 = TermWindow {
            start_epoch_secs: 1000,
            end_epoch_secs: 2000,
        };
        let overlap = TermWindow {
            start_epoch_secs: 1500,
            end_epoch_secs: 2500,
        };
        let adjacent = TermWindow {
            start_epoch_secs: 2000,
            end_epoch_secs: 3000,
        };
        pool.reserve("r1", slot1, 2).unwrap();
        assert_eq!(pool.available_for(overlap), 0);
        assert!(pool.reserve("r2", overlap, 1).is_err());
        // Adjacent slot [2000, 3000) does not overlap [1000, 2000).
        pool.reserve("r3", adjacent, 2).unwrap();
        // Releasing r1 frees [1000, 2000), while [1500, 2500) still overlaps r3 at [2000, 2500).
        pool.transition("r1", AllocationState::Committed).unwrap();
        pool.transition("r1", AllocationState::Released).unwrap();
        assert!(pool.reserve("r2", overlap, 1).is_err());
        pool.reserve("r2", slot1, 2).unwrap();
        pool.transition("r3", AllocationState::Released).unwrap();
        pool.transition("r2", AllocationState::Released).unwrap();
        pool.reserve("r4", overlap, 1).unwrap();
    }
}
