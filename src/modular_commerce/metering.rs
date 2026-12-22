//! Metered usage of a subscription: readings, and the close of a period with the tariff its agreement carries.
use super::{
    RateMeterReq, RecordMeterReq, enforce_kernel_authority, host_kernel_registry,
    kernel_store_for_app, map_kernel_err, strict_kernel_only_enabled,
};
use crate::foundation::App;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::{AttestationMode, MeterReading};
use veyndo_kernel::eis::{agreed_rule, sync_and_collect_evaluators};
use veyndo_kernel::store::{
    Binding, PeriodClose, PeriodCloseReceipt, PeriodSide, PgKernelStore, RuleLookup, SHOP_WORKER,
};
use veyndo_kernel::traits::VersionedPortId;
use veyndo_orders::domain::kernel_steps::BILL_USAGE;
use veyndo_orders::ports::{OrderFact, OrderRecord, kernel, order_of};
use veyndo_pricing::store::metering::{self as meters, StoredPeriodRating};

/// One reading as both stores keep it.
struct Reading<'a> {
    event: &'a str,
    source: &'a str,
    unit: &'a str,
    quantity: i64,
}

/// The kernel's name of a period. The agreement of an order can carry several subscriptions, so it includes theirs there.
fn kernel_period(agreement: &Agreement, subscription: &str, period: &str) -> String {
    if order_of(agreement) == subscription {
        period.to_string()
    } else {
        format!("{subscription}:{period}")
    }
}

/// The key of a period's close. Releases before agreements carried terms named the tariff in it as well.
fn close_key(agreement: &Agreement, period: &str, earlier_tariff: Option<&str>) -> String {
    match earlier_tariff {
        Some(tariff) => format!("rate:{}:{period}:{tariff}", agreement.id),
        None => format!("rate:{}:{period}", agreement.id),
    }
}

async fn record_reading(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    period: &str,
    reading: &Reading<'_>,
) -> Result<bool> {
    PgKernelStore::record_meter_reading_in_conn(
        conn,
        &MeterReading {
            tenant: tenant.into(),
            id: format!("mtr_{}_{period}_{}", agreement.id, reading.event),
            agreement_id: agreement.id.clone(),
            period_key: period.into(),
            meter_key: reading.source.into(),
            quantity: reading.quantity,
            unit: reading.unit.into(),
            idempotency_key: reading.event.into(),
            period_closed: false,
        },
    )
    .await
    .map_err(map_kernel_err)
}

pub(super) async fn exec_record_metering(a: &App, t: &str, req: RecordMeterReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    // The subscription's own lock comes first here and in the close, the kernel's meter lock second.
    let recorded = meters::record_measurement(
        &mut tx,
        t,
        &req.subscription_id,
        &req.external_event_id,
        &req.source,
        &req.meter_unit,
        req.quantity,
        &req.period_key,
    )
    .await?;
    let agreement = kernel()?
        .find_subscription_agreement(&mut tx, t, &req.subscription_id)
        .await?;
    enforce_kernel_authority(
        agreement.is_some(),
        "record_metering",
        strict_kernel_only_enabled(),
    )?;
    if let Some(agreement) = &agreement {
        record_reading(
            &mut tx,
            t,
            agreement,
            &kernel_period(agreement, &req.subscription_id, &req.period_key),
            &Reading {
                event: &req.external_event_id,
                source: &req.source,
                unit: &req.meter_unit,
                quantity: req.quantity,
            },
        )
        .await?;
    }
    tx.commit().await?;
    let mut val = serde_json::to_value(recorded).map_err(|e| bad(e.to_string()))?;
    if let Some(fields) = val.as_object_mut() {
        describe(fields, agreement.as_ref());
    }
    Ok(val)
}

fn describe(fields: &mut serde_json::Map<String, Value>, agreement: Option<&Agreement>) {
    match agreement {
        Some(agreement) => {
            fields.insert("authority".into(), json!("kernel"));
            fields.insert("kernelAgreementId".into(), json!(agreement.id));
        }
        None => {
            fields.insert(
                "authority".into(),
                json!("projection_only_no_kernel_agreement"),
            );
        }
    }
}

/// Readings from before the agreement existed belong to the same bill. `known` are the units the kernel already has.
async fn copy_earlier_readings(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    subscription: &str,
    period: &str,
    kernel_period: &str,
    known: i64,
) -> Result<()> {
    let measured = meters::period_measurements(&mut *conn, tenant, subscription, period).await?;
    if measured.iter().map(|row| row.quantity).sum::<i64>() == known {
        return Ok(());
    }
    for row in measured {
        record_reading(
            &mut *conn,
            tenant,
            agreement,
            kernel_period,
            &Reading {
                event: &row.external_event_id,
                source: &row.source,
                unit: &row.meter_unit,
                quantity: row.quantity,
            },
        )
        .await?;
    }
    Ok(())
}

/// Close the period in the kernel. `earlier_tariff` names the tariff of a period billed before agreements carried terms:
/// its first close answers, and a period the kernel never closed stays as it was billed.
async fn close_in_kernel(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    usage: &Usage<'_>,
    earlier_tariff: Option<&str>,
    rules: &RuleLookup<'_>,
) -> Result<Option<PeriodCloseReceipt>> {
    let Usage {
        subscription,
        period: period_key,
        actor,
    } = *usage;
    let period = kernel_period(agreement, subscription, period_key);
    let (known, closed) =
        PgKernelStore::meter_period_in_conn(&mut *conn, tenant, &agreement.id, &period)
            .await
            .map_err(map_kernel_err)?;
    if earlier_tariff.is_some() && !closed {
        return Ok(None);
    }
    let key = close_key(agreement, &period, earlier_tariff);
    if !closed {
        copy_earlier_readings(
            &mut *conn,
            tenant,
            agreement,
            subscription,
            period_key,
            &period,
            known,
        )
        .await?;
    }
    let receipt = PgKernelStore::close_agreed_period_in_conn(
        &mut *conn,
        &PeriodClose {
            tenant,
            agreement_id: &agreement.id,
            period_key: &period,
            buyer: PeriodSide {
                account_prefix: "acct:buyer",
                holder: "buyer",
            },
            seller: PeriodSide {
                account_prefix: "acct:seller",
                holder: "seller",
            },
            idempotency_key: &key,
            actor,
        },
        rules,
    )
    .await
    .map_err(map_kernel_err)?;
    // An order with a metered line gets the bill as evidence; the line stays open for the next period.
    kernel()?
        .attest(
            conn,
            tenant,
            order_of(agreement),
            OrderFact {
                obligation: BILL_USAGE,
                record: Some(OrderRecord {
                    id: subscription,
                    line: None,
                    may_add: false,
                }),
                mode: AttestationMode::Evidence,
                event: "usage.period_billed",
                evidence: json!({
                    "subscriptionId": subscription,
                    "periodKey": period_key,
                    "units": receipt.units,
                    "totalMinor": receipt.bill.total_minor,
                    "currency": receipt.bill.currency,
                    "ledgerTransactionId": receipt.ledger_transaction_id,
                }),
                key: &format!("usage:{period}:billed"),
            },
        )
        .await?;
    Ok(Some(receipt))
}

/// The published model a bill took its tariff from, with the number of the amendment that changed it.
fn tariff_version(agreement: &Agreement, terms_seq: i32) -> String {
    match terms_seq {
        0 => agreement.model_lock_id.clone(),
        seq => format!("{}+amended.{seq}", agreement.model_lock_id),
    }
}

/// A period of a subscription and who closes it.
#[derive(Clone, Copy)]
pub(super) struct Usage<'a> {
    pub(super) subscription: &'a str,
    pub(super) period: &'a str,
    /// The principal who asks, or the shop when the period is over.
    pub(super) actor: &'a str,
}

/// A billed period: its invoiceable row and, for an agreement of the kernel, what closed it.
pub(super) struct Billed {
    stored: StoredPeriodRating,
    closed: Option<PeriodCloseReceipt>,
}

/// Bill a period once. `billed` is its row if it has one; read it with [`meters::billed_period`] first, which holds the
/// subscription.
async fn bill(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&Agreement>,
    usage: &Usage<'_>,
    billed: Option<StoredPeriodRating>,
    rules: &RuleLookup<'_>,
) -> Result<Billed> {
    let earlier_tariff = billed
        .as_ref()
        .filter(|row| !row.agreed)
        .map(|row| row.tariff_version.clone());
    let closed = match agreement {
        Some(agreement) => {
            close_in_kernel(
                &mut *conn,
                tenant,
                agreement,
                usage,
                earlier_tariff.as_deref(),
                rules,
            )
            .await?
        }
        None => None,
    };
    let stored = match (billed, agreement, &closed) {
        (Some(row), _, _) => row,
        (None, Some(agreement), Some(closed)) => {
            meters::keep_billed_period(
                conn,
                tenant,
                usage.subscription,
                usage.period,
                &tariff_version(agreement, closed.bill.terms_seq),
                &closed.bill,
            )
            .await?
        }
        _ => {
            return Err(conflict(
                "The subscription has no agreement; a period is billed with the tariff its agreement carries",
            ));
        }
    };
    Ok(Billed { stored, closed })
}

/// The subscriptions a period of an agreement is billed for: every one that ever measured something, else the only one
/// the order started, else the order itself. So a base fee is charged once per meter, also in a period without usage.
async fn subscriptions(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<String>> {
    let own = order_of(agreement);
    let measured = PgKernelStore::metered_subjects_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    if !measured.is_empty() {
        let named = measured.into_iter();
        return Ok(named
            .map(|name| if name.is_empty() { own.into() } else { name })
            .collect());
    }
    let started = veyndo_payments::store::subscriptions::of_order(conn, tenant, own).await?;
    Ok(match <[String; 1]>::try_from(started) {
        Ok([only]) => vec![only],
        Err(_) => vec![own.into()],
    })
}

/// Wait for everybody who measures or bills one of the agreement's subscriptions, then for the agreement itself, and
/// return those subscriptions. Everyone takes the two in this order, so all subscriptions come before the agreement.
pub(super) async fn hold_meters(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<String>> {
    let mut held = subscriptions(&mut *conn, tenant, agreement).await?;
    held.sort();
    for subscription in &held {
        meters::hold(&mut *conn, tenant, subscription).await?;
    }
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let mut now = subscriptions(conn, tenant, agreement).await?;
    now.sort();
    if now != held {
        return Err(conflict(
            "Another subscription of the agreement was measured at this moment; its periods are closed together",
        ));
    }
    Ok(held)
}

/// Bill a period that is over for the shop itself, for the subscriptions [`hold_meters`] returned. One a person closed
/// before stays as it is.
pub(super) async fn bill_due_period(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (subscriptions, period): (&[String], &str),
    rules: &RuleLookup<'_>,
) -> Result<()> {
    for subscription in subscriptions {
        let usage = Usage {
            subscription,
            period,
            actor: SHOP_WORKER,
        };
        let billed =
            meters::billed_period(&mut *conn, tenant, usage.subscription, usage.period).await?;
        let named = kernel_period(agreement, usage.subscription, usage.period);
        let (_, closed) =
            PgKernelStore::meter_period_in_conn(&mut *conn, tenant, &agreement.id, &named)
                .await
                .map_err(map_kernel_err)?;
        if !closed {
            bill(&mut *conn, tenant, Some(agreement), &usage, billed, rules).await?;
        }
    }
    Ok(())
}

/// Bill a period of a subscription, within the mandate of the person who asks if they hold one. The request names only
/// the subscription and the period; the agreement states the price.
pub(super) async fn exec_rate_metering(
    a: &App,
    t: &str,
    principal: &str,
    req: RateMeterReq,
) -> Result<Value> {
    let store = kernel_store_for_app(a);
    // A process that has not priced for this shop yet loads the shop's own rules first.
    let loaded = sync_and_collect_evaluators(&store, host_kernel_registry(), t).await;
    let mut action = store
        .begin_shop_action(t, principal, "close_billing_period")
        .await
        .map_err(map_kernel_err)?;
    let billed =
        meters::billed_period(action.conn(), t, &req.subscription_id, &req.period_key).await?;
    let agreement = kernel()?
        .find_subscription_agreement(action.conn(), t, &req.subscription_id)
        .await?;
    enforce_kernel_authority(
        agreement.is_some(),
        "rate_metering",
        strict_kernel_only_enabled(),
    )?;
    let usage = Usage {
        subscription: &req.subscription_id,
        period: &req.period_key,
        actor: principal,
    };
    let rules = |rule: &VersionedPortId| {
        agreed_rule(host_kernel_registry(), t, rule)
            .map_err(|missing| loaded.as_ref().err().cloned().unwrap_or(missing))
    };
    let Billed { stored, closed } =
        bill(action.conn(), t, agreement.as_ref(), &usage, billed, &rules).await?;
    if let (Some(agreement), Some(closed)) = (&agreement, &closed)
        && closed.created
    {
        // The subject names the period as `eis.close_billing_period` does: it is the same action.
        let period = kernel_period(agreement, &req.subscription_id, &req.period_key);
        action = action
            .reserve(Binding {
                subject: &format!("period:{}|{period}", agreement.id),
                amount_minor: closed.bill.total_minor,
                unit: &closed.bill.currency,
                reference: &close_key(agreement, &period, None),
                approval_digest: req.approval_digest.as_deref(),
            })
            .await
            .map_err(map_kernel_err)?;
    }
    action.commit().await.map_err(map_kernel_err)?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    if let Some(fields) = val.as_object_mut() {
        describe(fields, agreement.as_ref());
        if let Some(closed) = closed {
            fields.insert("kernelPeriodQty".into(), json!(closed.units));
            fields.insert("kernelTotalMinor".into(), json!(closed.bill.total_minor));
            if let Some(id) = closed.ledger_transaction_id {
                fields.insert("kernelLedgerTxId".into(), json!(id));
            }
        }
    }
    Ok(val)
}
