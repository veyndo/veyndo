//! The calculated figures of a simulated year. Each is counted from recorded bookings and names the ones it was counted from.
use super::evidence::{Booking, Outcome};
use super::offer::Bookable;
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
    /// Wishes the shop refused because nothing was free for the time, or the goods were gone.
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
    /// Orders a later part came to.
    Came,
    /// Orders it never came to.
    StayedAway,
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

/// How a part of an offer gets into an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// The customer takes it instead of another one.
    Chosen,
    /// A recorded fact adds it.
    Later,
}

/// What is counted for one part of an offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfPart {
    /// The part.
    pub part: String,
    /// How it gets into an order.
    pub way: Way,
    /// The figures of the customers who wanted it, or of the orders it came to.
    pub figures: Vec<Figure>,
}

/// Every part a customer chose or a fact added, counted from the bookings it belongs to. Whoever wanted a part and was
/// refused counts for it. Nobody orders a part that comes later, so nobody is refused it.
pub fn by_part(offer: &Bookable, calendar: Calendar, bookings: &[Booking]) -> Vec<OfPart> {
    let with = |part: &str| -> Vec<&Booking> {
        let belongs = |booking: &&Booking| booking.has(part);
        bookings.iter().filter(belongs).collect()
    };
    let chosen = offer.branches().map(|branch| {
        let lent = branch.lines.loan.as_ref().map(|loan| loan.capacity);
        let capacity = lent.unwrap_or_else(|| offer.capacity());
        OfPart {
            part: branch.part.clone(),
            way: Way::Chosen,
            figures: count(calendar, capacity, &with(&branch.part)),
        }
    });
    let later = offer.later.iter().map(|later| {
        let came = with(&later.part);
        let away = |booking: &Booking| {
            booking.outcome == Some(Outcome::Ordered) && !booking.has(&later.part)
        };
        let away = chosen_by(bookings.iter(), &away);
        let mut counted = count(calendar, offer.capacity(), &came);
        counted.retain(|figure| matches!(figure.name, Name::Ordered | Name::OrderedMinor));
        for figure in &mut counted {
            if figure.name == Name::Ordered {
                figure.name = Name::Came;
            }
        }
        counted.insert(1, records(Name::StayedAway, away));
        OfPart {
            part: later.part.clone(),
            way: Way::Later,
            figures: counted,
        }
    });
    chosen.chain(later).collect()
}

/// Counts every figure from the bookings of a run in the order of their numbers. `capacity` is the number of things the
/// variant has.
pub fn figures(calendar: Calendar, capacity: i64, bookings: &[Booking]) -> Vec<Figure> {
    count(calendar, capacity, &bookings.iter().collect::<Vec<_>>())
}

/// A figure that counts the bookings behind it.
fn records(name: Name, behind: Vec<i32>) -> Figure {
    Figure {
        name,
        value: length(&behind),
        unit: Counted::Records,
        at: None,
        bookings: behind,
    }
}

fn count(calendar: Calendar, capacity: i64, bookings: &[&Booking]) -> Vec<Figure> {
    let chosen = |holds: &dyn Fn(&Booking) -> bool| chosen_by(bookings.iter().copied(), holds);
    let count = |name, holds: &dyn Fn(&Booking) -> bool| records(name, chosen(holds));
    let sum = |name, amount: &dyn Fn(&Booking) -> i64| Figure {
        name,
        value: bookings.iter().map(|booking| amount(booking)).sum(),
        unit: Counted::Minor,
        at: None,
        bookings: chosen(&|booking| amount(booking) != 0),
    };
    let became = |outcome| move |booking: &Booking| booking.outcome == Some(outcome);
    let handed_over: Vec<&Booking> = bookings
        .iter()
        .copied()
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

fn chosen_by<'a>(
    bookings: impl Iterator<Item = &'a Booking>,
    holds: &dyn Fn(&Booking) -> bool,
) -> Vec<i32> {
    bookings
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
    bookings: &[&Booking],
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
    use super::super::evidence::{Bill, Came, Obligation};
    use super::super::offer::tests::{choice, taken};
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
    fn a_part_counts_the_customers_who_wanted_it_and_the_orders_it_came_to() {
        let year = Calendar::from_date("2031-01-01", 365).unwrap();
        let offer = choice();
        let with = |parts: &[&str], mut booking: Booking| {
            booking.arrival.taken = taken(parts);
            booking
        };
        let mut one = with(&["digger", "kit"], ordered(1, 10_500));
        one.came.push(Came {
            part: "check".into(),
            at: at("2031-04-21", 8),
        });
        let two = with(&["truck", "start"], ordered(2, 9_900));
        let refused = Booking {
            outcome: Some(Outcome::Refused),
            ..Booking::of(wish(3))
        };
        let refused = with(&["truck", "kit"], refused);
        let every = [one, two, refused];
        let parts = by_part(&offer, year, &every);
        let names: Vec<_> = parts
            .iter()
            .map(|one| (one.part.as_str(), one.way))
            .collect();
        assert_eq!(
            names,
            [
                ("digger", Way::Chosen),
                ("truck", Way::Chosen),
                ("kit", Way::Chosen),
                ("start", Way::Chosen),
                ("check", Way::Later),
                ("book", Way::Later),
            ]
        );
        let of = |place: usize, name| value(&parts[place].figures, name);
        assert_eq!(of(0, Name::Ordered), (1, vec![1]));
        assert_eq!(of(0, Name::Refused), (0, vec![]));
        assert_eq!(of(1, Name::Ordered), (1, vec![2]));
        assert_eq!(of(1, Name::Refused), (1, vec![3]));
        assert_eq!(of(2, Name::Arrivals), (2, vec![1, 3]));
        assert_eq!(of(2, Name::OrderedMinor), (10_500, vec![1]));
        assert_eq!(of(4, Name::Came), (1, vec![1]));
        assert_eq!(of(4, Name::StayedAway), (1, vec![2]));
        assert_eq!(of(4, Name::OrderedMinor), (10_500, vec![1]));
        assert_eq!(of(5, Name::Came), (0, vec![]));
        assert_eq!(parts[5].figures.len(), 3);
        // The parts of a choice add up to the whole.
        let whole = figures(year, offer.capacity(), &every);
        for name in [
            Name::Arrivals,
            Name::Ordered,
            Name::Refused,
            Name::OrderedMinor,
        ] {
            let (all, _) = value(&whole, name);
            assert_eq!(of(0, name).0 + of(1, name).0, all, "{name:?}");
            assert_eq!(of(2, name).0 + of(3, name).0, all, "{name:?}");
        }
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
