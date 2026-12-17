//! Planning-only ingress and private continuation admission; identity and time are verified by native adapters.
pub fn planning_request_admissible(read_only: bool, planning_post: bool) -> bool {
    read_only || planning_post
}

pub fn agent_preview_admissible(
    active: bool,
    private_preview: bool,
    personal: bool,
    same_owner: bool,
    current: bool,
) -> bool {
    active && (!private_preview || personal && same_owner && current)
}

/// A frozen alternative can proceed only on a current, fully evaluated matching state.
pub fn decision_admissible(
    context: bool,
    versions: bool,
    identical: bool,
    complete: bool,
    satisfied: bool,
) -> bool {
    context && versions && identical && complete && satisfied
}

/// A child may narrow authority and reserve only unallocated capacity.
pub fn delegation_admissible(contained: bool, ceiling: u64, reserved: u64, requested: u64) -> bool {
    contained && reserved <= ceiling && requested <= ceiling.saturating_sub(reserved)
}
