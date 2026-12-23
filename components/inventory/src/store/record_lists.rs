//! Pages of booked windows and capacity pools with the exact number of matches.
use serde::Serialize;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::record_page::{RecordFilter, RecordPage};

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
    pub state: String,
    pub created_at: i64,
    #[serde(skip)]
    pub model_lock: Option<String>,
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
        f.ends_before
    )
    .fetch_one(conn)
    .await?)
}

pub async fn reservations(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<ReservationRecord>> {
    let total = count_reservations(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        ReservationRecord,
        "src/store/record_lists/reservations.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        f.ends_before,
        f.after.as_deref(),
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| row.id.clone()))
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

pub async fn pools(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<PoolRecord>> {
    let total = count_pools(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        PoolRecord,
        "src/store/record_lists/pools.sql",
        tenant,
        f.text.as_deref(),
        f.after.as_deref(),
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        row.resource_key.clone()
    }))
}
