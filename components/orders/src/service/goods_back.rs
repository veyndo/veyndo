//! Goods that are back, recorded at their order: those a withdrawal expected, those the buyer brought without one, and which of them go into the stock again. One transaction changes the order, its agreement, the money and the stock.
use crate::domain::goods_back::{Named, Refund, named};
use crate::domain::returns::{
    Quantity, Return, Wanted, bring_back, named_once, receive, restock, returns, total, with_buyer,
};
use crate::ports::{Leaving, kernel, reservations};
use crate::service::kernel_lifecycle as lifecycle;
use crate::service::{return_steps, withdrawals};
use crate::store::order_mutation::Tx;
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result, bad, conflict};

/// Puts pieces into the stock in one step, so that their products are locked in one order: those that never left, and those
/// that came back and can be sold again. The stock takes every piece of the second or the change is refused.
pub(super) async fn shelve(
    tx: &mut Tx<'_>,
    (tenant, id): (&str, &str),
    free: &[Quantity],
    back: &[Quantity],
) -> Result<()> {
    let all = total(free.iter().chain(back));
    if all.is_empty() {
        return Ok(());
    }
    let freed = reservations()?
        .release_part(&mut *tx, tenant, id, &all)
        .await?;
    let taken = |part: &Quantity| {
        let known = freed.iter().find(|freed| freed.id == part.id);
        known.is_some_and(|freed| freed.quantity >= part.quantity)
    };
    if back.iter().all(taken) {
        return Ok(());
    }
    Err(conflict(
        "The stock already has some of these pieces, or the order never took them from it",
    ))
}

/// Records the return step `body` asks for and stores the order: `received` for goods a withdrawal expects (`returnId`) or
/// for goods nobody withdrew (`positions`), `restocked` for what of an earlier return goes into the stock.
pub(super) async fn step(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (tenant, id): (&str, &str),
    (mut order, revision): (Value, i64),
    (target, returned): (&str, Option<&str>),
    body: &Value,
) -> Result<Value> {
    let goods = named(body)?;
    if let Some(positions) = &goods.positions {
        if target != "received" || returned.is_some() || positions.is_empty() {
            return Err(bad(
                "Name either the return whose goods are back or the pieces that came back",
            ));
        }
        let name = format!("{id}:back:{}", revision + 1);
        return brought(tx, h, (tenant, id), order, &name, (positions, &goods)).await;
    }
    let returned = returned.ok_or(bad("Return required"))?;
    if goods.refund != Refund::None {
        return Err(bad(
            "The price of a withdrawal was settled when it was accepted",
        ));
    }
    kernel()?.ensure_agreement(&mut *tx, tenant, &order).await?;
    let entry = match (target, &goods.restock) {
        ("received", pieces) => {
            let mut entry = receive(&mut order, returned)?;
            if let Some(pieces) = pieces {
                entry = restock(&mut order, returned, pieces)?;
            }
            return_steps::received(&mut *tx, tenant, id, &entry).await?;
            let key = format!("{returned}:back");
            lifecycle::parcels_settled(&mut *tx, tenant, id, &order, &key).await?;
            entry
        }
        ("restocked", Some(pieces)) => {
            let entry = restock(&mut order, returned, pieces)?;
            return_steps::restocked(&mut *tx, tenant, id, &entry).await?;
            entry
        }
        ("restocked", None) => return Err(bad("Name the pieces that go into the stock")),
        _ => return Err(conflict("Invalid return transition")),
    };
    shelve(&mut *tx, (tenant, id), &[], entry.sellable()).await?;
    withdrawals::record(&mut *tx, h, tenant, &mut order, &entry).await?;
    Ok(order)
}

/// Goods the buyer brought or sent back without a withdrawal. With a refund that is an accepted withdrawal of exactly these
/// pieces; without one the contract stands and only the goods are back.
async fn brought(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (tenant, id): (&str, &str),
    mut order: Value,
    name: &str,
    (positions, goods): (&[Quantity], &Named),
) -> Result<Value> {
    named_once(positions)?;
    let out = with_buyer(&order, false);
    let there = |part: &Quantity| {
        let known = out.iter().find(|out| out.id == part.id);
        known.is_some_and(|out| out.quantity >= part.quantity)
    };
    if !positions.iter().all(there) {
        return Err(conflict("Fewer pieces of these goods are with the buyer"));
    }
    let by = h.principal.user.as_deref().unwrap_or("merchant");
    let evidence = json!({"goodsBack": positions, "recordedBy": by});
    kernel()?.ensure_agreement(&mut *tx, tenant, &order).await?;
    if goods.refund != Refund::None {
        let wanted = Wanted {
            id: name,
            positions,
            parts: &[],
            goods_received: true,
            from_buyer: true,
            restock: goods.restock.as_deref(),
        };
        let along = (wanted, Leaving::Articles(positions));
        let done = withdrawals::accept(tx, h, (tenant, id), order, along, evidence).await?;
        let done = done.ok_or_else(|| conflict("Nothing is left of this order"))?;
        return Ok(done.order);
    }
    let mut entry = bring_back(&mut order, name, positions)?;
    if let Some(pieces) = &goods.restock {
        entry = restock(&mut order, name, pieces)?;
    }
    let currency = lifecycle::price(&order)?.1;
    return_steps::open(&mut *tx, tenant, id, (&entry, &currency), evidence).await?;
    shelve(&mut *tx, (tenant, id), &[], entry.sellable()).await?;
    withdrawals::record(&mut *tx, h, tenant, &mut order, &entry).await?;
    Ok(order)
}

/// The money the shop says it has just paid back for the goods `body` recorded, as far as it is still owed.
pub(super) async fn paid_out(
    tx: &mut Tx<'_>,
    (tenant, id): (&str, &str),
    body: &Value,
    order: &Value,
) -> Result<Option<i64>> {
    if named(body)?.refund != Refund::Paid {
        return Ok(None);
    }
    let Some(Return { id: name, .. }) = returns(order).pop() else {
        return Ok(None);
    };
    let owed_minor = return_steps::unpaid(tx, tenant, id, &name).await?;
    Ok((owed_minor > 0).then_some(owed_minor))
}
