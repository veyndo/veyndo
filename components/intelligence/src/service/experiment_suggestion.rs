//! The suggestion of the next experiment: the counted signals of the shop, what it already measured under the same conditions, and a prefilled design only when one signal fits. Nothing is saved and no model is called.
use crate::domain::experiment_model::{Automation, Design};
use crate::domain::experiment_outcome::Outcome;
use crate::domain::goal::{Goal, Measure};
use crate::domain::signals::{Earlier, Fit, Plan, plan};
use crate::ports::budgets;
use crate::store::experiments::{payment_size, remembered, running};
use crate::store::goals;
use crate::store::personalization::layout;
use crate::store::signals::{Window, count};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::channel;
use veyndo_core::store::environments::parent;
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_pricing::types::currency::scale;
use veyndo_shop::Settings;
use veyndo_shop::service::read_cache::settings;
use veyndo_shop::types::legal::version;

/// The period a suggestion looks back.
const DAYS: i32 = 30;
/// The settlement period of a suggested design; the shortest a design may have.
const SETTLEMENT_DAYS: i64 = 14;

/// The JSON fields `suggest` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SuggestInput {
    #[serde(deserialize_with = "lenient")]
    goal_id: Option<String>,
}

/// The goal a suggestion is for, with what its budget still covers.
struct Wanted {
    goal: Goal,
    open: bool,
    covered: bool,
}

/// The next experiment for the shop, or for one of its goals.
pub async fn suggest(a: &State, t: &str, h: &RequestContext, v: &Value) -> Result<Value> {
    let input: SuggestInput = view(v);
    let wanted = match input.goal_id.as_deref() {
        Some(id) => Some(wanted(a, t, id).await?),
        None => None,
    };
    let channel = wanted.as_ref().map_or(channel(h), |w| &w.goal.channel);
    let measure = wanted
        .as_ref()
        .map_or(Measure::default(), |w| w.goal.measure);
    let (settings, _) = settings(a, t, channel).await?;
    let currency = match &wanted {
        Some(w) => w.goal.budget.currency.clone(),
        None => shop_currency(&settings)?,
    };
    let policy = &settings.legal.behavior_analytics;
    let analytics = policy.enabled && settings.legal.purposes.get("analytics") == Some(&true);
    let policy_version = if analytics {
        version(&settings.legal)
    } else {
        String::new()
    };
    let window = Window {
        channel,
        days: DAYS,
        visitor_days: DAYS.min(policy.retention_days as i32),
        policy: &policy_version,
        simulated: parent(a, t).await?.is_some(),
        actor: budgets()?.holder(h),
    };
    let signals = count(a, t, &window).await?;
    let mode = layout(&a.db, t).await?;
    let (control, treatment) = if mode == "comparison" {
        ("comparison", "discovery")
    } else {
        ("discovery", "comparison")
    };
    let same = Same {
        currency: &currency,
        measure,
        pair: [control, treatment],
    };
    let earlier = remembered(&a.db, t, channel)
        .await?
        .iter()
        .filter_map(|data| same.earlier(data))
        .collect::<Vec<_>>();
    let plan = plan(&signals, &earlier);
    let payments = payment_size(&a.db, t, &currency).await?;
    let ends_in_time = wanted.as_ref().is_none_or(|w| {
        let needed =
            chrono::Duration::hours(plan.duration_hours) + chrono::Duration::days(SETTLEMENT_DAYS);
        chrono::Utc::now() + needed <= w.goal.ends_at()
    });
    let startable = wanted.as_ref().is_none_or(|w| w.open && w.covered) && ends_in_time;
    let warnings: Vec<&str> = [
        (!analytics, "analytics_off"),
        (payments.payments == 0, "no_live_payments"),
        // Both groups need the minimum; with fewer paid orders a month the readout would stay empty.
        ((1..200).contains(&payments.payments), "low_volume"),
        (running(&a.db, t, channel).await?, "already_running"),
        (wanted.as_ref().is_some_and(|w| !w.open), "goal_closed"),
        (
            wanted.as_ref().is_some_and(|w| w.open && !w.covered),
            "goal_budget_spent",
        ),
        (!ends_in_time, "goal_deadline"),
    ]
    .into_iter()
    .filter_map(|(hit, code)| hit.then_some(code))
    .collect();
    let design = (plan.fit == Fit::Fits && startable).then(|| Design {
        title: format!("{control} vs {treatment}"),
        locale: settings.main_locale.clone(),
        channel: channel.to_owned(),
        control: control.into(),
        treatment: treatment.into(),
        currency: currency.clone(),
        duration_hours: plan.duration_hours,
        settlement_days: SETTLEMENT_DAYS,
        minimum_per_arm: plan.minimum_per_arm as usize,
        outcome_cap_minor: payments.p95.clamp(1_000, 1_000_000_000_000),
        cuped_theta: 0.0,
        automation: Automation {
            finish: true,
            apply: false,
        },
    });
    if let Some(design) = &design {
        design.validate()?;
    }
    let Plan {
        fit,
        signal,
        minimum_per_arm,
        duration_hours,
        expected_visitors,
        earlier,
    } = plan;
    Ok(json!({
        "goalId": input.goal_id, "design": design, "fit": fit, "signal": signal, "signals": signals, "earlier": earlier,
        "plan": {"minimumPerArm":minimum_per_arm,"durationHours":duration_hours,"expectedVisitors":expected_visitors},
        "basis": {
            "scope": "shop", "channel": channel, "livePayments30Days": payments.payments, "p95PaymentMinor": payments.p95,
            "currentMode": mode, "currency": currency, "scale": scale(&currency), "measure": measure,
        },
        "warnings": warnings, "saved": false,
    }))
}

/// The goal `id` and whether its budget covers another step.
async fn wanted(a: &State, t: &str, id: &str) -> Result<Wanted> {
    let row = goals::one(&a.db, t, id)
        .await?
        .ok_or(bad("Goal not found"))?;
    let goal = row.goal()?;
    let state = budgets()?
        .states(a, t, std::slice::from_ref(&row.mandate_id))
        .await?
        .pop();
    let covered = state
        .is_some_and(|s| s.usable && s.total_minor - s.reserved_minor >= goal.budget.step_minor);
    Ok(Wanted {
        open: row.open(),
        goal,
        covered,
    })
}

/// The currency a shop prices in, if it is enabled, else its first enabled one.
fn shop_currency(settings: &Settings) -> Result<String> {
    let currencies = &settings.currencies;
    if currencies.enabled.contains(&currencies.pricing_currency) {
        return Ok(currencies.pricing_currency.clone());
    }
    currencies
        .enabled
        .first()
        .cloned()
        .ok_or(bad("Enable a currency before planning an experiment"))
}

/// The conditions an earlier result has to share: the channel is already the same.
struct Same<'a> {
    currency: &'a str,
    measure: Measure,
    /// The two layouts, in either order.
    pair: [&'a str; 2],
}

/// The remembered fields a suggestion reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Remembered {
    id: String,
    outcome: Option<Outcome>,
    conditions: Conditions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conditions {
    currency: String,
    control: String,
    treatment: String,
    measure: Measure,
    until: Option<String>,
    duration_hours: i64,
    minimum_per_arm: i64,
}

impl Same<'_> {
    /// The remembered result as an earlier answer; none while it has no outcome or held under other conditions.
    fn earlier(&self, data: &Value) -> Option<Earlier> {
        let known: Remembered = serde_json::from_value(data.clone()).ok()?;
        let (outcome, held) = (known.outcome?, known.conditions);
        let pair = [held.control.as_str(), held.treatment.as_str()];
        let same = held.currency == self.currency
            && held.measure == self.measure
            && self.pair.iter().all(|arm| pair.contains(arm));
        same.then_some(Earlier {
            experiment_id: known.id,
            control: held.control,
            treatment: held.treatment,
            result: outcome.result,
            reason: outcome.reason,
            minimum_per_arm: held.minimum_per_arm,
            duration_hours: held.duration_hours,
            until: held.until.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::experiment_outcome::Verdict;

    fn result() -> Value {
        json!({"id":"e","outcome":{"result":"takenBack","reason":"limitBroken"},"conditions":{"channel":"default","locale":"en-GB",
            "currency":"EUR","control":"discovery","treatment":"comparison","measure":"netRevenue","from":"a","until":"b",
            "durationHours":168,"settlementDays":14,"minimumPerArm":100}})
    }
    fn same<'a>(currency: &'a str, measure: Measure) -> Same<'a> {
        Same {
            currency,
            measure,
            pair: ["comparison", "discovery"],
        }
    }

    #[test]
    fn an_earlier_result_counts_under_the_same_conditions_only() {
        let known = same("EUR", Measure::NetRevenue).earlier(&result()).unwrap();
        assert_eq!(
            (known.result, known.until.as_str()),
            (Verdict::TakenBack, "b")
        );
        assert!(
            same("USD", Measure::NetRevenue)
                .earlier(&result())
                .is_none()
        );
        assert!(
            same("EUR", Measure::PaidOrders)
                .earlier(&result())
                .is_none()
        );
        for (path, value) in [
            ("/conditions/treatment", json!("page:home")),
            ("/outcome", Value::Null),
            ("/conditions", Value::Null),
        ] {
            let mut other = result();
            *other.pointer_mut(path).unwrap() = value;
            assert!(
                same("EUR", Measure::NetRevenue).earlier(&other).is_none(),
                "{path}"
            );
        }
    }
}
