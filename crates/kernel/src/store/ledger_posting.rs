//! Ledger postings: accounts, balanced transactions and their idempotent replay inside the caller's transaction.
use super::PgKernelStore;
use super::history::record;
use crate::ledger::{EntrySide, LedgerAccount, LedgerEntry, LedgerTransaction};
use crate::references::{impersonal, reference};
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// The stored transaction behind an idempotency key, and whether this call posted it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerReceipt {
    pub transaction_id: String,
    pub created: bool,
}

/// One leg without its random id: `(account, unit, debit, credit)`.
type Leg = (String, String, i64, i64);

fn legs(ledger_tx: &LedgerTransaction) -> Vec<Leg> {
    let mut legs: Vec<Leg> = ledger_tx
        .entries
        .iter()
        .map(|e| {
            let (debit, credit) = match e.side {
                EntrySide::Debit => (e.amount_minor, 0),
                EntrySide::Credit => (0, e.amount_minor),
            };
            (e.account_id.clone(), e.unit.clone(), debit, credit)
        })
        .collect();
    legs.sort();
    legs
}

impl PgKernelStore {
    /// Atom 6: Create or preserve a LedgerAccount inside an active tenant connection.
    pub async fn ensure_ledger_account_in_conn(
        conn: &mut PgConnection,
        acct: &LedgerAccount,
    ) -> Result<(), KernelError> {
        reference("holderRef", &acct.holder_ref)?;
        let opened = sqlx::query!(
            r#"
            INSERT INTO public.kernel_ledger_accounts (
                tenant, id, agreement_id, holder_ref, account_kind, unit, balance_minor, revision
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (tenant, id) DO NOTHING
            "#,
            acct.tenant,
            acct.id,
            acct.agreement_id,
            acct.holder_ref,
            acct.account_kind,
            acct.unit,
            acct.balance_minor,
            acct.revision.max(1)
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("ensure ledger account failed: {e}")))?;
        if opened.rows_affected() == 0 {
            return Ok(());
        }
        record(
            conn,
            &acct.tenant,
            Kind::LedgerAccount,
            std::slice::from_ref(&acct.id),
            "account.opened",
        )
        .await
    }

    /// Atom 6: Create or preserve a LedgerAccount under tenant isolation.
    pub async fn ensure_ledger_account(&self, acct: &LedgerAccount) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&acct.tenant).await?;
        Self::ensure_ledger_account_in_conn(&mut tx, acct).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger account failed: {e}")))?;
        Ok(())
    }

    /// The transaction already posted under this key. The same key with other amounts or accounts is a conflict.
    async fn posted_before(
        conn: &mut PgConnection,
        ledger_tx: &LedgerTransaction,
    ) -> Result<Option<LedgerReceipt>, KernelError> {
        let Some(id) = Self::find_ledger_transaction_in_conn(
            &mut *conn,
            &ledger_tx.tenant,
            &ledger_tx.idempotency_key,
        )
        .await?
        else {
            return Ok(None);
        };
        let rows = sqlx::query!(
            r#"
            SELECT account_id AS "account_id!", unit AS "unit!",
                   debit_minor AS "debit_minor!", credit_minor AS "credit_minor!"
            FROM public.kernel_ledger_entries
            WHERE tenant = $1 AND transaction_id = $2
            "#,
            ledger_tx.tenant,
            id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read posted ledger entries failed: {e}")))?;
        let mut stored: Vec<Leg> = rows
            .into_iter()
            .map(|r| (r.account_id, r.unit, r.debit_minor, r.credit_minor))
            .collect();
        stored.sort();
        if stored != legs(ledger_tx) {
            return Err(KernelError::conflict(format!(
                "ledger key '{}' already posted other entries as '{id}'",
                ledger_tx.idempotency_key
            )));
        }
        Ok(Some(LedgerReceipt {
            transaction_id: id,
            created: false,
        }))
    }

    /// Atom 6: The id of the transaction posted under an idempotency key.
    pub async fn find_ledger_transaction_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<Option<String>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT id AS "id!"
            FROM public.kernel_ledger_transactions
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("check ledger idempotency failed: {e}")))
    }

    /// Atom 6: Lock one account's row for the rest of the transaction and return its exact balance.
    pub async fn lock_ledger_balance_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        account_id: &str,
    ) -> Result<Option<i64>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT balance_minor AS "balance_minor!"
            FROM public.kernel_ledger_accounts
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            account_id
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock ledger balance failed: {e}")))
    }

    /// Atom 6: Post a strictly conserved double-entry LedgerTransaction inside an active tenant connection.
    ///
    /// A repeated idempotency key returns the stored transaction and posts nothing.
    pub async fn post_ledger_in_conn(
        conn: &mut PgConnection,
        ledger_tx: &LedgerTransaction,
    ) -> Result<LedgerReceipt, KernelError> {
        ledger_tx.verify_conservation()?;
        if let Some(receipt) = Self::posted_before(&mut *conn, ledger_tx).await? {
            return Ok(receipt);
        }
        // Deterministic account locking order avoids deadlocks across concurrent postings.
        let mut acct_deltas: BTreeMap<String, (&str, i64)> = BTreeMap::new();
        for e in &ledger_tx.entries {
            let signed = match e.side {
                EntrySide::Debit => e.amount_minor,
                EntrySide::Credit => -e.amount_minor,
            };
            let entry = acct_deltas
                .entry(e.account_id.clone())
                .or_insert((e.unit.as_str(), 0));
            if entry.0 != e.unit {
                return Err(KernelError::validation(format!(
                    "mixed asset units in account '{}': '{}' vs '{}'",
                    e.account_id, entry.0, e.unit
                )));
            }
            entry.1 = entry
                .1
                .checked_add(signed)
                .ok_or_else(|| KernelError::validation("account delta overflow"))?;
        }
        for (acct_id, (unit, _)) in &acct_deltas {
            let acct_unit = sqlx::query_scalar!(
                r#"
                SELECT unit AS "unit!"
                FROM public.kernel_ledger_accounts
                WHERE tenant = $1 AND id = $2
                FOR UPDATE
                "#,
                ledger_tx.tenant,
                acct_id
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| {
                KernelError::internal(format!("lock ledger account '{acct_id}' failed: {e}"))
            })?
            .ok_or_else(|| {
                KernelError::validation(format!("ledger account '{acct_id}' not found"))
            })?;
            if acct_unit != *unit {
                return Err(KernelError::validation(format!(
                    "account '{acct_id}' unit mismatch: account holds '{acct_unit}', entry specifies '{unit}'"
                )));
            }
        }
        // A concurrent call with the same key held these locks; its posting is visible now.
        if let Some(receipt) = Self::posted_before(&mut *conn, ledger_tx).await? {
            return Ok(receipt);
        }
        for (acct_id, (_, delta)) in &acct_deltas {
            sqlx::query!(
                r#"
                UPDATE public.kernel_ledger_accounts
                SET balance_minor = balance_minor + $3, revision = revision + 1
                WHERE tenant = $1 AND id = $2
                "#,
                ledger_tx.tenant,
                acct_id,
                delta
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("update account balance failed: {e}")))?;
        }
        Self::insert_ledger_rows(&mut *conn, ledger_tx).await?;
        // Accounts opened by a release without history get their opening event with the next posting.
        let accounts: Vec<String> = acct_deltas.into_keys().collect();
        record(
            conn,
            &ledger_tx.tenant,
            Kind::LedgerAccount,
            &accounts,
            "account.opened",
        )
        .await?;
        Ok(LedgerReceipt {
            transaction_id: ledger_tx.id.clone(),
            created: true,
        })
    }

    async fn insert_ledger_rows(
        conn: &mut PgConnection,
        ledger_tx: &LedgerTransaction,
    ) -> Result<(), KernelError> {
        impersonal("description", &ledger_tx.description)?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_ledger_transactions (
                tenant, id, agreement_id, idempotency_key, description, reversals_tx_id
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
            ledger_tx.tenant,
            ledger_tx.id,
            ledger_tx.agreement_id,
            ledger_tx.idempotency_key,
            ledger_tx.description,
            ledger_tx.reversals_tx_id
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert ledger transaction failed: {e}")))?;
        for entry in &ledger_tx.entries {
            let (debit_minor, credit_minor) = match entry.side {
                EntrySide::Debit => (entry.amount_minor, 0_i64),
                EntrySide::Credit => (0_i64, entry.amount_minor),
            };
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_ledger_entries (
                    tenant, id, transaction_id, account_id, unit, debit_minor, credit_minor
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
                ledger_tx.tenant,
                entry.id,
                ledger_tx.id,
                entry.account_id,
                entry.unit,
                debit_minor,
                credit_minor
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert ledger entry failed: {e}")))?;
        }
        Ok(())
    }

    /// Atom 6: Post a strictly conserved double-entry LedgerTransaction atomically.
    pub async fn post_ledger_transaction(
        &self,
        ledger_tx: &LedgerTransaction,
    ) -> Result<LedgerReceipt, KernelError> {
        let mut tx = self.begin_tenant_tx(&ledger_tx.tenant).await?;
        let receipt = Self::post_ledger_in_conn(&mut tx, ledger_tx).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger transaction failed: {e}")))?;
        Ok(receipt)
    }

    /// Atom 6: Ledger transactions with their entries, of one agreement and/or one transaction id.
    pub async fn list_ledger_transactions_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: Option<&str>,
        transaction_id: Option<&str>,
    ) -> Result<Vec<LedgerTransaction>, KernelError> {
        let tx_rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, idempotency_key AS "idempotency_key!",
                   description AS "description!", reversals_tx_id
            FROM public.kernel_ledger_transactions
            WHERE tenant = $1 AND ($2::text IS NULL OR agreement_id = $2) AND ($3::text IS NULL OR id = $3)
            ORDER BY created_at, id
            "#,
            tenant,
            agreement_id,
            transaction_id
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("list ledger txs failed: {e}")))?;
        let ids: Vec<String> = tx_rows.iter().map(|r| r.id.clone()).collect();
        let entry_rows = sqlx::query!(
            r#"
            SELECT id AS "id!", transaction_id AS "transaction_id!",
                   account_id AS "account_id!", unit AS "unit!",
                   debit_minor AS "debit_minor!", credit_minor AS "credit_minor!"
            FROM public.kernel_ledger_entries
            WHERE tenant = $1 AND transaction_id = ANY($2)
            ORDER BY created_at, id
            "#,
            tenant,
            &ids
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list ledger entries failed: {e}")))?;
        let mut by_tx: BTreeMap<String, Vec<LedgerEntry>> = BTreeMap::new();
        for e in entry_rows {
            let (side, amount_minor) = if e.debit_minor > 0 {
                (EntrySide::Debit, e.debit_minor)
            } else {
                (EntrySide::Credit, e.credit_minor)
            };
            by_tx
                .entry(e.transaction_id)
                .or_default()
                .push(LedgerEntry {
                    id: e.id,
                    account_id: e.account_id,
                    unit: e.unit,
                    side,
                    amount_minor,
                });
        }
        Ok(tx_rows
            .into_iter()
            .map(|r| LedgerTransaction {
                tenant: tenant.to_string(),
                entries: by_tx.remove(&r.id).unwrap_or_default(),
                id: r.id,
                agreement_id: r.agreement_id,
                idempotency_key: r.idempotency_key,
                description: r.description,
                reversals_tx_id: r.reversals_tx_id,
            })
            .collect())
    }

    /// Atom 6: One posted transaction with its entries.
    pub async fn ledger_transaction_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        transaction_id: &str,
    ) -> Result<LedgerTransaction, KernelError> {
        Self::list_ledger_transactions_in_conn(conn, tenant, None, Some(transaction_id))
            .await?
            .pop()
            .ok_or_else(|| {
                KernelError::validation(format!("ledger transaction '{transaction_id}' not found"))
            })
    }

    /// Atom 6: List append-only LedgerTransactions (optionally filtered by `agreement_id`).
    pub async fn list_ledger_transactions(
        &self,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<Vec<LedgerTransaction>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out =
            Self::list_ledger_transactions_in_conn(&mut tx, tenant, agreement_id, None).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list ledger txs failed: {e}")))?;
        Ok(out)
    }
}
