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

/// Check whether a tenant-scoped capacity pool exists for `resource_key`.
pub async fn pool_exists(tx: &mut PgConnection, tenant: &str, resource_key: &str) -> Result<bool> {
    let exists: Option<i32> = sqlx::query_scalar!(
        "SELECT total_capacity FROM capacity_pools WHERE tenant=$1 AND resource_key=$2 LIMIT 1",
        tenant,
        resource_key
    )
    .fetch_optional(tx)
    .await?;
    Ok(exists.is_some())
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

    // A hold and a final claim serialize on the same pool. Expiry is enforced
    // even when workers are offline. Use peak usage, not the sum of disjoint slots.
    let existing_overlap: i64 = sqlx::query_scalar!(
        r#"WITH active AS (
           SELECT greatest(starts_at, $3::bigint) AS begins, ends_at, quantity
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state <> 'released'
             AND (order_id IS NOT NULL OR left(id,5) <> 'hold_' OR created_at > statement_timestamp() - interval '15 minutes')
             AND starts_at < $4 AND $3 < ends_at
        ), changes AS (
           SELECT begins AS point, quantity AS delta FROM active
           UNION ALL SELECT ends_at, -quantity FROM active
        ), usage AS (
           SELECT sum(delta) OVER (ORDER BY point RANGE UNBOUNDED PRECEDING) AS used FROM changes
        ) SELECT COALESCE(max(used), 0)::bigint AS "used!" FROM usage"#,
        tenant, resource_key, starts_at, ends_at
    )
    .fetch_one(&mut *tx)
    .await?;

    let available = i64::from(total) - existing_overlap;
    if available < i64::from(quantity) {
        return Err(conflict("Insufficient capacity for requested time window"));
    }

    sqlx::query!(
        r#"INSERT INTO capacity_allocations(tenant, id, resource_key, order_id, starts_at, ends_at, quantity, state)
           VALUES($1, $2, $3, $4, $5, $6, $7, 'committed')"#,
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

/// A held resource is not interchangeable with another window in the same pool.
pub struct ClaimedWindow<'a> {
    pub resource: &'a str,
    pub start: i64,
    pub end: i64,
    pub quantity: i32,
}

/// Atomically consume a single hold. The order idempotency ledger owns successful replays.
/// Two lines of the same purchase must not count one allocation twice.
pub async fn attach_order(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
    window: ClaimedWindow<'_>,
) -> Result<AllocationRow> {
    sqlx::query_scalar!(
        "SELECT total_capacity FROM capacity_pools WHERE tenant=$1 AND resource_key=$2 FOR UPDATE",
        tenant,
        window.resource
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| conflict("Reservation pool removed"))?;
    sqlx::query_as!(
        AllocationRow,
        r#"UPDATE capacity_allocations
           SET order_id = $3
           WHERE tenant = $1 AND id = $2 AND state = 'committed' AND order_id IS NULL
             AND left(id,5) = 'hold_' AND created_at > clock_timestamp() - interval '15 minutes'
             AND resource_key = $4 AND starts_at = $5 AND ends_at = $6 AND quantity = $7
           RETURNING id, resource_key, order_id, starts_at, ends_at, quantity, state"#,
        tenant,
        id,
        order_id,
        window.resource,
        window.start,
        window.end,
        window.quantity
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| {
        conflict(
            "Reservation unavailable or inconsistent with the ordered resource, window or quantity",
        )
    })
}

/// Lookup by identity must not depend on the pagination of the seller's overview.
pub async fn pool(
    tx: &mut PgConnection,
    tenant: &str,
    key: &str,
) -> Result<Option<CapacityPoolRow>> {
    Ok(sqlx::query_as!(
        CapacityPoolRow,
        "SELECT resource_key, total_capacity, unit FROM capacity_pools WHERE tenant=$1 AND resource_key=$2",
        tenant, key
    ).fetch_optional(tx).await?)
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
             AND (order_id IS NOT NULL OR left(id,5) <> 'hold_' OR created_at > statement_timestamp() - interval '15 minutes')
           ORDER BY starts_at ASC, id ASC LIMIT 200"#,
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
