//! Which bookings leave time for access that ends before the return, and which time the refusal names.
use super::{NEVER, admit};
use serde_json::{Value, json};
use veyndo_host::model_relations::ModelRelation;
use veyndo_host::profile::CommitmentSpec;
use veyndo_pricing::domain::offer::TermWindow;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// The handover of the loans below; the order is paid a day before.
const START: i64 = 1_000 * DAY;

fn couple(from: &str, to: &str, anchor: &str, offset: i64) -> ModelRelation {
    serde_json::from_value(json!({"kind": "temporal_coupling", "from": from, "to": to,
        "temporalAnchor": anchor, "offsetSecs": offset}))
    .unwrap()
}

fn after(from: &str, to: &str) -> ModelRelation {
    serde_json::from_value(json!({"kind": "depends_on", "from": from, "to": to})).unwrap()
}

fn line(id: &str, commitment: &str) -> CommitmentSpec {
    let spec: Value =
        json!({"lineId": id, "commitment": commitment, "charge": "once", "resourceType": "x"});
    serde_json::from_value(spec).unwrap()
}

/// What an order paid at `now` is told that lends `rental` for `length` seconds, and `crane` for a week from the same start.
fn told(
    relations: &[ModelRelation],
    length: i64,
    now: i64,
) -> Result<(), (String, Option<String>)> {
    let from = |length: i64| {
        Some(TermWindow {
            start_epoch_secs: START,
            end_epoch_secs: START + length,
        })
    };
    let lines = [
        (line("rental:loan", "loan_and_return"), from(length)),
        (line("crane:loan", "loan_and_return"), from(7 * DAY)),
        (line("access:open", "grant_access"), None),
        (line("other:open", "grant_access"), None),
        (line("kit:goods", "deliver"), None),
    ];
    let lines: Vec<_> = lines.iter().map(|(line, term)| (line, *term)).collect();
    admit(relations, &lines, now)
        .map_err(|refused| (refused.1.clone(), refused.pointer().map(str::to_owned)))
}

/// The minutes a refusal names.
fn longer_than(told: Result<(), (String, Option<String>)>) -> i64 {
    let (_, pointer) = told.unwrap_err();
    let pointer = pointer.unwrap();
    (pointer.strip_prefix("/offer/bookLonger/").unwrap())
        .parse()
        .unwrap()
}

#[test]
fn a_booking_has_to_be_longer_than_the_time_its_access_ends_before_the_return() {
    let hire = [
        couple("rental", "access", "after_start", 0),
        couple("rental", "access", "before_end", 2 * HOUR),
    ];
    let paid = START - DAY;
    assert_eq!(told(&hire, 2 * HOUR + 60, paid), Ok(()));
    for length in [60, HOUR, 2 * HOUR] {
        let (words, pointer) = told(&hire, length, paid).unwrap_err();
        assert!(
            words.ends_with("book a time longer than 2 hours"),
            "{words}"
        );
        assert_eq!(pointer.as_deref(), Some("/offer/bookLonger/120"));
    }
    // What begins a while after the handover needs that while as well, and of several times the longest is named.
    let both = [
        couple("rental", "access", "after_start", 30 * 60),
        couple("rental", "access", "before_end", 2 * HOUR),
        couple("rental", "other", "before_end", 3 * DAY),
        couple("rental", "other", "after_start", 0),
    ];
    assert_eq!(longer_than(told(&both[..2], HOUR, paid)), 150);
    let (words, _) = told(&both, HOUR, paid).unwrap_err();
    assert!(words.ends_with("longer than 3 days"), "{words}");
    assert_eq!(longer_than(told(&both, 3 * DAY, paid)), 3 * 1440);
    assert_eq!(told(&both, 3 * DAY + 60, paid), Ok(()));
}

#[test]
fn access_that_waits_for_other_parts_begins_with_the_last_of_them() {
    let ends = couple("rental", "access", "before_end", HOUR);
    let behind = |relations: &[ModelRelation], length: i64| {
        let mut all = relations.to_vec();
        all.push(ends.clone());
        told(&all, length, START - DAY)
    };
    // The kit waits for the handover and the access for the kit.
    let chain = [
        couple("rental", "kit", "after_start", 0),
        after("kit", "access"),
    ];
    assert_eq!(longer_than(behind(&chain, HOUR)), 60);
    assert_eq!(behind(&chain, HOUR + 60), Ok(()));
    // The crane comes back after a week, so the access begins then.
    let crane = [after("crane", "access")];
    assert_eq!(longer_than(behind(&crane, DAY)), 7 * 1440 + 60);
    assert_eq!(behind(&crane, 7 * DAY + HOUR + 60), Ok(()));
    // Access that waits for the return it is to end before has no time in any booking.
    let circle = [couple("rental", "access", "after_completion", 0)];
    assert_eq!(behind(&circle, 30 * DAY).unwrap_err().0, NEVER);
    // A part the order does not hold keeps nothing waiting, and access without a stated end is none of this.
    assert_eq!(behind(&[after("choice", "access")], HOUR), Ok(()));
    assert_eq!(told(&crane, 60, START), Ok(()));
}

#[test]
fn access_that_waits_for_a_booked_time_begins_with_that_time_at_the_earliest() {
    let hire = [
        after("talk", "access"),
        couple("rental", "access", "before_end", 2 * HOUR),
    ];
    let (loan, talk, access) = (
        line("rental:loan", "loan_and_return"),
        line("talk:seat", "reserve_window"),
        line("access:open", "grant_access"),
    );
    let sold = |length: i64, begins: i64| {
        let booked = |start: i64, end: i64| {
            Some(TermWindow {
                start_epoch_secs: start,
                end_epoch_secs: end,
            })
        };
        let lines = [
            (&loan, booked(START, START + length)),
            (&talk, booked(begins, begins + HOUR)),
            (&access, None),
        ];
        admit(&hire, &lines, START - DAY)
            .map_err(|refused| (refused.1.clone(), refused.pointer().map(str::to_owned)))
    };
    // The briefing on the machine begins with the loan, so nobody opens anything before the handover.
    assert_eq!(longer_than(sold(HOUR, START)), 120);
    assert_eq!(sold(2 * HOUR + 60, START), Ok(()));
    // A briefing of its own the next day needs a loan that lasts until then.
    assert_eq!(longer_than(sold(DAY, START + DAY)), 1440 + 120);
    assert_eq!(sold(DAY + 2 * HOUR + 60, START + DAY), Ok(()));
    assert_eq!(sold(HOUR, START - 3 * HOUR), Ok(()));
}

#[test]
fn access_that_begins_with_the_payment_is_sold_until_its_end_has_passed() {
    let from_payment = [couple("rental", "access", "before_end", 2 * HOUR)];
    // A booking of tomorrow ends the access an hour before the handover, and until then the buyer has it.
    assert_eq!(told(&from_payment, HOUR, START - DAY), Ok(()));
    // At the counter the machine goes out at once.
    assert_eq!(longer_than(told(&from_payment, HOUR, START)), 120);
    // A booking that began ten minutes and a second ago has that much less left; the full minute after it works.
    let late = START + 10 * 60 + 1;
    assert_eq!(longer_than(told(&from_payment, HOUR, late)), 131);
    assert_eq!(told(&from_payment, 131 * 60 + 60, late), Ok(()));
}

#[test]
fn many_ways_to_one_part_are_looked_at_once() {
    let name = |level: usize, side: &str| format!("{side}{level}");
    let mut relations = vec![couple("rental", "a0", "after_start", 60)];
    for level in 0..60 {
        for side in ["b", "c"] {
            relations.push(after(&name(level, "a"), &name(level, side)));
            relations.push(after(&name(level, side), &name(level + 1, "a")));
        }
    }
    relations.push(couple("rental", "a60", "before_end", HOUR));
    let parts: Vec<_> = (relations.iter())
        .map(|one| line(&format!("{}:x", one.to), "grant_access"))
        .collect();
    let term = TermWindow {
        start_epoch_secs: START,
        end_epoch_secs: START + HOUR,
    };
    let loan = line("rental:loan", "loan_and_return");
    let mut lines: Vec<_> = parts.iter().map(|part| (part, None)).collect();
    lines.push((&loan, Some(term)));
    let refused = admit(&relations, &lines, START).unwrap_err();
    assert_eq!(refused.pointer(), Some("/offer/bookLonger/61"));
}
