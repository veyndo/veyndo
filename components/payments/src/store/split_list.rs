//! Pages of settlement splits with the exact number of matches, and the shares that wait to be paid out.
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::record_page::{RecordFilter, RecordPage};

/// A stored split; `open` while a share waits to be paid out.
#[derive(Clone, Debug)]
pub struct SplitRecord {
    pub order_id: String,
    pub currency: String,
    pub currency_scale: i16,
    pub gross_minor: i64,
    pub shares: Value,
    pub released_parties: Value,
    pub refunded_minor: i64,
    pub revision: i64,
    pub state: String,
    pub created_at: i64,
    pub model_lock: Option<String>,
}

/// What waits to be paid out in one currency.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuePayouts {
    pub currency: String,
    pub currency_scale: i16,
    pub shares: i64,
    pub amount_minor: i64,
}

pub async fn count_splits(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/split_list/splits_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.order.as_deref(),
        f.text.as_deref()
    )
    .fetch_one(conn)
    .await?)
}

pub async fn splits(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<SplitRecord>> {
    let total = count_splits(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        SplitRecord,
        "src/store/split_list/splits.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.order.as_deref(),
        f.text.as_deref(),
        f.after.as_deref(),
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| row.order_id.clone()))
}

pub async fn due(
    conn: &mut PgConnection,
    tenant: &str,
    models: Option<&[String]>,
) -> Result<Vec<DuePayouts>> {
    Ok(
        sqlx::query_file_as!(DuePayouts, "src/store/split_list/due.sql", tenant, models)
            .fetch_all(conn)
            .await?,
    )
}
