//! Time windows of a shared resource: every booking is a kernel allocation first and a row of the inventory's window table second.
use super::kernel_error;
use super::{MERCHANT, ensure_merchant};
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_core::{Result, bad, conflict};
use veyndo_inventory::store::allocations::{
    self as windows, AllocationRow, CapacityPoolRow, TakenWindow,
};
use veyndo_inventory::store::record_lists::PoolRecord;
use veyndo_kernel::allocation::{ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::references::reference;
use veyndo_kernel::store::{LiveAllocation, PgKernelStore};
use veyndo_orders::store::commerce_models::list_rentals_for_order;

/// How long a window stays held when nobody commits it to an agreement. Never shorter than the window itself.
const HOLD_SECS: i64 = 365 * 86_400;
/// How many allocations of the kernel one answer about a pool reads.
const LIVE_LIMIT: i64 = 1_000;
/// The end of a taken place that has no window: it is never free.
const NO_END: i64 = 253_402_300_799;
/// How the kernel starts its answer when a pool has no place left. A merchant reads the words of the window table.
const POOL_FULL: &str = "insufficient pool";

/// One booking to make.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Booking<'a> {
    pub id: &'a str,
    pub resource_key: &'a str,
    pub order: Option<&'a str>,
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
}

pub(crate) fn pool_id(resource_key: &str) -> String {
    format!("pool:{resource_key}")
}

pub(crate) fn kernel_pool(tenant: &str, row: &CapacityPoolRow) -> ResourcePool {
    ResourcePool {
        tenant: tenant.into(),
        id: pool_id(&row.resource_key),
        resource: ResourceRef {
            owner: "merchant".into(),
            kind: "capacity".into(),
            id: row.resource_key.clone(),
            rev: 1,
        },
        capacity: i64::from(row.total_capacity),
        unit: row.unit.clone(),
    }
}

async fn hold(conn: &mut PgConnection, tenant: &str, booking: &Booking<'_>) -> Result<()> {
    let window = TimeWindow::new(booking.starts_at, booking.ends_at).map_err(kernel_error)?;
    let left = booking
        .ends_at
        .saturating_sub(chrono::Utc::now().timestamp());
    PgKernelStore::reserve_allocation_with_id_in_conn(
        conn,
        tenant,
        booking.id,
        &pool_id(booking.resource_key),
        MERCHANT,
        i64::from(booking.quantity),
        HOLD_SECS.max(left),
        Some(window),
        booking.id,
    )
    .await
    .map(drop)
    .map_err(|error| {
        if error.message.starts_with(POOL_FULL) {
            conflict("Insufficient capacity for requested time window")
        } else {
            kernel_error(error)
        }
    })
}

/// Hold in the kernel what only the window table knows: bookings from an earlier release that overlap this window.
/// Without them the kernel pool would look emptier than it is.
async fn take_over(
    conn: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
    (starts_at, ends_at): (i64, i64),
) -> Result<()> {
    let booked = windows::overlapping(&mut *conn, tenant, resource_key, starts_at, ends_at).await?;
    let ids: Vec<String> = booked.iter().map(|row| row.id.clone()).collect();
    let unknown = PgKernelStore::unknown_allocations_in_conn(&mut *conn, tenant, &ids)
        .await
        .map_err(kernel_error)?;
    for row in booked.iter().filter(|row| unknown.contains(&row.id)) {
        hold(
            &mut *conn,
            tenant,
            &Booking {
                id: &row.id,
                resource_key,
                order: row.order_id.as_deref(),
                starts_at: row.starts_at,
                ends_at: row.ends_at,
                quantity: row.quantity,
            },
        )
        .await?;
    }
    Ok(())
}

/// Lock the kernel pool of a resource, creating it from the inventory's row when it is older than the kernel.
async fn open_pool(conn: &mut PgConnection, tenant: &str, resource_key: &str) -> Result<()> {
    let pool = windows::pool(&mut *conn, tenant, resource_key)
        .await?
        .ok_or_else(|| bad("Unknown capacity resource pool"))?;
    ensure_merchant(&mut *conn, tenant).await?;
    PgKernelStore::ensure_resource_pool_in_conn(conn, &kernel_pool(tenant, &pool))
        .await
        .map_err(kernel_error)
}

/// Book a window. The kernel pool lock decides who gets the last place, whichever way the booking came in.
pub(crate) async fn book(
    conn: &mut PgConnection,
    tenant: &str,
    booking: &Booking<'_>,
) -> Result<AllocationRow> {
    let window = (booking.starts_at, booking.ends_at);
    TimeWindow::new(window.0, window.1).map_err(kernel_error)?;
    // The caller may choose the ID, and the kernel keeps it. What an earlier release booked stays as it is.
    reference("id", booking.id).map_err(kernel_error)?;
    open_pool(&mut *conn, tenant, booking.resource_key).await?;
    take_over(&mut *conn, tenant, booking.resource_key, window).await?;
    hold(&mut *conn, tenant, booking).await?;
    windows::reserve_window(
        conn,
        tenant,
        booking.id,
        booking.resource_key,
        booking.order,
        booking.starts_at,
        booking.ends_at,
        booking.quantity,
    )
    .await
}

/// What only the kernel holds of the given resources, such as a reservation an agent made: it has no window in the shop.
async fn kernel_only(
    conn: &mut PgConnection,
    tenant: &str,
    pools: &[String],
) -> Result<Vec<LiveAllocation>> {
    let mut live = PgKernelStore::live_allocations_in_conn(&mut *conn, tenant, pools, LIVE_LIMIT)
        .await
        .map_err(kernel_error)?;
    let ids: Vec<String> = live.iter().map(|one| one.id.clone()).collect();
    let unmatched: BTreeSet<String> = windows::without_window(conn, tenant, &ids)
        .await?
        .into_iter()
        .collect();
    live.retain(|one| unmatched.contains(&one.id));
    Ok(live)
}

/// The times at which places of a resource are taken: the windows of the shop, and what only the kernel holds.
/// The kernel counts both when it gives away the last place, so shoppers see both.
pub(crate) async fn taken(
    conn: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Vec<TakenWindow>> {
    let mut taken = windows::taken_windows(&mut *conn, tenant, resource_key).await?;
    let held = kernel_only(conn, tenant, &[pool_id(resource_key)]).await?;
    taken.extend(held.into_iter().map(|one| TakenWindow {
        starts_at: one.starts_at.unwrap_or(0),
        ends_at: one.ends_at.unwrap_or(NO_END),
        quantity: i32::try_from(one.quantity).unwrap_or(i32::MAX),
    }));
    Ok(taken)
}

/// Add what only the kernel holds to the listed pools, which count the windows of the shop: the list says the same
/// about a pool as the answer to shoppers.
pub(crate) async fn count_kernel_only(
    conn: &mut PgConnection,
    tenant: &str,
    pools: &mut [PoolRecord],
) -> Result<()> {
    let ids: Vec<String> = pools
        .iter()
        .map(|pool| pool_id(&pool.resource_key))
        .collect();
    let held = kernel_only(conn, tenant, &ids).await?;
    let now = chrono::Utc::now().timestamp();
    for (pool, id) in pools.iter_mut().zip(&ids) {
        for one in held.iter().filter(|one| &one.pool_id == id) {
            if one.ends_at.unwrap_or(NO_END) <= now {
                continue;
            }
            pool.upcoming += 1;
            if one.starts_at.unwrap_or(0) <= now {
                pool.taken += one.quantity;
            }
        }
    }
    Ok(())
}

/// Give a window that was booked before the order to the order.
pub(crate) async fn attach(
    conn: &mut PgConnection,
    tenant: &str,
    allocation: &str,
    order: &str,
) -> Result<AllocationRow> {
    let row = windows::attach_order(&mut *conn, tenant, allocation, order).await?;
    open_pool(&mut *conn, tenant, &row.resource_key).await?;
    take_over(
        conn,
        tenant,
        &row.resource_key,
        (row.starts_at, row.ends_at),
    )
    .await?;
    Ok(row)
}

/// Free the windows of an ended order. A window behind a rental that is out stays taken until the rental is back.
pub(super) async fn release_order(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<usize> {
    let held = windows::held_by_order(&mut *conn, tenant, order).await?;
    if held.is_empty() {
        return Ok(0);
    }
    let out: BTreeSet<String> = list_rentals_for_order(&mut *conn, tenant, order)
        .await?
        .into_iter()
        .filter(|rental| rental.state != "reserved")
        .filter_map(|rental| rental.allocation_id)
        .collect();
    let mut released = 0;
    for window in held.iter().filter(|window| !out.contains(&window.id)) {
        PgKernelStore::release_allocation_in_conn(&mut *conn, tenant, &window.id)
            .await
            .map_err(kernel_error)?;
        released += usize::from(windows::release_window(&mut *conn, tenant, &window.id).await?);
    }
    Ok(released)
}
