//! Counts what the shop already stores: consenting visitors, decided payments, returns and synthetic customer runs. Aggregates only; no visitor, order or person leaves this module.
use crate::domain::signals::{Signal, SignalKind};
use veyndo_core::{Result, State};

/// The channel and period of a count, under the channel's current analytics policy.
pub struct Window<'a> {
    pub channel: &'a str,
    /// The period of orders, returns and runs.
    pub days: i32,
    /// The period of visitors: no longer than their events are kept.
    pub visitor_days: i32,
    /// The current policy version; empty when analytics is off, so no receipt matches.
    pub policy: &'a str,
    /// Whether the shop is a private sandbox, where orders carry a simulated payment.
    pub simulated: bool,
    /// The person who asks: only their own synthetic runs count.
    pub actor: &'a str,
}

/// Every signal of the period with its count and its base.
pub async fn count(a: &State, t: &str, w: &Window<'_>) -> Result<Vec<Signal>> {
    let (days, visitor_days) = (i64::from(w.days), i64::from(w.visitor_days));
    let mut tx = a.db.begin_read_snapshot().await?;
    let carts =
        veyndo_shop::store::consent_log::analytics_carts(&mut *tx, t, w.channel, w.policy).await?;
    let visitors = sqlx::query_file!(
        "src/store/signals_behavior.sql",
        t,
        w.channel,
        w.visitor_days,
        &carts
    )
    .fetch_one(&mut *tx)
    .await?;
    let withdrawn =
        veyndo_shop::store::consumer_requests::withdrawn_orders(&mut *tx, t, w.days).await?;
    let orders = sqlx::query!(
        r#"SELECT count(*) FILTER(WHERE p.captured_minor IS NOT NULL) AS "paid!",
            count(*) FILTER(WHERE p.captured_minor IS NOT NULL AND (p.refunded_minor>0 OR o.id=ANY($4))) AS "returned!",
            count(*) FILTER(WHERE p.closed) AS "failed!"
           FROM orders o CROSS JOIN LATERAL intelligence_order_payment(o.tenant,o.id,$5) p
           WHERE o.tenant=$1 AND o.data->>'salesChannelId'=$2 AND o.created_at>=economic_now()-make_interval(days=>$3)"#,
        t,
        w.channel,
        w.days,
        &withdrawn,
        w.simulated
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let runs = scenario_runs(a, t, w).await?;
    Ok(vec![
        Signal::new(
            SignalKind::ViewsWithoutCart,
            visitors.viewed_only,
            visitors.viewed,
            visitor_days,
        ),
        Signal::new(
            SignalKind::CartsWithoutCheckout,
            visitors.added_only,
            visitors.added,
            visitor_days,
        ),
        Signal::new(
            SignalKind::FailedCheckouts,
            orders.failed,
            orders.paid + orders.failed,
            days,
        ),
        Signal::new(
            SignalKind::Questions,
            visitors.asked,
            visitors.viewed,
            visitor_days,
        ),
        Signal::new(
            SignalKind::FailedScenarioRuns,
            runs.failed,
            runs.ended,
            days,
        ),
        Signal::new(SignalKind::Returns, orders.returned, orders.paid, days),
    ])
}

/// Ended synthetic customer runs.
struct Runs {
    ended: i64,
    failed: i64,
}

/// The person's own runs in this shop and in its private sandboxes, where synthetic customers shop.
///
/// A sandbox is a shop of its own, so the shop's scope cannot see it; the statement names the shops and the person, and
/// returns two numbers.
async fn scenario_runs(a: &State, t: &str, w: &Window<'_>) -> Result<Runs> {
    let mut tx = a.db.begin_privileged().await?;
    let mut shops = veyndo_core::store::environments::sandboxes(&mut *tx, t).await?;
    shops.push(t.to_owned());
    let runs = sqlx::query_as!(
        Runs,
        r#"SELECT count(*) AS "ended!",
            count(*) FILTER(WHERE run_state='failed' OR proposal->'scenario'->>'outcome'='blocked') AS "failed!"
           FROM tasks WHERE tenant=ANY($1) AND run_actor=$2 AND run_request ? 'scenario' AND run_state IN ('ready','failed') AND created_at>=now()-make_interval(days=>$3)"#,
        &shops,
        w.actor,
        w.days
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(runs)
}
