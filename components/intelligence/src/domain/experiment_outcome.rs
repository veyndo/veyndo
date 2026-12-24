//! What an experiment ended in, free of I/O: exactly one of improved, taken back or not provable, from the final readout and from what happened to the experiment beside it.
use super::goal::{Check, Measure};
use serde::{Deserialize, Serialize};

/// What happened to an experiment beside its preregistered design and its readout.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Course {
    /// The shop's layout setting when the run started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// A limit broke during the run; the run stopped and everyone gets the control arm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stop>,
    /// The proved layout was published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<Publication>,
    /// The watch of a published layout is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched: Option<Watched>,
    /// A publication that did not start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
}

/// A run a broken limit stopped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    /// The broken limit with what was observed.
    pub check: Check,
    /// When.
    pub at: String,
    /// The shop's layout setting at that moment; a later manual change of it wins over the control arm.
    pub layout: String,
}

/// A published layout and the state it replaced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    /// The shop's layout setting before.
    pub before: String,
    /// The published setting.
    pub after: String,
    /// When.
    pub at: String,
    /// Until when the goal's limits are watched.
    pub until: String,
    /// Who published it: a person, or the worker under the merchant's approved automation.
    pub actor: String,
}

/// How the watch of a published layout ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watched {
    /// When.
    pub at: String,
    /// The limit that ended it; none when the watch ran to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// Whether the state before was restored.
    pub restored: bool,
    /// Whether the shop no longer carried the published layout: a later change by a person stays as it is.
    pub changed_since: bool,
}

/// Why a proved layout was not published.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RefusalReason {
    /// The goal's budget does not cover the step.
    Budget,
    /// Another person has to approve the step.
    Approval,
    /// The goal is closed or its deadline has passed.
    GoalClosed,
    /// The merchant changed the layout while the experiment ran.
    LayoutChanged,
}

/// A publication that did not start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    /// Why.
    pub reason: RefusalReason,
    /// When.
    pub at: String,
}

/// The three ways an experiment ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// The final readout proves an improvement and nothing took it back.
    Improved,
    /// A limit of the goal broke.
    TakenBack,
    /// Neither: the data do not show an improvement.
    NotProvable,
}

/// Why it ended that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The lower bound of the interval lies above zero.
    Proved,
    /// A limit broke during the run.
    LimitBroken,
    /// A limit broke while the published layout was watched.
    LimitBrokenAfterPublication,
    /// The run was stopped before its fixed end.
    StoppedEarly,
    /// The measurement comes from a private sandbox.
    Simulated,
    /// Visitors withdrew their consent, so the groups are incomplete.
    ConsentWithdrawn,
    /// Orders of the groups were paid in another currency.
    MixedCurrency,
    /// A group has fewer visitors than preregistered.
    TooFewUnits,
    /// The interval includes zero.
    NoDifference,
}

/// The end of an experiment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// One of three.
    pub result: Verdict,
    /// Why.
    pub reason: Reason,
}

/// Where an experiment without an outcome stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Registered, not started.
    Draft,
    /// Visitors are still assigned.
    Running,
    /// Refunds may still arrive.
    Settling,
    /// The proved layout is published and its limits are watched.
    Watching,
}

/// The facts an outcome follows from.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    /// `draft`, `running`, `stopped` or `completed`.
    pub state: &'a str,
    /// Whether the settlement period is over.
    pub settled: bool,
    /// Whether the final readout proves an improvement.
    pub proved: bool,
    /// Whether both groups reached the preregistered number of visitors.
    pub minimum_met: bool,
    /// Whether visitors withdrew their consent.
    pub withdrawn: bool,
    /// Whether another currency was paid.
    pub mixed_currency: bool,
    /// Whether the shop is a private sandbox.
    pub simulated: bool,
    /// What happened beside the readout.
    pub course: &'a Course,
}

/// The one outcome of an experiment, or the phase it is still in.
///
/// A broken limit comes first: it is a safety rule, so what the readout would show no longer matters. A run that was
/// stopped early never proves anything, and neither does a measurement of a private sandbox.
pub fn outcome(f: &Facts<'_>) -> Result<Outcome, Phase> {
    let end = |result, reason| Ok(Outcome { result, reason });
    let unproved = |reason| end(Verdict::NotProvable, reason);
    if f.course.stopped.is_some() {
        return end(Verdict::TakenBack, Reason::LimitBroken);
    }
    if f.course.watched.as_ref().is_some_and(|w| w.check.is_some()) {
        return end(Verdict::TakenBack, Reason::LimitBrokenAfterPublication);
    }
    match f.state {
        "draft" => return Err(Phase::Draft),
        "stopped" => return unproved(Reason::StoppedEarly),
        _ if !f.settled && f.state == "running" => return Err(Phase::Running),
        _ if !f.settled => return Err(Phase::Settling),
        _ => {}
    }
    if f.simulated {
        unproved(Reason::Simulated)
    } else if f.withdrawn {
        unproved(Reason::ConsentWithdrawn)
    } else if f.mixed_currency {
        unproved(Reason::MixedCurrency)
    } else if !f.minimum_met {
        unproved(Reason::TooFewUnits)
    } else if !f.proved {
        unproved(Reason::NoDifference)
    } else if f.course.published.is_some() && f.course.watched.is_none() {
        Err(Phase::Watching)
    } else {
        end(Verdict::Improved, Reason::Proved)
    }
}

/// What the interval rests on, as codes the Studio words in every language.
pub fn assumptions(measure: Measure) -> Vec<&'static str> {
    let mut out = vec![
        "independentVisitors",
        "consentingVisitorsOnly",
        "fixedEnd",
        "recordedRefundsOnly",
    ];
    if measure == Measure::NetRevenue {
        out.push("cappedAmounts");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::goal::Limit;
    use super::*;

    fn check() -> Check {
        Check {
            limit: Limit::RefundRate,
            allowed: 1000,
            observed: Some(2000),
            base: 20,
            judged: true,
            broken: true,
        }
    }
    fn stop() -> Option<Stop> {
        Some(Stop {
            check: check(),
            at: "t".into(),
            layout: "balanced".into(),
        })
    }
    fn published() -> Option<Publication> {
        Some(Publication {
            before: "discovery".into(),
            after: "comparison".into(),
            at: "t".into(),
            until: "u".into(),
            actor: "a".into(),
        })
    }
    fn watched(check: Option<Check>) -> Option<Watched> {
        Some(Watched {
            at: "v".into(),
            restored: check.is_some(),
            changed_since: false,
            check,
        })
    }
    fn proved(course: &Course) -> Facts<'_> {
        Facts {
            state: "completed",
            settled: true,
            proved: true,
            minimum_met: true,
            withdrawn: false,
            mixed_currency: false,
            simulated: false,
            course,
        }
    }

    #[test]
    fn only_a_settled_proof_of_real_payments_is_an_improvement() {
        let course = Course::default();
        let good = proved(&course);
        assert_eq!(
            outcome(&good),
            Ok(Outcome {
                result: Verdict::Improved,
                reason: Reason::Proved
            })
        );
        for (facts, reason) in [
            (
                Facts {
                    simulated: true,
                    ..good
                },
                Reason::Simulated,
            ),
            (
                Facts {
                    withdrawn: true,
                    ..good
                },
                Reason::ConsentWithdrawn,
            ),
            (
                Facts {
                    mixed_currency: true,
                    ..good
                },
                Reason::MixedCurrency,
            ),
            (
                Facts {
                    minimum_met: false,
                    ..good
                },
                Reason::TooFewUnits,
            ),
            (
                Facts {
                    proved: false,
                    ..good
                },
                Reason::NoDifference,
            ),
            (
                Facts {
                    state: "stopped",
                    ..good
                },
                Reason::StoppedEarly,
            ),
        ] {
            assert_eq!(
                outcome(&facts),
                Ok(Outcome {
                    result: Verdict::NotProvable,
                    reason
                })
            );
        }
        for (facts, phase) in [
            (
                Facts {
                    state: "draft",
                    settled: false,
                    ..good
                },
                Phase::Draft,
            ),
            (
                Facts {
                    state: "running",
                    settled: false,
                    ..good
                },
                Phase::Running,
            ),
            (
                Facts {
                    settled: false,
                    ..good
                },
                Phase::Settling,
            ),
        ] {
            assert_eq!(outcome(&facts), Err(phase));
        }
    }

    #[test]
    fn a_broken_limit_takes_back_whatever_the_readout_shows() {
        let course = Course {
            stopped: stop(),
            ..Course::default()
        };
        let facts = Facts {
            state: "stopped",
            ..proved(&course)
        };
        assert_eq!(
            outcome(&facts),
            Ok(Outcome {
                result: Verdict::TakenBack,
                reason: Reason::LimitBroken
            })
        );
        let course = Course {
            published: published(),
            watched: watched(Some(check())),
            ..Course::default()
        };
        assert_eq!(
            outcome(&proved(&course)),
            Ok(Outcome {
                result: Verdict::TakenBack,
                reason: Reason::LimitBrokenAfterPublication
            })
        );
    }

    #[test]
    fn a_published_layout_counts_only_after_its_watch() {
        let open = Course {
            published: published(),
            ..Course::default()
        };
        assert_eq!(outcome(&proved(&open)), Err(Phase::Watching));
        let over = Course {
            watched: watched(None),
            ..open
        };
        assert_eq!(
            outcome(&proved(&over)).map(|o| o.result),
            Ok(Verdict::Improved)
        );
    }

    #[test]
    fn a_course_reads_back_as_it_was_written() {
        let course = Course {
            stopped: stop(),
            published: published(),
            watched: watched(None),
            refused: None,
            layout: Some("balanced".into()),
        };
        let stored = serde_json::to_value(&course).unwrap();
        assert_eq!(serde_json::from_value::<Course>(stored).unwrap(), course);
        assert_eq!(
            serde_json::from_str::<Course>("{}").unwrap(),
            Course::default()
        );
    }
}
