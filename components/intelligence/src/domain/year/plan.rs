//! Who comes when: the arrivals of a simulated year. They follow from the sheet, the start value and the first day alone, so two variants meet the same customers and a run that continues after a break meets the same ones again.
use super::shares::Shares;
use super::sheet::{Sheet, Topic};
use crate::domain::actors::rules::Draw;
use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// One day in seconds.
pub const DAY: i64 = 86_400;
/// The most days customers arrive on.
pub const MOST_DAYS: i64 = 366;
/// The most bookings of a run.
pub const MOST_ARRIVALS: i64 = 5_000;
/// The hour things are handed over and come back.
const HANDS_OVER: i64 = 8 * 3_600;
/// The first hour somebody books, and for how many minutes from then on.
const OPENS: i64 = 8 * 3_600;
const OPEN_MINUTES: u64 = 12 * 60;
/// The hour a meter is read on the last day of a month.
const READS: i64 = 20 * 3_600;
/// The numbers of one customer's bookings lie this far from those of the next one.
const APART: i64 = 1_000;

/// One customer who wants to book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrival {
    /// The position in the year, from one.
    pub number: i32,
    /// Which customer it is, from one.
    pub customer: i32,
    /// When the customer comes, in seconds since 1970 like every time here.
    pub at: i64,
    /// From when on the customer wants to book.
    pub starts_at: i64,
    /// Until when.
    pub ends_at: i64,
    /// Whether the customer leaves after reserving.
    pub leaves: bool,
    /// How many days after the order it is paid; zero for at once.
    pub pays_after_days: i64,
    /// How many days late the thing comes back; zero for in time.
    pub returns_after_days: i64,
    /// How many units the customer uses on each day.
    pub units_per_day: i64,
    /// Whether the thing comes back damaged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub damaged: bool,
    /// The part of every choice the customer takes, in the order of the choices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<String>,
}

/// What a year assumes about its customers beside when they can come.
#[derive(Clone, Copy, Debug)]
pub struct People<'a> {
    /// The assumption sheet.
    pub sheet: &'a Sheet,
    /// The groups of parts of which a buyer takes one each.
    pub choices: &'a [Vec<String>],
    /// How many take each of them.
    pub shares: &'a Shares,
}

/// A meter reading for one month.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    /// The month, such as `2031-04`.
    pub period: String,
    /// When the meter is read.
    pub at: i64,
    /// What it shows for the month.
    pub units: i64,
}

/// The first day of the run and how many days customers arrive on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    /// The start of the first day.
    pub start: i64,
    /// The number of days.
    pub days: i64,
}

impl Calendar {
    /// The calendar from a date such as `2031-01-01`.
    pub fn from_date(date: &str, days: i64) -> Option<Self> {
        let start = date.parse::<NaiveDate>().ok()?;
        let start = start.and_hms_opt(0, 0, 0)?.and_utc().timestamp();
        Some(Self { start, days })
    }

    /// The end of the last day.
    pub fn end(self) -> i64 {
        self.start + self.days * DAY
    }

    /// Everybody who comes, in the order they come. Every number is drawn in a fixed order, so a changed assumption
    /// changes nothing but what it names.
    pub fn arrivals(self, people: People<'_>, seed: u64) -> Vec<Arrival> {
        let of = |topic| people.sheet.value(topic);
        let bookings = of(Topic::BookingsPerCustomer);
        let mut arrivals: Vec<Arrival> = (1..=of(Topic::Customers))
            .flat_map(|customer| (0..bookings).map(move |booking| (customer, booking)))
            .map(|(customer, booking)| {
                let place = usize::try_from(customer * APART + booking).unwrap_or_default();
                let mut draw = Draw::at(seed, place);
                let day = self.start + number(draw.below(self.days.unsigned_abs())) * DAY;
                let at = day + OPENS + number(draw.below(OPEN_MINUTES)) * 60;
                let starts_at = day + around(&mut draw, of(Topic::LeadDays)) * DAY + HANDS_OVER;
                let ends_at = starts_at + around(&mut draw, of(Topic::BookedDays)) * DAY;
                let units_per_day = around(&mut draw, of(Topic::UsagePerDay));
                let leaves = number(draw.below(100)) < of(Topic::Leavers);
                let late = number(draw.below(100)) < of(Topic::LatePayers);
                let pays = around(&mut draw, of(Topic::PaymentDelay));
                let held = number(draw.below(100)) < of(Topic::LateReturns);
                let returns = around(&mut draw, of(Topic::ReturnDelay));
                let damaged = number(draw.below(100)) < of(Topic::DamagedReturns);
                let taken = people.shares.choose(people.choices, &mut draw);
                Arrival {
                    number: 0,
                    customer: i32::try_from(customer).unwrap_or(i32::MAX),
                    at,
                    starts_at,
                    ends_at,
                    leaves,
                    pays_after_days: if late { pays } else { 0 },
                    returns_after_days: if held { returns } else { 0 },
                    units_per_day,
                    damaged,
                    taken,
                }
            })
            .collect();
        arrivals.sort_by_key(|arrival| (arrival.at, arrival.customer, arrival.starts_at));
        for (number, arrival) in (1..).zip(&mut arrivals) {
            arrival.number = number;
        }
        arrivals
    }
}

impl Arrival {
    /// When the order is paid.
    pub fn pays_at(&self) -> i64 {
        self.at + self.pays_after_days * DAY
    }

    /// When the thing really comes back.
    pub fn returns_at(&self) -> i64 {
        self.ends_at + self.returns_after_days * DAY
    }

    /// The meter readings of the booking: on the last evening of every month, and when the thing comes back. A month
    /// without use has none.
    pub fn readings(&self) -> Vec<Reading> {
        let (from, until) = (day(self.starts_at), day(self.returns_at()));
        let mut readings = Vec::new();
        let mut begin = from;
        while begin < until {
            let next = month_after(begin);
            let units = (until.min(next) - begin) / DAY * self.units_per_day;
            if units > 0 {
                readings.push(Reading {
                    period: month(begin),
                    at: self.returns_at().min(next - DAY + READS),
                    units,
                });
            }
            begin = next;
        }
        readings
    }
}

/// The start of the day a moment lies in.
pub fn day(at: i64) -> i64 {
    at.div_euclid(DAY) * DAY
}

/// The month a moment lies in, such as `2031-04`.
pub fn month(at: i64) -> String {
    date(at).format("%Y-%m").to_string()
}

/// The first moment of the month after the one a moment lies in.
pub fn month_after(at: i64) -> i64 {
    let date = date(at);
    let first = date.with_day(1).unwrap_or(date) + Months::new(1);
    first.and_time(chrono::NaiveTime::MIN).and_utc().timestamp()
}

fn date(at: i64) -> NaiveDate {
    DateTime::<Utc>::from_timestamp(at, 0)
        .unwrap_or_default()
        .date_naive()
}

fn number(drawn: u64) -> i64 {
    i64::try_from(drawn).unwrap_or(i64::MAX)
}

/// A whole number from half the mean to one and a half times it, every one equally likely; its average is the mean.
fn around(draw: &mut Draw, mean: i64) -> i64 {
    let least = (mean + 1) / 2;
    let most = mean + mean / 2;
    least + number(draw.below((most - least + 1).unsigned_abs()))
}

#[cfg(test)]
mod tests {
    use super::super::sheet::Assumption;
    use super::*;

    fn year() -> Calendar {
        Calendar::from_date("2031-01-01", 365).unwrap()
    }

    fn at(date: &str, hour: i64) -> i64 {
        Calendar::from_date(date, 1).unwrap().start + hour * 3_600
    }

    fn come(sheet: &Sheet, seed: u64) -> Vec<Arrival> {
        let people = People {
            sheet,
            choices: &[],
            shares: &Shares::default(),
        };
        year().arrivals(people, seed)
    }

    #[test]
    fn the_same_start_value_brings_the_same_customers_and_another_one_does_not() {
        let sheet = Sheet::example();
        let arrivals = come(&sheet, 7);
        assert_eq!(arrivals, come(&sheet, 7));
        assert_ne!(arrivals, come(&sheet, 8));
        assert_eq!(arrivals.len(), 300);
        assert!(arrivals.is_sorted_by_key(|arrival| arrival.at));
        assert_eq!(arrivals.last().unwrap().number, 300);
        for customer in 1..=100 {
            let own = arrivals.iter().filter(|a| a.customer == customer);
            assert_eq!(own.count(), 3, "everybody books as often as the sheet says");
        }
        for one in &arrivals {
            assert!((year().start..year().end()).contains(&one.at));
            assert!(one.at < one.starts_at && one.starts_at < one.ends_at);
            assert!((14..=42).contains(&((one.ends_at - one.starts_at) / DAY)));
        }
    }

    #[test]
    fn a_changed_assumption_changes_only_what_it_names() {
        let changed = |topic: Topic, value: i64| {
            let mut lines = serde_json::to_value(Sheet::example()).unwrap();
            let line = &mut lines.as_array_mut().unwrap()[topic as usize];
            line["value"] = value.into();
            line["low"] = value.min(1).into();
            line["high"] = value.max(1).into();
            let sheet = Sheet::admitted(serde_json::from_value(lines).unwrap(), &[]).unwrap();
            come(&sheet, 7)
        };
        let before = come(&Sheet::example(), 7);
        let punctual = changed(Topic::LatePayers, 0);
        for (before, after) in before.iter().zip(&punctual) {
            assert_eq!(after.pays_after_days, 0);
            let same = Arrival {
                pays_after_days: before.pays_after_days,
                ..after.clone()
            };
            assert_eq!(*before, same);
        }
        assert!(before.iter().any(|arrival| arrival.pays_after_days > 0));
        // More customers join; nobody who came before comes at another time.
        let more = changed(Topic::Customers, 120);
        assert!(before.iter().all(|old| more.iter().any(|new| {
            let same = Arrival {
                number: old.number,
                ..new.clone()
            };
            same == *old
        })));
    }

    #[test]
    fn choices_and_damage_are_drawn_behind_everything_else() {
        let choices = [vec!["kit".to_owned(), "start".to_owned()]];
        let shares = Shares::example(&choices);
        let mut lines = serde_json::to_value(Sheet::example()).unwrap();
        let damaged = serde_json::json!(Assumption::example(Topic::DamagedReturns));
        lines.as_array_mut().unwrap().push(damaged);
        let asked = [Topic::DamagedReturns];
        let sheet = Sheet::admitted(serde_json::from_value(lines).unwrap(), &asked).unwrap();
        let people = People {
            sheet: &sheet,
            choices: &choices,
            shares: &shares,
        };
        let choosing = year().arrivals(people, 7);
        let taking = |part: &str| choosing.iter().filter(|one| one.taken == [part]).count();
        assert_eq!(taking("kit") + taking("start"), choosing.len());
        assert!(taking("kit") > 100 && taking("start") > 100);
        assert!(choosing.iter().any(|one| one.damaged));
        let plain: Vec<Arrival> = (choosing.into_iter())
            .map(|one| Arrival {
                damaged: false,
                taken: Vec::new(),
                ..one
            })
            .collect();
        assert_eq!(plain, come(&Sheet::example(), 7), "the same people come");
        let written = serde_json::to_value(&plain[0]).unwrap();
        assert!(written.get("taken").is_none() && written.get("damaged").is_none());
    }

    #[test]
    fn a_meter_is_read_at_the_end_of_every_month_and_when_the_thing_comes_back() {
        let arrival = Arrival {
            number: 1,
            customer: 1,
            at: at("2031-01-20", 9),
            starts_at: at("2031-01-30", 8),
            ends_at: at("2031-02-27", 8),
            leaves: false,
            pays_after_days: 0,
            returns_after_days: 3,
            units_per_day: 5,
            damaged: false,
            taken: Vec::new(),
        };
        let read = |period: &str, at: i64, units: i64| Reading {
            period: period.into(),
            at,
            units,
        };
        assert_eq!(
            arrival.readings(),
            [
                read("2031-01", at("2031-01-31", 20), 10),
                read("2031-02", at("2031-02-28", 20), 140),
                read("2031-03", at("2031-03-02", 8), 5),
            ]
        );
        // Whoever returns it on the first morning of a month used nothing in that month.
        let on_time = Arrival {
            ends_at: at("2031-02-01", 8),
            returns_after_days: 0,
            ..arrival.clone()
        };
        assert_eq!(
            on_time.readings(),
            [read("2031-01", at("2031-01-31", 20), 10)]
        );
        let idle = Arrival {
            units_per_day: 0,
            ..arrival
        };
        assert!(idle.readings().is_empty());
    }

    #[test]
    fn numbers_lie_evenly_around_their_mean() {
        let mut draw = Draw::at(1, 1);
        let drawn: Vec<i64> = (0..2_000).map(|_| around(&mut draw, 10)).collect();
        assert_eq!(drawn.iter().min(), Some(&5));
        assert_eq!(drawn.iter().max(), Some(&15));
        assert_eq!(around(&mut draw, 0), 0);
        assert_eq!(around(&mut draw, 1), 1);
        assert_eq!(month_after(at("2031-12-31", 23)), at("2032-01-01", 0));
    }
}
