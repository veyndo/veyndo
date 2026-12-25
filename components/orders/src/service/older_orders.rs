//! Reads an order that is older than the terms of its lines as if it stated them: from its own purchased lines and what the shop published for them.
use crate::domain::older_orders::{state, unstated};
use crate::domain::sold_parts::OfferTerms;
use crate::ports::offers;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// Who reads the order: its buyer sees no delivery that nothing travels in, the merchant keeps every one there is to handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Buyer,
    Merchant,
}

/// Completes one order. An order that says its terms, or that holds no offer, stays as it is.
pub async fn complete(
    conn: &mut PgConnection,
    tenant: &str,
    order: &mut Value,
    reader: Reader,
) -> Result<()> {
    let sold = unstated(order);
    if sold.is_empty() {
        return Ok(());
    }
    let terms = match offers() {
        Some(offers) => offers.usage(conn, tenant, &sold).await?,
        None => OfferTerms::default(),
    };
    state(order, &sold, &terms, reader == Reader::Buyer)
}

/// [`complete`] for a page without a transaction of its own; almost every order needs none.
pub async fn complete_for_page(
    a: &State,
    tenant: &str,
    order: &mut Value,
    reader: Reader,
) -> Result<()> {
    if unstated(order).is_empty() {
        return Ok(());
    }
    let mut tx = a.db.begin().await?;
    complete(&mut tx, tenant, order, reader).await?;
    Ok(tx.rollback().await?)
}

/// Completes an order for its buyer in a list of them, which shows no price of usage and so does not look it up.
pub fn complete_in_list(order: &mut Value) -> Result<()> {
    let sold = unstated(order);
    if sold.is_empty() {
        return Ok(());
    }
    state(order, &sold, &OfferTerms::default(), true)
}
