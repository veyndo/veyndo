//! Atom 6 (Conserved Ledger): Append-only multi-asset double-entry accounting with conservation invariant.
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Side of a double-entry ledger leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntrySide {
    Debit,
    Credit,
}

/// Account holding exact minor-unit balances for one asset unit (currency, deposit, seat, kWh).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerAccount {
    pub tenant: String,
    pub id: String,
    pub agreement_id: Option<String>,
    pub holder_ref: String,
    pub account_kind: String,
    pub unit: String,
    pub balance_minor: i64,
    pub revision: i64,
}

/// Immutable single entry leg belonging to a LedgerTransaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntry {
    pub id: String,
    pub account_id: String,
    pub unit: String,
    pub side: EntrySide,
    pub amount_minor: i64,
}

impl LedgerEntry {
    pub fn debit(
        account_id: impl Into<String>,
        unit: impl Into<String>,
        amount_minor: i64,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            account_id: account_id.into(),
            unit: unit.into(),
            side: EntrySide::Debit,
            amount_minor,
        }
    }

    pub fn credit(
        account_id: impl Into<String>,
        unit: impl Into<String>,
        amount_minor: i64,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            account_id: account_id.into(),
            unit: unit.into(),
            side: EntrySide::Credit,
            amount_minor,
        }
    }

    pub fn signed_delta(&self) -> i128 {
        match self.side {
            EntrySide::Debit => i128::from(self.amount_minor),
            EntrySide::Credit => -i128::from(self.amount_minor),
        }
    }
}

/// Atomic append-only multi-asset LedgerTransaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerTransaction {
    pub tenant: String,
    pub id: String,
    pub agreement_id: Option<String>,
    pub idempotency_key: String,
    pub description: String,
    pub reversals_tx_id: Option<String>,
    pub entries: Vec<LedgerEntry>,
}

impl LedgerTransaction {
    /// Formal Invariant #2: For every unit u in T, sum(debit(e)) - sum(credit(e)) == 0.
    pub fn verify_conservation(&self) -> Result<(), KernelError> {
        if self.entries.is_empty() {
            return Err(KernelError::validation(
                "ledger transaction must have at least two entries",
            ));
        }
        let mut net_by_unit: BTreeMap<&str, i128> = BTreeMap::new();
        for entry in &self.entries {
            if entry.amount_minor <= 0 {
                return Err(KernelError::validation(format!(
                    "ledger entry amount_minor must be > 0 (got {})",
                    entry.amount_minor
                )));
            }
            if entry.unit.trim().is_empty() {
                return Err(KernelError::validation(
                    "ledger entry unit must not be empty",
                ));
            }
            let sum = net_by_unit.entry(entry.unit.as_str()).or_insert(0);
            *sum = sum
                .checked_add(entry.signed_delta())
                .ok_or_else(|| KernelError::validation("ledger arithmetic overflow"))?;
        }
        for (unit, diff) in net_by_unit {
            if diff != 0 {
                return Err(KernelError::conflict(format!(
                    "ledger conservation violation on unit '{unit}': sum(debit) - sum(credit) = {diff} != 0"
                )));
            }
        }
        Ok(())
    }

    /// Construct exact opposite compensating transaction preserving original history cleanly.
    pub fn reversed(&self, reversal_idempotency_key: String, description: String) -> Self {
        let entries = self
            .entries
            .iter()
            .map(|e| LedgerEntry {
                id: uuid::Uuid::new_v4().to_string(),
                account_id: e.account_id.clone(),
                unit: e.unit.clone(),
                side: match e.side {
                    EntrySide::Debit => EntrySide::Credit,
                    EntrySide::Credit => EntrySide::Debit,
                },
                amount_minor: e.amount_minor,
            })
            .collect();
        Self {
            tenant: self.tenant.clone(),
            id: uuid::Uuid::new_v4().to_string(),
            agreement_id: self.agreement_id.clone(),
            idempotency_key: reversal_idempotency_key,
            description,
            reversals_tx_id: Some(self.id.clone()),
            entries,
        }
    }
}

/// In-memory append-only conserved ledger book used for domain validation and property tests.
#[derive(Clone, Debug, Default)]
pub struct LedgerBook {
    pub accounts: BTreeMap<String, LedgerAccount>,
    pub transactions: Vec<LedgerTransaction>,
}

impl LedgerBook {
    pub fn ensure_account(
        &mut self,
        tenant: &str,
        id: &str,
        unit: &str,
        kind: &str,
        holder_ref: &str,
    ) {
        self.accounts
            .entry(id.to_string())
            .or_insert_with(|| LedgerAccount {
                tenant: tenant.to_string(),
                id: id.to_string(),
                agreement_id: None,
                holder_ref: holder_ref.to_string(),
                account_kind: kind.to_string(),
                unit: unit.to_string(),
                balance_minor: 0,
                revision: 1,
            });
    }

    pub fn apply(&mut self, tx: LedgerTransaction) -> Result<(), KernelError> {
        tx.verify_conservation()?;
        if self
            .transactions
            .iter()
            .any(|t| t.idempotency_key == tx.idempotency_key)
        {
            return Ok(());
        }
        for entry in &tx.entries {
            let acct = self.accounts.get_mut(&entry.account_id).ok_or_else(|| {
                KernelError::validation(format!("missing ledger account '{}'", entry.account_id))
            })?;
            if acct.unit != entry.unit {
                return Err(KernelError::validation(format!(
                    "account '{}' unit '{}' disagrees with entry unit '{}'",
                    acct.id, acct.unit, entry.unit
                )));
            }
            let delta = i64::try_from(entry.signed_delta())
                .map_err(|_| KernelError::validation("delta overflows i64"))?;
            acct.balance_minor = acct
                .balance_minor
                .checked_add(delta)
                .ok_or_else(|| KernelError::validation("account balance overflow"))?;
            acct.revision += 1;
        }
        self.transactions.push(tx);
        Ok(())
    }

    /// Global asset conservation sum across all accounts for a unit (always equals 0).
    pub fn net_sum_for_unit(&self, unit: &str) -> i128 {
        self.accounts
            .values()
            .filter(|a| a.unit == unit)
            .map(|a| i128::from(a.balance_minor))
            .sum()
    }
}
