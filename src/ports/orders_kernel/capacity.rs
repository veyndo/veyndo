//! Time windows of a shared resource: every booking is a kernel allocation first and a row of the inventory's window table second.
use super::{MERCHANT, ensure_merchant};
use crate::modular_commerce::map_kernel_err;
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};
use veyndo_inventory::store::allocations::{self as windows, AllocationRow, CapacityPoolRow};
use veyndo_kernel::allocation::{ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::store::PgKernelStore;

/// How long a window stays held when nobody commits it to an agreement. Never shorter than the window itself.
const HOLD_SECS: i64 = 365 * 86_400;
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
    let window = TimeWindow::new(booking.starts_at, booking.ends_at).map_err(map_kernel_err)?;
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
            map_kernel_err(error)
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
        .map_err(map_kernel_err)?;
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
        .map_err(map_kernel_err)
}

/// Book a window. The kernel pool lock decides who gets the last place, whichever way the booking came in.
pub(crate) async fn book(
    conn: &mut PgConnection,
    tenant: &str,
    booking: &Booking<'_>,
) -> Result<AllocationRow> {
    let window = (booking.starts_at, booking.ends_at);
    TimeWindow::new(window.0, window.1).map_err(map_kernel_err)?;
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
