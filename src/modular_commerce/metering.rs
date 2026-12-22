//! Metered usage of a subscription: the rated period and its kernel close share one valuation, one key and one transaction.
use super::{
    RateMeterReq, RecordMeterReq, enforce_kernel_authority, kernel_store_for_app, map_kernel_err,
    strict_kernel_only_enabled,
};
use crate::foundation::App;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Result, bad};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::{AttestationMode, MeterReading};
use veyndo_kernel::ledger::LedgerAccount;
use veyndo_kernel::store::{Binding, PeriodClose, PeriodCloseReceipt, PgKernelStore};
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

/// The key of a period's close: one bill for each tariff version.
fn close_key(agreement: &Agreement, period: &str, tariff_version: &str) -> String {
    format!("rate:{}:{period}:{tariff_version}", agreement.id)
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

/// Close the period in the kernel with exactly the units and the total the tariff gave.
async fn close_in_kernel(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    rated: &StoredPeriodRating,
) -> Result<PeriodCloseReceipt> {
    let subscription = rated.subscription_id.as_str();
    let period = kernel_period(agreement, subscription, &rated.period_key);
    let (units, closed) =
        PgKernelStore::meter_period_in_conn(&mut *conn, tenant, &agreement.id, &period)
            .await
            .map_err(map_kernel_err)?;
    if !closed && units != rated.total_units {
        // Readings from before the agreement existed belong to the same bill.
        let readings =
            meters::period_measurements(&mut *conn, tenant, subscription, &rated.period_key)
                .await?;
        for row in &readings {
            record_reading(
                &mut *conn,
                tenant,
                agreement,
                &period,
                &Reading {
                    event: &row.external_event_id,
                    source: &row.source,
                    unit: &row.meter_unit,
                    quantity: row.quantity,
                },
            )
            .await?;
        }
    }
    let currency = rated.currency.as_str();
    let buyer = format!("acct:buyer:{}:{currency}", agreement.id);
    let seller = format!("acct:seller:{}:{currency}", agreement.id);
    for (account, holder, kind) in [
        (&buyer, "buyer", "receivable"),
        (&seller, "seller", "revenue"),
    ] {
        PgKernelStore::ensure_ledger_account_in_conn(
            &mut *conn,
            &LedgerAccount {
                tenant: tenant.into(),
                id: account.clone(),
                agreement_id: Some(agreement.id.clone()),
                holder_ref: holder.into(),
                account_kind: kind.into(),
                unit: currency.into(),
                balance_minor: 0,
                revision: 1,
            },
        )
        .await
        .map_err(map_kernel_err)?;
    }
    let closed = PgKernelStore::close_valued_period_in_conn(
        &mut *conn,
        &PeriodClose {
            tenant,
            agreement_id: &agreement.id,
            period_key: &period,
            units: rated.total_units,
            total_minor: rated.rated.total_minor,
            buyer_acct: &buyer,
            seller_acct: &seller,
            currency,
            idempotency_key: &close_key(agreement, &period, &rated.tariff_version),
        },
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
                    "periodKey": rated.period_key,
                    "units": closed.units,
                    "totalMinor": closed.total_minor,
                    "currency": currency,
                    "ledgerTransactionId": closed.ledger_transaction_id,
                }),
                key: &format!("usage:{period}:billed"),
            },
        )
        .await?;
    Ok(closed)
}

/// Rate a period and close it in the kernel, within the mandate of the person who asks if they hold one.
pub(super) async fn exec_rate_metering(
    a: &App,
    t: &str,
    principal: &str,
    req: RateMeterReq,
) -> Result<Value> {
    let mut action = kernel_store_for_app(a)
        .begin_shop_action(t, principal, "close_billing_period")
        .await
        .map_err(map_kernel_err)?;
    let rated = meters::rate_period(
        action.conn(),
        t,
        &req.subscription_id,
        &req.period_key,
        &req.tariff_version,
        &req.currency,
        &req.meter_unit,
        &req.tariff,
    )
    .await?;
    let agreement = kernel()?
        .find_subscription_agreement(action.conn(), t, &req.subscription_id)
        .await?;
    enforce_kernel_authority(
        agreement.is_some(),
        "rate_metering",
        strict_kernel_only_enabled(),
    )?;
    let closed = match &agreement {
        Some(agreement) => Some(close_in_kernel(action.conn(), t, agreement, &rated).await?),
        None => None,
    };
    if let (Some(agreement), Some(closed)) = (&agreement, &closed)
        && closed.created
    {
        // The subject names the period as `eis.close_billing_period` does: it is the same action.
        let period = kernel_period(agreement, &req.subscription_id, &req.period_key);
        action = action
            .reserve(Binding {
                subject: &format!("period:{}|{period}", agreement.id),
                amount_minor: closed.total_minor,
                unit: &rated.currency,
                reference: &close_key(agreement, &period, &rated.tariff_version),
                approval_digest: req.approval_digest.as_deref(),
            })
            .await
            .map_err(map_kernel_err)?;
    }
    action.commit().await.map_err(map_kernel_err)?;
    let mut val = serde_json::to_value(rated).map_err(|e| bad(e.to_string()))?;
    if let Some(fields) = val.as_object_mut() {
        describe(fields, agreement.as_ref());
        if let Some(closed) = closed {
            fields.insert("kernelPeriodQty".into(), json!(closed.units));
            fields.insert("kernelTotalMinor".into(), json!(closed.total_minor));
            if let Some(id) = closed.ledger_transaction_id {
                fields.insert("kernelLedgerTxId".into(), json!(id));
            }
        }
    }
    Ok(val)
}
