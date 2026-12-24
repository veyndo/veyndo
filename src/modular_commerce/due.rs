//! What a shop does by itself because its time has come: it closes the billing periods that are over and marks the obligations nobody fulfilled in time.
//!
//! Shops take turns with one bounded step each, so none of them waits for another one's backlog. A step is one
//! transaction: a worker that stops in the middle leaves the period open, and another worker takes it up again.
use super::metering::{bill_due_period, hold_meters};
use super::{host_kernel_registry, kernel_store_for_app, map_kernel_err};
use crate::foundation::App;
use crate::ports::orders_kernel::parts::never_used;
use std::future::Future;
use std::pin::Pin;
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::{Result, conflict};
use veyndo_kernel::eis::{agreed_rule, sync_and_collect_evaluators};
use veyndo_kernel::store::{PeriodClaim, PgKernelStore};
use veyndo_orders::store::deadlines;

/// How many shops one pass serves before the worker looks for its next wake-up.
const TURNS: usize = 25;
/// How many obligations one step marks.
const MARKS: i64 = 200;
/// How many steps [`catch_up`] takes before it reports that a shop never gets done.
const MOST_STEPS: usize = 20_000;

/// What a worker does when it is a shop's turn.
#[derive(Clone, Copy, Debug)]
enum Step {
    ClosePeriod,
    MarkOverdue,
}

/// The shops a worker served last, one per step.
#[derive(Debug, Default)]
pub(crate) struct Turns {
    closed: String,
    marked: String,
}

impl Turns {
    /// Serve up to [`TURNS`] shops per step. Returns whether there was work, so the caller comes back at once.
    pub(crate) async fn once(&mut self, a: &App) -> Result<bool> {
        let closed = pass(a, Step::ClosePeriod, &mut self.closed).await;
        let marked = pass(a, Step::MarkOverdue, &mut self.marked).await;
        Ok(closed? | marked?)
    }
}

/// Do what the time of one shop has made due, for a shop that keeps its own time: the shared workers leave it alone. It
/// closes periods, marks late obligations, frees ended holds, renews subscriptions and settles payments, one step after the
/// other on one connection. Returns how many steps there were.
pub(crate) async fn catch_up(a: &App, shop: &str) -> Result<usize> {
    scoped(Scope::Tenant(shop.into()), async {
        let mut steps = 0;
        while close_period(a, shop).await?
            || mark_overdue(a, shop).await?
            || super::holds::release_ended_once(a, Some(shop)).await?
            || crate::payments::ledger_once(a, Some(shop)).await?
        {
            steps += 1;
            if steps == MOST_STEPS {
                return Err(conflict("The work of this shop does not come to an end"));
            }
        }
        Ok(steps)
    })
    .await
}

async fn pass(a: &App, step: Step, last: &mut String) -> Result<bool> {
    let mut worked = false;
    for _ in 0..TURNS {
        let Some(shop) = next_shop(a, step, last).await? else {
            break;
        };
        last.clone_from(&shop);
        // A shop on its way to another installation keeps its open periods and late steps for the target.
        if !may_work(a, &shop).await? {
            continue;
        }
        let scope = Scope::Tenant(shop.clone());
        let done: Pin<Box<dyn Future<Output = Result<bool>> + Send + '_>> = match step {
            Step::ClosePeriod => Box::pin(scoped(scope, close_period(a, &shop))),
            Step::MarkOverdue => Box::pin(scoped(scope, mark_overdue(a, &shop))),
        };
        match done.await {
            Ok(done) => worked |= done,
            // The next shop gets its turn all the same.
            Err(e) => eprintln!("{step:?} failed for one shop: status={}", e.0.as_u16()),
        }
    }
    Ok(worked)
}

async fn may_work(a: &App, shop: &str) -> Result<bool> {
    let asked = veyndo_core::store::tenants::takes_work(&a.core.db, shop);
    scoped(Scope::System, asked).await
}

/// The next shop in name order after the last one with work for a step; behind the last one it starts again at the first.
async fn next_shop(a: &App, step: Step, last: &str) -> Result<Option<String>> {
    scoped(Scope::System, async {
        let mut tx = a.core.db.begin().await?;
        for after in [last, ""] {
            let shop = match step {
                Step::ClosePeriod => PgKernelStore::shop_with_due_period_in_conn(&mut tx, after)
                    .await
                    .map_err(map_kernel_err)?,
                Step::MarkOverdue => deadlines::shop_with_late(&mut tx, after).await?,
            };
            if shop.is_some() || last.is_empty() {
                return Ok(shop);
            }
        }
        Ok(None)
    })
    .await
}

/// Close the period of a shop that has waited longest and plan the next one of its agreement, in one transaction.
async fn close_period(a: &App, shop: &str) -> Result<bool> {
    let store = kernel_store_for_app(a);
    let loaded = sync_and_collect_evaluators(&store, host_kernel_registry(), shop).await;
    let mut tx = a.core.db.begin().await?;
    // Whoever works on the agreement right now goes first; the period is tried again later.
    crate::store::process::bounded_waits(&mut tx).await?;
    let Some(due) = PgKernelStore::take_due_period_in_conn(&mut tx, shop)
        .await
        .map_err(map_kernel_err)?
    else {
        return Ok(false);
    };
    let closed = async {
        let agreement = PgKernelStore::get_agreement_in_conn(&mut tx, shop, &due.agreement_id)
            .await
            .map_err(map_kernel_err)?;
        let subscriptions = hold_meters(&mut tx, shop, &agreement).await?;
        let mut claim =
            PgKernelStore::period_claim_in_conn(&mut tx, shop, &agreement.id, &due.period_key)
                .await
                .map_err(map_kernel_err)?;
        // Whoever cancels or withdraws an order owes no base fee for the days it stood; usage somebody measured stays owed.
        // The same holds for a metered part that was withdrawn before anything was measured.
        if claim == PeriodClaim::Last
            && (deadlines::is_over(&mut tx, shop, &agreement.id).await?
                || never_used(&mut tx, shop, &agreement).await?)
        {
            claim = PeriodClaim::Ended;
        }
        if !matches!(claim, PeriodClaim::NotYet | PeriodClaim::Ended) {
            let bill = (subscriptions.as_slice(), due.period_key.as_str());
            bill_due_period(&mut tx, shop, &agreement, bill, &|rule| {
                agreed_rule(host_kernel_registry(), shop, rule)
                    .map_err(|missing| loaded.as_ref().err().cloned().unwrap_or(missing))
            })
            .await?;
        }
        PgKernelStore::plan_next_period_in_conn(&mut tx, shop, &due, claim)
            .await
            .map_err(map_kernel_err)
    }
    .await;
    match closed {
        Ok(()) => tx.commit().await?,
        Err(reason) => {
            tx.rollback().await?;
            let mut tx = a.core.db.begin().await?;
            PgKernelStore::postpone_period_in_conn(&mut tx, shop, &due, &reason.1)
                .await
                .map_err(map_kernel_err)?;
            tx.commit().await?;
        }
    }
    Ok(true)
}

/// Mark the late obligations of a shop, those due longest first.
async fn mark_overdue(a: &App, shop: &str) -> Result<bool> {
    let mut tx = a.core.db.begin().await?;
    let late = deadlines::late(&mut tx, shop, MARKS).await?;
    let marked = PgKernelStore::mark_overdue_in_conn(&mut tx, shop, &late)
        .await
        .map_err(map_kernel_err)?;
    tx.commit().await?;
    // Obligations of an agreement another transaction holds are left for a later pass; they alone are no reason to hurry.
    Ok(!marked.is_empty())
}
