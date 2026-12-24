//! Core-driven subscriptions, free of I/O: plan terms, billing periods (month ends clamp to the anchor day), the dunning schedule, cycle outcomes from the payment ledger and the self-service commands. Proration is explicitly none: a plan never changes mid-period and cancellation never refunds automatically.
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::{Result, bad, conflict};

/// The subscription terms of one product.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub interval_unit: String,
    #[serde(default = "one")]
    pub interval_count: i32,
    #[serde(default)]
    pub trial_days: i32,
    #[serde(default = "retries")]
    pub retry_days: Vec<i32>,
    #[serde(default = "cancelled")]
    pub final_status: String,
    #[serde(default = "yes")]
    pub active: bool,
}

fn one() -> i32 {
    1
}
fn retries() -> Vec<i32> {
    vec![1, 3, 5, 7]
}
fn cancelled() -> String {
    "cancelled".into()
}
fn yes() -> bool {
    true
}

impl Plan {
    /// The same bounds the table enforces, checked before any write.
    pub fn validate(&self) -> Result<()> {
        if !["day", "week", "month", "year"].contains(&self.interval_unit.as_str())
            || !(1..=36).contains(&self.interval_count)
            || !(0..=365).contains(&self.trial_days)
            || self.retry_days.len() > 8
            || self.retry_days.iter().any(|d| !(1..=31).contains(d))
            || !["cancelled", "unpaid"].contains(&self.final_status.as_str())
        {
            return Err(bad("Invalid subscription plan"));
        }
        Ok(())
    }
}

/// The field of a payment's funding choice that holds the plan the buyer agreed to.
pub const AGREED_PLAN: &str = "agreedPlan";

/// The plan a buyer agreed to with the consent to later charges, with the terms the checkout judged. The subscription starts
/// from it, whatever the merchant changes until the payment is captured.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgreedPlan {
    pub product_id: String,
    pub plan: Plan,
}

impl AgreedPlan {
    /// What the checkout recorded in the context of a payment: `Some(None)` when no product of the order had a plan, and
    /// nothing on a payment that a release without this record took.
    pub fn recorded(context: &Value) -> Result<Option<Option<Self>>> {
        context
            .get("funding")
            .and_then(|funding| funding.get(AGREED_PLAN))
            .map(|agreed| serde_json::from_value(agreed.clone()))
            .transpose()
            .map_err(|_| bad("The subscription plan recorded with this payment cannot be read"))
    }
}

/// The end of a period that starts at `start`; months keep the `anchor` day and clamp to the month's end.
pub fn advance(start: DateTime<Utc>, unit: &str, count: i32, anchor: u32) -> Result<DateTime<Utc>> {
    let count = u32::try_from(count).map_err(|_| bad("Invalid interval"))?;
    let next = match unit {
        "day" => start.checked_add_signed(Duration::days(count.into())),
        "week" => start.checked_add_signed(Duration::weeks(count.into())),
        "month" | "year" => {
            let months = if unit == "year" { count * 12 } else { count };
            let date = start.date_naive();
            let first = NaiveDate::from_ymd_opt(date.year(), date.month(), 1)
                .and_then(|d| d.checked_add_months(Months::new(months)));
            first.and_then(|f| {
                let last = last_day(f.year(), f.month());
                f.with_day(anchor.clamp(1, 31).min(last))
                    .map(|d| d.and_time(start.time()).and_utc())
            })
        }
        _ => None,
    };
    next.filter(|n| *n > start)
        .ok_or(bad("Invalid subscription interval"))
}

fn last_day(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt()).map_or(28, |d| d.day())
}

/// When the next charge of a declined cycle is due: the `attempts`-th retry day, or `None` once the schedule is spent.
pub fn retry_at(now: DateTime<Utc>, retry_days: &[i32], attempts: i32) -> Option<DateTime<Utc>> {
    let index = usize::try_from(attempts).ok()?.checked_sub(1)?;
    let days = *retry_days.get(index)?;
    now.checked_add_signed(Duration::days(days.into()))
}

/// What the payment ledger says about the attempt that charges a cycle.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Outcome {
    /// Captured or authorized: the cycle is paid.
    Paid,
    /// The provider asks for customer authentication (SCA) before charging.
    ActionRequired,
    /// Declined without funds.
    Declined,
    /// Still pending at the provider.
    Pending,
}

/// The cycle outcome of an attempt state; an uncertain or pending charge stays pending, never declined.
pub fn outcome(state: &str, authentication_required: bool) -> Outcome {
    match state {
        "captured" | "authorized" | "partially_captured" | "partially_refunded" | "refunded" => {
            Outcome::Paid
        }
        "cancelled" | "expired" => Outcome::Declined,
        "ready" if authentication_required => Outcome::ActionRequired,
        _ => Outcome::Pending,
    }
}

/// The subscription state after a cycle's charge was declined and the schedule is spent.
pub fn exhausted(plan_final: &str) -> &'static str {
    if plan_final == "unpaid" {
        "unpaid"
    } else {
        "cancelled"
    }
}

/// The state a merchant or customer command leads to; `cancel` with `at_period_end` keeps the subscription running until then.
pub fn command(status: &str, op: &str, at_period_end: bool) -> Result<&'static str> {
    let next = match (op, status) {
        ("cancel", "cancelled") => return Err(conflict("Subscription already cancelled")),
        ("cancel", _) if at_period_end && ["trialing", "active"].contains(&status) => "active",
        ("cancel", _) => "cancelled",
        ("pause", "active" | "trialing") => "paused",
        ("resume", "paused") => "active",
        _ => return Err(conflict("Subscription cannot do this in its current state")),
    };
    Ok(if op == "cancel" && at_period_end && status == "trialing" {
        "trialing"
    } else {
        next
    })
}

/// Decline codes a provider may report; anything else is `other`.
pub const DECLINES: [&str; 7] = [
    "insufficient_funds",
    "card_declined",
    "expired_card",
    "authentication_required",
    "processing_error",
    "do_not_honor",
    "other",
];

/// The normalized decline code of a provider answer.
pub fn decline(code: Option<&str>) -> &'static str {
    code.and_then(|c| DECLINES.iter().find(|d| **d == c).copied())
        .unwrap_or("other")
}

/// How a subscription cycle outcome drives its linked entitlement module (C03).
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementDirective {
    /// Payment settled or trial active: grant or renew the linked entitlement.
    Renew,
    /// Payment declined or subscription paused: suspend without erasing history.
    Suspend,
    /// Subscription cancelled or exhausted: revoke entitlement access.
    Revoke,
    /// Payment still pending / SCA in progress: preserve current entitlement state.
    NoChange,
}

/// Deterministic rule linking subscription status + payment cycle outcome to entitlement validity (C03).
pub fn entitlement_directive(status: &str, cycle: Outcome) -> EntitlementDirective {
    match (status, cycle) {
        ("cancelled" | "unpaid", _) => EntitlementDirective::Revoke,
        ("paused", _) => EntitlementDirective::Suspend,
        ("active" | "trialing", Outcome::Paid) => EntitlementDirective::Renew,
        (_, Outcome::Declined) => EntitlementDirective::Suspend,
        (_, Outcome::Pending | Outcome::ActionRequired) => EntitlementDirective::NoChange,
        _ => EntitlementDirective::NoChange,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn months_keep_the_anchor_day_and_clamp_to_the_month_end() {
        let jan31 = at("2026-01-31T09:00:00Z");
        let feb = advance(jan31, "month", 1, 31).unwrap();
        assert_eq!(feb, at("2026-02-28T09:00:00Z"));
        assert_eq!(
            advance(feb, "month", 1, 31).unwrap(),
            at("2026-03-31T09:00:00Z")
        );
        assert_eq!(
            advance(at("2028-02-29T00:00:00Z"), "year", 1, 29).unwrap(),
            at("2029-02-28T00:00:00Z")
        );
        assert_eq!(
            advance(jan31, "week", 2, 31).unwrap(),
            at("2026-02-14T09:00:00Z")
        );
        assert!(advance(jan31, "fortnight", 1, 31).is_err());
        assert!(advance(jan31, "day", 0, 31).is_err());
    }

    #[test]
    fn dunning_follows_the_plan_schedule_and_then_stops() {
        let now = at("2026-11-29T00:00:00Z");
        assert_eq!(retry_at(now, &[1, 3], 1), Some(at("2026-11-30T00:00:00Z")));
        assert_eq!(retry_at(now, &[1, 3], 2), Some(at("2026-12-02T00:00:00Z")));
        assert_eq!(retry_at(now, &[1, 3], 3), None);
        assert_eq!(retry_at(now, &[1, 3], 0), None);
        assert_eq!(exhausted("unpaid"), "unpaid");
        assert_eq!(exhausted("cancelled"), "cancelled");
    }

    #[test]
    fn only_the_ledger_marks_a_cycle_paid() {
        assert_eq!(outcome("captured", false), Outcome::Paid);
        assert_eq!(outcome("ready", true), Outcome::ActionRequired);
        assert_eq!(outcome("ready", false), Outcome::Pending);
        assert_eq!(outcome("cancelled", false), Outcome::Declined);
        assert_eq!(outcome("pending", false), Outcome::Pending);
        assert_eq!(decline(Some("insufficient_funds")), "insufficient_funds");
        assert_eq!(decline(Some("<script>")), "other");
    }

    #[test]
    fn commands_respect_the_state() {
        assert_eq!(command("active", "pause", false).unwrap(), "paused");
        assert_eq!(command("paused", "resume", false).unwrap(), "active");
        assert_eq!(command("active", "cancel", true).unwrap(), "active");
        assert_eq!(command("trialing", "cancel", true).unwrap(), "trialing");
        assert_eq!(command("past_due", "cancel", false).unwrap(), "cancelled");
        assert!(command("cancelled", "cancel", false).is_err());
        assert!(command("past_due", "pause", false).is_err());
        assert!(command("active", "resume", false).is_err());
    }

    #[test]
    fn plans_are_bounded() {
        let mut p: Plan =
            serde_json::from_value(serde_json::json!({"intervalUnit":"month"})).unwrap();
        assert!(p.validate().is_ok());
        assert_eq!(p.retry_days, vec![1, 3, 5, 7]);
        p.retry_days = vec![0];
        assert!(p.validate().is_err());
        p.retry_days = vec![2];
        p.interval_count = 37;
        assert!(p.validate().is_err());
    }

    #[test]
    fn a_payment_states_the_agreed_plan_that_there_was_none_or_nothing() {
        let plan: Plan =
            serde_json::from_value(serde_json::json!({"intervalUnit":"month","trialDays":7}))
                .unwrap();
        let agreed = AgreedPlan {
            product_id: "box".into(),
            plan,
        };
        let taken = |funding: Value| serde_json::json!({ "funding": funding });
        let recorded = |context: Value| AgreedPlan::recorded(&context).unwrap();
        assert_eq!(
            recorded(taken(serde_json::json!({"agreedPlan":&agreed}))),
            Some(Some(agreed))
        );
        assert_eq!(
            recorded(taken(serde_json::json!({ "agreedPlan": null }))),
            Some(None)
        );
        assert_eq!(recorded(taken(serde_json::json!({"save":true}))), None);
        assert_eq!(recorded(Value::Null), None);
        assert!(
            AgreedPlan::recorded(&taken(
                serde_json::json!({"agreedPlan":{"productId":"box"}})
            ))
            .is_err()
        );
    }

    #[test]
    fn entitlement_directive_tracks_subscription_payment_and_cancellation() {
        assert_eq!(
            entitlement_directive("active", Outcome::Paid),
            EntitlementDirective::Renew
        );
        assert_eq!(
            entitlement_directive("active", Outcome::Declined),
            EntitlementDirective::Suspend
        );
        assert_eq!(
            entitlement_directive("active", Outcome::Pending),
            EntitlementDirective::NoChange
        );
        assert_eq!(
            entitlement_directive("paused", Outcome::Paid),
            EntitlementDirective::Suspend
        );
        assert_eq!(
            entitlement_directive("cancelled", Outcome::Paid),
            EntitlementDirective::Revoke
        );
    }
}
