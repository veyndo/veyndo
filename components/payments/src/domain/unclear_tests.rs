//! Unclear payment effects: what an answer proves, how the questions slow down, and where they end.
use super::unclear::{
    Asked, Finding, FollowUp, Heard, heard, known, moves_money, next, read, wait,
};
use crate::domain::attempt::{Attempt, sample};
use serde_json::{Value, json};
use veyndo_core::StatusCode;

fn payment(state: &str) -> Attempt {
    Attempt {
        state: state.into(),
        ..sample()
    }
}

fn asked(operation: &str, amount_minor: Option<i64>) -> Asked<'_> {
    Asked {
        operation,
        key: "job-1",
        amount_minor,
        capture_id: None,
        age_secs: 90,
    }
}

fn effect(state: &str) -> Value {
    json!({"effect":{"requestKey":"job-1","state":state}})
}

#[test]
fn only_operations_that_move_money_are_followed() {
    let p = payment("ready");
    for op in [
        "capture",
        "authorize",
        "void",
        "refund",
        "cancel",
        "terminal_collect",
    ] {
        assert!(moves_money(&p, op), "{op}");
    }
    for op in ["reconcile", "create", "inspect", "dispute_sync"] {
        assert!(!moves_money(&p, op), "{op}");
    }
    let mut renewal = payment("pending");
    renewal.context = json!({"funding":{"offSession":true}});
    assert!(moves_money(&renewal, "create"));
    let mut paypal = payment("ready");
    paypal.provider = "paypal".into();
    assert!(!moves_money(&paypal, "cancel"));
}

#[test]
fn a_lost_answer_is_not_a_refusal() {
    assert_eq!(heard(StatusCode::BAD_GATEWAY), Heard::Nothing);
    assert_eq!(heard(StatusCode::GATEWAY_TIMEOUT), Heard::Nothing);
    assert_eq!(heard(StatusCode::UNPROCESSABLE_ENTITY), Heard::Refused);
    assert_eq!(heard(StatusCode::CONFLICT), Heard::Stopped);
    assert_eq!(heard(StatusCode::SERVICE_UNAVAILABLE), Heard::NotSent);
}

#[test]
fn the_ledger_state_answers_for_a_single_capture() {
    let whole = asked("capture", None);
    assert_eq!(known(&payment("captured"), &whole), Some(Finding::Done));
    assert_eq!(known(&payment("cancelled"), &whole), Some(Finding::Failed));
    assert_eq!(known(&payment("approved"), &whole), None);
    assert_eq!(
        read(&payment("approved"), &whole, &json!({"status":"approved"})),
        Finding::NotExecuted
    );
    assert_eq!(
        read(&payment("approved"), &whole, &json!({"status":"pending"})),
        Finding::Pending
    );
    // A part of a capture is proved by its own receipt, never by the total.
    let part = asked("capture", Some(400));
    assert_eq!(known(&payment("captured"), &part), None);
    let keyed = json!({"captures":[{"id":"c","amountMinor":400,"requestKey":"other"}]});
    let keyless = json!({"captures":[{"id":"c","amountMinor":400}]});
    assert_eq!(
        read(&payment("partially_captured"), &part, &keyed),
        Finding::NotExecuted
    );
    assert_eq!(
        read(&payment("partially_captured"), &part, &keyless),
        Finding::Open
    );
}

#[test]
fn a_refund_is_never_proved_by_a_total() {
    let p = payment("partially_refunded");
    let refund = asked("refund", Some(300));
    assert_eq!(known(&p, &refund), None);
    assert_eq!(
        read(&p, &refund, &json!({"status":"captured"})),
        Finding::Open
    );
    assert_eq!(
        read(&p, &refund, &json!({"refunds":[]})),
        Finding::NotExecuted
    );
    assert_eq!(
        read(
            &p,
            &refund,
            &json!({"refunds":[{"id":"r","amountMinor":300}]})
        ),
        Finding::Open
    );
    assert_eq!(read(&p, &refund, &effect("none")), Finding::NotExecuted);
    assert_eq!(read(&p, &refund, &effect("failed")), Finding::Failed);
    assert_eq!(read(&p, &refund, &effect("pending")), Finding::Pending);
    // The provider claims it, but no receipt was admitted.
    assert_eq!(read(&p, &refund, &effect("confirmed")), Finding::Open);
    let foreign = json!({"effect":{"requestKey":"job-2","state":"none"}});
    assert_eq!(read(&p, &refund, &foreign), Finding::Open);
}

#[test]
fn an_operation_is_sent_again_only_after_the_provider_does_not_know_it() {
    let mut refund = asked("refund", Some(300));
    assert_eq!(
        next(Finding::NotExecuted, &refund, (3, 1), false),
        FollowUp::SendAgain
    );
    assert_eq!(
        next(Finding::NotExecuted, &refund, (3, 8), false),
        FollowUp::Failed
    );
    assert_eq!(
        next(Finding::NotExecuted, &refund, (1, 1), true),
        FollowUp::Failed
    );
    for finding in [Finding::Open, Finding::Pending] {
        assert!(matches!(
            next(finding, &refund, (3, 1), false),
            FollowUp::Ask(_)
        ));
    }
    // The first request can still arrive.
    refund.age_secs = 20;
    assert_eq!(
        next(Finding::NotExecuted, &refund, (2, 1), false),
        FollowUp::Ask(60)
    );
    let mut reader = asked("terminal_collect", None);
    assert_eq!(
        next(Finding::NotExecuted, &reader, (3, 1), false),
        FollowUp::Failed
    );
    reader.age_secs = 5;
    assert_eq!(
        next(Finding::Done, &reader, (1, 1), false),
        FollowUp::Succeeded
    );
}

#[test]
fn the_questions_slow_down_and_end_at_a_person() {
    let waits: Vec<i64> = (0..12).map(wait).collect();
    assert!(waits.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!((waits[0], waits[11]), (5, 21_600));
    let (mut age, mut asks) = (0, 0);
    let mut refund = asked("refund", Some(300));
    loop {
        refund.age_secs = age;
        match next(Finding::Open, &refund, (asks, 1), false) {
            FollowUp::Ask(wait) => age += wait,
            end => {
                assert_eq!((end, age), (FollowUp::Person, 24 * 3600));
                break;
            }
        }
        asks += 1;
        assert!(asks < 20);
    }
    // A refund the bank works on is no task yet.
    refund.age_secs = 3 * 24 * 3600;
    assert_eq!(
        next(Finding::Pending, &refund, (12, 1), false),
        FollowUp::Ask(21_600)
    );
    refund.age_secs = 14 * 24 * 3600;
    assert_eq!(
        next(Finding::Pending, &refund, (60, 1), false),
        FollowUp::Person
    );
}
