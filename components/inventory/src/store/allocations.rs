//! Transactional PostgreSQL store for time-window capacity pools and allocations (B03).
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};

/// One stored capacity pool row.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapacityPoolRow {
    pub resource_key: String,
    pub total_capacity: i32,
    pub unit: String,
}

/// One stored time-window allocation row.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationRow {
    pub id: String,
    pub resource_key: String,
    pub order_id: Option<String>,
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
    pub state: String,
}

/// Holds the pool definitions of a shop until the transaction ends, also for pools it does not have yet. Whoever writes
/// one takes this before any row, bookings do not.
pub async fn lock_definitions(tx: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,738))",
        tenant
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Create or update a capacity pool for `resource_key` with total capacity > 0.
pub async fn upsert_pool(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
    total_capacity: i32,
    unit: &str,
) -> Result<()> {
    if resource_key.trim().is_empty() || total_capacity <= 0 {
        return Err(bad(
            "Capacity pool requires non-empty resourceKey and totalCapacity > 0",
        ));
    }
    sqlx::query!(
        r#"INSERT INTO capacity_pools(tenant, resource_key, total_capacity, unit)
           VALUES($1, $2, $3, $4)
           ON CONFLICT (tenant, resource_key) DO UPDATE
           SET total_capacity = EXCLUDED.total_capacity, unit = EXCLUDED.unit, updated_at = now()"#,
        tenant,
        resource_key,
        total_capacity,
        unit
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The capacity pool of `resource_key`.
pub async fn pool(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Option<CapacityPoolRow>> {
    Ok(sqlx::query_as!(
        CapacityPoolRow,
        "SELECT resource_key, total_capacity, unit FROM capacity_pools WHERE tenant=$1 AND resource_key=$2",
        tenant,
        resource_key
    )
    .fetch_optional(tx)
    .await?)
}

/// Every booking that is not released and overlaps `[starts_at, ends_at)`.
pub async fn overlapping(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
    starts_at: i64,
    ends_at: i64,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state <> 'released' AND starts_at < $4 AND $3 < ends_at
           ORDER BY starts_at, id"#,
        tenant,
        resource_key,
        starts_at,
        ends_at
    )
    .fetch_all(tx)
    .await?)
}

/// Atomically reserve `quantity` inside `[starts_at, ends_at)` by locking the pool row `FOR UPDATE`.
#[allow(clippy::too_many_arguments)]
pub async fn reserve_window(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    resource_key: &str,
    order_id: Option<&str>,
    starts_at: i64,
    ends_at: i64,
    quantity: i32,
) -> Result<AllocationRow> {
    if ends_at <= starts_at || quantity <= 0 || id.trim().is_empty() {
        return Err(bad("Invalid time window or quantity"));
    }
    let pool_cap: Option<i32> = sqlx::query_scalar!(
        "SELECT total_capacity FROM capacity_pools WHERE tenant=$1 AND resource_key=$2 FOR UPDATE",
        tenant,
        resource_key
    )
    .fetch_optional(&mut *tx)
    .await?;
    let total = pool_cap.ok_or_else(|| bad("Unknown capacity resource pool"))?;

    // Peak concurrent occupancy over [starts_at, ends_at), never summing disjoint bookings.
    let existing_overlap: i64 = sqlx::query_scalar!(
        r#"WITH active AS (
           SELECT greatest(starts_at, $3::bigint) AS begins, ends_at, quantity
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state <> 'released'
             AND starts_at < $4 AND $3 < ends_at
        ), changes AS (
           SELECT begins AS point, quantity AS delta FROM active
           UNION ALL SELECT ends_at, -quantity FROM active
        ), usage AS (
           SELECT sum(delta) OVER (ORDER BY point RANGE UNBOUNDED PRECEDING) AS used FROM changes
        ) SELECT COALESCE(max(used), 0)::bigint AS "used!" FROM usage"#,
        tenant,
        resource_key,
        starts_at,
        ends_at
    )
    .fetch_one(&mut *tx)
    .await?;

    let available = i64::from(total) - existing_overlap;
    if available < i64::from(quantity) {
        return Err(conflict("Insufficient capacity for requested time window"));
    }

    let booked = sqlx::query!(
        r#"INSERT INTO capacity_allocations(tenant, id, resource_key, order_id, starts_at, ends_at, quantity, state)
           VALUES($1, $2, $3, $4, $5, $6, $7, 'committed') ON CONFLICT (tenant, id) DO NOTHING"#,
        tenant,
        id,
        resource_key,
        order_id,
        starts_at,
        ends_at,
        quantity
    )
    .execute(&mut *tx)
    .await?;
    if booked.rows_affected() == 0 {
        return Err(conflict("This window is already booked"));
    }

    Ok(AllocationRow {
        id: id.into(),
        resource_key: resource_key.into(),
        order_id: order_id.map(str::to_string),
        starts_at,
        ends_at,
        quantity,
        state: "committed".into(),
    })
}

/// Release a previously reserved window allocation idempotently.
pub async fn release_window(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    let rows = sqlx::query!(
        r#"UPDATE capacity_allocations SET state='released'
           WHERE tenant=$1 AND id=$2 AND state <> 'released'"#,
        tenant,
        id
    )
    .execute(tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

/// Bind an existing unattached capacity allocation to a committed order atomically.
pub async fn attach_order(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
) -> Result<AllocationRow> {
    let row = sqlx::query_as!(
        AllocationRow,
        r#"UPDATE capacity_allocations
           SET order_id = $3
           WHERE tenant = $1 AND id = $2 AND state <> 'released' AND (order_id IS NULL OR order_id = $3)
           RETURNING id, resource_key, order_id, starts_at, ends_at, quantity, state"#,
        tenant,
        id,
        order_id
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| conflict("Capacity reservation not found or already claimed by another order"))?;
    Ok(row)
}

/// The windows an order holds and has not given back, in the order every booking takes its resources.
pub async fn held_by_order(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state
           FROM capacity_allocations
           WHERE tenant=$1 AND order_id=$2 AND state <> 'released'
           ORDER BY resource_key, id"#,
        tenant,
        order_id
    )
    .fetch_all(tx)
    .await?)
}

/// List current allocations for a capacity resource in chronological order.
pub async fn list_for_resource(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2
           ORDER BY starts_at ASC, id ASC LIMIT 200"#,
        tenant,
        resource_key
    )
    .fetch_all(tx)
    .await?)
}

/// The latest committed reservations across the recently changed pools; every pool contributes at most one page.
pub async fn list_recent_reservations(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT a.id, a.resource_key, a.order_id, a.starts_at, a.ends_at, a.quantity, a.state
           FROM (SELECT resource_key FROM capacity_pools WHERE tenant=$1
                 ORDER BY updated_at DESC, resource_key ASC LIMIT 25) p
           CROSS JOIN LATERAL (
             SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state
             FROM capacity_allocations
             WHERE tenant=$1 AND resource_key=p.resource_key AND state='committed'
             ORDER BY starts_at DESC LIMIT 25) a
           ORDER BY a.starts_at DESC, a.id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}

/// Copies the capacity pools into a sandbox shop; reservations stay with the live shop.
pub async fn copy_pools(tx: &mut PgConnection, tenant: &str, stage: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO capacity_pools(tenant,resource_key,total_capacity,unit) SELECT $2,resource_key,total_capacity,unit FROM capacity_pools WHERE tenant=$1",
        tenant,
        stage
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Every pool definition of a shop, by resource. What is booked in a pool is operational and not part of it. The
/// definitions stay locked, so a pool that is saved while a release runs is written after the release and not lost in it.
pub async fn every_pool(tx: &mut PgConnection, tenant: &str) -> Result<Vec<CapacityPoolRow>> {
    lock_definitions(&mut *tx, tenant).await?;
    Ok(sqlx::query_as!(
        CapacityPoolRow,
        "SELECT resource_key, total_capacity, unit FROM capacity_pools WHERE tenant=$1 ORDER BY resource_key",
        tenant
    )
    .fetch_all(tx)
    .await?)
}

/// How much of a resource is taken when, for shoppers: no order and no reservation ID, which would let
/// anyone claim another buyer's reservation.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenWindow {
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
}

/// The windows of a resource that are not released, latest first.
pub async fn taken_windows(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Vec<TakenWindow>> {
    Ok(sqlx::query_as!(
        TakenWindow,
        r#"SELECT starts_at, ends_at, quantity
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state<>'released'
           ORDER BY ends_at DESC, starts_at DESC LIMIT 1000"#,
        tenant,
        resource_key
    )
    .fetch_all(tx)
    .await?)
}

/// List recent capacity pools configured for `tenant`.
pub async fn list_pools(tx: &mut PgConnection, tenant: &str) -> Result<Vec<CapacityPoolRow>> {
    Ok(sqlx::query_as!(
        CapacityPoolRow,
        r#"SELECT resource_key, total_capacity, unit
           FROM capacity_pools
           WHERE tenant=$1
           ORDER BY updated_at DESC, resource_key ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
