//! What partners get of the money that was really paid for an order, when its model states shares: the split is written with
//! the payment that settles the price and follows every refund, void and dispute after it.
use super::{kernel_error, parts};
use crate::modular_commerce::{
    build_refund_split_ledger_tx, build_split_ledger_tx, post_accounts_and_tx_in_conn,
};
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};
use veyndo_host::model_relations::RelationKind;
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_ledger::{
    cash_account, disputed_account, paid_minor, receivable_account,
};
use veyndo_orders::domain::kernel_steps::REFUND_RETURN;
use veyndo_orders::ports::order_of;
use veyndo_payments::domain::payouts::SettlementSplit;
use veyndo_payments::service::payout_provider;
use veyndo_payments::store::settlement_splits::{Followed, follow_paid, record_split};
use veyndo_pricing::types::currency::scale;

/// The shop as a party of its own splits; it has its share with the payment.
const SHOP: &str = "merchant";

/// How an agreement divides its money.
pub(crate) struct Shares {
    group: String,
    /// Party, role and share in 1/10000.
    partners: Vec<(String, String, u32)>,
}

/// The shares the model of an agreement states; none for most of them.
pub(crate) async fn stated(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Option<Shares>> {
    let Some(graph) = parts::agreed(conn, tenant, agreement).await? else {
        return Ok(None);
    };
    let one = graph
        .relations
        .into_iter()
        .find(|one| one.kind == RelationKind::SharedSettlement && !one.shares.is_empty());
    Ok(one.map(|one| Shares {
        group: one.settlement_group.unwrap_or_default(),
        partners: (one.shares.into_iter())
            .map(|share| (share.party_id, share.role, share.share_bps))
            .collect(),
    }))
}

/// Refuse a split or a refund of one that somebody types in for an order whose shares follow its payments.
pub(crate) async fn refuse_by_hand(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<()> {
    if stated(conn, tenant, agreement).await?.is_some() {
        return Err(conflict("The shares of this order follow its payments"));
    }
    Ok(())
}

/// Refuse to pay a partner while a withdrawal still owes the buyer money: the share falls with that refund.
pub(crate) async fn refuse_early_payout(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<()> {
    if stated(&mut *conn, tenant, agreement).await?.is_none() {
        return Ok(());
    }
    let open = super::facts::unsettled(conn, tenant, agreement).await?;
    if open.iter().any(|(_, node)| node.type_uri == REFUND_RETURN) {
        return Err(conflict(
            "A refund of this order is still open; pay the partner after it",
        ));
    }
    Ok(())
}

/// Bring the split of an order in line with its money. The caller holds the agreement.
pub(super) async fn follow(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    currency: &str,
) -> Result<()> {
    let Some(shares) = stated(&mut *conn, tenant, agreement).await? else {
        return Ok(());
    };
    let order = order_of(agreement);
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
    // An order owes in one currency; money in another one is no part of its price.
    let [Some(open), cash, disputed] = balance else {
        return Ok(());
    };
    let paid = paid_minor(cash.unwrap_or(0), disputed.unwrap_or(0), open);
    divide(
        conn,
        tenant,
        agreement,
        &shares,
        (order, currency),
        (paid, open),
    )
    .await
}

/// Bring the split of a billed period in line with what was paid of its bill. The caller holds the agreement.
pub(crate) async fn follow_use(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (reference, currency): (&str, &str),
    (paid, billed): (i64, i64),
) -> Result<()> {
    let Some(shares) = stated(&mut *conn, tenant, agreement).await? else {
        return Ok(());
    };
    divide(
        conn,
        tenant,
        agreement,
        &shares,
        (reference, currency),
        (paid, billed - paid),
    )
    .await
}

/// Divide money once nothing of it is open any more, and let the split follow it from then on.
async fn divide(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    shares: &Shares,
    (reference, currency): (&str, &str),
    (paid, open): (i64, i64),
) -> Result<()> {
    let id = &agreement.id;
    let posting = match follow_paid(&mut *conn, tenant, reference, paid).await? {
        Followed::Changed { revision, taken } => {
            build_refund_split_ledger_tx(tenant, id, reference, currency, revision, &taken)?
        }
        Followed::NoSplit if open <= 0 && paid > 0 => {
            let digits = scale(currency).ok_or_else(|| bad("Unknown currency"))?;
            let (group, partners) = (&shares.group, &shares.partners);
            let split = SettlementSplit::by_bps((currency, digits.into()), paid, group, partners)?;
            let provider = payout_provider::connected(&mut *conn, tenant).await?;
            record_split(&mut *conn, tenant, reference, &split, provider, &[SHOP]).await?;
            build_split_ledger_tx(tenant, id, reference, &split)?
        }
        Followed::NoSplit | Followed::AsBefore => return Ok(()),
    };
    post_accounts_and_tx_in_conn(conn, posting).await.map(drop)
}
