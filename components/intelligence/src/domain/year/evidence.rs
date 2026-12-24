//! What the shop answered to every customer of a simulated year, and what happens next to a booking.
use super::plan::{Arrival, DAY, Reading, day, month_after};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How long after the start of a day the run looks at finished bookings.
const LOOKS: i64 = 6 * 3_600;

/// What came of a customer's wish to book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// The shop had nothing free for the whole time.
    Refused,
    /// The customer reserved the time and left.
    Left,
    /// The customer ordered.
    Ordered,
}

/// What the shop said when it refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    /// The status of the answer.
    pub status: u16,
    /// Its words.
    pub detail: String,
}

/// The order a booking became.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    /// The shop's ID.
    pub id: String,
    /// The total in minor units.
    pub total_minor: i64,
}

/// What the shop billed for one month.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bill {
    /// The month.
    pub period: String,
    /// The units of the month.
    pub units: i64,
    /// The amount in minor units.
    pub total_minor: i64,
}

/// One obligation of the agreement behind the order, as the shop states it at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Obligation {
    /// Its name in the agreement.
    pub node: String,
    /// What it became.
    pub state: String,
    /// When the shop marked it as late.
    pub overdue_at: Option<i64>,
}

/// A part of the offer that a recorded fact added to the order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Came {
    /// The part.
    pub part: String,
    /// The moment of the fact it came with.
    pub at: i64,
}

/// One customer's wish and everything the shop did about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Booking {
    /// What the customer wanted; the shop had no part in it.
    pub arrival: Arrival,
    /// What came of it; nothing before the customer came.
    pub outcome: Option<Outcome>,
    /// Why the shop refused.
    pub refusal: Option<Refusal>,
    /// The reservation.
    pub hold: Option<String>,
    /// The order.
    pub order: Option<Order>,
    /// When it was paid.
    pub paid_at: Option<i64>,
    /// When the thing was handed over.
    pub handed_over_at: Option<i64>,
    /// When the shop then said it is due back.
    pub due_at: Option<i64>,
    /// Whether at that time no thing was back: a late one was missing.
    pub missing: bool,
    /// When it came back.
    pub returned_at: Option<i64>,
    /// The readings the shop took.
    pub readings: Vec<Reading>,
    /// When the metering ended.
    pub settled_at: Option<i64>,
    /// How long after a month the shop closes it; nothing when it bills no use.
    pub closes_after: Option<i64>,
    /// What the shop billed for use.
    pub bills: Vec<Bill>,
    /// The parts that came later, in the order they came.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub came: Vec<Came>,
    /// The obligations at the end.
    pub obligations: Vec<Obligation>,
    /// When the run looked at the finished booking.
    pub finished_at: Option<i64>,
}

/// What happens to a booking. At the same moment the earlier kind comes first: a thing that comes back can be handed over
/// again at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// The thing comes back.
    Return,
    /// The meter is read.
    Read,
    /// The metering of a returned thing ends.
    Settle,
    /// The thing is handed over.
    HandOver,
    /// The order is paid.
    Pay,
    /// The customer comes.
    Arrive,
    /// The run records what became of the obligations and what was billed.
    Finish,
}

impl Booking {
    /// A customer who has not come yet.
    pub fn of(arrival: Arrival) -> Self {
        Self {
            arrival,
            outcome: None,
            refusal: None,
            hold: None,
            order: None,
            paid_at: None,
            handed_over_at: None,
            due_at: None,
            missing: false,
            returned_at: None,
            readings: Vec::new(),
            settled_at: None,
            closes_after: None,
            bills: Vec::new(),
            came: Vec::new(),
            obligations: Vec::new(),
            finished_at: None,
        }
    }

    /// The next reading nobody took yet.
    pub fn next_reading(&self) -> Option<Reading> {
        self.arrival.readings().into_iter().nth(self.readings.len())
    }

    /// What happens next and when; nothing when the booking is finished. It follows from the record alone, so a run that
    /// broke off goes on where it stopped. `metered` says whether the offer bills use.
    pub fn next(&self, metered: bool) -> Option<(i64, Step)> {
        let arrival = &self.arrival;
        if self.outcome.is_none() {
            return Some((arrival.at, Step::Arrive));
        }
        if self.outcome != Some(Outcome::Ordered) || self.finished_at.is_some() {
            return None;
        }
        let mut open = Vec::new();
        if self.paid_at.is_none() {
            open.push((arrival.pays_at(), Step::Pay));
        }
        if self.handed_over_at.is_none() {
            open.push((arrival.starts_at, Step::HandOver));
        } else if self.returned_at.is_none() {
            open.push((arrival.returns_at(), Step::Return));
        }
        if metered {
            if let Some(reading) = self.next_reading() {
                open.push((reading.at, Step::Read));
            }
            if self.settled_at.is_none() {
                open.push((arrival.returns_at(), Step::Settle));
            }
        }
        // The last month is closed and billed before the run looks.
        let closed = self
            .closes_after
            .map(|after| month_after(arrival.returns_at()) + after + DAY - 1);
        open.push((
            day(closed.unwrap_or(arrival.returns_at() + DAY)).max(day(arrival.pays_at())) + LOOKS,
            Step::Finish,
        ));
        open.into_iter().min()
    }

    /// Whether the thing was out at a moment.
    pub fn is_out(&self, at: i64) -> bool {
        self.handed_over_at.is_some_and(|from| from <= at)
            && self.returned_at.is_none_or(|until| at < until)
    }

    /// Whether the shop marked an obligation of the booking as late.
    pub fn was_late(&self) -> bool {
        self.obligations.iter().any(|one| one.overdue_at.is_some())
    }

    /// Whether the order was paid later than it was placed.
    pub fn paid_late(&self) -> bool {
        self.paid_at.is_some_and(|paid| paid > self.arrival.at)
    }

    /// Whether a part belongs to the booking: the customer chose it, or it came later.
    pub fn has(&self, part: &str) -> bool {
        self.arrival.taken.iter().any(|taken| taken == part)
            || self.came.iter().any(|came| came.part == part)
    }

    /// The record without the IDs the shop made up: equal in every sandbox that behaves the same. Parts that came later
    /// are named only where there are any.
    pub fn comparable(&self) -> Value {
        let record = json!({"arrival":self.arrival,"outcome":self.outcome,"refusal":self.refusal,
            "totalMinor":self.order.as_ref().map(|order| order.total_minor),"paidAt":self.paid_at,
            "handedOverAt":self.handed_over_at,"dueAt":self.due_at,"missing":self.missing,"returnedAt":self.returned_at,"readings":self.readings,
            "settledAt":self.settled_at,"bills":self.bills,"obligations":self.obligations});
        json!(Comparable {
            record,
            came: &self.came,
        })
    }
}

/// The comparable record with the parts that came later, where there are any.
#[derive(Serialize)]
struct Comparable<'a> {
    #[serde(flatten)]
    record: Value,
    #[serde(skip_serializing_if = "<[Came]>::is_empty")]
    came: &'a [Came],
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::plan::Calendar;
    use super::*;

    pub fn at(date: &str, hour: i64) -> i64 {
        Calendar::from_date(date, 1).unwrap().start + hour * 3_600
    }

    /// Comes on 1 March, books 10 March to 20 April, pays two days later and brings it back a day late.
    pub fn wish(number: i32) -> Arrival {
        Arrival {
            number,
            customer: number,
            at: at("2031-03-01", 9),
            starts_at: at("2031-03-10", 8),
            ends_at: at("2031-04-20", 8),
            leaves: false,
            pays_after_days: 2,
            returns_after_days: 1,
            units_per_day: 3,
            damaged: false,
            taken: Vec::new(),
        }
    }

    pub fn ordered(number: i32, total_minor: i64) -> Booking {
        Booking {
            outcome: Some(Outcome::Ordered),
            order: Some(Order {
                id: format!("o{number}"),
                total_minor,
            }),
            closes_after: Some(DAY),
            ..Booking::of(wish(number))
        }
    }

    #[test]
    fn a_booking_goes_from_its_order_to_its_last_bill() {
        let mut booking = Booking::of(wish(1));
        let mut seen = Vec::new();
        while let Some((at, step)) = booking.next(true) {
            seen.push((at, step));
            match step {
                Step::Arrive => booking = ordered(1, 100),
                Step::Pay => booking.paid_at = Some(at),
                Step::HandOver => booking.handed_over_at = Some(at),
                Step::Read => booking.readings.push(booking.next_reading().unwrap()),
                Step::Return => booking.returned_at = Some(at),
                Step::Settle => booking.settled_at = Some(at),
                Step::Finish => booking.finished_at = Some(at),
            }
        }
        assert_eq!(
            seen,
            [
                (at("2031-03-01", 9), Step::Arrive),
                (at("2031-03-03", 9), Step::Pay),
                (at("2031-03-10", 8), Step::HandOver),
                (at("2031-03-31", 20), Step::Read),
                (at("2031-04-21", 8), Step::Return),
                (at("2031-04-21", 8), Step::Read),
                (at("2031-04-21", 8), Step::Settle),
                (at("2031-05-02", 6), Step::Finish),
            ]
        );
        assert!(booking.paid_late());
    }

    #[test]
    fn whoever_is_refused_or_leaves_has_nothing_more_to_do() {
        for outcome in [Outcome::Refused, Outcome::Left] {
            let booking = Booking {
                outcome: Some(outcome),
                ..Booking::of(wish(1))
            };
            assert_eq!(booking.next(true), None);
        }
    }

    #[test]
    fn a_thing_is_out_from_its_hand_over_until_it_comes_back() {
        let mut booking = ordered(1, 100);
        assert!(!booking.is_out(at("2031-03-10", 8)));
        booking.handed_over_at = Some(at("2031-03-10", 8));
        assert!(booking.is_out(at("2031-03-10", 8)) && booking.is_out(at("2032-01-01", 0)));
        booking.returned_at = Some(at("2031-04-21", 8));
        assert!(!booking.is_out(at("2031-04-21", 8)));
    }

    #[test]
    fn two_records_that_differ_only_in_the_shops_ids_compare_as_equal() {
        let one = ordered(1, 100);
        let mut other = one.clone();
        other.order.as_mut().unwrap().id = "another".into();
        other.hold = Some("hold".into());
        assert_eq!(one.comparable(), other.comparable());
        other.came.push(Came {
            part: "check".into(),
            at: 1,
        });
        assert_ne!(one.comparable(), other.comparable());
        assert!(one.comparable().get("came").is_none());
        other.came.clear();
        other.order.as_mut().unwrap().total_minor = 101;
        assert_ne!(one.comparable(), other.comparable());
    }
}
