//! Metered usage: deduplicated readings and the one-way close of a period with the amount its valuation gave.
use super::PgKernelStore;
use super::history::{meter_period_id, record_meter_close};
use crate::effects::MeterReading;
use crate::ledger::{LedgerEntry, LedgerTransaction};
use crate::references::impersonal;
use crate::traits::{KernelError, ValuationPort};
use crate::valuation::ValuationInput;
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// A period to close, with the total its pinned valuation gave for exactly `units` of usage.
#[derive(Clone, Copy, Debug)]
pub struct PeriodClose<'a> {
    pub tenant: &'a str,
    pub agreement_id: &'a str,
    pub period_key: &'a str,
    pub units: i64,
    pub total_minor: i64,
    pub buyer_acct: &'a str,
    pub seller_acct: &'a str,
    pub currency: &'a str,
    pub idempotency_key: &'a str,
}

/// The posting of a closed period, its usage, and whether this call closed it.
#[derive(Clone, Debug)]
pub struct PeriodCloseReceipt {
    pub ledger_transaction_id: Option<String>,
    pub units: i64,
    pub total_minor: i64,
    pub created: bool,
}

/// Lets readings and the close of one agreement run one after the other, also before the first reading exists.
async fn lock_meter(
    conn: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
) -> Result<(), KernelError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 7735))",
        serde_json::json!([tenant, agreement_id]).to_string()
    )
    .execute(conn)
    .await
    .map_err(|e| KernelError::internal(format!("lock meter failed: {e}")))?;
    Ok(())
}

impl PgKernelStore {
    /// Atom 7: Deduplicated usage reading inside an active tenant transaction.
    ///
    /// Returns whether the reading is new. A repeated key with other facts is a conflict; a repeated key
    /// after the period closed still reports the stored reading, a new reading does not.
    pub async fn record_meter_reading_in_conn(
        conn: &mut PgConnection,
        reading: &MeterReading,
    ) -> Result<bool, KernelError> {
        if reading.quantity < 0 {
            return Err(KernelError::validation(
                "meter quantity must be non-negative",
            ));
        }
        lock_meter(&mut *conn, &reading.tenant, &reading.agreement_id).await?;
        let known = sqlx::query!(
            r#"
            SELECT meter_key AS "meter_key!", quantity AS "quantity!", unit AS "unit!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3 AND idempotency_key = $4
            "#,
            reading.tenant,
            reading.agreement_id,
            reading.period_key,
            reading.idempotency_key
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("check meter reading failed: {e}")))?;
        if let Some(known) = known {
            if known.meter_key != reading.meter_key
                || known.quantity != reading.quantity
                || known.unit != reading.unit
            {
                return Err(KernelError::conflict(format!(
                    "meter reading '{}' already recorded with different facts",
                    reading.idempotency_key
                )));
            }
            return Ok(false);
        }
        let already_closed = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(bool_or(period_closed), false) AS "closed!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            "#,
            reading.tenant,
            reading.agreement_id,
            reading.period_key
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("check closed meter period failed: {e}")))?;
        if already_closed {
            return Err(KernelError::conflict(format!(
                "billing period '{}' is closed",
                reading.period_key
            )));
        }
        for (field, value) in [
            ("periodKey", &reading.period_key),
            ("meterKey", &reading.meter_key),
            ("unit", &reading.unit),
            ("idempotencyKey", &reading.idempotency_key),
        ] {
            impersonal(field, value)?;
        }
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_meter_readings (
                tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, period_closed
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, false)
            "#,
            reading.tenant,
            reading.id,
            reading.agreement_id,
            reading.period_key,
            reading.meter_key,
            reading.quantity,
            reading.unit,
            reading.idempotency_key
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert meter reading failed: {e}")))?;
        Ok(true)
    }

    /// Atom 7: Deduplicated usage reading per `(tenant, agreement, period, idempotency_key)`.
    pub async fn record_meter_reading(&self, reading: &MeterReading) -> Result<bool, KernelError> {
        let mut tx = self.begin_tenant_tx(&reading.tenant).await?;
        let created = Self::record_meter_reading_in_conn(&mut tx, reading).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit meter reading failed: {e}")))?;
        Ok(created)
    }

    /// Usage recorded for a period and whether it is closed.
    pub async fn meter_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
    ) -> Result<(i64, bool), KernelError> {
        lock_meter(&mut *conn, tenant, agreement_id).await?;
        let row = sqlx::query!(
            r#"
            SELECT COALESCE(SUM(quantity), 0)::bigint AS "units!",
                   COALESCE(bool_or(period_closed), false) AS "closed!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            "#,
            tenant,
            agreement_id,
            period_key
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read meter period failed: {e}")))?;
        Ok((row.units, row.closed))
    }

    /// The receipt of a period this key closed before; any other close of the period is a conflict.
    async fn closed_before(
        conn: &mut PgConnection,
        close: &PeriodClose<'_>,
        units: i64,
    ) -> Result<PeriodCloseReceipt, KernelError> {
        let recorded = sqlx::query_scalar!(
            r#"
            SELECT payload AS "payload!" FROM public.kernel_state_events
            WHERE tenant = $1 AND entity_kind = 'meter_period' AND entity_id = $2
            ORDER BY seq DESC LIMIT 1
            "#,
            close.tenant,
            meter_period_id(close.agreement_id, close.period_key)
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("read meter close failed: {e}")))?
        .unwrap_or_default();
        let transaction =
            Self::find_ledger_transaction_in_conn(&mut *conn, close.tenant, close.idempotency_key)
                .await?;
        let total = match &transaction {
            Some(id) => sqlx::query_scalar!(
                r#"
                SELECT COALESCE(SUM(debit_minor), 0)::bigint AS "total!"
                FROM public.kernel_ledger_entries WHERE tenant = $1 AND transaction_id = $2
                "#,
                close.tenant,
                id
            )
            .fetch_one(conn)
            .await
            .map_err(|e| KernelError::internal(format!("read closed amount failed: {e}")))?,
            None => 0,
        };
        let same_key = recorded.get("idempotency_key").and_then(|k| k.as_str())
            == Some(close.idempotency_key)
            || transaction.is_some();
        if !same_key || total != close.total_minor || units != close.units {
            return Err(KernelError::conflict(format!(
                "billing period '{}' on agreement '{}' already closed",
                close.period_key, close.agreement_id
            )));
        }
        Ok(PeriodCloseReceipt {
            ledger_transaction_id: transaction,
            units,
            total_minor: total,
            created: false,
        })
    }

    /// Atom 6+7: Close a period once with an amount valued outside, and post it as receivable against revenue.
    ///
    /// The amount covers `close.units`; other recorded usage is a conflict. The same key returns the first close.
    pub async fn close_valued_period_in_conn(
        conn: &mut PgConnection,
        close: &PeriodClose<'_>,
    ) -> Result<PeriodCloseReceipt, KernelError> {
        if close.total_minor < 0 {
            return Err(KernelError::validation("period total must be non-negative"));
        }
        let (units, closed) = Self::meter_period_in_conn(
            &mut *conn,
            close.tenant,
            close.agreement_id,
            close.period_key,
        )
        .await?;
        if closed {
            return Self::closed_before(conn, close, units).await;
        }
        if units != close.units {
            return Err(KernelError::conflict(format!(
                "period '{}' holds {units} recorded units, the valuation covers {}",
                close.period_key, close.units
            )));
        }
        let marked = sqlx::query!(
            r#"
            UPDATE public.kernel_meter_readings
            SET period_closed = true
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            "#,
            close.tenant,
            close.agreement_id,
            close.period_key
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("mark billing period closed failed: {e}")))?;
        if marked.rows_affected() == 0 {
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_meter_readings (
                    tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, period_closed
                )
                VALUES ($1, $2, $3, $4, '_period_close', 0, 'unit', $5, true)
                "#,
                close.tenant,
                uuid::Uuid::new_v4().to_string(),
                close.agreement_id,
                close.period_key,
                format!("close:{}:{}", close.period_key, close.idempotency_key)
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert close marker failed: {e}")))?;
        }
        let posted = if close.total_minor > 0 {
            let ltx = LedgerTransaction {
                tenant: close.tenant.to_string(),
                id: format!("tx-period-{}", uuid::Uuid::new_v4()),
                agreement_id: Some(close.agreement_id.to_string()),
                idempotency_key: close.idempotency_key.to_string(),
                description: format!(
                    "Close billing period {} ({units} metered units)",
                    close.period_key
                ),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit(close.buyer_acct, close.currency, close.total_minor),
                    LedgerEntry::credit(close.seller_acct, close.currency, close.total_minor),
                ],
            };
            Some(
                Self::post_ledger_in_conn(&mut *conn, &ltx)
                    .await?
                    .transaction_id,
            )
        } else {
            None
        };
        record_meter_close(conn, close).await?;
        Ok(PeriodCloseReceipt {
            ledger_transaction_id: posted,
            units,
            total_minor: close.total_minor,
            created: true,
        })
    }

    /// Atom 6+7: Close a metered billing period inside an active tenant connection, valued by a linear port.
    #[allow(clippy::too_many_arguments)]
    pub async fn close_billing_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
        port: &dyn ValuationPort,
        buyer_acct: &str,
        seller_acct: &str,
        unit_minor_per_unit: i64,
        tax_bps: u32,
        currency: &str,
        idempotency_key: &str,
    ) -> Result<(Option<LedgerTransaction>, i64), KernelError> {
        let (units, _) =
            Self::meter_period_in_conn(&mut *conn, tenant, agreement_id, period_key).await?;
        let usage_units = u64::try_from(units)
            .map_err(|_| KernelError::validation("negative meter sum cannot be billed"))?;
        let total_minor = if usage_units == 0 {
            0
        } else {
            port.evaluate(ValuationInput {
                selection_key: format!("period:{period_key}"),
                unit_minor: unit_minor_per_unit,
                quantity: 0,
                usage_units,
                tax_bps,
                currency: currency.to_string(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            })
            .map_err(|e| KernelError::validation(format!("period valuation failed: {e}")))?
            .total_minor
        };
        let receipt = Self::close_valued_period_in_conn(
            &mut *conn,
            &PeriodClose {
                tenant,
                agreement_id,
                period_key,
                units,
                total_minor,
                buyer_acct,
                seller_acct,
                currency,
                idempotency_key,
            },
        )
        .await?;
        let transaction = match receipt.ledger_transaction_id {
            Some(id) => Some(Self::ledger_transaction_in_conn(conn, tenant, &id).await?),
            None => None,
        };
        Ok((transaction, receipt.units))
    }

    /// Atom 6+7: Close a metered billing period once under TX lock, evaluate usage via pinned ValuationPort, and post balanced receivable/revenue entries.
    #[allow(clippy::too_many_arguments)]
    pub async fn close_billing_period(
        &self,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
        port: &dyn ValuationPort,
        buyer_acct: &str,
        seller_acct: &str,
        unit_minor_per_unit: i64,
        tax_bps: u32,
        currency: &str,
        idempotency_key: &str,
    ) -> Result<(Option<LedgerTransaction>, i64), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::close_billing_period_in_conn(
            &mut tx,
            tenant,
            agreement_id,
            period_key,
            port,
            buyer_acct,
            seller_acct,
            unit_minor_per_unit,
            tax_bps,
            currency,
            idempotency_key,
        )
        .await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit close_billing_period failed: {e}"))
        })?;
        Ok(out)
    }
}
