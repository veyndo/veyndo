//! Time windows of a shared resource: every booking is a kernel allocation first and a row of the inventory's window table second.
//! An order books its windows, the shop blocks some itself, and a visitor holds one for their cart until they order or the hold ends.
use super::kernel_error;
use super::{MERCHANT, ensure_merchant};
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_core::economic_time;
use veyndo_core::party::PartyRef;
use veyndo_core::{Result, bad, conflict};
use veyndo_inventory::store::allocations::{
    self as windows, AllocationRow, CapacityPoolRow, CartHold, HeldElsewhere, NewWindow,
    TakenWindow,
};
use veyndo_inventory::store::record_lists::PoolRecord;
use veyndo_kernel::allocation::{ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::references::reference;
use veyndo_kernel::store::{LiveAllocation, PgKernelStore};
use veyndo_kernel::validity::{HOLD, PER_HOLDER, PER_VISITOR};
use veyndo_orders::store::commerce_models::list_rentals_for_order;

/// How many allocations of the kernel one answer about a pool reads.
const LIVE_LIMIT: i64 = 1_000;
/// The end of a taken place that has no window: it is never free.
const NO_END: i64 = 253_402_300_799;
/// How the kernel starts its answer when a pool has no place left. A merchant reads the words of the window table.
const POOL_FULL: &str = "insufficient pool";

/// Who a window is held for before there is an order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Holder<'a> {
    pub cart: &'a str,
    /// A digest that stands for the visitor over all their carts.
    pub visitor: Option<&'a str>,
}

/// One booking to make. Without an order and a holder the shop blocks the time itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Booking<'a> {
    pub id: &'a str,
    pub resource_key: &'a str,
    pub order: Option<&'a str>,
    pub holder: Option<Holder<'a>>,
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

/// How long the kernel holds a booking that no agreement commits. A cart gets one day; what the shop blocks or an order
/// without an agreement keeps is held at least until the window is over.
fn seconds(booking: &Booking<'_>, ends: Option<i64>, now: i64) -> i64 {
    match (ends, booking.holder) {
        (Some(ends), _) => ends.saturating_sub(now).max(1),
        (None, Some(_)) => HOLD.max_secs,
        (None, None) => booking.ends_at.saturating_sub(now).max(HOLD.max_secs),
    }
}

async fn hold(
    conn: &mut PgConnection,
    tenant: &str,
    booking: &Booking<'_>,
    ends: Option<i64>,
) -> Result<()> {
    let window = TimeWindow::new(booking.starts_at, booking.ends_at).map_err(kernel_error)?;
    let now = economic_time::seconds(&mut *conn, tenant).await?;
    let holder = match booking.holder {
        Some(holder) => {
            let party = PartyRef::cart(tenant, holder.cart).reference();
            PgKernelStore::party_principal_in_conn(&mut *conn, tenant, &party, "guest")
                .await
                .map_err(kernel_error)?
                .id
        }
        None => MERCHANT.to_string(),
    };
    PgKernelStore::reserve_allocation_with_id_in_conn(
        conn,
        tenant,
        booking.id,
        &pool_id(booking.resource_key),
        &holder,
        i64::from(booking.quantity),
        seconds(booking, ends, now),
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

/// Refuses one more hold for a cart or visitor that holds as much as the shop allows.
async fn admit_holder(
    conn: &mut PgConnection,
    tenant: &str,
    holder: &Holder<'_>,
    units: i64,
) -> Result<()> {
    windows::lock_count(&mut *conn, tenant, &format!("cart:{}", holder.cart)).await?;
    let held = windows::held_for_cart(&mut *conn, tenant, holder.cart).await?;
    PER_HOLDER
        .admit(held.windows, held.units, units)
        .map_err(kernel_error)?;
    if let Some(visitor) = holder.visitor {
        windows::lock_count(&mut *conn, tenant, &format!("visitor:{visitor}")).await?;
        let held = windows::held_for_visitor(&mut *conn, tenant, visitor).await?;
        PER_VISITOR
            .admit(held.windows, held.units, units)
            .map_err(kernel_error)?;
    }
    Ok(())
}

pub(super) async fn release(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<usize> {
    let mut released = 0;
    for id in ids {
        PgKernelStore::release_allocation_in_conn(&mut *conn, tenant, id)
            .await
            .map_err(kernel_error)?;
        released += usize::from(windows::release_window(&mut *conn, tenant, id).await?);
    }
    Ok(released)
}

/// Release the holds of a resource that are over, in the kernel and in the window table.
pub(crate) async fn release_ended(
    conn: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<usize> {
    let ended = windows::ended_holds(&mut *conn, tenant, resource_key).await?;
    release(conn, tenant, &ended).await
}

/// Release what a cart holds and no order took: one window, or all of them when the cart ends.
pub(crate) async fn release_cart(
    conn: &mut PgConnection,
    tenant: &str,
    cart: &str,
    id: Option<&str>,
) -> Result<usize> {
    let held = windows::holds_of_carts(&mut *conn, tenant, &[cart.to_string()], id).await?;
    release(conn, tenant, &held).await
}

/// Release everything these carts hold and no order took, when all of them end at once.
pub(crate) async fn release_carts(
    conn: &mut PgConnection,
    tenant: &str,
    carts: &[String],
) -> Result<usize> {
    let held = windows::holds_of_carts(&mut *conn, tenant, carts, None).await?;
    release(conn, tenant, &held).await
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
                holder: None,
                starts_at: row.starts_at,
                ends_at: row.ends_at,
                quantity: row.quantity,
            },
            row.expires_at,
        )
        .await?;
    }
    Ok(())
}

/// Hold in the kernel every running or coming booking of a resource.
pub(crate) async fn adopt(conn: &mut PgConnection, tenant: &str, resource_key: &str) -> Result<()> {
    open_pool(&mut *conn, tenant, resource_key).await?;
    release_ended(&mut *conn, tenant, resource_key).await?;
    let now = economic_time::seconds(&mut *conn, tenant).await?;
    take_over(conn, tenant, resource_key, (now, i64::MAX)).await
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
    TimeWindow::bookable(window.0, window.1).map_err(kernel_error)?;
    // The caller may choose the ID, and the kernel keeps it. What an earlier release booked stays as it is.
    reference("id", booking.id).map_err(kernel_error)?;
    if let Some(holder) = &booking.holder {
        admit_holder(&mut *conn, tenant, holder, i64::from(booking.quantity)).await?;
    }
    open_pool(&mut *conn, tenant, booking.resource_key).await?;
    release_ended(&mut *conn, tenant, booking.resource_key).await?;
    take_over(&mut *conn, tenant, booking.resource_key, window).await?;
    hold(&mut *conn, tenant, booking, None).await?;
    windows::reserve_window(
        conn,
        tenant,
        &NewWindow {
            id: booking.id,
            resource_key: booking.resource_key,
            order_id: booking.order,
            hold: booking.holder.map(|holder| CartHold {
                cart: holder.cart,
                visitor: holder.visitor,
                seconds: HOLD.max_secs,
            }),
            starts_at: booking.starts_at,
            ends_at: booking.ends_at,
            quantity: booking.quantity,
        },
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
    taken.extend(held.iter().map(window_of));
    Ok(taken)
}

/// The time at which an allocation takes places; one without a window takes them always.
fn window_of(one: &LiveAllocation) -> TakenWindow {
    TakenWindow {
        starts_at: one.starts_at.unwrap_or(0),
        ends_at: one.ends_at.unwrap_or(NO_END),
        quantity: i32::try_from(one.quantity).unwrap_or(i32::MAX),
    }
}

/// How much of each resource is taken at its busiest moment from now on: the windows of the shop, and what only the
/// kernel holds.
pub(crate) async fn busiest(
    conn: &mut PgConnection,
    tenant: &str,
    resources: &[String],
) -> Result<Vec<(String, i64)>> {
    let pools: Vec<String> = resources.iter().map(|key| pool_id(key)).collect();
    let held = kernel_only(&mut *conn, tenant, &pools).await?;
    let elsewhere: Vec<HeldElsewhere> = resources
        .iter()
        .zip(&pools)
        .flat_map(|(key, id)| {
            let of = held.iter().filter(move |one| &one.pool_id == id);
            of.map(move |one| HeldElsewhere {
                resource_key: key.clone(),
                window: window_of(one),
            })
        })
        .collect();
    windows::busiest(conn, tenant, resources, &elsewhere).await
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
    let held = kernel_only(&mut *conn, tenant, &ids).await?;
    let now = economic_time::seconds(conn, tenant).await?;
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

/// Give a window to an order: the one its cart holds, or for the merchant (`cart` is none) one the shop blocked itself.
pub(crate) async fn attach(
    conn: &mut PgConnection,
    tenant: &str,
    allocation: &str,
    order: &str,
    cart: Option<&str>,
) -> Result<AllocationRow> {
    let row = windows::attach_order(&mut *conn, tenant, allocation, order, cart).await?;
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
    let given_back: Vec<String> = held
        .into_iter()
        .map(|window| window.id)
        .filter(|id| !out.contains(id))
        .collect();
    release(conn, tenant, &given_back).await
}
