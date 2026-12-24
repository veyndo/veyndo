//! Which step a rental or an access right can take from where it is; the store and the offered actions follow the same table.

/// Every step of a rental in the order it happens.
pub const RENTAL_STEPS: [&str; 4] = ["handover", "return_clean", "claim_damage", "close"];
/// Every step of an access right.
pub const ACCESS_STEPS: [&str; 5] = ["activate", "redeem", "renew", "suspend", "revoke"];

/// The state a rental reaches with `step`; none when it cannot take the step now.
pub fn rental_after(state: &str, step: &str) -> Option<&'static str> {
    match (step, state) {
        ("handover", "reserved") => Some("handed_over"),
        ("return_clean", "handed_over") => Some("returned"),
        ("claim_damage", "handed_over" | "returned") => Some("damaged"),
        ("close", "returned" | "damaged") => Some("closed"),
        _ => None,
    }
}

/// The state an access right reaches with `step`; none when it cannot take the step now. A list shows an active right
/// whose time is over as `expired`: it can be renewed or withdrawn, not used.
pub fn access_after(state: &str, step: &str) -> Option<&'static str> {
    match (step, state) {
        ("activate", "pending" | "suspended")
        | ("redeem", "active")
        | ("renew", "active" | "suspended" | "pending" | "expired") => Some("active"),
        ("suspend", "active") => Some("suspended"),
        ("revoke", state) if state != "revoked" => Some("revoked"),
        _ => None,
    }
}

/// The time of an access right whose agreed days count from its start: as long as agreed, from `now` on if it waited.
pub fn time_from_start(
    from: Option<i64>,
    until: Option<i64>,
    now: i64,
) -> (Option<i64>, Option<i64>) {
    let from = from.unwrap_or(now);
    let waited = now.saturating_sub(from).max(0);
    (
        Some(from.saturating_add(waited)),
        until.map(|until| until.saturating_add(waited)),
    )
}

/// Whether an access right with a number of uses has one left.
pub fn has_use_left(used: i64, max: Option<i64>) -> bool {
    max.is_none_or(|max| used < max)
}

/// Whether an access right is in the time it was agreed for.
pub fn is_valid_at(from: Option<i64>, until: Option<i64>, now: i64) -> bool {
    from.is_none_or(|from| from <= now) && until.is_none_or(|until| now < until)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(steps: &[&'static str], after: fn(&str, &str) -> Option<&'static str>) -> String {
        let named = |state: &str| -> Vec<&str> {
            steps
                .iter()
                .copied()
                .filter(|step| after(state, step).is_some())
                .collect()
        };
        let states: &[&str] = if steps == RENTAL_STEPS {
            &["reserved", "handed_over", "returned", "damaged", "closed"]
        } else {
            &["pending", "active", "suspended", "revoked", "expired"]
        };
        states
            .iter()
            .map(|state| format!("{state}: {}", named(state).join(" ")))
            .collect::<Vec<_>>()
            .join("; ")
    }

    #[test]
    fn every_state_has_exactly_its_steps() {
        assert_eq!(
            open(&RENTAL_STEPS, rental_after),
            "reserved: handover; handed_over: return_clean claim_damage; returned: claim_damage close; damaged: close; closed: "
        );
        assert_eq!(
            open(&ACCESS_STEPS, access_after),
            "pending: activate renew revoke; active: redeem renew suspend revoke; suspended: activate renew revoke; revoked: ; expired: renew revoke"
        );
        assert!(has_use_left(2, Some(3)) && !has_use_left(3, Some(3)) && has_use_left(9, None));
        assert_eq!(
            time_from_start(Some(10), Some(40), 25),
            (Some(25), Some(55))
        );
        assert_eq!(
            time_from_start(Some(10), Some(40), 10),
            (Some(10), Some(40))
        );
        assert_eq!(time_from_start(Some(30), None, 25), (Some(30), None));
        assert_eq!(time_from_start(None, None, 25), (Some(25), None));
        assert!(is_valid_at(None, None, 5) && is_valid_at(Some(5), Some(6), 5));
        assert!(!is_valid_at(Some(6), None, 5) && !is_valid_at(None, Some(5), 5));
    }
}
