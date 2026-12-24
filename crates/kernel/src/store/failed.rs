//! What a statement of the kernel that failed means for the caller: one that only waited too long can be sent again, and one
//! that held a zero character has to be written differently.
use crate::traits::KernelError;

/// A change that somebody else holds too long, in the words of the server's other answers of this kind.
const HELD: &str = "Another change of this shop is still being written; retry in a moment";
/// No connection to the database became free in time.
const FULL: &str = "Database capacity busy; retry later";
/// PostgreSQL stores no zero character, neither as text nor inside a document.
const ZERO: &str = "The request holds a zero character, which cannot be stored";

/// `what` is what the statement did, for the log of the server. Nothing was changed when the answer is `busy`.
pub fn failed(what: &str, error: sqlx::Error) -> KernelError {
    match &error {
        sqlx::Error::PoolTimedOut => KernelError::busy(FULL),
        // The statement waited for a lock longer than its connection allows.
        sqlx::Error::Database(cause) if cause.code().as_deref() == Some("55P03") => {
            KernelError::busy(HELD)
        }
        sqlx::Error::Database(cause)
            if matches!(cause.code().as_deref(), Some("22021" | "22P05")) =>
        {
            KernelError::validation(ZERO)
        }
        _ => KernelError::internal(format!("{what} failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::failed;

    #[test]
    fn only_a_wait_can_be_sent_again() {
        let full = failed("read offer", sqlx::Error::PoolTimedOut);
        assert_eq!((full.code.as_str(), full.retryable), ("busy", true));
        let broken = failed("read offer", sqlx::Error::RowNotFound);
        assert_eq!(
            (broken.code.as_str(), broken.retryable),
            ("internal_error", false)
        );
        assert!(broken.message.starts_with("read offer failed: "));
    }
}
