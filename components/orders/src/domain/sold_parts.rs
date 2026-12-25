//! The part of an offer a line of a cart or an order stands for: what it is called, when it is booked for, how it is paid, and the day goods for a booked time arrive.
use super::kernel_steps::LineKind;
use super::obligations::FulfilmentKind;
use chrono::DateTime;
use chrono_tz::Tz;
use serde::Serialize;
use std::collections::HashMap;
use veyndo_pricing::offer::{ChargeKind, OfferLineRef, TermWindow, UsageTariff};

/// What usage of a counted line costs, as the shop published it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageRule {
    pub tariff: UsageTariff,
    /// The span the included units, the base price and the highest amount count for.
    pub period: Option<String>,
}

/// What the shop says about the offers of a cart, by what the lines state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferTerms {
    /// What an offer is called in the language of the cart, by its ID.
    pub names: HashMap<String, String>,
    /// What usage costs, by the ID of the offer and the line.
    pub usage: HashMap<(String, String), UsageRule>,
}

impl OfferTerms {
    pub fn name(&self, offer: &OfferLineRef) -> Option<&String> {
        self.names.get(&offer.offer_id)
    }

    fn usage(&self, offer: &OfferLineRef) -> Option<&UsageRule> {
        self.usage
            .get(&(offer.offer_id.clone(), offer.line_id.clone()))
    }
}

/// The part of an offer a line stands for, with everything the buyer agrees to beside the price: the name the offer had when
/// the cart was priced, the booked time, how often the price is due and what usage costs. An order keeps it with its lines.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferPart<'a> {
    line_id: &'a str,
    offer_id: &'a str,
    offer_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a String>,
    /// The time the part is booked for, or for work the one its offer is booked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    time: Option<BookedTime>,
    /// Whether the part is paid once, again and again, by usage or by step.
    charge: &'static str,
    /// How often the price of the part is due, or the span its tariff counts for.
    #[serde(skip_serializing_if = "Option::is_none")]
    period: Option<&'a String>,
    /// What usage of the part costs.
    #[serde(skip_serializing_if = "Option::is_none")]
    tariff: Option<&'a UsageTariff>,
}

/// A booked time, and whether the shop holds a place for it. A line whose place is held keeps the quantity it is held for.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BookedTime {
    starts_at: i64,
    ends_at: i64,
    reserved: bool,
}

impl<'a> OfferPart<'a> {
    /// The part `offer` stands for among all lines `sold` with it.
    pub fn of(offer: &'a OfferLineRef, sold: &[&OfferLineRef], terms: &'a OfferTerms) -> Self {
        let usage = terms.usage(offer);
        Self {
            line_id: &offer.line_id,
            offer_id: &offer.offer_id,
            offer_version: offer.offer_version,
            name: terms.name(offer),
            charge: match offer.charge {
                ChargeKind::Once => "once",
                ChargeKind::Recurring { .. } => "recurring",
                ChargeKind::Metered { .. } => "usage",
                ChargeKind::Milestone { .. } => "milestone",
            },
            period: match &offer.charge {
                ChargeKind::Recurring { period, .. } => Some(period),
                _ => usage.and_then(|rule| rule.period.as_ref()),
            },
            tariff: usage.map(|rule| &rule.tariff),
            time: time_of(offer, sold).map(|term| BookedTime {
                starts_at: term.start_epoch_secs,
                ends_at: term.end_epoch_secs,
                reserved: offer.subject.id.starts_with("alloc:"),
            }),
        }
    }
}

/// The time a line of an offer is for: its own booked one, or for work the one that all booked parts of its offer share.
pub fn time_of(offer: &OfferLineRef, sold: &[&OfferLineRef]) -> Option<TermWindow> {
    booked(offer).or_else(|| {
        let kind = LineKind::of_fulfilment(&FulfilmentKind::from(&offer.commitment));
        let mut times = booked_with(offer, sold).filter(|_| kind == LineKind::Service);
        let first = times.next()?;
        times.all(|time| time == first).then_some(first)
    })
}

/// When the booked time begins that goods are needed for: that of a hire itself, or the first one of the offer they are
/// sold with. None for goods that leave as soon as the shop can send them.
pub fn needed_at(offer: &OfferLineRef, sold: &[&OfferLineRef]) -> Option<i64> {
    let first = || {
        booked_with(offer, sold)
            .map(|term| term.start_epoch_secs)
            .min()
    };
    booked(offer)
        .map(|term| term.start_epoch_secs)
        .or_else(first)
}

fn booked(offer: &OfferLineRef) -> Option<TermWindow> {
    offer
        .term
        .filter(|_| offer.commitment.requires_term_window())
}

/// The booked times of the offer a line belongs to.
fn booked_with<'a>(
    offer: &'a OfferLineRef,
    sold: &'a [&'a OfferLineRef],
) -> impl Iterator<Item = TermWindow> + 'a {
    (sold.iter().copied())
        .filter(|other| other.offer_id == offer.offer_id)
        .filter_map(booked)
}

/// The earliest and latest day of a delivery: counted in calendar days, or the day a booked time begins with its exact moment.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryDays {
    pub earliest: String,
    pub latest: String,
    pub basis: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<i64>,
}

impl DeliveryDays {
    /// Days counted from the one the order is placed on.
    pub fn counted(earliest: String, latest: String) -> Self {
        Self {
            earliest,
            latest,
            basis: "calendar-days",
            starts_at: None,
        }
    }

    /// Goods for a booked time are there when it begins, never counted from today. The day is the one the reader has then, in
    /// UTC without a time zone.
    pub fn booked(starts_at: i64, zone: Tz) -> Option<Self> {
        let start = DateTime::from_timestamp(starts_at, 0)?.with_timezone(&zone);
        let day = start.format("%Y-%m-%d").to_string();
        Some(Self {
            earliest: day.clone(),
            latest: day,
            basis: "booked-start",
            starts_at: Some(starts_at),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MORNING: i64 = 1_818_054_000;
    const DAY: i64 = 86_400;

    fn line(id: &str, offer: &str, commitment: &str, start: Option<i64>) -> OfferLineRef {
        let commitment = match commitment {
            "provide_service" => json!({"kind":"custom","code":commitment}),
            kind => json!({ "kind": kind }),
        };
        let term = start.map(|start| json!({"startEpochSecs":start,"endEpochSecs":start + DAY}));
        serde_json::from_value(json!({"lineId":id,"offerId":offer,"offerVersion":1,
            "subject":{"tenant":"hall","source":"inventory","resourceType":"window","id":id,"version":"1"},
            "commitment":commitment,"charge":{"kind":"once"},"term":term}))
        .unwrap()
    }

    #[test]
    fn work_is_done_in_the_time_its_offer_is_booked_for() {
        let at = |lines: &[OfferLineRef], line: usize| {
            let sold: Vec<&OfferLineRef> = lines.iter().collect();
            time_of(&lines[line], &sold).map(|time| time.start_epoch_secs)
        };
        let mut lines = vec![
            line("room", "day", "reserve_window", Some(MORNING)),
            line("camera", "day", "loan_and_return", Some(MORNING)),
            line("light", "day", "provide_service", None),
            line("power", "day", "process_usage", None),
            line("tailor", "suit", "provide_service", None),
        ];
        assert_eq!(at(&lines, 0), Some(MORNING));
        assert_eq!(at(&lines, 2), Some(MORNING));
        // Usage is counted whenever it happens, and work without a booking has no time.
        assert_eq!(at(&lines, 3), None);
        assert_eq!(at(&lines, 4), None);
        // Two different times say nothing about the work.
        lines[1] = line("camera", "day", "loan_and_return", Some(MORNING + DAY));
        assert_eq!(at(&lines, 2), None);
    }

    #[test]
    fn the_day_of_a_booked_delivery_is_the_one_the_reader_has() {
        // Half past eleven at night in UTC is the next day in Berlin and the same one in New York.
        let late = 1_798_673_400;
        let day = |zone| DeliveryDays::booked(late, zone).unwrap().earliest;
        assert_eq!(day(Tz::UTC), "2026-12-30");
        assert_eq!(day(Tz::Europe__Berlin), "2026-12-31");
        assert_eq!(day(Tz::America__New_York), "2026-12-30");
        assert_eq!(DeliveryDays::booked(i64::MAX, Tz::UTC), None);
    }
}
