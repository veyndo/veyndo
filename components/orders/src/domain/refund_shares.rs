//! Which withdrawals the money that went back has paid: the oldest first, each up to what it owes.

/// The money one return of an agreement owes the buyer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owed {
    /// `None` for a return from before its amount was recorded: it is paid once the shop keeps nothing of the order.
    pub owed_minor: Option<i64>,
    /// What earlier refunds paid of it.
    pub paid_minor: i64,
    /// Whether its refund is complete already.
    pub settled: bool,
}

/// What a return has been paid by now, and whether that completes its refund.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paid {
    pub paid_minor: i64,
    pub settles: bool,
}

/// The returns whose refund moves on, by their position in `returns`. `back_minor` is everything the buyer got back of
/// the order, `kept_minor` what the shop still has of it. Money that was paid back before a withdrawal counts for it.
pub fn shares(returns: &[Owed], back_minor: i64, kept_minor: i64) -> Vec<(usize, Paid)> {
    let mut left = back_minor.max(0);
    let mut moved = Vec::new();
    for (index, entry) in returns.iter().enumerate() {
        if entry.settled {
            left -= entry.owed_minor.unwrap_or(entry.paid_minor).min(left);
            continue;
        }
        let (paid_minor, settles) = match entry.owed_minor {
            Some(owed) => {
                let paid = owed.min(left).max(entry.paid_minor);
                (paid, paid >= owed)
            }
            None => (left, kept_minor <= 0),
        };
        left = (left - paid_minor).max(0);
        if settles || paid_minor > entry.paid_minor {
            moved.push((
                index,
                Paid {
                    paid_minor,
                    settles,
                },
            ));
        }
    }
    moved
}

/// How much of the lost disputes only paid what withdrawals owed and no refund covers.
pub fn refunded_by_loss(returns: &[Owed], refunded_minor: i64, lost_minor: i64) -> i64 {
    let owed: i64 = returns.iter().filter_map(|entry| entry.owed_minor).sum();
    (owed - refunded_minor).clamp(0, lost_minor.max(0))
}

#[cfg(test)]
mod tests {
    use super::{Owed, Paid, refunded_by_loss, shares};

    fn owed(owed_minor: i64, paid_minor: i64) -> Owed {
        Owed {
            owed_minor: Some(owed_minor),
            paid_minor,
            settled: paid_minor >= owed_minor && owed_minor > 0,
        }
    }
    fn paid(paid_minor: i64, settles: bool) -> Paid {
        Paid {
            paid_minor,
            settles,
        }
    }

    #[test]
    fn a_partial_refund_pays_its_part_and_leaves_the_rest_open() {
        assert_eq!(shares(&[owed(1000, 0)], 400, 600), [(0, paid(400, false))]);
        assert_eq!(shares(&[owed(1000, 400)], 400, 600), []);
        assert_eq!(shares(&[owed(1000, 400)], 1000, 0), [(0, paid(1000, true))]);
        // Nothing was paid for the goods, so nothing goes back.
        assert_eq!(shares(&[owed(0, 0)], 0, 0), [(0, paid(0, true))]);
    }

    #[test]
    fn the_oldest_withdrawal_is_paid_first() {
        let two = [owed(300, 0), owed(500, 0)];
        assert_eq!(
            shares(&two, 450, 550),
            [(0, paid(300, true)), (1, paid(150, false))]
        );
        let later = [owed(300, 300), owed(500, 150)];
        assert_eq!(shares(&later, 800, 200), [(1, paid(500, true))]);
    }

    #[test]
    fn a_return_without_an_amount_waits_until_nothing_is_kept() {
        let old = [Owed::default()];
        assert_eq!(shares(&old, 400, 600), [(0, paid(400, false))]);
        assert_eq!(shares(&old, 1000, 0), [(0, paid(1000, true))]);
    }

    #[test]
    fn a_lost_dispute_counts_as_refund_up_to_what_is_owed() {
        assert_eq!(refunded_by_loss(&[owed(1000, 0)], 0, 1000), 1000);
        assert_eq!(refunded_by_loss(&[owed(300, 0)], 100, 1000), 200);
        assert_eq!(refunded_by_loss(&[], 0, 1000), 0);
        assert_eq!(refunded_by_loss(&[owed(300, 300)], 500, 400), 0);
    }
}
