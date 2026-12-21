//! The behaviour consent filter rewritten for per-channel retention policies, so reports join a `policies` relation instead of one channel's parameters.
use super::behavior::ELIGIBLE;

/// `ELIGIBLE` with the channel and retention days from `policies` and pre-filtered consented cart IDs from `consented_carts`.
pub fn eligible_per_channel() -> String {
    ELIGIBLE
        .replace(
            "FROM session_signal_events e",
            "FROM session_signal_events e JOIN policies p ON p.channel=e.channel_id JOIN consented_carts c ON c.channel=e.channel_id AND c.cart_id=e.cart_id",
        )
        .replace("AND e.channel_id=$2", "")
        .replace("days=>$3", "days=>p.days")
        .replace("AND e.cart_id=ANY($4)", "")
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_of_the_filter_is_rewritten() {
        let sql = super::eligible_per_channel();
        assert!(sql.contains("JOIN policies p ON p.channel=e.channel_id"));
        assert!(
            sql.contains(
                "JOIN consented_carts c ON c.channel=e.channel_id AND c.cart_id=e.cart_id"
            )
        );
        for gone in ["e.channel_id=$2", "days=>$3", "e.cart_id=ANY($4)"] {
            assert!(!sql.contains(gone), "{gone}");
        }
    }
}
