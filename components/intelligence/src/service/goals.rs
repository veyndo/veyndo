//! Goals of a shop: stating one gives it a budget in the kernel, closing one stops its runs and ends that budget.
use crate::domain::goal::Goal;
use crate::ports::{BudgetTerms, budgets};
use crate::service::experiment_report::{Place, stop};
use crate::store::{experiments, goals as store};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::channel;
use veyndo_core::{RequestContext, Result, State, bad, conflict};
use veyndo_pricing::types::currency::scale;
use veyndo_shop::service::read_cache::settings;

/// Every goal of the shop with what the kernel counted for it.
pub async fn list(a: &State, t: &str) -> Result<Value> {
    let rows = store::list(&a.db, t).await?;
    let mandates = rows
        .iter()
        .map(|g| g.mandate_id.clone())
        .collect::<Vec<_>>();
    let states = budgets()?.states(a, t, &mandates).await?;
    let goals = rows
        .iter()
        .map(|row| {
            let goal = row.goal()?;
            let state = states.iter().find(|s| s.mandate == row.mandate_id);
            let (total, reserved) = state.map_or((goal.budget.total_minor, 0), |s| {
                (s.total_minor, s.reserved_minor)
            });
            Ok(json!({
                "id": row.id, "goal": goal, "revision": row.revision, "state": row.state, "over": row.over,
                "createdAt": row.created_at, "closedAt": row.closed_at,
                "budget": {
                    "totalMinor": total, "reservedMinor": reserved, "stepMinor": goal.budget.step_minor,
                    "currency": goal.budget.currency, "currencyScale": scale(&goal.budget.currency),
                    "usable": row.open() && state.is_some_and(|s| s.usable)
                        && total - reserved >= goal.budget.step_minor,
                },
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({ "goals": goals }))
}

/// The JSON fields the goal operations read, typed as they read them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct GoalInput {
    goal: Value,
    /// The goal to close, or the id a new one shall have.
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

/// The parts of a goal the shop knows when the merchant leaves them out.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Stated {
    channel: Value,
    #[serde(deserialize_with = "lenient")]
    budget: StatedBudget,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct StatedBudget {
    #[serde(deserialize_with = "lenient")]
    total_minor: i64,
    step_minor: Value,
    currency: Value,
}

/// The arguments of [`create`] as a person reviews them: every field the statement left out is filled in, the goal is
/// checked and has its id, so that an approved step that runs twice states one goal. Reviewing the result again changes
/// nothing.
pub async fn reviewed(a: &State, t: &str, h: &RequestContext, v: &Value) -> Result<Value> {
    // A model that wrote something else as the id chose none.
    let id = own_id(v).unwrap_or_else(|_| new_id());
    Ok(json!({"id": id, "goal": stated(a, t, h, v).await?, "approve": true}))
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The id the caller chose for a new goal, or a new one.
fn own_id(v: &Value) -> Result<String> {
    match view::<GoalInput>(v).id {
        Some(id) => uuid::Uuid::parse_str(&id)
            .map(|id| id.to_string())
            .map_err(|_| bad("The id of a new goal is a UUID")),
        None => Ok(new_id()),
    }
}

/// The answer to a goal that exists already: a repeated request states nothing new, another goal cannot take its id.
fn repeated(kept: &store::GoalRow, goal: &Goal) -> Result<Value> {
    if kept.goal()? != *goal {
        return Err(conflict("Another goal has this id"));
    }
    Ok(json!({"id":kept.id,"saved":true}))
}

/// The goal a merchant stated, completed from the shop and checked against it.
async fn stated(a: &State, t: &str, h: &RequestContext, v: &Value) -> Result<Goal> {
    let mut goal = view::<GoalInput>(v).goal;
    let given: Stated = view(&goal);
    let target = match given.channel {
        Value::Null => channel(h).to_owned(),
        Value::String(id) => id,
        _ => return Err(bad("Goal channel required")),
    };
    let (settings, _) = settings(a, t, &target).await?;
    let currencies = &settings.currencies;
    merge(&mut goal, json!({ "channel": target }))?;
    if let Some(budget) = goal.get_mut("budget").filter(|b| b.is_object()) {
        if given.budget.currency.is_null() {
            merge(budget, json!({"currency": currencies.pricing_currency}))?;
        }
        if given.budget.step_minor.is_null() {
            // One experiment and the publication of its result.
            let step = given.budget.total_minor.max(1).midpoint(1);
            merge(budget, json!({ "stepMinor": step }))?;
        }
    }
    let goal: Goal = serde_json::from_value(goal).map_err(|_| {
        bad("Invalid goal: title, limits, budget {totalMinor} and deadline (YYYY-MM-DD) required")
    })?;
    goal.validate(chrono::Utc::now().date_naive())?;
    if !currencies.enabled.contains(&goal.budget.currency) {
        return Err(bad("Goal currency is not enabled"));
    }
    let costed = settings.ai_policy.corridors.iter().any(|corridor| {
        corridor.currency == goal.budget.currency && corridor.unit_cost_net_minor.is_some()
    });
    if goal.limits.margin_min_bps.is_some() && !costed {
        return Err(bad(
            "A margin limit needs unit costs in the price guardrails; without them it could never be judged",
        ));
    }
    if !veyndo_marketing::store::behavior_channels::channel_exists(&a.db, t, &goal.channel).await? {
        return Err(bad("Channel does not belong to shop"));
    }
    Ok(goal)
}

/// Saves a goal and gives it its budget; the caller checked rights and approval. The same goal under the same id is
/// saved once.
pub async fn create(a: &State, t: &str, h: &RequestContext, v: &Value) -> Result<Value> {
    let (id, goal) = (own_id(v)?, stated(a, t, h, v).await?);
    if let Some(kept) = store::one(&a.db, t, &id).await? {
        return repeated(&kept, &goal);
    }
    let budgets = budgets()?;
    let actor = budgets.holder(h);
    let mandate = budgets
        .open(
            a,
            t,
            BudgetTerms {
                goal: &id,
                giver: actor,
                total_minor: goal.budget.total_minor,
                currency: &goal.budget.currency,
                ends_at: goal.ends_at().timestamp(),
            },
        )
        .await?;
    let saved = async {
        let mut tx = a.db.begin().await?;
        let new = store::NewGoal {
            id: &id,
            goal: &goal,
            mandate: &mandate,
            actor,
        };
        store::insert(&mut tx, t, new).await?;
        tx.commit().await?;
        Ok::<_, veyndo_core::Error>(())
    }
    .await;
    if let Err(e) = saved {
        // The same request may have saved the goal in the meantime. A budget nobody can use must not stay open.
        if let Some(kept) = store::one(&a.db, t, &id).await? {
            return repeated(&kept, &goal);
        }
        budgets.close(a, t, &mandate).await?;
        return Err(e);
    }
    Ok(json!({"id":id,"saved":true}))
}

/// Closes a goal: its runs stop, no further step starts, and its budget ends. A published layout stays watched.
pub async fn close(a: &State, t: &str, h: &RequestContext, v: &Value) -> Result<Value> {
    let input: GoalInput = view(v);
    let id = input.id.as_deref().ok_or(bad("Goal required"))?;
    let budgets = budgets()?;
    let actor = budgets.holder(h);
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    experiments::lock_shop(&mut tx, t).await?;
    let row = store::one(&mut *tx, t, id)
        .await?
        .ok_or(bad("Goal not found"))?;
    // Closing a closed goal again only makes sure that its budget has ended too.
    if row.state == "open" {
        let revision = input.revision.unwrap_or_default();
        if !store::close(&mut tx, t, id, revision).await? {
            return Err(conflict("Goal revision changed"));
        }
        for experiment in experiments::running_of(&mut *tx, t, id).await? {
            stop(&mut tx, t, &experiment, &place, actor).await?;
        }
    }
    tx.commit().await?;
    budgets.close(a, t, &row.mandate_id).await?;
    Ok(json!({"id":id,"saved":true}))
}
