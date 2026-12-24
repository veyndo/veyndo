//! Whether access that ends a stated time before the return of a loan can be used at all in the time a buyer chose.
//!
//! The parts of an order begin and end as agreed: a loan with its booking, a booked time no sooner than it was booked for, and
//! everything else once the order is paid or once what it waits for has happened. Access that would be over before it begins
//! is not sold.
use super::relations::is_in;
use super::sale::books_time;
use std::collections::BTreeMap;
use veyndo_core::{Error, Result, conflict};
use veyndo_host::model_relations::{ModelRelation, TemporalAnchor};
use veyndo_host::profile::CommitmentSpec;
use veyndo_orders::domain::kernel_steps::LineKind;
use veyndo_pricing::domain::offer::TermWindow;

const NEVER: &str = "The access in this offer would end before it begins whatever time you choose, so the offer cannot be bought";

/// The start of a part and the moment it is fulfilled, in seconds.
type Span = (i64, i64);

/// Whether a relation ends access before a loan is due back.
pub(super) fn ends_early(one: &ModelRelation) -> bool {
    one.temporal_anchor == Some(TemporalAnchor::BeforeEnd) && one.offset_secs.is_some()
}

/// What an order takes of a composition, as far as the time of its parts depends on it.
struct Taken<'a> {
    relations: &'a [ModelRelation],
    lines: &'a [(&'a CommitmentSpec, Option<TermWindow>)],
    /// When the order is paid, at the earliest.
    now: i64,
}

impl<'a> Taken<'a> {
    fn holds(&self, part: &str) -> bool {
        (self.lines.iter()).any(|(line, _)| is_in(&line.line_id, part))
    }

    /// The times a part books, each with whether it lends a thing for that time.
    fn booked(&self, part: &str) -> impl Iterator<Item = (Span, bool)> {
        let own = (self.lines.iter())
            .filter(move |(line, _)| is_in(&line.line_id, part) && books_time(line));
        own.filter_map(|(line, term)| {
            let lends = LineKind::of_commitment(&line.commitment) == LineKind::Rental;
            term.map(|term| ((term.start_epoch_secs, term.end_epoch_secs), lends))
        })
    }

    /// The time a part lends its things for: all of them are there from the last start to the last agreed return.
    fn lent(&self, part: &str) -> Option<Span> {
        let loans = self.booked(part).filter(|(_, lends)| *lends);
        loans
            .map(|(span, _)| span)
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
    }

    /// When a part begins and is fulfilled if `loan` is back `later` seconds after its agreed end.
    fn span(
        &self,
        part: &'a str,
        (loan, later): (&str, i64),
        known: &mut BTreeMap<&'a str, Span>,
    ) -> Span {
        if let Some(known) = known.get(part) {
            return *known;
        }
        // A circle from an earlier release ends here.
        known.insert(part, (self.now, self.now));
        let mut begin = self.now;
        for one in self.relations.iter().filter(|one| one.orders()) {
            if one.to != part || !self.holds(&one.from) {
                continue;
            }
            let (begun, done) = self.span(&one.from, (loan, later), known);
            let at_start = one.temporal_anchor == Some(TemporalAnchor::AfterStart);
            let reached = if at_start { begun } else { done };
            begin = begin.max(reached.saturating_add(one.offset_secs.unwrap_or_default()));
        }
        // As agreed, a booked time is given from its start on.
        let starts = self.booked(part).map(|((start, _), _)| start);
        let begin = starts.fold(begin, i64::max);
        let span = match self.lent(part) {
            Some((_, end)) => {
                let lent = part == loan || is_in(part, loan);
                let more = if lent { later } else { 0 };
                (begin, begin.max(end.saturating_add(more)))
            }
            None => (begin, begin),
        };
        known.insert(part, span);
        span
    }

    /// The seconds between the moment `access` would be over and the moment it begins; nothing when it can be used.
    fn missing(&self, one: &'a ModelRelation, later: i64) -> Option<i64> {
        let (_, due) = self.lent(&one.from)?;
        let over = (due.saturating_add(later)).saturating_sub(one.offset_secs?);
        let (begin, _) = self.span(&one.to, (&one.from, later), &mut BTreeMap::new());
        (begin >= over).then(|| begin.saturating_sub(over))
    }
}

/// Refuse a booking in which access would be over before it begins, and say how long the booking has to be instead.
pub(super) fn admit(
    relations: &[ModelRelation],
    lines: &[(&CommitmentSpec, Option<TermWindow>)],
    now: i64,
) -> Result<()> {
    let taken = Taken {
        relations,
        lines,
        now,
    };
    let mut longest = None;
    for one in relations.iter().filter(|one| ends_early(one)) {
        if !taken.holds(&one.to) {
            continue;
        }
        let (Some(missing), Some((start, end))) = (taken.missing(one, 0), taken.lent(&one.from))
        else {
            continue;
        };
        // A longer booking does not help access that waits for its end.
        if taken.missing(one, missing.saturating_add(1)).is_some() {
            return Err(conflict(NEVER));
        }
        longest = longest.max(Some(end.saturating_sub(start).saturating_add(missing)));
    }
    longest.map_or(Ok(()), |secs| Err(book_longer(secs)))
}

/// The refusal that names the time a booking has to be longer than. Studio and the shop read the minutes from its pointer.
fn book_longer(secs: i64) -> Error {
    // A clock stands between two minutes; the full one after it works.
    let minutes = secs.div_euclid(60) + i64::from(secs.rem_euclid(60) > 0);
    let (count, unit) = match minutes {
        days if days % 1440 == 0 => (days / 1440, "day"),
        hours if hours % 60 == 0 => (hours / 60, "hour"),
        minutes => (minutes, "minute"),
    };
    let plural = if count == 1 { "" } else { "s" };
    Error::conflict_at(
        &format!("/offer/bookLonger/{minutes}"),
        format!(
            "The access in this offer would end before it begins; book a time longer than {count} {unit}{plural}"
        ),
    )
}

#[cfg(test)]
#[path = "access_window_tests.rs"]
mod tests;
