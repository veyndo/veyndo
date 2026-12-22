//! What the host knows about a caller beyond their principal: the person who acts for a party that stands for several people, and the accounts the caller has no right to see.
use super::EisExecState;
use crate::ledger::{LedgerAccount, LedgerTransaction};
use crate::store::{AmendmentDelta, PgKernelStore};
use crate::traits::{KernelError, RequestScope};
use async_trait::async_trait;
use sqlx::PgConnection;

/// How a party decides whether one of its people may bind it.
#[async_trait]
pub trait Representation: Send + Sync {
    /// Refuses a sum the party leaves to someone else; `None` when nobody can state the sum beforehand. It runs first
    /// in the transaction that binds, and keeps what it decided on locked until that transaction ends.
    async fn admits(
        &self,
        conn: &mut PgConnection,
        currency: &str,
        amount_minor: Option<i64>,
    ) -> Result<(), KernelError>;
}

/// Someone who acts for a party of several people, such as an employee for their company.
#[derive(Clone, Copy)]
pub struct Person<'a> {
    /// The person's own reference, such as their account ID.
    pub reference: &'a str,
    pub representation: &'a dyn Representation,
}

/// What a request never states about itself.
#[derive(Clone, Copy, Default)]
pub struct Caller<'a> {
    pub person: Option<Person<'a>>,
    /// Account kinds a ledger statement leaves out for this caller.
    pub withheld_accounts: &'a [&'a str],
}

impl Caller<'_> {
    /// The party's own check of what this person is about to bind.
    pub(super) async fn admits(
        &self,
        conn: &mut PgConnection,
        currency: &str,
        amount_minor: Option<i64>,
    ) -> Result<(), KernelError> {
        match &self.person {
            Some(person) => {
                person
                    .representation
                    .admits(conn, currency, amount_minor)
                    .await
            }
            None => Ok(()),
        }
    }

    /// What a change of an agreement binds this person's party to, read before the action starts: the money a stored
    /// proposal adds, or no sum for new terms and for a proposal of their own. `None` when nobody acts for a party, and
    /// for an unknown agreement or proposal, which the verb answers itself.
    pub(super) async fn change(
        &self,
        store: &PgKernelStore,
        tenant: &str,
        agreement: &str,
        amendment: Option<&str>,
    ) -> Result<Option<Change>, KernelError> {
        if self.person.is_none() {
            return Ok(None);
        }
        let Ok(agreement) = store.get_agreement(tenant, agreement).await else {
            return Ok(None);
        };
        let currency = store.get_quote(tenant, &agreement.quote_id).await?.currency;
        let Some(amendment) = amendment else {
            return Ok(Some((currency, None)));
        };
        let Ok(proposed) = store.get_amendment(tenant, amendment).await else {
            return Ok(None);
        };
        let change = AmendmentDelta::stored(&proposed)?;
        if change.terms.is_some() {
            return Ok(Some((currency, None)));
        }
        let (minor, currency) = change.bound()?.in_unit(&currency);
        Ok(Some((currency, Some(minor))))
    }

    /// Records who acted for the principal, next to what they did under this idempotency key.
    pub(super) async fn acted(
        &self,
        conn: &mut PgConnection,
        scope: &RequestScope,
        agreement_id: &str,
        verb: &str,
        key: &str,
    ) -> Result<(), KernelError> {
        let Some(person) = &self.person else {
            return Ok(());
        };
        let act = Act {
            tenant: &scope.tenant,
            agreement_id,
            principal_id: &scope.principal_id,
            verb,
            reference: key,
            person: person.reference,
        };
        PgKernelStore::record_act_in_conn(conn, &act).await
    }

    /// Leaves out the accounts this caller may not see, with every posting on them: its other entries would state the
    /// same amount.
    pub(super) fn withhold(
        &self,
        accounts: &mut Vec<LedgerAccount>,
        transactions: &mut Vec<LedgerTransaction>,
    ) {
        let hidden: Vec<_> = accounts
            .extract_if(.., |account| {
                self.withheld_accounts
                    .contains(&account.account_kind.as_str())
            })
            .map(|account| account.id)
            .collect();
        transactions.retain(|transaction| {
            let mut entries = transaction.entries.iter();
            !entries.any(|entry| hidden.contains(&entry.account_id))
        });
    }
}

/// The currency and the sum of a change, if it states one.
pub(super) type Change = (String, Option<i64>);

/// What a person did for the party `principal_id`.
pub struct Act<'a> {
    pub tenant: &'a str,
    pub agreement_id: &'a str,
    pub principal_id: &'a str,
    pub verb: &'a str,
    /// The idempotency key of the action.
    pub reference: &'a str,
    pub person: &'a str,
}

/// Keeps the state of one call together with what the host knows about its caller.
impl<'a> EisExecState<'a> {
    pub(super) fn of(caller: Caller<'a>, verb: &str) -> Self {
        Self {
            caller,
            revision: 1,
            affected_ids: Vec::new(),
            events: vec![format!("kernel.{verb}")],
            external_status: None,
            agreement_hint: None,
            exec_trace: super::EisExecutionTrace::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LedgerEntry;

    #[test]
    fn a_statement_leaves_out_the_kinds_a_caller_may_not_see() {
        let account = |id: &str, kind: &str| LedgerAccount {
            tenant: "shop".into(),
            id: id.into(),
            agreement_id: None,
            holder_ref: id.into(),
            account_kind: kind.into(),
            unit: "EUR".into(),
            balance_minor: 0,
            revision: 1,
        };
        let posting = |id: &str, from: &str, to: &str| LedgerTransaction {
            tenant: "shop".into(),
            id: id.into(),
            agreement_id: None,
            idempotency_key: id.into(),
            description: id.into(),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit(from, "EUR", 5),
                LedgerEntry::credit(to, "EUR", 5),
            ],
        };
        let books = || {
            (
                vec![
                    account("owed", "receivable"),
                    account("sold", "revenue"),
                    account("partner", "payable"),
                    account("held", "escrow"),
                ],
                vec![
                    posting("order", "owed", "sold"),
                    posting("split", "held", "partner"),
                ],
            )
        };
        let (mut accounts, mut transactions) = books();
        Caller::default().withhold(&mut accounts, &mut transactions);
        assert_eq!((accounts.len(), transactions.len()), (4, 2));
        let caller = Caller {
            withheld_accounts: &["escrow", "payable"],
            ..Caller::default()
        };
        caller.withhold(&mut accounts, &mut transactions);
        let shown: Vec<_> = accounts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(shown, ["owed", "sold"]);
        let posted: Vec<_> = transactions.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(posted, ["order"]);
    }
}
