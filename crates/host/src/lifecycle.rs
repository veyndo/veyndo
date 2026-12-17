//! Explicit module lifecycle transitions (Installed -> Active -> Draining -> Deactivated) protecting open obligations (A09).
use crate::Check;
use serde::{Deserialize, Serialize};

/// Lifecycle state of an installed module version inside a tenant or host process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleLifecycleState {
    Installed,
    Active,
    Draining,
    Deactivated,
}

/// Outstanding business state checked before a module may leave active service or be deactivated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeactivationGuard<'a> {
    pub open_obligations: u64,
    pub active_agreements: u64,
    pub retained_for: &'a str,
}

impl<'a> DeactivationGuard<'a> {
    pub fn unused(is_unused: bool, retained_for: &'a str) -> Self {
        Self {
            open_obligations: u64::from(!is_unused),
            active_agreements: 0,
            retained_for,
        }
    }
}

/// Validate whether a module may transition from `current` to `target` under `guard`.
pub fn transition(
    module: &str,
    current: ModuleLifecycleState,
    target: ModuleLifecycleState,
    guard: &DeactivationGuard<'_>,
) -> Check<ModuleLifecycleState> {
    use ModuleLifecycleState::*;
    match (current, target) {
        (a, b) if a == b => Ok(b),
        (Installed, Active)
        | (Active, Draining)
        | (Draining, Active)
        | (Deactivated, Installed) => Ok(target),
        (Installed | Active | Draining, Deactivated) => {
            if guard.open_obligations > 0 || guard.active_agreements > 0 {
                return Err(format!(
                    "cannot deactivate {module}: still required for {}",
                    guard.retained_for
                ));
            }
            Ok(Deactivated)
        }
        _ => Err(format!(
            "invalid lifecycle transition for {module}: {current:?} -> {target:?}"
        )),
    }
}

/// Check whether an active/draining module can be safely deactivated for a shop.
pub fn can_deactivate(module: &str, is_unused: bool, retained_for: &str) -> Check<()> {
    transition(
        module,
        ModuleLifecycleState::Draining,
        ModuleLifecycleState::Deactivated,
        &DeactivationGuard::unused(is_unused, retained_for),
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deactivation_requires_zero_open_obligations_and_agreements() {
        let busy = DeactivationGuard {
            open_obligations: 2,
            active_agreements: 0,
            retained_for: "open orders",
        };
        assert!(
            transition(
                "b2b",
                ModuleLifecycleState::Active,
                ModuleLifecycleState::Draining,
                &busy
            )
            .is_ok()
        );
        let err = transition(
            "b2b",
            ModuleLifecycleState::Draining,
            ModuleLifecycleState::Deactivated,
            &busy,
        )
        .unwrap_err();
        assert!(err.contains("open orders"));

        let idle = DeactivationGuard {
            open_obligations: 0,
            active_agreements: 0,
            retained_for: "open orders",
        };
        assert_eq!(
            transition(
                "b2b",
                ModuleLifecycleState::Draining,
                ModuleLifecycleState::Deactivated,
                &idle
            )
            .unwrap(),
            ModuleLifecycleState::Deactivated
        );
    }
}
