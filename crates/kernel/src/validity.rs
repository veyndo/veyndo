//! How long a caller may ask the shop to keep capacity or a price: one upper limit each, whichever route, tool or client asks.
use crate::traits::KernelError;

/// The longest time one kind of promise may be requested for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Validity {
    what: &'static str,
    pub max_secs: i64,
}

/// Capacity held for someone who has not committed yet is missing for everyone else.
pub const HOLD: Validity = Validity {
    what: "a hold",
    max_secs: 24 * 60 * 60,
};

/// A quoted price binds the shop until it lapses.
pub const QUOTE: Validity = Validity {
    what: "a quote",
    max_secs: 30 * 24 * 60 * 60,
};

/// What a quote lasts when the caller names no duration.
pub const DEFAULT_QUOTE_SECS: i64 = 300;

impl Validity {
    /// The requested duration, refused outside the limit rather than shortened, so that the caller never relies on a promise the shop did not give.
    pub fn admit(self, requested_secs: i64) -> Result<i64, KernelError> {
        if (1..=self.max_secs).contains(&requested_secs) {
            return Ok(requested_secs);
        }
        Err(KernelError::validation(format!(
            "ttlSeconds must be between 1 and {}: {} lasts at most {} hours",
            self.max_secs,
            self.what,
            self.max_secs / 3600
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_outside_the_limit_is_refused_not_shortened() {
        for validity in [HOLD, QUOTE] {
            assert_eq!(validity.admit(1).unwrap(), 1);
            assert_eq!(
                validity.admit(validity.max_secs).unwrap(),
                validity.max_secs
            );
            for outside in [i64::MIN, -1, 0, validity.max_secs + 1, i64::MAX] {
                let refused = validity.admit(outside).unwrap_err();
                assert_eq!(refused.code, "validation_error", "{outside}");
            }
        }
        assert!(QUOTE.admit(DEFAULT_QUOTE_SECS).is_ok());
    }
}
