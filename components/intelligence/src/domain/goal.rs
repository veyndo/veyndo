//! A merchant's goal, free of I/O: what is measured, the limits that must hold, the budget its kernel mandate gets, the deadline, and the judgement whether observed orders break a limit.
use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use veyndo_core::{Result, bad};

/// Basis points of a whole.
const WHOLE: i64 = 10_000;
/// The largest amount a goal may put at stake, in minor units.
const MAX_MINOR: i64 = 1_000_000_000_000;
/// A deadline lies at most this many days ahead.
const MAX_DAYS: u64 = 730;

/// What an experiment of the goal compares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Measure {
    /// Captured payments minus refunds of a visitor's cart.
    #[default]
    NetRevenue,
    /// Whether a visitor's cart ended in a paid order that was not fully refunded.
    PaidOrders,
}

/// The limits that must hold while an experiment runs and after a layout was published.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    /// Refunded share of the captured amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_rate_max_bps: Option<i64>,
    /// Orders whose payment was closed without a capture, as a share of all orders with a decided payment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_checkouts_max_bps: Option<i64>,
    /// Net sales minus unit costs, as a share of net sales; needs unit costs in the shop's price guardrails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_min_bps: Option<i64>,
    /// A share is judged once it rests on this many orders.
    #[serde(default = "minimum_orders")]
    pub minimum_orders: i64,
}

fn minimum_orders() -> i64 {
    20
}

/// What the merchant is ready to risk: the ceiling of the goal's mandate and the amount every step reserves from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    /// The ceiling of the mandate.
    pub total_minor: i64,
    /// What one start or one publication reserves, and what the tested layout may fall short before it is stopped.
    pub step_minor: i64,
    /// The currency the goal is measured and limited in.
    pub currency: String,
}

/// A goal as the merchant stated it. It never changes; it is closed and replaced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Goal {
    /// The merchant's own words.
    pub title: String,
    /// The sales channel it holds for.
    pub channel: String,
    /// What improves.
    #[serde(default)]
    pub measure: Measure,
    /// What must not get worse.
    pub limits: Limits,
    /// What may be risked.
    pub budget: Budget,
    /// The last day, in UTC.
    pub deadline: NaiveDate,
    /// How long a published layout is watched.
    #[serde(default = "watch_days")]
    pub watch_days: i64,
}

fn watch_days() -> i64 {
    7
}

impl Goal {
    /// The moment the goal ends: the end of its last day in UTC.
    pub fn ends_at(&self) -> DateTime<Utc> {
        self.deadline
            .checked_add_days(Days::new(1))
            .unwrap_or(self.deadline)
            .and_time(NaiveTime::MIN)
            .and_utc()
    }

    /// Bounds of a goal; `today` is the current day in UTC.
    pub fn validate(&self, today: NaiveDate) -> Result<()> {
        let share = |value: Option<i64>| value.is_none_or(|bps| (0..=WHOLE).contains(&bps));
        let limits = &self.limits;
        if self.title.trim().is_empty()
            || self.title.len() > 600
            || self.title.contains('\0')
            || self.channel.is_empty()
        {
            return Err(bad(
                "A goal needs its own words (at most 600 bytes) and a sales channel",
            ));
        }
        if limits.refund_rate_max_bps.is_none()
            && limits.failed_checkouts_max_bps.is_none()
            && limits.margin_min_bps.is_none()
        {
            return Err(bad(
                "A goal needs at least one limit: refund rate, failed checkouts or margin",
            ));
        }
        if !share(limits.refund_rate_max_bps)
            || !share(limits.failed_checkouts_max_bps)
            || !share(limits.margin_min_bps)
            || !(5..=1000).contains(&limits.minimum_orders)
        {
            return Err(bad(
                "Limits are shares of 0 to 10000 basis points, judged from 5 to 1000 orders on",
            ));
        }
        let budget = &self.budget;
        if !(1..=MAX_MINOR).contains(&budget.total_minor)
            || !(1..=budget.total_minor).contains(&budget.step_minor)
        {
            return Err(bad(
                "A budget needs a positive total and a positive amount per step within it",
            ));
        }
        veyndo_pricing::types::currency::scale(&budget.currency)
            .ok_or(bad("Unsupported goal currency"))?;
        let last = today
            .checked_add_days(Days::new(MAX_DAYS))
            .unwrap_or(NaiveDate::MAX);
        if self.deadline < today || self.deadline > last {
            return Err(bad(
                "The deadline is a day from today up to two years ahead",
            ));
        }
        if !(1..=30).contains(&self.watch_days) {
            return Err(bad("A published layout is watched for 1 to 30 days"));
        }
        Ok(())
    }
}

/// What a planner has to know to turn a merchant's sentence into a goal; a relative deadline counts from `today`.
pub fn guidance(today: NaiveDate) -> String {
    format!(
        "When the merchant says what should improve, one limit that must hold, how much may be risked and until when, the \
         proposal must carry exactly one step in operations, because the merchant approves the step and not the summary: \
         {{\"name\":\"knowledge.goal.create\",\"label\":\"…\",\"arguments_json\":\"{{\\\"goal\\\":{{…}}}}\"}}. \
         One limit is enough. It is not a tool to call, it needs no private workspace, so propose it in the live shop too, \
         and it changes no product, price or layout. title keeps the merchant's own words. More orders or buyers is measure \
         paidOrders, more revenue is netRevenue. Shares are basis points, one percent is 100; amounts are minor units, one \
         euro is 100. Leave out channel unless the merchant named a sales channel, and leave out every other field that was \
         not said and is not required. When the merchant named no amount at risk, no limit or no deadline, the proposal \
         carries no step and the summary asks for it; never fill in a usual value. \
         Today is {today}."
    )
}

/// What the orders of one group of visitors show, in minor units of the goal's currency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Figures {
    /// Visitors' carts in the group; zero when the group is every order of a channel.
    pub units: i64,
    /// Orders with a captured payment.
    pub paid_orders: i64,
    /// Orders whose payments were all closed without a capture.
    pub failed_checkouts: i64,
    /// Captured payments.
    pub captured_minor: i64,
    /// Refunds of these payments.
    pub refunded_minor: i64,
    /// Net sales of the lines with a known unit cost.
    pub costed_net_minor: i64,
    /// The unit costs of these lines.
    pub cost_minor: i64,
}

impl Figures {
    fn net(&self) -> i128 {
        i128::from(self.captured_minor) - i128::from(self.refunded_minor)
    }
}

/// Which limit was judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Limit {
    /// The refunded share.
    RefundRate,
    /// The share of closed payments.
    FailedCheckouts,
    /// The margin after unit costs.
    Margin,
    /// The shortfall against the current layout, compared with the amount the step reserved.
    Budget,
}

/// One limit against what was observed. Shares are in basis points, the budget is in minor units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// The limit.
    pub limit: Limit,
    /// What the merchant allowed.
    pub allowed: i64,
    /// What the orders show; none without any order it could rest on.
    pub observed: Option<i64>,
    /// The number of orders the observation rests on.
    pub base: i64,
    /// Whether the observation rests on enough orders to act on it.
    pub judged: bool,
    /// Whether the limit is broken.
    pub broken: bool,
}

/// A share in basis points, rounded half up; none without a whole.
fn bps(part: i128, whole: i128) -> Option<i64> {
    let value = (part * i128::from(WHOLE) * 2 + whole) / (whole * 2).max(1);
    (whole > 0).then(|| i64::try_from(value).unwrap_or(i64::MAX))
}

/// Every limit of the goal against the tested group, and against the control group for the budget.
///
/// A limit is compared exactly, not through its rounded share. A publication has no control group any more, so its
/// watch checks the merchant's limits only.
pub fn checks(
    limits: &Limits,
    step_minor: i64,
    tested: &Figures,
    control: Option<&Figures>,
) -> Vec<Check> {
    let mut out = Vec::new();
    let enough = |base: i64| base >= limits.minimum_orders;
    let above = |part: i128, whole: i128, allowed: i64| {
        part * i128::from(WHOLE) > whole * i128::from(allowed)
    };
    if let Some(allowed) = limits.refund_rate_max_bps {
        let (part, whole) = (tested.refunded_minor.into(), tested.captured_minor.into());
        let judged = enough(tested.paid_orders) && whole > 0;
        out.push(Check {
            limit: Limit::RefundRate,
            allowed,
            observed: bps(part, whole),
            base: tested.paid_orders,
            judged,
            broken: judged && above(part, whole, allowed),
        });
    }
    if let Some(allowed) = limits.failed_checkouts_max_bps {
        let base = tested.paid_orders + tested.failed_checkouts;
        let (part, whole) = (tested.failed_checkouts.into(), base.into());
        out.push(Check {
            limit: Limit::FailedCheckouts,
            allowed,
            observed: bps(part, whole),
            base,
            judged: enough(base),
            broken: enough(base) && above(part, whole, allowed),
        });
    }
    if let Some(allowed) = limits.margin_min_bps {
        let whole = i128::from(tested.costed_net_minor);
        let margin = whole - i128::from(tested.cost_minor);
        let judged = enough(tested.paid_orders) && whole > 0;
        out.push(Check {
            limit: Limit::Margin,
            allowed,
            observed: (whole > 0).then(|| {
                let share = margin * i128::from(WHOLE) / whole;
                i64::try_from(share).unwrap_or(i64::MIN)
            }),
            base: tested.paid_orders,
            judged,
            broken: judged && margin * i128::from(WHOLE) < whole * i128::from(allowed),
        });
    }
    if let Some(control) = control {
        // What the tested group would have brought with the control group's average per visitor, minus what it brought.
        let units = i128::from(control.units);
        let short = control.net() * i128::from(tested.units) - tested.net() * units;
        let judged = enough(control.paid_orders) && units > 0 && tested.units > 0;
        out.push(Check {
            limit: Limit::Budget,
            allowed: step_minor,
            observed: (units > 0 && tested.units > 0)
                .then(|| i64::try_from(short.max(0) / units).unwrap_or(i64::MAX)),
            base: control.paid_orders,
            judged,
            broken: judged && short > i128::from(step_minor) * units,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn goal() -> Value {
        json!({"title":"More revenue without more returns","channel":"default","measure":"netRevenue",
            "limits":{"refundRateMaxBps":1000,"failedCheckoutsMaxBps":2000,"marginMinBps":3000,"minimumOrders":10},
            "budget":{"totalMinor":50000,"stepMinor":20000,"currency":"EUR"},"deadline":"2027-03-31","watchDays":7})
    }
    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }
    fn stated(v: Value) -> Result<Goal> {
        let goal: Goal = serde_json::from_value(v).map_err(|_| bad("shape"))?;
        goal.validate(day("2027-01-01"))?;
        Ok(goal)
    }
    fn limits() -> Limits {
        stated(goal()).unwrap().limits
    }
    fn broken(checks: &[Check]) -> Vec<Limit> {
        checks
            .iter()
            .filter(|c| c.broken)
            .map(|c| c.limit)
            .collect()
    }

    #[test]
    fn a_goal_ends_with_its_last_day() {
        let goal = stated(goal()).unwrap();
        assert_eq!(goal.ends_at().to_rfc3339(), "2027-04-01T00:00:00+00:00");
        assert_eq!(goal.measure, Measure::NetRevenue);
    }

    #[test]
    fn a_goal_without_a_limit_a_budget_or_a_future_deadline_is_refused() {
        for (path, value) in [
            ("/title", json!(" ")),
            ("/title", json!("a\0b")),
            ("/limits", json!({})),
            ("/limits/refundRateMaxBps", json!(10001)),
            ("/limits/marginMinBps", json!(-1)),
            ("/limits/minimumOrders", json!(4)),
            ("/limits/satisfaction", json!(5)),
            ("/budget/totalMinor", json!(0)),
            ("/budget/stepMinor", json!(50001)),
            ("/budget/currency", json!("ZZZ")),
            ("/deadline", json!("2026-12-31")),
            ("/deadline", json!("2029-06-01")),
            ("/watchDays", json!(0)),
            ("/measure", json!("clicks")),
            ("/priceMinor", json!(100)),
        ] {
            let mut changed = goal();
            let (parent, key) = path.rsplit_once('/').unwrap();
            changed.pointer_mut(parent).unwrap()[key] = value;
            assert!(stated(changed).is_err(), "{path}");
        }
    }

    #[test]
    fn a_share_is_judged_from_the_stated_number_of_orders_on() {
        let few = Figures {
            paid_orders: 9,
            captured_minor: 9000,
            refunded_minor: 9000,
            ..Figures::default()
        };
        assert!(broken(&checks(&limits(), 1, &few, None)).is_empty());
        let enough = Figures {
            paid_orders: 10,
            captured_minor: 10000,
            refunded_minor: 1001,
            costed_net_minor: 0,
            ..few
        };
        let judged = checks(&limits(), 1, &enough, None);
        assert_eq!(broken(&judged), [Limit::RefundRate]);
        // The shown share is rounded, the comparison is not.
        assert_eq!(judged[0].observed, Some(1001));
        let at_the_limit = Figures {
            refunded_minor: 1000,
            ..enough
        };
        assert!(broken(&checks(&limits(), 1, &at_the_limit, None)).is_empty());
        let hair = Figures {
            captured_minor: 1_000_000,
            refunded_minor: 100_001,
            ..enough
        };
        let judged = checks(&limits(), 1, &hair, None);
        assert_eq!((judged[0].observed, judged[0].broken), (Some(1000), true));
    }

    #[test]
    fn failed_checkouts_and_margin_have_their_own_base() {
        let failing = Figures {
            paid_orders: 7,
            failed_checkouts: 3,
            captured_minor: 7000,
            ..Figures::default()
        };
        assert_eq!(
            broken(&checks(&limits(), 1, &failing, None)),
            [Limit::FailedCheckouts]
        );
        let thin = Figures {
            paid_orders: 10,
            captured_minor: 11900,
            costed_net_minor: 10000,
            cost_minor: 7001,
            ..Figures::default()
        };
        assert_eq!(broken(&checks(&limits(), 1, &thin, None)), [Limit::Margin]);
        let uncosted = Figures {
            costed_net_minor: 0,
            cost_minor: 0,
            ..thin
        };
        let judged = checks(&limits(), 1, &uncosted, None);
        assert!(broken(&judged).is_empty() && !judged[2].judged && judged[2].observed.is_none());
    }

    #[test]
    fn the_tested_layout_may_fall_short_by_the_amount_of_its_step_only() {
        let control = Figures {
            units: 20,
            paid_orders: 10,
            captured_minor: 10000,
            ..Figures::default()
        };
        let tested = Figures {
            units: 10,
            ..Figures::default()
        };
        // Ten visitors would have brought 5000 with the current layout.
        let judged = checks(&limits(), 5000, &tested, Some(&control));
        assert_eq!((judged[3].observed, judged[3].broken), (Some(5000), false));
        assert_eq!(
            broken(&checks(&limits(), 4999, &tested, Some(&control))),
            [Limit::Budget]
        );
        let young = Figures {
            paid_orders: 9,
            ..control
        };
        assert!(broken(&checks(&limits(), 1, &tested, Some(&young))).is_empty());
        // A watched publication has no control group.
        assert!(
            checks(&limits(), 1, &tested, None)
                .iter()
                .all(|c| c.limit != Limit::Budget)
        );
        let better = Figures {
            units: 10,
            paid_orders: 10,
            captured_minor: 10000,
            ..Figures::default()
        };
        assert_eq!(
            checks(&limits(), 1, &better, Some(&control))[3].observed,
            Some(0)
        );
    }
}
