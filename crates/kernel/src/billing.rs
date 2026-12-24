//! How often an agreement is billed: calendar periods (UTC) with their keys and bounds, and how long after its end a period stays open for late readings.
use crate::obligation_dag::ObligationNode;
use crate::terms::{days_from_epoch, period_begin};
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const DAY: i64 = 86_400;
/// A period stays open this long for readings that arrive late, unless the agreement states another span.
pub const CLOSE_AFTER_SECS: i64 = DAY;
/// The longest an agreement can keep a period open after its end.
const MAX_CLOSE_AFTER_SECS: i64 = 92 * DAY;

/// The length of a billing period. Periods follow the calendar, so two agreements billed by month have the same ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BillingInterval {
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

/// When metered usage is billed. The shop closes each period by itself once it is over and `close_after_secs` have passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingTerms {
    pub interval: BillingInterval,
    #[serde(default = "close_after")]
    pub close_after_secs: i64,
}

fn close_after() -> i64 {
    CLOSE_AFTER_SECS
}

/// One calendar period; it ends where the next one begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    pub key: String,
    pub begin: i64,
    pub end: i64,
}

impl BillingInterval {
    pub const ALL: [Self; 5] = [
        Self::Day,
        Self::Week,
        Self::Month,
        Self::Quarter,
        Self::Year,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Quarter => "quarter",
            Self::Year => "year",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|interval| interval.as_str() == name)
    }

    /// The period a moment lies in.
    pub fn period_at(self, moment: i64) -> BillingPeriod {
        let days = moment.div_euclid(DAY);
        let (year, month, day) = date(days);
        let (key, end) = match self {
            Self::Day => (format!("{year:04}-{month:02}-{day:02}"), days + 1),
            Self::Week => {
                // The ISO week belongs to the year of its Thursday; 1970-01-01 was one.
                let monday = days - (days + 3).rem_euclid(7);
                let (week_year, ..) = date(monday + 3);
                let fourth = days_from_epoch(week_year, 1, 4);
                let first = fourth - (fourth + 3).rem_euclid(7);
                let week = (monday - first) / 7 + 1;
                (format!("{week_year:04}-W{week:02}"), monday + 7)
            }
            Self::Month => (
                format!("{year:04}-{month:02}"),
                month_begin(year, month + 1),
            ),
            Self::Quarter => {
                let quarter = (month - 1) / 3 + 1;
                (
                    format!("{year:04}-Q{quarter}"),
                    month_begin(year, quarter * 3 + 1),
                )
            }
            Self::Year => (format!("{year:04}"), days_from_epoch(year + 1, 1, 1)),
        };
        let begin = period_begin(&key).unwrap_or(moment);
        BillingPeriod {
            key,
            begin,
            end: end * DAY,
        }
    }

    /// Whether a key names a period of this length, also behind a `prefix:`.
    pub fn names(self, period_key: &str) -> bool {
        let own = period_key.rsplit(':').next().unwrap_or_default();
        period_begin(own).is_some_and(|begin| self.period_at(begin).key == own)
    }

    /// The first period that begins at a moment or after it.
    pub fn first_from(self, moment: i64) -> BillingPeriod {
        let running = self.period_at(moment);
        if running.begin >= moment {
            running
        } else {
            self.period_at(running.end)
        }
    }
}

impl BillingTerms {
    pub fn every(interval: BillingInterval) -> Self {
        Self {
            interval,
            close_after_secs: CLOSE_AFTER_SECS,
        }
    }

    /// The moment from which the shop closes a period.
    pub fn close_at(&self, period: &BillingPeriod) -> i64 {
        period.end.saturating_add(self.close_after_secs)
    }

    pub(crate) fn validate(&self) -> Result<(), KernelError> {
        if (0..=MAX_CLOSE_AFTER_SECS).contains(&self.close_after_secs) {
            Ok(())
        } else {
            Err(KernelError::validation(format!(
                "a billing period closes 0 to {MAX_CLOSE_AFTER_SECS} seconds after its end"
            )))
        }
    }
}

/// The billing interval an obligation of a model publishes next to its tariff, as `period`.
///
/// `strict` refuses a name that is no interval, for a model that is being published. An agreement on an older model with
/// such a name has no interval, and the merchant closes its periods.
pub(crate) fn published_interval(
    node: &ObligationNode,
    strict: bool,
) -> Result<Option<BillingInterval>, KernelError> {
    let metered = (node.payload.get("tariff")).is_some_and(|tariff| !tariff.is_null());
    let Some(name) = node.payload.get("period").filter(|raw| !raw.is_null()) else {
        return Ok(None);
    };
    if !metered {
        return Ok(None);
    }
    let interval = name.as_str().and_then(BillingInterval::named);
    if interval.is_none() && strict {
        let known = BillingInterval::ALL.map(BillingInterval::as_str).join(", ");
        return Err(KernelError::validation(format!(
            "obligation '{}' is billed by an unknown period {}; known are {known}",
            node.node_key,
            Value::to_string(name)
        )));
    }
    Ok(interval)
}

/// The first day of a month in days since 1970; month 13 is January of the next year.
fn month_begin(year: i64, month: i64) -> i64 {
    if month > 12 {
        days_from_epoch(year + 1, month - 12, 1)
    } else {
        days_from_epoch(year, month, 1)
    }
}

/// Year, month and day of a date of the proleptic Gregorian calendar, from its days since 1970.
fn date(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(key: &str) -> i64 {
        period_begin(key).unwrap()
    }

    #[test]
    fn every_moment_lies_in_exactly_one_period_and_the_next_begins_where_it_ends() {
        // 1996 to 2036 in steps of 11 hours: leap years, long ISO years and every turn of the year.
        let mut moment = at("1996-01-01") + 1;
        while moment < at("2036") {
            for interval in BillingInterval::ALL {
                let period = interval.period_at(moment);
                assert!(
                    period.begin <= moment && moment < period.end,
                    "{interval:?} {period:?} {moment}"
                );
                assert_eq!(period_begin(&period.key), Some(period.begin));
                assert_eq!(interval.period_at(period.begin), period);
                assert_eq!(interval.period_at(period.end - 1), period);
                assert_eq!(interval.period_at(period.end).begin, period.end);
            }
            moment += 11 * 3_600;
        }
    }

    #[test]
    fn periods_are_named_like_the_keys_of_the_readings() {
        let named = |interval: BillingInterval, day: &str| interval.period_at(at(day)).key;
        assert_eq!(named(BillingInterval::Day, "2028-02-29"), "2028-02-29");
        assert_eq!(named(BillingInterval::Month, "2028-02-29"), "2028-02");
        assert_eq!(named(BillingInterval::Quarter, "2027-12-31"), "2027-Q4");
        assert_eq!(named(BillingInterval::Year, "2027-12-31"), "2027");
        // The ISO week of 1 January 2027 still belongs to 2026.
        assert_eq!(named(BillingInterval::Week, "2027-01-01"), "2026-W53");
        assert_eq!(named(BillingInterval::Week, "2027-01-04"), "2027-W01");
        assert_eq!(BillingInterval::Month.period_at(-1).key, "1969-12");
    }

    #[test]
    fn a_key_names_a_period_of_one_length_only() {
        for (interval, own) in BillingInterval::ALL.into_iter().zip([
            "2026-11-15",
            "2026-W47",
            "2026-11",
            "2026-Q4",
            "2026",
        ]) {
            for other in BillingInterval::ALL {
                assert_eq!(other.names(own), other == interval, "{other:?} {own}");
            }
            assert!(interval.names(&format!("sub-1:{own}")));
        }
        for odd in ["", "November", "2026-13", "2026-11 ", "2026-11:usage"] {
            assert!(!BillingInterval::Month.names(odd), "{odd}");
        }
        // No day of that date and no such ISO week: each would begin inside the next period.
        assert!(!BillingInterval::Day.names("2026-11-31"));
        assert!(!BillingInterval::Week.names("2025-W53"));
    }

    #[test]
    fn a_later_interval_starts_with_its_first_whole_period() {
        let month = BillingInterval::Month;
        assert_eq!(month.first_from(at("2027-03")).key, "2027-03");
        assert_eq!(month.first_from(at("2027-03") + 1).key, "2027-04");
        assert_eq!(month.first_from(at("2027-12-31")).key, "2028-01");
        let terms = BillingTerms::every(month);
        assert_eq!(
            terms.close_at(&month.period_at(at("2027-01-15"))),
            at("2027-02-02")
        );
        for (secs, admitted) in [(0, true), (-1, false), (MAX_CLOSE_AFTER_SECS + 1, false)] {
            let terms = BillingTerms {
                interval: month,
                close_after_secs: secs,
            };
            assert_eq!(terms.validate().is_ok(), admitted, "{secs}");
        }
    }

    #[test]
    fn only_a_metered_obligation_publishes_an_interval() {
        let node = |payload: Value| ObligationNode {
            node_key: "usage".into(),
            debtor_party: "merchant".into(),
            creditor_party: "buyer".into(),
            type_uri: "veyndo:commitment:meter_usage".into(),
            payload,
            state: crate::obligation_dag::ObligationState::Ready,
            trigger_kind: "manual".into(),
        };
        let tariff = json!({"unit": "kWh", "minorPerUnit": 30});
        let monthly = node(json!({"tariff": tariff, "period": "month"}));
        assert_eq!(
            published_interval(&monthly, true).unwrap(),
            Some(BillingInterval::Month)
        );
        // A subscription renews by month too, but nothing is metered.
        let renewed = node(json!({"charge": "recurring", "period": "month"}));
        assert_eq!(published_interval(&renewed, true).unwrap(), None);
        let unknown = node(json!({"tariff": tariff, "period": "fortnight"}));
        assert!(published_interval(&unknown, true).is_err());
        assert_eq!(published_interval(&unknown, false).unwrap(), None);
    }
}
