//! Days a list names in words: `today` is resolved at every read in the time zone of the person who reads.
use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use veyndo_core::{Result, bad};

/// A span of agreed ends, relative to the moment of the read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DueDay {
    /// Already past.
    Overdue,
    Today,
    Tomorrow,
    /// Today and the six days after it.
    Week,
}

impl DueDay {
    pub(super) const ALL: [Self; 4] = [Self::Overdue, Self::Today, Self::Tomorrow, Self::Week];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Overdue => "overdue",
            Self::Today => "today",
            Self::Tomorrow => "tomorrow",
            Self::Week => "week",
        }
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|day| day.name() == name)
    }

    /// The span as a start that belongs to it and an end that does not, in seconds since 1970.
    pub(super) fn span(self, now: DateTime<Utc>, zone: Tz) -> (Option<i64>, i64) {
        let today = now.with_timezone(&zone).date_naive();
        let day = |ahead: u64| {
            let date = today.checked_add_days(Days::new(ahead)).unwrap_or(today);
            starts_at(date, zone)
        };
        match self {
            Self::Overdue => (None, now.timestamp()),
            Self::Today => (Some(day(0)), day(1)),
            Self::Tomorrow => (Some(day(1)), day(2)),
            Self::Week => (Some(day(0)), day(7)),
        }
    }
}

/// The first moment of a date. Where the clock is put forward at midnight the date begins an hour later.
fn starts_at(date: NaiveDate, zone: Tz) -> i64 {
    (0..=3)
        .filter_map(|hour| date.and_hms_opt(hour, 0, 0))
        .find_map(|time| zone.from_local_datetime(&time).earliest())
        .map_or_else(
            || date.and_time(chrono::NaiveTime::MIN).and_utc().timestamp(),
            |moment| moment.timestamp(),
        )
}

/// The time zone a reader names; UTC without one.
pub(super) fn zone(name: Option<&str>) -> Result<Tz> {
    name.map_or(Ok(Tz::UTC), |name| {
        name.parse().map_err(|_| bad("Unknown time zone"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn span(day: DueDay, now: &str, name: &str) -> (Option<String>, String) {
        let text = |seconds: i64| DateTime::from_timestamp(seconds, 0).unwrap().to_rfc3339();
        let (from, before) = day.span(at(now), zone(Some(name)).unwrap());
        (from.map(text), text(before))
    }

    #[test]
    fn a_day_is_the_day_of_the_reader() {
        // Half past midnight in Berlin is still the day before in UTC.
        let now = "2026-12-21T23:30:00Z";
        assert_eq!(
            span(DueDay::Today, now, "Europe/Berlin"),
            (
                Some("2026-12-21T23:00:00+00:00".into()),
                "2026-12-22T23:00:00+00:00".into()
            )
        );
        assert_eq!(
            span(DueDay::Today, now, "UTC"),
            (
                Some("2026-12-21T00:00:00+00:00".into()),
                "2026-12-22T00:00:00+00:00".into()
            )
        );
        assert_eq!(
            span(DueDay::Overdue, now, "UTC"),
            (None, "2026-12-21T23:30:00+00:00".into())
        );
    }

    #[test]
    fn a_day_with_a_clock_change_has_its_real_length() {
        // The clock goes back on 25 October 2026 in Berlin, so the day has 25 hours.
        let (from, before) =
            DueDay::Today.span(at("2026-10-25T12:00:00Z"), chrono_tz::Europe::Berlin);
        assert_eq!(before - from.unwrap(), 25 * 3600);
        // In Beirut the clock goes forward at midnight, so the day begins at one.
        let (from, before) =
            DueDay::Today.span(at("2026-03-29T12:00:00Z"), chrono_tz::Asia::Beirut);
        assert_eq!(before - from.unwrap(), 23 * 3600);
    }

    #[test]
    fn an_unknown_zone_is_refused() {
        assert!(zone(Some("Mars/Olympus")).is_err());
        assert_eq!(zone(None).unwrap(), Tz::UTC);
        assert_eq!(DueDay::named("today"), Some(DueDay::Today));
        assert_eq!(DueDay::named("someday"), None);
    }
}
