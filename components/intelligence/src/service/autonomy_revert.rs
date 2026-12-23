//! Takes results of agent runs back: today's automatic price changes to the day's baseline, by request or when the
//! daily exposure limit is exceeded, the released build of a development run out of the live shop, and a published
//! layout to the setting it replaced.
use super::autonomy::today;
use crate::domain::development::{self, Outcome, Work};
use crate::domain::experiment_outcome::Publication;
use crate::knowledge;
use crate::ports::{DevelopmentHost, TakenBack};
use crate::store::personalization::replace_layout;
use crate::store::{agent_runs, autonomy as store};
use crate::types::events::{AutonomyReverted, PriceReverted};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};
use veyndo_identity::permit;
use veyndo_pricing::decimal::Decimal;
use veyndo_pricing::money::{Currency, Money};
use veyndo_pricing::service::conversion::exact_amount;
use veyndo_shop::Settings;
use veyndo_shop::service::read_cache::config;
static LAST_GUARD: AtomicU64 = AtomicU64::new(0);
/// A price in minor units with its scale.
fn minor(s: &Settings, code: &str, price: Decimal) -> Result<(i64, u8)> {
    let scale = s
        .currencies
        .definitions
        .iter()
        .find(|d| d.code == code)
        .ok_or(bad("Currency missing"))?
        .scale;
    Ok((exact_amount(price, code, scale)?.minor(), scale))
}
/// Which of today's changes are taken back; nothing named means all of them.
#[derive(Clone, Copy, Default)]
pub struct Selection<'a> {
    pub product: Option<&'a str>,
    /// The run that made the change last.
    pub task: Option<&'a str>,
}
/// A product is only restored while it still carries the price the autopilot set; a later manual edit wins.
pub async fn revert(
    a: &State,
    t: &str,
    actor: &str,
    only: Selection<'_>,
    automatic: bool,
) -> Result<Value> {
    let (s, _) = config(a, t).await?;
    let mut tx = a.db.begin().await?;
    let rows = store::changed_locked(&mut tx, t, only.product, only.task).await?;
    let (mut reverted, mut skipped) = (Vec::new(), Vec::new());
    for row in rows {
        let (id, code) = (row.product_id, row.currency);
        let baseline = row.baseline_minor;
        let (current, scale) = minor(&s, &code, row.price.0)?;
        if current == baseline {
            skipped.push(json!({"productId":id,"reason":"at_baseline"}));
            continue;
        }
        let set = row
            .changes
            .and_then(|changes| {
                changes.as_array().and_then(|list| {
                    list.iter()
                        .map(view::<ProposedChange>)
                        .find(|c| c.product_id.as_deref() == Some(id.as_str()))
                        .and_then(|c| c.price)
                })
            })
            .and_then(|price| minor(&s, &code, price).ok())
            .map(|(value, _)| value);
        if set != Some(current) {
            skipped.push(json!({"productId":id,"reason":"changed_since"}));
            continue;
        }
        let price = Money::new(baseline, Currency::new(&code, scale).map_err(bad)?)
            .amount()
            .decimal();
        let changed = store::restore_price(&mut tx, t, &id, price, row.revision).await?;
        let Some(changed) = changed else {
            skipped.push(json!({"productId":id,"reason":"changed_since"}));
            continue;
        };
        knowledge::sync_product(&mut tx, t, &json!(changed)).await?;
        let reverted_price = PriceReverted {
            product_id: &id,
            revision: changed.revision,
        };
        veyndo_core::events::emit(&mut *tx, t, &reverted_price).await?;
        reverted.push(id);
    }
    if !reverted.is_empty() {
        let event = AutonomyReverted {
            actor,
            automatic,
            product_ids: &reverted,
        };
        veyndo_core::events::emit(&mut *tx, t, &event).await?;
    }
    tx.commit().await?;
    Ok(json!({"reverted":reverted,"skipped":skipped,"automatic":automatic}))
}
/// The JSON fields `request` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RequestInput {
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    product_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    task_id: Option<String>,
}

/// Takes back results on explicit request: today's automatic changes, or what one run released.
pub async fn request<H: DevelopmentHost>(
    host: &H,
    t: &str,
    h: &RequestContext,
    v: &Value,
) -> Result<Value> {
    let a = host.models().core;
    let input: RequestInput = view(v);
    if input.approve != Some(true) {
        return Err(bad("Explicit approve=true required"));
    }
    if let Some(task) = input.task_id.as_deref() {
        let run = agent_runs::get(&a.db, t, task)
            .await?
            .ok_or(Error(StatusCode::NOT_FOUND, "Agent run not found".into()))?;
        if let Some(work) = development::work(&run.run_request) {
            return released(host, t, h, &run, &work).await;
        }
    }
    permit(h, "catalog.write")?;
    permit(h, "settings.write")?;
    let only = Selection {
        product: input.product_id.as_deref(),
        task: input.task_id.as_deref(),
    };
    let actor = header(h, "x-rac-user").unwrap_or("integration");
    revert(a, t, actor, only, false).await
}
/// Takes the released build of a development run back and notes it with the run.
async fn released<H: DevelopmentHost>(
    host: &H,
    t: &str,
    h: &RequestContext,
    run: &agent_runs::TaskRun,
    work: &Work,
) -> Result<Value> {
    permit(h, "apps.manage")?;
    let Some(Outcome::Build { build_id, .. }) =
        development::finished(&run.run_checkpoint).map(|f| f.outcome)
    else {
        return Err(conflict("This run has built nothing to take back"));
    };
    let entry = |app: &str| format!("app.{app}");
    let resting = agent_runs::Resting {
        tenant: t,
        id: &run.id,
        state: &run.run_state,
    };
    let taken = host.take_back(h, &work.live, &build_id, resting).await?;
    let result = match &taken {
        TakenBack::Kept { app, reason } => {
            return Ok(
                json!({"taskId":run.id,"reverted":[],"skipped":[{"app":app,"reason":reason}],"automatic":false}),
            );
        }
        TakenBack::Deactivated { app } => {
            json!({"taskId":run.id,"reverted":[entry(app)],"skipped":[],"automatic":false})
        }
        TakenBack::Restored { app, version } => {
            json!({"taskId":run.id,"reverted":[entry(app)],"skipped":[],"automatic":false,"restoredVersion":version})
        }
    };
    Ok(result)
}
/// Puts the layout setting back that a publication replaced. A shop that no longer carries the published layout keeps
/// what a person set since; the answer is false then.
pub async fn restore_layout(
    tx: &mut sqlx::PgConnection,
    t: &str,
    published: &Publication,
) -> Result<bool> {
    replace_layout(tx, t, &published.after, &published.before).await
}
/// Worker guard: at most every 30 seconds per process, restore shops whose exposure today is above their limit.
pub async fn guard_once(a: &State) -> Result<bool> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let last = LAST_GUARD.load(Ordering::Relaxed);
    if now < last + 30
        || LAST_GUARD
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return Ok(false);
    }
    let tenants = store::shops_today(&a.db).await?;
    let mut worked = false;
    for t in tenants {
        // One shop's failure must not stop the guard for the others.
        let result = async {
            let (s, _) = config(a, &t).await?;
            let Some(limit) = s.ai_policy.autonomy.max_daily_exposure_minor else {
                return Ok(false);
            };
            let (total, _) = today(&a.db, &t, &s, &[]).await?;
            if total <= u128::from(limit) {
                return Ok(false);
            }
            let outcome = revert(a, &t, "autopilot-guard", Selection::default(), true).await?;
            Ok::<_, Error>(
                view::<Reverted>(&outcome)
                    .reverted
                    .is_some_and(|r| !r.is_empty()),
            )
        }
        .await;
        match result {
            Ok(done) => worked |= done,
            Err(e) => tracing::warn!(tenant = %t, status = e.0.as_u16(), "autopilot guard failed"),
        }
    }
    Ok(worked)
}

/// One change of the run's proposal.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProposedChange {
    #[serde(deserialize_with = "lenient")]
    product_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    price: Option<Decimal>,
}

/// The products a revert restored.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Reverted {
    #[serde(deserialize_with = "lenient")]
    reverted: Option<Vec<Value>>,
}
