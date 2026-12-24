//! The kernel ledger follows the payment ledger: every confirmed capture, refund, cancellation and dispute of an attempt is booked on the agreement of its order in the same transaction.
use crate::domain::attempt::Attempt;
use crate::domain::money_moves::moved;
use crate::domain::settlements;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{RequestContext, Result, bad, conflict};
use veyndo_orders::ports::{booked_total, kernel};
use veyndo_orders::service::kernel_lifecycle::{self as lifecycle, Dispute, Receipt};
use veyndo_orders::service::{transitions, withdrawals};

fn receipt<'a>(p: &'a Attempt, key: &'a str, amount_minor: i64) -> Receipt<'a> {
    Receipt {
        key,
        amount_minor,
        currency: &p.currency,
        source: &p.provider,
    }
}

/// Book what changed between two states of an attempt. `order` is the document before the change.
/// Afterwards the kernel shows exactly the captured and refunded totals of the attempt, or nothing is written.
pub async fn follow(
    conn: &mut PgConnection,
    before: &Attempt,
    after: &Attempt,
    order: &Value,
    state: &str,
) -> Result<()> {
    let ended = ["cancelled", "expired"].contains(&state);
    let money = |p: &Attempt| (settlements::captured(p), p.refunded);
    let moved = moved(before, after);
    if !ended && money(before) == money(after) {
        return Ok(());
    }
    let (tenant, id) = (after.tenant.as_str(), after.order.as_str());
    kernel()?
        .ensure_agreement(&mut *conn, tenant, order)
        .await?;
    for (key, amount) in &moved.captures {
        lifecycle::captured(&mut *conn, tenant, id, receipt(after, key, *amount)).await?;
    }
    for (key, amount) in &moved.refunds {
        lifecycle::refunded(&mut *conn, tenant, id, receipt(after, key, *amount)).await?;
    }
    // Money of an attempt from before its receipts were kept has no receipt of its own.
    let booked = kernel()?.booked_money(&mut *conn, tenant, id).await?;
    let (captured, refunded) = money(after);
    let missing = captured - booked_total(&booked, "capture") + booked_total(&booked, "void");
    let owed = refunded - booked_total(&booked, "refund");
    if missing < 0 || owed < 0 {
        return Err(conflict(
            "The order books more money than its payment confirms",
        ));
    }
    if missing > 0 {
        let key = format!("{}:{captured}", after.id);
        lifecycle::captured(&mut *conn, tenant, id, receipt(after, &key, missing)).await?;
    }
    if owed > 0 {
        let key = format!("{}:{refunded}", after.id);
        lifecycle::refunded(&mut *conn, tenant, id, receipt(after, &key, owed)).await?;
    }
    if ended {
        lifecycle::ended(conn, tenant, id, &after.currency, state).await?;
    }
    Ok(())
}

/// A receipt acts for the shop of its attempt and names the provider it came from.
fn receipt_context(p: &Attempt) -> Result<RequestContext> {
    let mut h = RequestContext::new();
    h.insert(
        "x-tenant",
        p.tenant.parse().map_err(|_| bad("Invalid shop"))?,
    );
    h.principal.user = Some(format!("payment:{}", p.provider));
    Ok(h)
}

/// The money that went back may be the last thing a withdrawn order waited for: then the order ends. The provider's
/// receipt is what ends it, so the record names the provider.
pub async fn conclude(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, p: &Attempt) -> Result<()> {
    let h = receipt_context(p)?;
    withdrawals::conclude(tx, &h, (&p.tenant, &p.order))
        .await
        .map(drop)
}

/// The payment of a sale at a register arrived while the buyer stands there: the goods leave with them.
pub async fn taken_along(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
) -> Result<()> {
    let h = receipt_context(p)?;
    transitions::taken_along(tx, &h, (&p.tenant, &p.order))
        .await
        .map(drop)
}

/// Book what a dispute moved. The totals are the stored ones, so an older report changes nothing.
pub async fn disputed(
    conn: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
    id: &str,
    lost: bool,
    (withdrawn_minor, reinstated_minor): (i64, i64),
) -> Result<()> {
    if withdrawn_minor == 0 {
        return Ok(());
    }
    let order =
        veyndo_orders::store::payment_ledger::order_document_locked(conn, &p.tenant, &p.order)
            .await?;
    kernel()?
        .ensure_agreement(&mut *conn, &p.tenant, &order)
        .await?;
    let dispute = Dispute {
        id,
        currency: &p.currency,
        withdrawn_minor,
        reinstated_minor,
        lost,
    };
    lifecycle::disputed(&mut *conn, &p.tenant, &p.order, dispute).await?;
    conclude(conn, p).await
}

#[cfg(test)]
mod tests {
    use super::receipt_context;
    use crate::domain::attempt::sample;
    use veyndo_core::shop_scope::{header, tenant};

    /// A company order gives its budget back when it ends, and only the shop of the receipt can say whether it has one.
    #[test]
    fn a_receipt_acts_for_the_shop_of_its_attempt() {
        let p = sample();
        let h = receipt_context(&p).unwrap();
        assert_eq!(tenant(&h).unwrap(), p.tenant);
        assert_eq!(
            header(&h, "x-rac-user"),
            Some(format!("payment:{}", p.provider).as_str())
        );
    }
}
