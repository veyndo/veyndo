//! Money events of an order as balanced kernel ledger transactions, each posted once per key.
use super::{buyer, kernel_error, paid_back, shares};
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::ledger::{EntrySide, LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_ledger::{
    OrderLedgerEvent, OrderLeg, cash_account, disputed_account, paid_minor, receivable_account,
};
use veyndo_orders::ports::{BookedMoney, OrderPosted, OrderPosting, order_of};

/// The key of the entry that opened the receivable of an order.
pub(super) fn opening_key(order: &str) -> String {
    format!("ledger:checkout:{order}")
}

fn debits(entries: &[LedgerEntry]) -> i64 {
    entries
        .iter()
        .filter(|entry| entry.side == EntrySide::Debit)
        .map(|entry| entry.amount_minor)
        .sum()
}

/// Every money event posted for an order so far, oldest first; the entry that opened its books has another key.
pub(super) async fn booked(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<BookedMoney>> {
    let prefix = format!("order:{}:", order_of(agreement));
    Ok(
        PgKernelStore::list_ledger_transactions_in_conn(conn, tenant, Some(&agreement.id), None)
            .await
            .map_err(kernel_error)?
            .into_iter()
            .filter_map(|posted| {
                let (event, key) = posted
                    .idempotency_key
                    .strip_prefix(&prefix)?
                    .split_once(':')?;
                Some(BookedMoney {
                    event: event.into(),
                    key: key.into(),
                    amount_minor: debits(&posted.entries),
                })
            })
            .collect(),
    )
}

/// Open the accounts a posting needs and that the order does not have yet.
pub(super) async fn open_accounts(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    buyer: &str,
    legs: &[OrderLeg],
) -> Result<()> {
    for leg in legs {
        let holder = if matches!(leg.kind, "receivable" | "deposit_owed") {
            buyer
        } else {
            "merchant"
        };
        PgKernelStore::ensure_ledger_account_in_conn(
            &mut *conn,
            &LedgerAccount {
                tenant: tenant.into(),
                id: leg.account.clone(),
                agreement_id: agreement.map(str::to_string),
                holder_ref: holder.into(),
                account_kind: leg.kind.into(),
                unit: leg.unit.clone(),
                balance_minor: 0,
                revision: 1,
            },
        )
        .await
        .map_err(kernel_error)?;
    }
    Ok(())
}

pub(super) fn entries(legs: Vec<OrderLeg>) -> Vec<LedgerEntry> {
    legs.into_iter()
        .map(|leg| match leg.side {
            EntrySide::Debit => LedgerEntry::debit(leg.account, leg.unit, leg.amount_minor),
            EntrySide::Credit => LedgerEntry::credit(leg.account, leg.unit, leg.amount_minor),
        })
        .collect()
}

/// The transaction an earlier call posted under the same key, if it is the same event.
async fn posted_before(
    conn: &mut PgConnection,
    tenant: &str,
    key: &str,
    event: &OrderLedgerEvent<'_>,
    unit: &str,
) -> Result<Option<(String, i64)>> {
    let Some(id) = PgKernelStore::find_ledger_transaction_in_conn(&mut *conn, tenant, key)
        .await
        .map_err(kernel_error)?
    else {
        return Ok(None);
    };
    let stored = PgKernelStore::ledger_transaction_in_conn(conn, tenant, &id)
        .await
        .map_err(kernel_error)?;
    let amount = debits(&stored.entries);
    let same_amount = event.amount_minor().is_none_or(|wanted| wanted == amount);
    if !same_amount || stored.entries.iter().any(|entry| entry.unit != unit) {
        return Err(conflict(
            "The ledger event was already posted with another amount or currency",
        ));
    }
    Ok(Some((id, amount)))
}

/// What was really paid for an order and what its buyer still owes. An order owes in one currency; money in another one is
/// no part of its price, and then there is nothing to say.
pub(super) async fn paid_and_open(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    currency: &str,
) -> Result<Option<(i64, i64)>> {
    let mut balance = [None; 3];
    for (found, account) in balance.iter_mut().zip([
        receivable_account(order, currency),
        cash_account(order, currency),
        disputed_account(order, currency),
    ]) {
        *found = PgKernelStore::lock_ledger_balance_in_conn(&mut *conn, tenant, &account)
            .await
            .map_err(kernel_error)?;
    }
    let [Some(open), cash, disputed] = balance else {
        return Ok(None);
    };
    let paid = paid_minor(cash.unwrap_or(0), disputed.unwrap_or(0), open);
    Ok(Some((paid, open)))
}

pub(super) async fn post(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    posting: OrderPosting<'_>,
) -> Result<OrderPosted> {
    let OrderPosting {
        event,
        currency,
        key,
    } = posting;
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(bad("Ledger events need a three-letter currency code"));
    }
    if key.trim().is_empty() {
        return Err(bad("Ledger events need a key"));
    }
    // What an event posts depends on what is open, so the events of one order run one after the other.
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let order = order_of(agreement);
    let receivable = receivable_account(order, currency);
    let open = PgKernelStore::lock_ledger_balance_in_conn(&mut *conn, tenant, &receivable)
        .await
        .map_err(kernel_error)?
        .unwrap_or(0);
    let unit = event.unit(currency);
    let gives_back = matches!(
        event,
        OrderLedgerEvent::Refunded { .. }
            | OrderLedgerEvent::DisputeLost { .. }
            | OrderLedgerEvent::LossRefunded { .. }
    );
    let idempotency_key = format!("order:{order}:{}:{key}", event.name());
    if let Some((id, amount_minor)) =
        posted_before(&mut *conn, tenant, &idempotency_key, &event, &unit).await?
    {
        return Ok(OrderPosted {
            agreement_id: agreement.id.clone(),
            ledger_transaction_id: Some(id),
            amount_minor,
            open_receivable_minor: open,
            created: false,
        });
    }
    let legs = event.legs(order, currency, open)?;
    if legs.is_empty() {
        return Ok(OrderPosted {
            agreement_id: agreement.id.clone(),
            ledger_transaction_id: None,
            amount_minor: 0,
            open_receivable_minor: open,
            created: false,
        });
    }
    let buyer = buyer(agreement);
    open_accounts(&mut *conn, tenant, Some(&agreement.id), buyer, &legs).await?;
    let entries = entries(legs);
    let reverses = match event {
        OrderLedgerEvent::Cancelled => {
            PgKernelStore::find_ledger_transaction_in_conn(&mut *conn, tenant, &opening_key(order))
                .await
                .map_err(kernel_error)?
        }
        _ => None,
    };
    let amount_minor = debits(&entries);
    let moved: i64 = entries
        .iter()
        .filter(|entry| entry.account_id == receivable)
        .map(|entry| match entry.side {
            EntrySide::Debit => entry.amount_minor,
            EntrySide::Credit => -entry.amount_minor,
        })
        .sum();
    let receipt = PgKernelStore::post_ledger_in_conn(
        &mut *conn,
        &LedgerTransaction {
            tenant: tenant.into(),
            id: format!("ltx:{}:{order}:{key}", event.name()),
            agreement_id: Some(agreement.id.clone()),
            idempotency_key,
            description: format!("Order {order}: {}", event.name().replace('_', " ")),
            reversals_tx_id: reverses,
            entries,
        },
    )
    .await
    .map_err(kernel_error)?;
    if receipt.created && unit == currency {
        shares::follow(&mut *conn, tenant, agreement, currency).await?;
        if gives_back {
            paid_back::follow(conn, tenant, agreement, currency).await?;
        }
    }
    Ok(OrderPosted {
        agreement_id: agreement.id.clone(),
        ledger_transaction_id: Some(receipt.transaction_id),
        amount_minor,
        open_receivable_minor: open + moved,
        created: receipt.created,
    })
}
