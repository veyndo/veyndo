//! Transactional PostgreSQL store for time-window capacity pools and allocations (B03).
//!
//! A window is taken by an order, blocked by the shop itself, or held for a cart. Only a hold ends by itself: the
//! statements below count a window without an order until its `expires_at`.
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeMap;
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
    /// When a hold ends unless an order takes the window; `None` for a booking and for a time the shop blocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
}

/// The cart a window is held for and how long.
#[derive(Clone, Copy, Debug)]
pub struct CartHold<'a> {
    pub cart: &'a str,
    /// A digest that is the same for all carts of one visitor, or nothing when the request does not tell.
    pub visitor: Option<&'a str>,
    pub seconds: i64,
}

/// A window to take.
#[derive(Clone, Copy, Debug)]
pub struct NewWindow<'a> {
    pub id: &'a str,
    pub resource_key: &'a str,
    pub order_id: Option<&'a str>,
    pub hold: Option<CartHold<'a>>,
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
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
           SET total_capacity = EXCLUDED.total_capacity, unit = EXCLUDED.unit, updated_at = economic_now()"#,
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

/// Every window that is taken and overlaps `[starts_at, ends_at)`.
pub async fn overlapping(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
    starts_at: i64,
    ends_at: i64,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state,
                  CASE WHEN order_id IS NULL THEN EXTRACT(EPOCH FROM expires_at)::bigint END AS expires_at
           FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state <> 'released' AND starts_at < $4 AND $3 < ends_at
             AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at > (SELECT economic_now()))
           ORDER BY starts_at, id"#,
        tenant,
        resource_key,
        starts_at,
        ends_at
    )
    .fetch_all(tx)
    .await?)
}

/// Atomically take a window by locking the pool row `FOR UPDATE`.
pub async fn reserve_window(
    tx: &mut PgConnection,
    tenant: &str,
    window: &NewWindow<'_>,
) -> Result<AllocationRow> {
    let (starts_at, ends_at) = (window.starts_at, window.ends_at);
    if ends_at <= starts_at || window.quantity <= 0 || window.id.trim().is_empty() {
        return Err(bad("Invalid time window or quantity"));
    }
    let pool_cap: Option<i32> = sqlx::query_scalar!(
        "SELECT total_capacity FROM capacity_pools WHERE tenant=$1 AND resource_key=$2 FOR UPDATE",
        tenant,
        window.resource_key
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
             AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at > (SELECT economic_now()))
        ), changes AS (
           SELECT begins AS point, quantity AS delta FROM active
           UNION ALL SELECT ends_at, -quantity FROM active
        ), usage AS (
           SELECT sum(delta) OVER (ORDER BY point RANGE UNBOUNDED PRECEDING) AS used FROM changes
        ) SELECT COALESCE(max(used), 0)::bigint AS "used!" FROM usage"#,
        tenant,
        window.resource_key,
        starts_at,
        ends_at
    )
    .fetch_one(&mut *tx)
    .await?;

    let available = i64::from(total) - existing_overlap;
    if available < i64::from(window.quantity) {
        return Err(conflict("Insufficient capacity for requested time window"));
    }

    let (cart, visitor, seconds) = match window.hold {
        Some(hold) => (Some(hold.cart), hold.visitor, Some(hold.seconds)),
        None => (None, None, None),
    };
    sqlx::query_as!(
        AllocationRow,
        r#"INSERT INTO capacity_allocations(tenant, id, resource_key, order_id, starts_at, ends_at, quantity, state, cart_id, visitor, expires_at)
           VALUES($1, $2, $3, $4, $5, $6, $7, 'committed', $8, $9, economic_now() + make_interval(secs => ($10::bigint)::double precision))
           ON CONFLICT (tenant, id) DO NOTHING
           RETURNING id, resource_key, order_id, starts_at, ends_at, quantity, state,
                     CASE WHEN order_id IS NULL THEN EXTRACT(EPOCH FROM expires_at)::bigint END AS expires_at"#,
        tenant,
        window.id,
        window.resource_key,
        window.order_id,
        starts_at,
        ends_at,
        window.quantity,
        cart,
        visitor,
        seconds
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| conflict("This window is already booked"))
}

/// Release a previously reserved window allocation idempotently.
pub async fn release_window(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    let rows = sqlx::query!(
        r#"UPDATE capacity_allocations SET state='released', visitor=NULL
           WHERE tenant=$1 AND id=$2 AND state <> 'released'"#,
        tenant,
        id
    )
    .execute(tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

/// The order that holds a window. The window stays as it is until the transaction ends, so no order can take it meanwhile.
pub async fn holder(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT order_id FROM capacity_allocations WHERE tenant=$1 AND id=$2 AND state<>'released' FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?
    .flatten())
}

/// Give a window to an order: for a purchase the one its cart holds, for the merchant (`cart` is none) one the shop
/// blocked itself. A window that somebody else holds or whose hold has ended is not there for this order. A hold of the
/// previous release names no cart; its unguessable ID is the proof.
pub async fn attach_order(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
    cart: Option<&str>,
) -> Result<AllocationRow> {
    sqlx::query_as!(
        AllocationRow,
        r#"UPDATE capacity_allocations
           SET order_id = $3, visitor = NULL
           WHERE tenant = $1 AND id = $2 AND state <> 'released'
             AND (order_id = $3 OR (order_id IS NULL AND (expires_at IS NULL OR expires_at > (SELECT economic_now()))
                  AND CASE WHEN $4::text IS NULL THEN cart_id IS NULL
                           ELSE cart_id = $4 OR (cart_id IS NULL AND expires_at IS NOT NULL) END))
           RETURNING id, resource_key, order_id, starts_at, ends_at, quantity, state, NULL::bigint AS expires_at"#,
        tenant,
        id,
        order_id,
        cart
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| {
        conflict("The reservation of this time has ended or belongs to another cart; reserve the time again")
    })
}

/// Hold the count of a cart or visitor for the rest of the transaction, so that two reservations at once cannot both take
/// the last one a limit leaves.
pub async fn lock_count(tx: &mut PgConnection, tenant: &str, holder: &str) -> Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 7741))",
        serde_json::json!([tenant, holder]).to_string()
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// How many windows and units are held at this moment for a cart, or for a visitor over all their carts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub windows: i64,
    pub units: i64,
}

pub async fn held_for_cart(tx: &mut PgConnection, tenant: &str, cart: &str) -> Result<Held> {
    Ok(sqlx::query_as!(
        Held,
        r#"SELECT count(*) AS "windows!", coalesce(sum(quantity), 0)::bigint AS "units!"
           FROM capacity_allocations
           WHERE tenant=$1 AND cart_id=$2 AND state <> 'released' AND order_id IS NULL AND expires_at > (SELECT economic_now())"#,
        tenant,
        cart
    )
    .fetch_one(tx)
    .await?)
}

pub async fn held_for_visitor(tx: &mut PgConnection, tenant: &str, visitor: &str) -> Result<Held> {
    Ok(sqlx::query_as!(
        Held,
        r#"SELECT count(*) AS "windows!", coalesce(sum(quantity), 0)::bigint AS "units!"
           FROM capacity_allocations
           WHERE tenant=$1 AND visitor=$2 AND state <> 'released' AND order_id IS NULL AND expires_at > (SELECT economic_now())"#,
        tenant,
        visitor
    )
    .fetch_one(tx)
    .await?)
}

/// The windows these carts hold and no order took, or only the one with this ID.
pub async fn holds_of_carts(
    tx: &mut PgConnection,
    tenant: &str,
    carts: &[String],
    id: Option<&str>,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id FROM capacity_allocations
           WHERE tenant=$1 AND cart_id=ANY($2) AND state <> 'released' AND order_id IS NULL AND ($3::text IS NULL OR id=$3)
           ORDER BY resource_key, id FOR UPDATE"#,
        tenant,
        carts,
        id
    )
    .fetch_all(tx)
    .await?)
}

/// Holds of a resource that are over and not released yet.
pub async fn ended_holds(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id FROM capacity_allocations
           WHERE tenant=$1 AND resource_key=$2 AND state <> 'released' AND order_id IS NULL AND expires_at <= (SELECT economic_now())
           ORDER BY id LIMIT 500 FOR UPDATE SKIP LOCKED"#,
        tenant,
        resource_key
    )
    .fetch_all(tx)
    .await?)
}

/// Resources with holds that are over: those of one shop, or those of every shop the shared workers serve. A shop that
/// keeps its own time is served by itself.
pub async fn resources_with_ended_holds(
    tx: &mut PgConnection,
    shop: Option<&str>,
    limit: i64,
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT tenant, resource_key FROM capacity_allocations
           WHERE state <> 'released' AND order_id IS NULL AND expires_at <= (SELECT economic_now())
             AND CASE WHEN $1::text IS NULL THEN NOT keeps_own_time(tenant) ELSE tenant = $1 END AND public.veyndo_shop_open(tenant)
           ORDER BY tenant, resource_key LIMIT $2"#,
        shop,
        limit
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.tenant, row.resource_key))
    .collect())
}

/// The windows an order holds and has not given back, in the order every booking takes its resources.
pub async fn held_by_order(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Vec<AllocationRow>> {
    Ok(sqlx::query_as!(
        AllocationRow,
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state, NULL::bigint AS expires_at
           FROM capacity_allocations
           WHERE tenant=$1 AND order_id=$2 AND state <> 'released'
           ORDER BY resource_key, id"#,
        tenant,
        order_id
    )
    .fetch_all(tx)
    .await?)
}

/// When the last booking of a resource that lies ahead or is under way ends; nothing when it is free from now on.
pub async fn last_end(
    tx: &mut PgConnection,
    tenant: &str,
    resource_key: &str,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "SELECT max(ends_at) FROM capacity_allocations
         WHERE tenant=$1 AND resource_key=$2 AND state<>'released' AND ends_at>extract(epoch FROM economic_now())::bigint
           AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at>economic_now())",
        tenant,
        resource_key
    )
    .fetch_one(tx)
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
        r#"SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state,
                  CASE WHEN order_id IS NULL THEN EXTRACT(EPOCH FROM expires_at)::bigint END AS expires_at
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
        r#"SELECT a.id, a.resource_key, a.order_id, a.starts_at, a.ends_at, a.quantity, a.state, a.expires_at
           FROM (SELECT resource_key FROM capacity_pools WHERE tenant=$1
                 ORDER BY updated_at DESC, resource_key ASC LIMIT 25) p
           CROSS JOIN LATERAL (
             SELECT id, resource_key, order_id, starts_at, ends_at, quantity, state,
                    CASE WHEN order_id IS NULL THEN EXTRACT(EPOCH FROM expires_at)::bigint END AS expires_at
             FROM capacity_allocations
             WHERE tenant=$1 AND resource_key=p.resource_key AND state='committed'
               AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at > (SELECT economic_now()))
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

/// The windows of a resource that are taken, latest first.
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
             AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at > (SELECT economic_now()))
           ORDER BY ends_at DESC, starts_at DESC LIMIT 1000"#,
        tenant,
        resource_key
    )
    .fetch_all(tx)
    .await?)
}

/// A time at which places of the resource of this name are taken.
#[derive(Clone, Debug)]
pub struct HeldElsewhere {
    pub resource_key: String,
    pub window: TakenWindow,
}

/// How much of each resource is taken at its busiest moment from now on, by the windows of the shop and by what somebody
/// else counts as `elsewhere`. Bookings that never overlap do not add up.
pub async fn busiest(
    tx: &mut PgConnection,
    tenant: &str,
    resources: &[String],
    elsewhere: &[HeldElsewhere],
) -> Result<Vec<(String, i64)>> {
    let of = |read: fn(&TakenWindow) -> i64| -> Vec<i64> {
        elsewhere.iter().map(|one| read(&one.window)).collect()
    };
    let keys: Vec<String> = elsewhere
        .iter()
        .map(|one| one.resource_key.clone())
        .collect();
    Ok(sqlx::query!(
        r#"WITH held AS (
             SELECT resource_key,starts_at,ends_at,quantity::bigint AS quantity FROM capacity_allocations
             WHERE tenant=$1 AND resource_key=ANY($2) AND state<>'released'
               AND (order_id IS NOT NULL OR expires_at IS NULL OR expires_at > (SELECT economic_now()))
             UNION ALL SELECT resource_key,starts_at,ends_at,quantity
             FROM unnest($3::text[],$4::bigint[],$5::bigint[],$6::bigint[]) AS other(resource_key,starts_at,ends_at,quantity)
           ), taken AS (
             SELECT * FROM held WHERE ends_at>(SELECT EXTRACT(EPOCH FROM economic_now())::bigint)
           ), changes AS (
             SELECT resource_key,starts_at AS point,quantity AS delta FROM taken
             UNION ALL SELECT resource_key,ends_at,-quantity FROM taken
           ), used AS (
             SELECT resource_key,sum(delta) OVER (PARTITION BY resource_key ORDER BY point RANGE UNBOUNDED PRECEDING) AS total FROM changes
           )
           SELECT resource_key AS "resource_key!",max(total)::bigint AS "most!" FROM used GROUP BY 1"#,
        tenant,
        resources,
        &keys,
        &of(|window| window.starts_at),
        &of(|window| window.ends_at),
        &of(|window| i64::from(window.quantity))
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.resource_key, row.most))
    .collect())
}

/// Those of the given IDs that no window of the shop has, whatever its state.
pub async fn without_window(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT wanted.id AS "id!" FROM unnest($2::text[]) AS wanted(id)
           WHERE NOT EXISTS (SELECT 1 FROM capacity_allocations a WHERE a.tenant=$1 AND a.id=wanted.id)"#,
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// How many units each of these windows takes, by window ID. One that is given back takes none and is left out.
pub async fn held_units(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<BTreeMap<String, i32>> {
    Ok(sqlx::query!(
        "SELECT id, quantity FROM capacity_allocations WHERE tenant=$1 AND id=ANY($2) AND state<>'released'",
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.id, row.quantity))
    .collect())
}

/// Which of the named resources have a pool.
pub async fn known_pools(
    tx: &mut PgConnection,
    tenant: &str,
    named: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT resource_key FROM capacity_pools WHERE tenant=$1 AND resource_key=ANY($2)",
        tenant,
        named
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

/// References of running or coming windows that have no agreement.
pub async fn windows_without_agreement(
    tx: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT a.order_id AS "reference!" FROM capacity_allocations a
           WHERE a.tenant=$1 AND a.state<>'released' AND a.order_id IS NOT NULL
             AND a.ends_at>(SELECT extract(epoch FROM economic_now())::bigint) AND NOT EXISTS(
               SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=a.order_id OR k.idempotency_key IN (
                 a.order_id, 'checkout:order:'||a.order_id, 'checkout:order:'||regexp_replace(a.order_id,'^agr_',''))))
           ORDER BY 1 LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(tx)
    .await?)
}

/// Resources with a running or coming window that the kernel does not hold.
pub async fn resources_outside_kernel(
    tx: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT a.resource_key FROM capacity_allocations a
           WHERE a.tenant=$1 AND a.state<>'released' AND a.ends_at>(SELECT extract(epoch FROM economic_now())::bigint) AND NOT EXISTS(
             SELECT 1 FROM kernel_allocations k WHERE k.tenant=$1 AND k.id=a.id)
           ORDER BY a.resource_key LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(tx)
    .await?)
}
