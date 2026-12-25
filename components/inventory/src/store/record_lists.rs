//! Pages of booked windows and capacity pools with the exact number of matches.
use serde::Serialize;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::record_page::{RecordFilter, RecordPage, unknown_page};

/// A booked window of a resource.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationRecord {
    pub id: String,
    pub resource_key: String,
    pub order_id: Option<String>,
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
    /// `tentative` while a cart holds the window and nobody ordered it.
    pub state: String,
    /// Until when the cart holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_until: Option<i64>,
    pub created_at: i64,
    #[serde(skip)]
    pub model_lock: Option<String>,
    #[serde(skip)]
    pub place: i64,
}

/// A resource that can be booked for a time.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolRecord {
    pub resource_key: String,
    pub total_capacity: i32,
    pub unit: String,
    /// What bookings take at this moment.
    pub taken: i64,
    /// Bookings that are not over yet.
    pub upcoming: i64,
}

pub async fn count_reservations(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/record_lists/reservations_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        f.ends_from,
        f.ends_before,
        &f.found
    )
    .fetch_one(conn)
    .await?)
}

pub async fn reservations(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<ReservationRecord>> {
    let start = f.start()?;
    let total = count_reservations(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        ReservationRecord,
        "src/store/record_lists/reservations.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        f.ends_from,
        f.ends_before,
        f.sorted.by.name(),
        f.sorted.sign(),
        f.is_newest_first(),
        start.as_ref().map(|start| start.place),
        start.as_ref().map(|start| start.id.as_str()),
        f.fetch(),
        &f.found
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        f.cursor(row.place, &row.id)
    }))
}

/// A booked time of an order a partner takes part in.
#[derive(Clone, Debug)]
pub struct PartnerWindow {
    pub id: String,
    pub order_id: String,
    pub resource_key: String,
    pub starts_at: i64,
    pub ends_at: i64,
    pub quantity: i32,
}

/// The next booked times that are not over at `now`, of the orders whose offer gives the party a share and of those in
/// `shared`, where somebody gave it one by hand.
pub async fn windows_of_partner(
    conn: &mut PgConnection,
    tenant: &str,
    party: &str,
    shared: &[String],
    now: i64,
    limit: i64,
) -> Result<Vec<PartnerWindow>> {
    Ok(sqlx::query_file_as!(
        PartnerWindow,
        "src/store/record_lists/partner_windows.sql",
        tenant,
        party,
        shared,
        now,
        limit
    )
    .fetch_all(conn)
    .await?)
}

pub async fn count_pools(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!" FROM capacity_pools
           WHERE tenant=$1 AND ($2::text IS NULL OR strpos(lower(resource_key),lower($2))>0)"#,
        tenant,
        f.text.as_deref()
    )
    .fetch_one(conn)
    .await?)
}

/// Pools are listed by name, so the name is the place; the prefix tells it from the cursor of another list.
const BY_NAME: &str = "name:";

fn pool_after(cursor: &str) -> Result<&str> {
    cursor
        .strip_prefix(BY_NAME)
        .filter(|name| !name.is_empty())
        .ok_or_else(unknown_page)
}

pub async fn pools(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<PoolRecord>> {
    let after = f.after.as_deref().map(pool_after).transpose()?;
    let total = count_pools(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        PoolRecord,
        "src/store/record_lists/pools.sql",
        tenant,
        f.text.as_deref(),
        after,
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        format!("{BY_NAME}{}", row.resource_key)
    }))
}
