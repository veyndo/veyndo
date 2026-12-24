//! Core-driven subscriptions: signup from a paid order with off-session consent, the renewal worker (one cycle per period, off-session charge through the saved instrument's provider, SCA hand-off to the customer, dunning retries) and merchant and customer self-service commands. The provider only charges; it never owns the schedule.
use crate::domain::attempt::Attempt;
use crate::domain::renewals::{self, Instrument};
use crate::domain::subscriptions::{self as rules, AgreedPlan, Outcome, Plan};
use crate::ports::Renewals;
use crate::store::jobs::enqueue_tx;
use crate::store::subscriptions::{self as store, Change, CycleChange, Locked};
use crate::types::events::SubscriptionChanged;
use chrono::{DateTime, Datelike, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{
    Error, RequestContext, Result, State, StatusCode, bad, conflict, economic_time, hash, uid,
};
use veyndo_identity::{merchant, permit};
use veyndo_orders::domain::returns::wholly_withdrawn;
use veyndo_orders::service::withdrawals;

/// The consent scope of an attempt's funding choice.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Scope {
    #[serde(deserialize_with = "lenient")]
    funding: ScopeFunding,
}

/// The funding fields signup reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ScopeFunding {
    #[serde(deserialize_with = "lenient")]
    consent_scope: Option<String>,
    #[serde(deserialize_with = "lenient")]
    consent_version: Option<String>,
    #[serde(deserialize_with = "lenient")]
    customer_id: Option<String>,
}

/// The consent scope a funding choice asks for.
pub fn scope(context: &Value) -> &'static str {
    if view::<Scope>(context).funding.consent_scope.as_deref() == Some("off_session") {
        "off_session"
    } else {
        "on_session"
    }
}

fn rfc(t: DateTime<Utc>) -> String {
    t.to_rfc3339()
}

fn parse(t: &str) -> Result<DateTime<Utc>> {
    crate::domain::disputes::timestamp(t)
}

/// The plan snapshot a subscription keeps: the plan terms plus the day its months are anchored to.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Snapshot {
    #[serde(deserialize_with = "lenient")]
    anchor_day: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    retry_days: Vec<i32>,
    #[serde(deserialize_with = "lenient")]
    final_status: Option<String>,
}

#[allow(clippy::too_many_arguments)]
async fn publish(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    kind: &str,
    s: &Locked,
    status: &str,
    (sequence, order): (i32, Option<&str>),
    period_end: &str,
    (decline, action): (Option<&str>, Option<&str>),
) -> Result<()> {
    let event = SubscriptionChanged {
        subscription_id: &s.id,
        customer_id: &s.customer_id,
        status,
        sequence,
        order_id: order,
        amount_minor: s.amount_minor,
        currency: &s.currency,
        current_period_end: period_end,
        decline_code: decline,
        action_url: action,
    };
    veyndo_core::events::emit_as(tx, tenant, kind, &event).await
}

/// The plan an order of these products follows: that of its first product with a plan, which also names the subscription.
fn plan_of_order(products: &[String], plans: &[store::PlanRow]) -> Option<AgreedPlan> {
    let row = products
        .iter()
        .find_map(|id| plans.iter().find(|row| row.product_id == *id))?;
    Some(AgreedPlan {
        product_id: row.product_id.clone(),
        plan: row.plan(),
    })
}

/// Records the consent of a newly saved instrument and, for an off-session consent on an order of plan products, creates the
/// subscription with its paid first cycle. It follows the plan the buyer agreed to in the checkout.
pub async fn on_saved(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
    instrument: &str,
) -> Result<()> {
    let funding = view::<Scope>(&p.context).funding;
    let customer = funding
        .customer_id
        .as_deref()
        .ok_or(bad("Customer required"))?;
    let consent_scope = scope(&p.context);
    store::record_consent(
        tx,
        &store::NewConsent {
            tenant: &p.tenant,
            id: instrument,
            customer,
            instrument,
            scope: consent_scope,
            version: funding
                .consent_version
                .as_deref()
                .unwrap_or("save-payment@1"),
            channel: p.ctx().channel.as_str().unwrap_or("default"),
        },
    )
    .await?;
    if consent_scope != "off_session" {
        return Ok(());
    }
    let order = store::order(tx, &p.tenant, &p.order).await?;
    if wholly_withdrawn(&order) {
        return Ok(());
    }
    let agreed = match AgreedPlan::recorded(&p.context)? {
        Some(agreed) => agreed,
        // A release without this record took the payment, so the plan of the moment is all there is.
        None => {
            let products: Vec<String> = renewals::ordered_products(&order)
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            plan_of_order(&products, &store::plans_of(tx, &p.tenant, &products).await?)
        }
    };
    let Some(AgreedPlan { product_id, plan }) = agreed else {
        return Ok(());
    };
    let now = economic_time::now(&mut **tx, &p.tenant).await?;
    let (status, end, trial) = if plan.trial_days > 0 {
        let end = now + chrono::Duration::days(plan.trial_days.into());
        ("trialing", end, Some(rfc(end)))
    } else {
        (
            "active",
            rules::advance(now, &plan.interval_unit, plan.interval_count, now.day())?,
            None,
        )
    };
    let mut snapshot = json!(plan);
    merge(&mut snapshot, json!({"anchorDay": now.day()}))?;
    let id = uid();
    let created = store::create(
        tx,
        &store::NewSubscription {
            tenant: &p.tenant,
            id: &id,
            customer,
            instrument,
            consent: instrument,
            order: &p.order,
            attempt: &p.id,
            product: &product_id,
            plan: &snapshot,
            status,
            amount: p.amount,
            currency: &p.currency,
            scale: p.currency_scale,
            unit: &plan.interval_unit,
            count: plan.interval_count,
            start: &rfc(now),
            end: &rfc(end),
            trial_end: trial.as_deref(),
        },
    )
    .await?;
    if created {
        let s = store::lock(tx, &p.tenant, &id, None)
            .await?
            .ok_or(bad("Subscription missing"))?;
        publish(
            tx,
            &p.tenant,
            "subscription.created",
            &s,
            status,
            (1, Some(&p.order)),
            &rfc(end),
            (None, None),
        )
        .await?;
    }
    Ok(())
}

/// Charges one cycle: a renewal order and attempt through the saved instrument, queued as a provider `create`.
async fn charge(
    renewals: &dyn Renewals,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Locked,
    sequence: i32,
    try_number: i32,
) -> Result<Option<(String, String)>> {
    let Some(i) = store::charging(tx, &s.tenant, &s.instrument_id, &s.consent_id).await? else {
        return Ok(None);
    };
    if !i.consent_active {
        return Ok(None);
    }
    let signup = store::order(tx, &s.tenant, &s.initial_order_id).await?;
    let (signup_context, currency, scale) =
        store::attempt_context(tx, &s.tenant, &s.initial_attempt_id).await?;
    let order_id = uid();
    let attempt = uid();
    let prefix = veyndo_orders::store::company::order_prefix(tx, &s.tenant).await?;
    let number = veyndo_orders::domain::company_model::order_number(&prefix, &order_id);
    let now = economic_time::now(&mut **tx, &s.tenant).await?;
    let document = renewals::order(
        &signup,
        (&order_id, &number),
        &attempt,
        (&s.id, sequence),
        &rfc(now),
    )?;
    let key = format!("subscription:{}:{sequence}:{try_number}", s.id);
    let cart = store::order_cart(tx, &s.tenant, &s.initial_order_id).await?;
    renewals
        .place(tx, &s.tenant, &cart, &key, &document)
        .await?;
    let context = renewals::attempt_context(
        &signup_context,
        &Instrument {
            id: &s.instrument_id,
            reference: &i.reference,
            customer: &s.customer_id,
            consent: &s.consent_id,
        },
        (&s.id, sequence, &s.initial_attempt_id),
    )?;
    store::insert_attempt(
        tx,
        &store::NewAttempt {
            id: &attempt,
            tenant: &s.tenant,
            order: &order_id,
            provider: &i.provider,
            version: &i.adapter_version,
            amount: s.amount_minor,
            currency: &currency,
            environment: &i.environment,
            context: &context,
            scale,
        },
    )
    .await?;
    for (product, quantity) in renewals::ordered_products(&document) {
        crate::ports::reservations()?
            .reserve(tx, &s.tenant, &attempt, &product, quantity)
            .await?;
    }
    enqueue_tx(
        tx,
        &s.tenant,
        &attempt,
        "create",
        &format!("{attempt}:create"),
        &json!({}),
    )
    .await?;
    Ok(Some((order_id, attempt)))
}

/// The authentication request and decline code a provider recorded on an attempt.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ChargeResult {
    #[serde(deserialize_with = "lenient")]
    authentication_required: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    decline_code: Option<String>,
}

/// One unit of subscription work: settle a charged cycle, retry a due one, or open the next period. `shop` narrows it to one
/// shop; without it the work of every shop is taken but of those that keep their own time. Returns whether work was done.
pub async fn once(renewals: &dyn Renewals, a: &State, shop: Option<&str>) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    if let Some(c) = store::lock_open(&mut tx, shop).await? {
        settle(renewals, &mut tx, c).await?;
        tx.commit().await?;
        return Ok(true);
    }
    let Some(s) = store::lock_due(&mut tx, shop).await? else {
        tx.commit().await?;
        return Ok(false);
    };
    renew(renewals, &mut tx, &s).await?;
    tx.commit().await?;
    Ok(true)
}

/// Settles a cycle whose charge has a ledger outcome, or charges a due retry again.
async fn settle(
    renewals: &dyn Renewals,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    c: store::Open,
) -> Result<()> {
    let s = store::lock(tx, &c.tenant, &c.subscription_id, None)
        .await?
        .ok_or(bad("Subscription missing"))?;
    let snapshot: Snapshot = view(&s.plan);
    let result: ChargeResult = view(c.attempt_context.as_ref().unwrap_or(&Value::Null));
    let outcome = if c.due {
        Outcome::Declined
    } else {
        rules::outcome(
            c.attempt_state.as_deref().unwrap_or(""),
            result.authentication_required == Some(true),
        )
    };
    if s.status == "cancelled" {
        store::update_cycle(
            tx,
            &c.tenant,
            &c.subscription_id,
            c.sequence,
            &CycleChange {
                status: if outcome == Outcome::Paid {
                    "paid"
                } else {
                    "void"
                },
                order: None,
                attempt: None,
                attempts: c.attempts,
                next_retry_at: None,
                decline_code: None,
                action_url: None,
            },
        )
        .await?;
    } else if c.due {
        // A due retry charges the same cycle again with a new renewal order.
        match charge(renewals, tx, &s, c.sequence, c.attempts + 1).await? {
            Some((order, attempt)) => {
                store::update_cycle(
                    tx,
                    &c.tenant,
                    &c.subscription_id,
                    c.sequence,
                    &CycleChange {
                        status: "charging",
                        order: Some(&order),
                        attempt: Some(&attempt),
                        attempts: c.attempts + 1,
                        next_retry_at: None,
                        decline_code: None,
                        action_url: None,
                    },
                )
                .await?;
            }
            None => {
                fail(
                    tx,
                    &s,
                    &c.period_end,
                    c.sequence,
                    c.attempts,
                    Some("other"),
                    &snapshot,
                )
                .await?
            }
        }
    } else {
        settled(tx, &s, &c, outcome, (&result, &snapshot)).await?;
    }
    Ok(())
}

/// Applies a charge outcome to the cycle and the subscription.
async fn settled(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Locked,
    c: &store::Open,
    outcome: Outcome,
    (result, snapshot): (&ChargeResult, &Snapshot),
) -> Result<()> {
    match outcome {
        Outcome::Paid => {
            store::update_cycle(
                tx,
                &c.tenant,
                &c.subscription_id,
                c.sequence,
                &CycleChange {
                    status: "paid",
                    order: None,
                    attempt: None,
                    attempts: c.attempts,
                    next_retry_at: None,
                    decline_code: None,
                    action_url: None,
                },
            )
            .await?;
            store::update(
                tx,
                &s.tenant,
                &s.id,
                &Change {
                    status: "active",
                    period_start: Some(&c.period_start),
                    period_end: Some(&c.period_end),
                    sequence: c.sequence,
                    cancel_at_period_end: s.cancel_at_period_end,
                },
            )
            .await?;
            publish(
                tx,
                &s.tenant,
                "subscription.renewed",
                s,
                "active",
                (c.sequence, c.order_id.as_deref()),
                &c.period_end,
                (None, None),
            )
            .await?;
        }
        Outcome::ActionRequired => {
            store::update_cycle(
                tx,
                &c.tenant,
                &c.subscription_id,
                c.sequence,
                &CycleChange {
                    status: "action_required",
                    order: None,
                    attempt: None,
                    attempts: c.attempts,
                    next_retry_at: None,
                    decline_code: Some("authentication_required"),
                    action_url: c.approval_url.as_deref(),
                },
            )
            .await?;
            store::update(
                tx,
                &s.tenant,
                &s.id,
                &Change {
                    status: "action_required",
                    period_start: None,
                    period_end: None,
                    sequence: s.sequence,
                    cancel_at_period_end: s.cancel_at_period_end,
                },
            )
            .await?;
            publish(
                tx,
                &s.tenant,
                "subscription.action_required",
                s,
                "action_required",
                (c.sequence, c.order_id.as_deref()),
                &s.current_period_end,
                (Some("authentication_required"), c.approval_url.as_deref()),
            )
            .await?;
        }
        Outcome::Declined => {
            let code = rules::decline(result.decline_code.as_deref());
            fail(
                tx,
                s,
                &c.period_end,
                c.sequence,
                c.attempts,
                Some(code),
                snapshot,
            )
            .await?;
        }
        Outcome::Pending => {}
    }
    Ok(())
}

/// Opens the next period of a due subscription (or resumes or ends it).
async fn renew(
    renewals: &dyn Renewals,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Locked,
) -> Result<()> {
    if s.status == "paused" {
        store::update(
            tx,
            &s.tenant,
            &s.id,
            &Change {
                status: "active",
                period_start: None,
                period_end: None,
                sequence: s.sequence,
                cancel_at_period_end: s.cancel_at_period_end,
            },
        )
        .await?;
        publish(
            tx,
            &s.tenant,
            "subscription.resumed",
            s,
            "active",
            (s.sequence, None),
            &s.current_period_end,
            (None, None),
        )
        .await?;
    } else if s.cancel_at_period_end {
        end(tx, s, true).await?;
    } else {
        let snapshot: Snapshot = view(&s.plan);
        let start = parse(&s.current_period_end)?;
        let end = rules::advance(
            start,
            &s.interval_unit,
            s.interval_count,
            snapshot.anchor_day.unwrap_or(start.day()),
        )?;
        let sequence = s.sequence + 1;
        match charge(renewals, tx, s, sequence, 1).await? {
            Some((order, attempt)) => {
                store::open_cycle(
                    tx,
                    &s.tenant,
                    &s.id,
                    sequence,
                    (&rfc(start), &rfc(end)),
                    s.amount_minor,
                    (&order, &attempt),
                )
                .await?;
            }
            None => {
                store::open_cycle_failed(
                    tx,
                    &s.tenant,
                    &s.id,
                    sequence,
                    (&rfc(start), &rfc(end)),
                    s.amount_minor,
                )
                .await?;
                let status =
                    rules::exhausted(snapshot.final_status.as_deref().unwrap_or("cancelled"));
                store::update(
                    tx,
                    &s.tenant,
                    &s.id,
                    &Change {
                        status,
                        period_start: None,
                        period_end: None,
                        sequence: s.sequence,
                        cancel_at_period_end: s.cancel_at_period_end,
                    },
                )
                .await?;
                publish(
                    tx,
                    &s.tenant,
                    "subscription.payment_failed",
                    s,
                    status,
                    (sequence, None),
                    &s.current_period_end,
                    (Some("other"), None),
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// A declined charge schedules the next retry, or ends the subscription once the plan's schedule is spent.
async fn fail(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Locked,
    period_end: &str,
    sequence: i32,
    attempts: i32,
    code: Option<&str>,
    snapshot: &Snapshot,
) -> Result<()> {
    let now = economic_time::now(&mut **tx, &s.tenant).await?;
    match rules::retry_at(now, &snapshot.retry_days, attempts) {
        Some(at) => {
            store::update_cycle(
                tx,
                &s.tenant,
                &s.id,
                sequence,
                &CycleChange {
                    status: "retrying",
                    order: None,
                    attempt: None,
                    attempts,
                    next_retry_at: Some(&rfc(at)),
                    decline_code: code,
                    action_url: None,
                },
            )
            .await?;
            store::update(
                tx,
                &s.tenant,
                &s.id,
                &Change {
                    status: "past_due",
                    period_start: None,
                    period_end: None,
                    sequence: s.sequence,
                    cancel_at_period_end: s.cancel_at_period_end,
                },
            )
            .await?;
            publish(
                tx,
                &s.tenant,
                "subscription.payment_failed",
                s,
                "past_due",
                (sequence, None),
                period_end,
                (code, None),
            )
            .await?;
        }
        None => {
            let status = rules::exhausted(snapshot.final_status.as_deref().unwrap_or("cancelled"));
            store::update_cycle(
                tx,
                &s.tenant,
                &s.id,
                sequence,
                &CycleChange {
                    status: "failed",
                    order: None,
                    attempt: None,
                    attempts,
                    next_retry_at: None,
                    decline_code: code,
                    action_url: None,
                },
            )
            .await?;
            store::update(
                tx,
                &s.tenant,
                &s.id,
                &Change {
                    status,
                    period_start: None,
                    period_end: None,
                    sequence: s.sequence,
                    cancel_at_period_end: s.cancel_at_period_end,
                },
            )
            .await?;
            let kind = if status == "cancelled" {
                "subscription.cancelled"
            } else {
                "subscription.payment_failed"
            };
            publish(
                tx,
                &s.tenant,
                kind,
                s,
                status,
                (sequence, None),
                period_end,
                (code, None),
            )
            .await?;
        }
    }
    Ok(())
}

/// The projection of one subscription with its latest cycles.
async fn project(
    a: &State,
    t: &str,
    s: &store::Subscription,
    merchant_view: bool,
) -> Result<Value> {
    let cycles = store::cycles(&a.db, t, &s.id).await?;
    Ok(
        json!({"id":s.id,"customerId":s.customer_id,"customerEmail":if merchant_view {json!(s.customer_email)} else {Value::Null},"instrumentId":s.instrument_id,"instrumentActive":s.instrument_active,"initialOrderId":s.initial_order_id,"productId":s.product_id,"productName":s.product_name,"plan":s.plan,"status":s.status,"amountMinor":s.amount_minor,"currency":s.currency,"currencyScale":s.currency_scale,"intervalUnit":s.interval_unit,"intervalCount":s.interval_count,"currentPeriodStart":s.current_period_start,"currentPeriodEnd":s.current_period_end,"trialEnd":s.trial_end,"cancelAtPeriodEnd":s.cancel_at_period_end,"pausedAt":s.paused_at,"cancelledAt":s.cancelled_at,"sequence":s.sequence,"revision":s.revision,"createdAt":s.created_at,
        "cycles":cycles.iter().map(|c|json!({"sequence":c.sequence,"periodStart":c.period_start,"periodEnd":c.period_end,"amountMinor":c.amount_minor,"status":c.status,"orderId":c.order_id,"attempts":c.attempts,"nextRetryAt":c.next_retry_at,"declineCode":c.decline_code,"actionUrl":c.action_url})).collect::<Vec<_>>()}),
    )
}

/// The shop's subscriptions for the merchant.
pub async fn merchant_list(a: &State, h: &RequestContext) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let mut out = Vec::new();
    for s in store::list(&a.db, &t, None).await? {
        out.push(project(a, &t, &s, true).await?);
    }
    Ok(json!({"subscriptions":out,"limit":200}))
}

/// A customer's own subscriptions.
pub async fn customer_list(a: &State, tenant: &str, customer: &str) -> Result<Value> {
    let mut out = Vec::new();
    for s in store::list(&a.db, tenant, Some(customer)).await? {
        out.push(project(a, tenant, &s, false).await?);
    }
    Ok(json!({"subscriptions":out}))
}

/// The JSON fields of a subscription command.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CommandInput {
    #[serde(deserialize_with = "lenient")]
    at_period_end: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

/// Ends the subscription a wholly withdrawn order started, in the transaction that accepted the withdrawal: a contract
/// the buyer withdrew from charges no further period. Any other order leaves its subscription as it is.
pub async fn end_with_order(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &str,
    order: &str,
) -> Result<()> {
    if !withdrawals::ended_contract(tx, tenant, order).await? {
        return Ok(());
    }
    let Some(s) = store::lock_of_order(tx, tenant, order).await? else {
        return Ok(());
    };
    if s.status == "cancelled" {
        return Ok(());
    }
    end(tx, &s, false).await
}

/// The order fields that lead to its subscription: only a later period names it, and its first order is known by its id.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Period {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    subscription: PeriodOf,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PeriodOf {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

/// Whether the subscription an order belongs to charges another period, and with it every part of its first order again.
pub async fn goes_on(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &str,
    order: &Value,
) -> Result<bool> {
    let period: Period = view(order);
    store::goes_on(tx, tenant, period.subscription.id.as_deref(), &period.id).await
}

/// Ends a subscription at once: nothing is charged any more, and its customer and the shop's flows hear about it.
async fn end(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Locked,
    cancel_at_period_end: bool,
) -> Result<()> {
    store::update(
        tx,
        &s.tenant,
        &s.id,
        &Change {
            status: "cancelled",
            period_start: None,
            period_end: None,
            sequence: s.sequence,
            cancel_at_period_end,
        },
    )
    .await?;
    store::void_open_cycles(tx, &s.tenant, &s.id).await?;
    publish(
        tx,
        &s.tenant,
        "subscription.cancelled",
        s,
        "cancelled",
        (s.sequence, None),
        &s.current_period_end,
        (None, None),
    )
    .await
}

/// Pauses, resumes or cancels one subscription (a customer only their own); cancellation never refunds automatically.
pub async fn command(
    a: &State,
    tenant: &str,
    customer: Option<&str>,
    id: &str,
    op: &str,
    input: &Value,
) -> Result<Value> {
    let args: CommandInput = view(input);
    if !["pause", "resume", "cancel"].contains(&op) {
        return Err(bad("Unknown subscription operation"));
    }
    let mut tx = a.db.begin().await?;
    let s = store::lock(&mut tx, tenant, id, customer)
        .await?
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Subscription not found".into(),
        ))?;
    if args.revision.is_some_and(|r| r != s.revision) {
        return Err(conflict("Subscription changed; reload it"));
    }
    let at_end = args.at_period_end.unwrap_or(customer.is_some());
    let next = rules::command(&s.status, op, at_end)?;
    let cancel_later = op == "cancel" && at_end && next != "cancelled";
    let revision = store::update(
        &mut tx,
        tenant,
        id,
        &Change {
            status: next,
            period_start: None,
            period_end: None,
            sequence: s.sequence,
            cancel_at_period_end: cancel_later || (s.cancel_at_period_end && op != "resume"),
        },
    )
    .await?;
    if next == "cancelled" {
        store::void_open_cycles(&mut tx, tenant, id).await?;
    }
    let kind = match (op, next) {
        ("pause", _) => Some("subscription.paused"),
        ("resume", _) => Some("subscription.resumed"),
        (_, "cancelled") => Some("subscription.cancelled"),
        _ => None,
    };
    if let Some(kind) = kind {
        publish(
            &mut tx,
            tenant,
            kind,
            &s,
            next,
            (s.sequence, None),
            &s.current_period_end,
            (None, None),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(json!({"id":id,"status":next,"cancelAtPeriodEnd":cancel_later,"revision":revision}))
}

/// A merchant command with `payments.manage` and explicit approval.
pub async fn merchant_command(
    a: &State,
    h: &RequestContext,
    id: &str,
    op: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    if view::<Approve>(input).approve != Some(true) {
        return Err(bad("approve=true required"));
    }
    command(a, &t, None, id, op, input).await
}

/// Explicit approval of a merchant command.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Approve {
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
}

/// The shop's plans.
pub async fn plans(a: &State, h: &RequestContext) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let rows = store::plans(&a.db, &t).await?;
    Ok(
        json!({"plans":rows.iter().map(|r|json!({"productId":r.product_id,"productName":r.product_name,"plan":r.plan(),"revision":r.revision})).collect::<Vec<_>>()}),
    )
}

/// The JSON fields of a plan edit.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlanInput {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    plan: Value,
}

/// Creates or changes a product's plan; existing subscriptions keep their frozen snapshot (no proration).
pub async fn save_plan(
    a: &State,
    h: &RequestContext,
    product: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    let args: PlanInput = view(input);
    let plan: Plan =
        serde_json::from_value(args.plan).map_err(|_| bad("Invalid subscription plan"))?;
    plan.validate()?;
    let mut tx = a.db.begin().await?;
    let revision =
        store::save_plan(&mut tx, &t, product, &plan, args.revision.unwrap_or(0)).await?;
    tx.commit().await?;
    Ok(json!({"productId":product,"plan":plan,"revision":revision}))
}

/// Refuses a checkout that mixes plan products of different intervals, or that buys a plan without an off-session consent the
/// method supports. Returns the plan the buyer agrees to, or nothing when no product has one.
pub async fn admit_checkout(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    products: &[String],
    off_session: bool,
    method_recurring: bool,
) -> Result<Option<AgreedPlan>> {
    let plans = store::plans_of(tx, tenant, products).await?;
    if plans.is_empty() {
        if off_session && !method_recurring {
            return Err(bad(
                "This payment method does not support merchant-initiated payments",
            ));
        }
        return Ok(None);
    }
    let first = (&plans[0].interval_unit, plans[0].interval_count);
    if plans.len()
        != products
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
        || plans
            .iter()
            .any(|p| (&p.interval_unit, p.interval_count) != first)
    {
        return Err(bad(
            "A subscription checkout contains only plan products with the same interval",
        ));
    }
    if !off_session || !method_recurring {
        return Err(bad(
            "Subscriptions need a saved payment method with consent to future charges",
        ));
    }
    Ok(plan_of_order(products, &plans))
}

/// A stable idempotency digest of a renewal placement.
pub fn fingerprint(key: &str, order: &Value) -> String {
    hash(&format!("{key}:{order}"))
}
