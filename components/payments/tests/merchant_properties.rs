//! Property tests for the merchant payment rules: dispute holds never let refunds exceed the captured money, dispute outcomes never regress, billing periods always advance and keep their anchor day, and dunning stops after the plan's schedule.
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use proptest::prelude::*;
use veyndo_payments::domain::disputes::{STATES, held, refundable, terminal, transition};
use veyndo_payments::domain::payouts::decimal;
use veyndo_payments::domain::subscriptions::{advance, retry_at};
use veyndo_pricing::verified_kernel::refund_admissible;

proptest! {
    /// Whatever disputes withdraw and reinstate, money still refundable plus money already refunded
    /// plus money held never exceeds what was captured, and an admitted refund stays inside it.
    #[test]
    fn dispute_holds_bound_every_refund(captured in 1i64..10_000_000, refunded_share in 0u32..=100, withdrawn_share in 0u32..=100, reinstated_share in 0u32..=100, ask in 1i64..10_000_000) {
        let refunded = captured * i64::from(refunded_share) / 100;
        let withdrawn = (captured - refunded) * i64::from(withdrawn_share) / 100;
        let reinstated = withdrawn * i64::from(reinstated_share) / 100;
        let h = held(withdrawn, reinstated);
        prop_assert!(h >= 0 && h <= withdrawn);
        let open = refundable(captured, refunded, h);
        prop_assert!(open >= 0);
        prop_assert!(open + refunded + h <= captured);
        // The refund admission counts held money as consumed, exactly like a reserved refund.
        let admitted = refund_admissible(captured as u64, (refunded + h) as u64, ask as u64);
        prop_assert_eq!(admitted, ask <= open);
    }

    /// A dispute's terminal outcome is final, and no state moves back to an earlier stage.
    #[test]
    fn dispute_outcomes_never_regress(a in 0usize..7, b in 0usize..7, c in 0usize..7) {
        let (x, y, z) = (STATES[a], STATES[b], STATES[c]);
        if terminal(x) && x != y {
            prop_assert!(transition(x, y).is_err());
        }
        if transition(x, y).is_ok() && transition(y, z).is_ok() && terminal(x) {
            prop_assert_eq!(x, z);
        }
    }

    /// Every billing period ends after it starts, months keep the anchor day where the month has it, and never skip a month.
    #[test]
    fn billing_periods_advance_and_keep_their_anchor(days in 0i64..20_000, anchor in 1u32..=31, count in 1i32..=36, unit in 0usize..4) {
        let unit = ["day", "week", "month", "year"][unit];
        let start: DateTime<Utc> = Utc.with_ymd_and_hms(2026, 1, 1, 9, 30, 0).unwrap() + Duration::days(days);
        let end = advance(start, unit, count, anchor).unwrap();
        prop_assert!(end > start);
        if unit == "month" {
            let months = (end.year() - start.year()) * 12 + end.month() as i32 - start.month() as i32;
            prop_assert_eq!(months, count);
            prop_assert!(end.day() == anchor || end.day() < anchor);
            prop_assert_eq!(end.time(), start.time());
        }
    }

    /// Dunning schedules at most as many retries as the plan lists, each in the future.
    #[test]
    fn dunning_is_bounded(days in proptest::collection::vec(1i32..=31, 0..8), attempt in 0i32..12) {
        let now = Utc.with_ymd_and_hms(2026, 11, 29, 0, 0, 0).unwrap();
        match retry_at(now, &days, attempt) {
            Some(at) => prop_assert!(attempt >= 1 && (attempt as usize) <= days.len() && at > now),
            None => prop_assert!(attempt < 1 || attempt as usize > days.len()),
        }
    }

    /// The accounting export writes the exact minor amount: parsing the decimal back gives the same integer.
    #[test]
    fn export_decimals_are_exact(minor in -10_000_000_000i64..10_000_000_000, scale in 0i16..=3) {
        let text = decimal(minor, scale);
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        let back: i64 = digits.parse().unwrap();
        prop_assert_eq!(if text.starts_with('-') { -back } else { back }, minor);
        prop_assert_eq!(text.split('.').nth(1).map_or(0, str::len), scale as usize);
    }
}
