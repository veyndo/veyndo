//! The repair of agreements that an earlier release opened with the buyer's words instead of a reference: one page of agreements per step, each with its own transaction, from the buyer the server recorded with the order.
use super::kernel_error;
use std::collections::HashMap;
use veyndo_core::Result;
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::store::party_names::NamedParty;
use veyndo_orders::ports::agreement_key;
use veyndo_orders::store::references::{RecordedBuyer, recorded_buyers};
use veyndo_runtime::scoped_pool::ScopedPool;
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// Agreements one step looks at.
const PAGE: i64 = 200;

/// Where the pass through the agreements stands: the shop and ID of the last one seen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Position {
    tenant: String,
    agreement: String,
}

/// Looks at the next page of all shops and replaces the words it finds. `None` ends the pass; the next one starts from
/// the front.
pub(crate) async fn once(db: &ScopedPool, after: Position) -> Result<Option<Position>> {
    step(db, Scope::System, after).await
}

/// One step through the shops this scope sees.
pub(super) async fn step(
    db: &ScopedPool,
    shops: Scope,
    after: Position,
) -> Result<Option<Position>> {
    let page = scoped(shops, page(db, &after)).await?;
    let Some((last, _)) = page.last() else {
        return Ok(None);
    };
    let next = Position {
        tenant: last.tenant.clone(),
        agreement: last.agreement.clone(),
    };
    for (named, reference) in &page {
        if named.party_ref != *reference {
            scoped(
                Scope::Tenant(named.tenant.clone()),
                refer(db, named, reference),
            )
            .await?;
        }
    }
    Ok(Some(next))
}

/// The next agreements that name neither a company, a cart nor an order, each with the reference of its buyer.
async fn page(db: &ScopedPool, after: &Position) -> Result<Vec<(NamedParty, String)>> {
    let mut conn = db.begin().await?;
    let named = PgKernelStore::named_parties_in_conn(
        &mut conn,
        &agreement_key(""),
        (&after.tenant, &after.agreement),
        PAGE,
    )
    .await
    .map_err(kernel_error)?;
    let (tenants, orders): (Vec<_>, Vec<_>) = named
        .iter()
        .map(|one| (one.tenant.clone(), order_of(one).to_owned()))
        .unzip();
    let buyers: HashMap<_, _> = recorded_buyers(&mut conn, &tenants, &orders)
        .await?
        .into_iter()
        .map(|buyer| ((buyer.tenant.clone(), buyer.order.clone()), buyer))
        .collect();
    conn.commit().await?;
    Ok(named
        .into_iter()
        .map(|one| {
            let order = order_of(&one).to_owned();
            let buyer = buyers.get(&(one.tenant.clone(), order.clone()));
            let reference = buyer
                .and_then(RecordedBuyer::reference)
                .unwrap_or_else(|| format!("order:{order}"));
            (one, reference)
        })
        .collect())
}

fn order_of(named: &NamedParty) -> &str {
    named
        .idempotency_key
        .strip_prefix(&agreement_key(""))
        .unwrap_or_default()
}

async fn refer(db: &ScopedPool, named: &NamedParty, reference: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    // A shop on its way to another installation refuses every change; its names are repaired where it goes on.
    if !veyndo_core::store::tenants::takes_work(&mut *tx, &named.tenant).await? {
        return Ok(());
    }
    PgKernelStore::refer_to_party_in_conn(
        &mut tx,
        named,
        reference,
        super::opening::display_kind(reference),
    )
    .await
    .map_err(kernel_error)?;
    tx.commit().await?;
    Ok(())
}
