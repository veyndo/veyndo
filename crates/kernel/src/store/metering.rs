//! Metered usage: deduplicated readings and the one-way close of a period with the terms its agreement carries.
use super::PgKernelStore;
use super::history::{meter_period_id, record_meter_close};
use crate::effects::MeterReading;
use crate::ledger::{LedgerAccount, LedgerEntry, LedgerTransaction};
use crate::references::impersonal;
use crate::terms::{MeteredUsage, PeriodBill, TermsInForce};
use crate::traits::{KernelError, ValuationPort, VersionedPortId};
use sqlx::PgConnection;
use std::sync::Arc;

/// One side of a period's posting. Its account is `<prefix>:<agreement>:<currency>`, opened when needed.
#[derive(Clone, Copy, Debug)]
pub struct PeriodSide<'a> {
    pub account_prefix: &'a str,
    pub holder: &'a str,
}

/// A period to close. Nothing here states a price: the agreement does.
#[derive(Clone, Copy, Debug)]
pub struct PeriodClose<'a> {
    pub tenant: &'a str,
    pub agreement_id: &'a str,
    pub period_key: &'a str,
    pub buyer: PeriodSide<'a>,
    pub seller: PeriodSide<'a>,
    pub idempotency_key: &'a str,
    /// The principal who closes the period, or [`super::SHOP_WORKER`]. The history keeps it.
    pub actor: &'a str,
}

/// Finds the price rule an agreement names, by its digest. It must fail when the code is missing.
pub type RuleLookup<'a> =
    dyn Fn(&VersionedPortId) -> Result<Arc<dyn ValuationPort>, KernelError> + Send + Sync + 'a;

/// The posting of a closed period, its usage, and whether this call closed it.
#[derive(Clone, Debug)]
pub struct PeriodCloseReceipt {
    pub ledger_transaction_id: Option<String>,
    pub units: i64,
    pub bill: PeriodBill,
    pub created: bool,
}

/// Lets readings, the close and a change of terms of one agreement run one after the other, also before the first
/// reading exists. The agreement comes first, as in every other change to it: a reading, a posting and an attestation
/// need its row later, while an amendment holds it from the start.
pub(super) async fn lock_meter(
    conn: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
) -> Result<(), KernelError> {
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, agreement_id).await?;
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
    /// after the period closed still reports the stored reading, a new reading does not. An agreement the shop bills
    /// by itself takes readings for the periods it still bills only.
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
        Self::admit_period(
            &mut *conn,
            &reading.tenant,
            &reading.agreement_id,
            &reading.period_key,
        )
        .await?;
        for (field, value) in [
            ("periodKey", &reading.period_key),
            ("meterKey", &reading.meter_key),
            ("unit", &reading.unit),
            ("idempotencyKey", &reading.idempotency_key),
        ] {
            impersonal(field, value)?;
        }
        // The meter is locked, so terms that are stored were agreed before this reading, also while the clock of a
        // sandbox stands still.
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_meter_readings (
                tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, period_closed, recorded_at
            )
            SELECT $1, $2, $3, $4, $5, $6, $7, $8, false, GREATEST(public.economic_now(), MAX(effective_from))
            FROM public.kernel_agreement_terms WHERE tenant = $1 AND agreement_id = $3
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
    ///
    /// The history names the key that closed the period. Only a close from before that history is known by its posting.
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
        // A period that cost nothing posted nothing; its key may have posted something else since.
        let transaction = if recorded.get("total_minor").and_then(|m| m.as_i64()) == Some(0) {
            None
        } else {
            Self::find_ledger_transaction_in_conn(&mut *conn, close.tenant, close.idempotency_key)
                .await?
        };
        let same_key = match recorded.get("idempotency_key").and_then(|k| k.as_str()) {
            Some(key) => key == close.idempotency_key,
            None => transaction.is_some(),
        };
        if !same_key {
            return Err(KernelError::conflict(format!(
                "billing period '{}' on agreement '{}' already closed",
                close.period_key, close.agreement_id
            )));
        }
        let mut bill = match recorded.get("bill") {
            Some(bill) => serde_json::from_value::<PeriodBill>(bill.clone())
                .map_err(|e| KernelError::internal(format!("decode period bill failed: {e}")))?,
            None => PeriodBill::default(),
        };
        // The books are the source of the amount, also for a period an earlier release closed.
        if let Some(id) = &transaction {
            let posted = Self::ledger_transaction_in_conn(conn, close.tenant, id).await?;
            let mut debits = posted
                .entries
                .iter()
                .filter(|entry| entry.side == crate::ledger::EntrySide::Debit);
            bill.total_minor = debits.clone().map(|entry| entry.amount_minor).sum();
            if let Some(entry) = debits.next_back() {
                bill.currency.clone_from(&entry.unit);
            }
        }
        Ok(PeriodCloseReceipt {
            ledger_transaction_id: transaction,
            units,
            bill,
            created: false,
        })
    }

    /// Usage of a period by unit and meter.
    async fn period_usage(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
    ) -> Result<Vec<MeteredUsage>, KernelError> {
        sqlx::query_as!(
            MeteredUsage,
            r#"
            SELECT unit AS "unit!", meter_key AS "meter_key!", SUM(quantity)::bigint AS "quantity!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            GROUP BY unit, meter_key ORDER BY unit, meter_key
            "#,
            tenant,
            agreement_id,
            period_key
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read period usage failed: {e}")))
    }

    /// Refuse the readings of a period as long as they can still be corrected: once recorded, a reading no agreed tariff
    /// line prices would keep the whole period from being billed.
    pub async fn check_period_lines_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
    ) -> Result<(), KernelError> {
        let TermsInForce { terms, .. } =
            Self::period_terms(&mut *conn, tenant, agreement_id, period_key).await?;
        let usage = Self::period_usage(conn, tenant, agreement_id, period_key).await?;
        terms.check_usage(&usage)
    }

    /// Atom 6+7: Close a period once and post what the agreement's own terms give for its usage.
    ///
    /// Tariff, price rule, tax basis and currency come from the terms that were in force when the period began. The
    /// same key returns the first close; another key for a closed period is a conflict.
    pub async fn close_agreed_period_in_conn(
        conn: &mut PgConnection,
        close: &PeriodClose<'_>,
        rules: &RuleLookup<'_>,
    ) -> Result<PeriodCloseReceipt, KernelError> {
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
        Self::admit_period(
            &mut *conn,
            close.tenant,
            close.agreement_id,
            close.period_key,
        )
        .await?;
        let TermsInForce { seq, terms, .. } = Self::period_terms(
            &mut *conn,
            close.tenant,
            close.agreement_id,
            close.period_key,
        )
        .await?;
        let usage = Self::period_usage(
            &mut *conn,
            close.tenant,
            close.agreement_id,
            close.period_key,
        )
        .await?;
        let now = sqlx::query_scalar!(
            r#"SELECT EXTRACT(EPOCH FROM public.economic_now())::bigint AS "now!""#
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("read server time failed: {e}")))?;
        let rule = rules(&terms.price_rule)?;
        let rated = terms.rate(close.period_key, &usage, rule.as_ref(), now)?;
        let bill = PeriodBill {
            total_minor: rated
                .iter()
                .try_fold(0_i64, |sum, part| sum.checked_add(part.total_minor))
                .ok_or_else(|| KernelError::validation("the period amount is too large"))?,
            currency: terms.currency.code,
            terms_seq: seq,
            price_rule: Some(terms.price_rule),
            rated,
        };
        Self::mark_period_closed(&mut *conn, close).await?;
        let posted = Self::post_period(&mut *conn, close, units, &bill).await?;
        record_meter_close(conn, close, &bill).await?;
        Ok(PeriodCloseReceipt {
            ledger_transaction_id: posted,
            units,
            bill,
            created: true,
        })
    }

    /// Mark the readings of a period closed; a period without readings gets a marker, so it cannot be billed twice.
    async fn mark_period_closed(
        conn: &mut PgConnection,
        close: &PeriodClose<'_>,
    ) -> Result<(), KernelError> {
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
        if marked.rows_affected() > 0 {
            return Ok(());
        }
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
        .execute(conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert close marker failed: {e}")))?;
        Ok(())
    }

    /// Post the billed amount as receivable against revenue. A period that costs nothing posts nothing. A key that posted
    /// before belongs to another period or call, so it cannot stand for this one.
    async fn post_period(
        conn: &mut PgConnection,
        close: &PeriodClose<'_>,
        units: i64,
        bill: &PeriodBill,
    ) -> Result<Option<String>, KernelError> {
        if bill.total_minor == 0 {
            return Ok(None);
        }
        let account = |side: PeriodSide<'_>| {
            format!(
                "{}:{}:{}",
                side.account_prefix, close.agreement_id, bill.currency
            )
        };
        let (buyer, seller) = (account(close.buyer), account(close.seller));
        for (id, holder, kind) in [
            (&buyer, close.buyer.holder, "receivable"),
            (&seller, close.seller.holder, "revenue"),
        ] {
            Self::ensure_ledger_account_in_conn(
                &mut *conn,
                &LedgerAccount {
                    tenant: close.tenant.to_string(),
                    id: id.clone(),
                    agreement_id: Some(close.agreement_id.to_string()),
                    holder_ref: holder.to_string(),
                    account_kind: kind.into(),
                    unit: bill.currency.clone(),
                    balance_minor: 0,
                    revision: 1,
                },
            )
            .await?;
        }
        let posted = Self::post_ledger_in_conn(
            conn,
            &LedgerTransaction {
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
                    LedgerEntry::debit(&buyer, &bill.currency, bill.total_minor),
                    LedgerEntry::credit(&seller, &bill.currency, bill.total_minor),
                ],
            },
        )
        .await?;
        if !posted.created {
            return Err(KernelError::conflict(format!(
                "key '{}' already posted '{}'; close billing period '{}' with a key of its own",
                close.idempotency_key, posted.transaction_id, close.period_key
            )));
        }
        Ok(Some(posted.transaction_id))
    }

    /// Atom 6+7: Close a period with the agreement's own terms in a transaction of its own.
    pub async fn close_agreed_period(
        &self,
        close: &PeriodClose<'_>,
        rules: &RuleLookup<'_>,
    ) -> Result<(PeriodCloseReceipt, Option<LedgerTransaction>), KernelError> {
        let mut tx = self.begin_tenant_tx(close.tenant).await?;
        let receipt = Self::close_agreed_period_in_conn(&mut tx, close, rules).await?;
        let posted = match &receipt.ledger_transaction_id {
            Some(id) => Some(Self::ledger_transaction_in_conn(&mut tx, close.tenant, id).await?),
            None => None,
        };
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit period close failed: {e}")))?;
        Ok((receipt, posted))
    }
}
