//! Which observation of the shop a layout experiment could answer, free of I/O. Every signal carries its count, its base and its period; when none fits, the plan says why and proposes nothing.
use super::experiment_outcome::{Reason, Verdict};
use serde::{Deserialize, Serialize};

/// The run lengths a suggestion chooses from, in hours; the last one is the longest a design may have.
const RUNS: [i64; 3] = [168, 336, 720];
/// The bounds of the preregistered number of visitors per group.
const MINIMUM: i64 = 100;
const MINIMUM_MAX: i64 = 5000;

/// What the shop observed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignalKind {
    /// Visitors who looked at a product and put nothing in the cart.
    ViewsWithoutCart,
    /// Visitors who filled a cart and did not start the checkout.
    CartsWithoutCheckout,
    /// Orders whose payment was closed without a capture.
    FailedCheckouts,
    /// Visitors who asked a question about a product.
    Questions,
    /// Runs of synthetic customers that failed or were blocked.
    FailedScenarioRuns,
    /// Paid orders with a refund or a declared withdrawal.
    Returns,
}

/// One signal: `count` of `base` in the last `days` days.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    /// What was observed.
    pub kind: SignalKind,
    /// How often.
    pub count: i64,
    /// Out of how many.
    pub base: i64,
    /// In how many days.
    pub days: i64,
    /// Whether another listing layout could change it at all.
    pub layout: bool,
}

impl Signal {
    /// A counted signal.
    pub fn new(kind: SignalKind, count: i64, base: i64, days: i64) -> Self {
        Self {
            kind,
            count,
            base,
            days,
            layout: kind == SignalKind::ViewsWithoutCart,
        }
    }
}

/// An earlier result of the same shop for one pair of layouts, with the conditions it held under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Earlier {
    /// The experiment.
    pub experiment_id: String,
    /// Its control arm.
    pub control: String,
    /// Its tested arm.
    pub treatment: String,
    /// One of three results.
    pub result: Verdict,
    /// Why.
    pub reason: Reason,
    /// The preregistered visitors per group.
    pub minimum_per_arm: i64,
    /// The preregistered length.
    pub duration_hours: i64,
    /// The end of the period it was measured in.
    pub until: String,
}

/// Why a suggestion proposes a design or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    /// A signal a layout can change, with enough visitors to measure it.
    Fits,
    /// Nothing was observed in the period.
    NothingObserved,
    /// The observations have causes another layout does not change.
    NotLayout,
    /// Too few visitors to prove anything within the longest run.
    TooFewVisitors,
    /// This pair of layouts already has an answer under the same conditions.
    Answered,
    /// A run with the largest group and length did not decide it.
    Exhausted,
}

/// What a suggestion rests on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Why it proposes a design or none.
    pub fit: Fit,
    /// The signal the design answers; none when nothing fits.
    pub signal: Option<Signal>,
    /// The visitors per group a run needs.
    pub minimum_per_arm: i64,
    /// The run length in hours.
    pub duration_hours: i64,
    /// The visitors expected in both groups within that length, from the base of the signal.
    pub expected_visitors: i64,
    /// The latest earlier result under the same conditions, whether or not a signal fits.
    pub earlier: Option<Earlier>,
}

/// Chooses the signal, the group size and the length from what was counted and from what this shop already measured.
///
/// `earlier` holds the results of the same two layouts under the same conditions, newest first. A result that proves or
/// takes back a layout answers the pair; an undecided one makes the next run larger and longer.
pub fn plan(signals: &[Signal], earlier: &[Earlier]) -> Plan {
    let usable = earlier.iter().find(|e| {
        matches!(
            e.reason,
            Reason::Proved
                | Reason::LimitBroken
                | Reason::LimitBrokenAfterPublication
                | Reason::TooFewUnits
                | Reason::NoDifference
        )
    });
    let none = |fit, earlier: Option<&Earlier>| Plan {
        fit,
        signal: None,
        minimum_per_arm: MINIMUM,
        duration_hours: RUNS[0],
        expected_visitors: 0,
        earlier: earlier.cloned(),
    };
    if signals.iter().all(|s| s.count == 0) {
        return none(Fit::NothingObserved, usable);
    }
    let Some(signal) = signals.iter().find(|s| s.layout && s.count > 0) else {
        return none(Fit::NotLayout, usable);
    };
    let (mut minimum, mut shortest) = (MINIMUM, 0);
    if let Some(e) = usable {
        if e.result != Verdict::NotProvable {
            return none(Fit::Answered, Some(e));
        }
        let longest = RUNS[RUNS.len() - 1];
        if e.minimum_per_arm >= MINIMUM_MAX && e.duration_hours >= longest {
            return none(Fit::Exhausted, Some(e));
        }
        minimum = (e.minimum_per_arm * 2).clamp(MINIMUM, MINIMUM_MAX);
        shortest = RUNS
            .into_iter()
            .find(|hours| *hours > e.duration_hours)
            .unwrap_or(longest);
    }
    let within = |hours: i64| signal.base * hours / (signal.days.max(1) * 24);
    let duration = RUNS
        .into_iter()
        .filter(|hours| *hours >= shortest)
        .find(|hours| within(*hours) >= 2 * minimum);
    let longest = RUNS[RUNS.len() - 1];
    Plan {
        fit: if duration.is_some() {
            Fit::Fits
        } else {
            Fit::TooFewVisitors
        },
        signal: duration.map(|_| *signal),
        minimum_per_arm: minimum,
        duration_hours: duration.unwrap_or(longest),
        expected_visitors: within(duration.unwrap_or(longest)),
        earlier: usable.cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views(count: i64, base: i64) -> Signal {
        Signal::new(SignalKind::ViewsWithoutCart, count, base, 30)
    }
    fn earlier(
        result: Verdict,
        reason: Reason,
        minimum_per_arm: i64,
        duration_hours: i64,
    ) -> Earlier {
        Earlier {
            experiment_id: "e".into(),
            control: "discovery".into(),
            treatment: "comparison".into(),
            result,
            reason,
            minimum_per_arm,
            duration_hours,
            until: "2027-01-01".into(),
        }
    }

    #[test]
    fn a_plan_names_the_signal_and_the_shortest_run_that_can_prove_something() {
        let plan = plan(&[views(700, 1000)], &[]);
        assert_eq!(
            (plan.fit, plan.duration_hours, plan.minimum_per_arm),
            (Fit::Fits, 168, 100)
        );
        assert_eq!(plan.signal, Some(views(700, 1000)));
        assert_eq!(plan.expected_visitors, 233);
        assert_eq!(super::plan(&[views(1, 500)], &[]).duration_hours, 336);
        assert_eq!(super::plan(&[views(1, 200)], &[]).duration_hours, 720);
    }

    #[test]
    fn nothing_fits_without_a_cause_a_layout_can_change_or_without_visitors() {
        let nothing = [views(0, 5000), Signal::new(SignalKind::Returns, 0, 10, 30)];
        assert_eq!(plan(&nothing, &[]).fit, Fit::NothingObserved);
        let elsewhere = [
            views(0, 5000),
            Signal::new(SignalKind::FailedCheckouts, 40, 50, 30),
        ];
        let plan = plan(&elsewhere, &[]);
        assert_eq!((plan.fit, plan.signal), (Fit::NotLayout, None));
        let few = super::plan(&[views(150, 199)], &[]);
        assert_eq!(
            (few.fit, few.signal, few.expected_visitors),
            (Fit::TooFewVisitors, None, 199)
        );
    }

    #[test]
    fn a_decided_pair_is_not_proposed_again() {
        for (result, reason) in [
            (Verdict::Improved, Reason::Proved),
            (Verdict::TakenBack, Reason::LimitBroken),
            (Verdict::TakenBack, Reason::LimitBrokenAfterPublication),
        ] {
            let plan = plan(&[views(700, 90000)], &[earlier(result, reason, 100, 168)]);
            assert_eq!((plan.fit, plan.signal), (Fit::Answered, None), "{reason:?}");
            assert!(plan.earlier.is_some());
        }
    }

    #[test]
    fn an_undecided_pair_gets_a_larger_and_longer_run_until_the_bounds() {
        let undecided = |minimum, hours| {
            [earlier(
                Verdict::NotProvable,
                Reason::NoDifference,
                minimum,
                hours,
            )]
        };
        let next = plan(&[views(700, 90000)], &undecided(100, 168));
        assert_eq!(
            (next.fit, next.minimum_per_arm, next.duration_hours),
            (Fit::Fits, 200, 336)
        );
        assert_eq!(
            plan(&[views(700, 90000)], &undecided(5000, 720)).fit,
            Fit::Exhausted
        );
        assert_eq!(
            plan(&[views(700, 900)], &undecided(400, 168)).fit,
            Fit::TooFewVisitors
        );
    }

    #[test]
    fn a_run_that_could_not_measure_anything_teaches_nothing() {
        for reason in [
            Reason::Simulated,
            Reason::StoppedEarly,
            Reason::ConsentWithdrawn,
            Reason::MixedCurrency,
        ] {
            let plan = plan(
                &[views(700, 90000)],
                &[earlier(Verdict::NotProvable, reason, 100, 168)],
            );
            assert_eq!((plan.fit, plan.earlier), (Fit::Fits, None), "{reason:?}");
        }
    }
}
