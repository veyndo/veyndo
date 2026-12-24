//! One stock owner for checkout, cancellation, payment attempts and subscription renewals, and the kernel's books behind it.
//! Every operation runs on the caller's connection. The owner never opens a nested transaction.
use super::orders_kernel::{MERCHANT, ensure_merchant, kernel_error};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_catalog::ports::{StockBooks, StockMove};
use veyndo_catalog::store::stock;
use veyndo_checkout::ports::Stock;
use veyndo_core::{PortFuture, Result};
use veyndo_inventory::{
    InventoryLines,
    store::{attempt_reservations, reservations},
};
use veyndo_kernel::store::{PgKernelStore, StockLine, stock_allocation};
use veyndo_orders::domain::returns::Quantity;
use veyndo_orders::ports::{OrderReservations, kernel};
use veyndo_payments::ports::PaymentReservations;
use veyndo_pricing::cart::Item;

pub(crate) struct Inventory;

impl Stock for Inventory {
    fn reserve<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        items: &'a [Item],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            // Two lines can sell the same product, for example alone and as a part of an offer.
            let mut stock_items: BTreeMap<&str, u32> = BTreeMap::new();
            for item in items.iter().filter(|i| i.requires_stock_reservation()) {
                let ordered = stock_items.entry(item.id.as_str()).or_default();
                *ordered = ordered.saturating_add(item.quantity);
            }
            if stock_items.is_empty() {
                return Ok(());
            }
            let lines = InventoryLines::new(stock_items.into_iter())?;
            reservations::allocate(conn, tenant, &lines, order).await?;
            reservations::consume(conn, tenant, &lines, order).await
        })
    }
}

fn pieces((id, quantity): (String, i32)) -> Quantity {
    let quantity = u64::try_from(quantity).unwrap_or(0);
    Quantity { id, quantity }
}

impl OrderReservations for Inventory {
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(reservations::release(conn, tenant, order))
    }
    fn release_part<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [Quantity],
    ) -> PortFuture<'a, Vec<Quantity>> {
        Box::pin(async move {
            let (ids, quantities): (Vec<String>, Vec<i32>) = parts
                .iter()
                .map(|part| {
                    (
                        part.id.clone(),
                        i32::try_from(part.quantity).unwrap_or(i32::MAX),
                    )
                })
                .unzip();
            let freed = reservations::release_part(conn, tenant, order, &ids, &quantities).await?;
            Ok(freed.into_iter().map(pieces).collect())
        })
    }
    fn held<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, Vec<Quantity>> {
        Box::pin(async move {
            let orders = [order.to_string()];
            let held = reservations::of_orders(conn, tenant, &orders, true).await?;
            Ok(held
                .into_iter()
                .map(|line| pieces((line.product, line.quantity)))
                .collect())
        })
    }
}

impl PaymentReservations for Inventory {
    fn reserve<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        attempt: &'a str,
        product: &'a str,
        quantity: i32,
    ) -> PortFuture<'a, ()> {
        Box::pin(attempt_reservations::reserve(
            conn, tenant, attempt, product, quantity,
        ))
    }
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        attempt: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            reservations::release(conn, tenant, order).await?;
            attempt_reservations::release_attempt(conn, tenant, attempt).await
        })
    }
}

/// The kernel's books on stock: a pool per product and an allocation per order, beside the product rows.
pub(crate) struct Books;

fn lines(moves: &[StockMove]) -> Vec<StockLine> {
    moves
        .iter()
        .map(|moved| StockLine {
            product: moved.product.clone(),
            quantity: moved.quantity.into(),
            left: moved.left.into(),
        })
        .collect()
}

impl StockBooks for Books {
    fn taken<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            ensure_merchant(&mut *conn, tenant).await?;
            let agreement = kernel()?.find_agreement(&mut *conn, tenant, order).await?;
            let taker = (
                order,
                agreement.as_ref().map(|agreement| agreement.id.as_str()),
                MERCHANT,
            );
            PgKernelStore::take_stock_in_conn(conn, tenant, taker, &lines(moves))
                .await
                .map_err(kernel_error)
        })
    }
    fn returned<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            PgKernelStore::return_stock_in_conn(conn, tenant, order, &lines(moves))
                .await
                .map_err(kernel_error)
        })
    }
    fn counted<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            PgKernelStore::count_stock_in_conn(conn, tenant, &lines(moves))
                .await
                .map_err(kernel_error)
        })
    }
    fn recounted<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            PgKernelStore::recount_stock_in_conn(conn, tenant, &lines(moves))
                .await
                .map_err(kernel_error)
        })
    }
}

/// The lines of these orders whose kernel allocation says something else than the order: goods it holds without an allocation
/// of the same size (`held`), or goods it gave back whose allocation is still there.
async fn differing(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
    held: bool,
) -> Result<Vec<reservations::Reserved>> {
    let lines = reservations::of_orders(&mut *conn, tenant, orders, held).await?;
    let ids = (lines.iter())
        .map(|line| stock_allocation(&line.order, &line.product))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(kernel_error)?;
    let allocated = PgKernelStore::held_quantities_in_conn(conn, tenant, &ids)
        .await
        .map_err(kernel_error)?;
    Ok(lines
        .into_iter()
        .zip(ids)
        .filter(|(line, id)| {
            let known = allocated.get(id);
            if held {
                known != Some(&i64::from(line.quantity))
            } else {
                known.is_some()
            }
        })
        .map(|(line, _)| line)
        .collect())
}

/// What orders hold of the stock without a kernel allocation of the same size.
pub(crate) async fn unallocated(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
) -> Result<Vec<reservations::Reserved>> {
    differing(conn, tenant, orders, true).await
}

/// What the kernel still holds for orders that gave it back, for example when an earlier release cancelled them.
pub(crate) async fn given_back(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
) -> Result<Vec<reservations::Reserved>> {
    differing(conn, tenant, orders, false).await
}

/// Bring the kernel's allocations of an order in line with the goods it holds: take what it took before the kernel kept stock
/// (`covered` says that it has an agreement) and free what it gave back. How many lines changed.
pub(crate) async fn adopt(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    covered: bool,
) -> Result<usize> {
    let orders = [order.to_string()];
    let mut products = BTreeSet::new();
    for held in [true, false] {
        let lines = reservations::of_orders(&mut *conn, tenant, &orders, held).await?;
        products.extend(lines.into_iter().map(|line| line.product));
    }
    let products: Vec<String> = products.into_iter().collect();
    let left = stock::lock_levels(&mut *conn, tenant, &products).await?;
    let moves = |lines: Vec<reservations::Reserved>| -> Vec<StockMove> {
        lines
            .into_iter()
            .filter_map(|line| {
                let left = *left.get(&line.product)?;
                Some(StockMove {
                    product: line.product,
                    quantity: line.quantity,
                    left,
                })
            })
            .collect()
    };
    let returned = moves(given_back(&mut *conn, tenant, &orders).await?);
    Books.returned(&mut *conn, tenant, order, &returned).await?;
    let taken = if covered {
        moves(unallocated(&mut *conn, tenant, &orders).await?)
    } else {
        Vec::new()
    };
    Books.taken(&mut *conn, tenant, order, &taken).await?;
    let changed = returned.len() + taken.len();
    if changed > 0 {
        stock::recount(conn, tenant, &left).await?;
    }
    Ok(changed)
}

/// A product whose row and whose pool in the kernel show a different stock.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StockDifference {
    pub product: String,
    pub stock: i64,
    pub kernel: i64,
}

/// Compare one page of the kernel's pools with the products and name the last pool of the page. The products are locked
/// first, so that an order that is just taking stock is not counted as a difference.
pub(crate) async fn compare(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    page: i64,
) -> Result<(Vec<StockDifference>, usize, Option<String>)> {
    let found = PgKernelStore::stock_pools_in_conn(&mut *conn, tenant, after, page)
        .await
        .map_err(kernel_error)?;
    let last = match i64::try_from(found.len()) {
        Ok(count) if count == page => found.last().map(|pool| pool.pool.clone()),
        _ => None,
    };
    let products: Vec<String> = found.into_iter().map(|pool| pool.product).collect();
    let stock = stock::lock_levels(&mut *conn, tenant, &products).await?;
    let differing = PgKernelStore::stock_pools_in_conn(conn, tenant, after, page)
        .await
        .map_err(kernel_error)?
        .into_iter()
        .filter_map(|pool| {
            let stock = i64::from(*stock.get(&pool.product)?);
            (stock != pool.available).then_some(StockDifference {
                product: pool.product,
                stock,
                kernel: pool.available,
            })
        })
        .collect();
    Ok((differing, stock.len(), last))
}
