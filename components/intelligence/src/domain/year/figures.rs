//! The calculated figures of a simulated year. Each is counted from recorded bookings and names the ones it was counted from.
use super::evidence::{Booking, Outcome};
use super::plan::{Calendar, DAY};
use serde::{Deserialize, Serialize};

/// What a figure states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Name {
    /// Customers who wanted to book.
    Arrivals,
    /// Orders.
    Ordered,
    /// Wishes the shop refused because nothing was free.
    Refused,
    /// Customers who left after reserving.
    Left,
    /// The total of all orders.
    OrderedMinor,
    /// Months of use the shop billed.
    Bills,
    /// The total of these bills.
    BilledMinor,
    /// The most things that were out at one moment.
    MostOut,
    /// How many of a thousand possible days things were out.
    UsedPermille,
    /// Returns the shop marked as late.
    LateReturns,
    /// Hand-overs at which a late thing was missing.
    Missing,
    /// Orders that were paid later than they were placed.
    LatePayments,
    /// The largest amount of placed and unpaid orders at one moment.
    MostUnpaidMinor,
}

/// What the value of a figure counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Counted {
    /// Records.
    Records,
    /// The minor unit of the run's currency.
    Minor,
    /// Parts of a thousand.
    Permille,
}

/// One figure with the bookings behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figure {
    /// What it states.
    pub name: Name,
    /// The value.
    pub value: i64,
    /// What the value counts.
    pub unit: Counted,
    /// The moment it was reached, for a figure that is a peak.
    pub at: Option<i64>,
    /// The numbers of the bookings it was counted from.
    pub bookings: Vec<i32>,
}

/// Counts every figure from the bookings of a run in the order of their numbers. `capacity` is the number of things the
/// variant has.
pub fn figures(calendar: Calendar, capacity: i64, bookings: &[Booking]) -> Vec<Figure> {
    let count = |name, holds: &dyn Fn(&Booking) -> bool| {
        let behind = chosen(bookings, holds);
        Figure {
            name,
            value: length(&behind),
            unit: Counted::Records,
            at: None,
            bookings: behind,
        }
    };
    let sum = |name, amount: &dyn Fn(&Booking) -> i64| Figure {
        name,
        value: bookings.iter().map(amount).sum(),
        unit: Counted::Minor,
        at: None,
        bookings: chosen(bookings, &|booking| amount(booking) != 0),
    };
    let became = |outcome| move |booking: &Booking| booking.outcome == Some(outcome);
    let handed_over: Vec<&Booking> = bookings
        .iter()
        .filter(|booking| booking.handed_over_at.is_some())
        .collect();
    let used = handed_over
        .iter()
        .map(|one| out_within(one, calendar))
        .sum();
    let bills = |booking: &Booking| booking.bills.len();
    vec![
        count(Name::Arrivals, &|booking| booking.outcome.is_some()),
        count(Name::Ordered, &became(Outcome::Ordered)),
        count(Name::Refused, &became(Outcome::Refused)),
        count(Name::Left, &became(Outcome::Left)),
        sum(Name::OrderedMinor, &ordered_minor),
        Figure {
            value: bookings
                .iter()
                .map(|one| i64::try_from(bills(one)).unwrap_or(0))
                .sum(),
            ..count(Name::Bills, &|booking| bills(booking) > 0)
        },
        sum(Name::BilledMinor, &|booking| {
            booking.bills.iter().map(|bill| bill.total_minor).sum()
        }),
        peak(Name::MostOut, Counted::Records, bookings, &|booking| {
            Some(Span {
                from: booking.handed_over_at?,
                until: booking.returned_at,
                amount: 1,
            })
        }),
        Figure {
            name: Name::UsedPermille,
            value: permille(used, capacity.saturating_mul(calendar.days) * DAY),
            unit: Counted::Permille,
            at: None,
            bookings: handed_over.iter().map(|one| one.arrival.number).collect(),
        },
        count(Name::LateReturns, &Booking::was_late),
        count(Name::Missing, &|booking| booking.missing),
        count(Name::LatePayments, &Booking::paid_late),
        peak(
            Name::MostUnpaidMinor,
            Counted::Minor,
            bookings,
            &|booking| {
                booking.order.as_ref()?;
                Some(Span {
                    from: booking.arrival.at,
                    until: booking.paid_at,
                    amount: ordered_minor(booking),
                })
            },
        ),
    ]
}

fn ordered_minor(booking: &Booking) -> i64 {
    booking.order.as_ref().map_or(0, |order| order.total_minor)
}

fn chosen(bookings: &[Booking], holds: &dyn Fn(&Booking) -> bool) -> Vec<i32> {
    bookings
        .iter()
        .filter(|booking| holds(booking))
        .map(|booking| booking.arrival.number)
        .collect()
}

fn length(numbers: &[i32]) -> i64 {
    i64::try_from(numbers.len()).unwrap_or(i64::MAX)
}

fn permille(part: i64, whole: i64) -> i64 {
    if whole <= 0 {
        0
    } else {
        i64::try_from(i128::from(part) * 1_000 / i128::from(whole)).unwrap_or(i64::MAX)
    }
}

/// How many seconds a thing was out within the days of the calendar.
fn out_within(booking: &Booking, calendar: Calendar) -> i64 {
    let from = booking.handed_over_at.unwrap_or(calendar.end());
    let until = booking.returned_at.unwrap_or(calendar.end());
    (until.min(calendar.end()) - from.max(calendar.start)).max(0)
}

/// The time something lasts, with what it counts for. It contains its beginning and not its end; without an end it goes on.
struct Span {
    from: i64,
    until: Option<i64>,
    amount: i64,
}

impl Span {
    fn end(&self) -> i64 {
        self.until.unwrap_or(i64::MAX)
    }
}

/// The largest sum of amounts at one moment, the first moment it was reached, and the bookings that made it up then.
fn peak(
    name: Name,
    unit: Counted,
    bookings: &[Booking],
    span: &dyn Fn(&Booking) -> Option<Span>,
) -> Figure {
    let spans: Vec<(i32, Span)> = bookings
        .iter()
        .filter_map(|booking| Some((booking.arrival.number, span(booking)?)))
        .collect();
    let mut changes: Vec<(i64, i64)> = spans
        .iter()
        .flat_map(|(_, span)| [(span.from, span.amount), (span.end(), -span.amount)])
        .collect();
    // What ends at a moment ends before anything begins at it.
    changes.sort_unstable();
    let (mut sum, mut most, mut at) = (0, 0, None);
    for (moment, change) in changes {
        sum += change;
        if sum > most {
            (most, at) = (sum, Some(moment));
        }
    }
    let there = |moment: i64| {
        spans
            .iter()
            .filter(move |(_, span)| (span.from..span.end()).contains(&moment))
    };
    Figure {
        name,
        value: most,
        unit,
        at,
        bookings: at
            .map(|at| there(at).map(|(number, _)| *number).collect())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::evidence::tests::{at, ordered, wish};
    use super::super::evidence::{Bill, Obligation};
    use super::*;

    fn value(figures: &[Figure], name: Name) -> (i64, Vec<i32>) {
        let one = figures.iter().find(|one| one.name == name).unwrap();
        (one.value, one.bookings.clone())
    }

    #[test]
    fn every_figure_names_the_bookings_it_was_counted_from() {
        let year = Calendar::from_date("2031-01-01", 365).unwrap();
        let mut one = ordered(1, 90_000);
        one.paid_at = Some(at("2031-03-03", 9));
        one.handed_over_at = Some(at("2031-03-10", 8));
        one.returned_at = Some(at("2031-04-21", 8));
        one.obligations = vec![Obligation {
            node: "loan".into(),
            state: "satisfied".into(),
            overdue_at: Some(at("2031-04-21", 0)),
        }];
        one.bills = [("2031-03", 66, 0), ("2031-04", 60, 750)]
            .map(|(period, units, total_minor)| Bill {
                period: period.into(),
                units,
                total_minor,
            })
            .to_vec();
        let mut two = ordered(2, 50_000);
        two.paid_at = Some(two.arrival.at);
        two.handed_over_at = Some(at("2031-04-21", 8));
        two.missing = true;
        let refused = Booking {
            outcome: Some(Outcome::Refused),
            ..Booking::of(wish(3))
        };
        let figures = figures(year, 2, &[one, two, refused, Booking::of(wish(4))]);
        assert_eq!(value(&figures, Name::Arrivals), (3, vec![1, 2, 3]));
        assert_eq!(value(&figures, Name::Ordered), (2, vec![1, 2]));
        assert_eq!(value(&figures, Name::Refused), (1, vec![3]));
        assert_eq!(value(&figures, Name::Left), (0, vec![]));
        assert_eq!(value(&figures, Name::OrderedMinor), (140_000, vec![1, 2]));
        assert_eq!(value(&figures, Name::Bills), (2, vec![1]));
        assert_eq!(value(&figures, Name::BilledMinor), (750, vec![1]));
        // The one came back in the moment the other one went out.
        assert_eq!(value(&figures, Name::MostOut), (1, vec![1]));
        assert_eq!(value(&figures, Name::LateReturns), (1, vec![1]));
        assert_eq!(value(&figures, Name::Missing), (1, vec![2]));
        assert_eq!(value(&figures, Name::LatePayments), (1, vec![1]));
        // The second order was paid at once and never stood open.
        assert_eq!(value(&figures, Name::MostUnpaidMinor), (90_000, vec![1]));
        // 42 days and the 254 days and 16 hours until the year ended, of 730 days for two things.
        assert_eq!(value(&figures, Name::UsedPermille), (406, vec![1, 2]));
    }

    #[test]
    fn a_year_without_customers_has_figures_and_no_evidence() {
        let year = Calendar::from_date("2031-01-01", 365).unwrap();
        for figure in figures(year, 0, &[]) {
            assert_eq!((figure.value, figure.at), (0, None), "{:?}", figure.name);
            assert!(figure.bookings.is_empty());
        }
    }
}
