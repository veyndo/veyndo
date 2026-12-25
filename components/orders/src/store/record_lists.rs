//! Pages of rentals, access rights and agreements with the exact number of matches, filtered by the model their order follows.
use crate::domain::access_unlock;
use crate::domain::shown_facts::over;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::record_page::{RecordFilter, RecordPage};

/// A rental with the window it was agreed for.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RentalRecord {
    pub id: String,
    pub order_id: String,
    pub resource_key: String,
    pub allocation_id: Option<String>,
    pub state: String,
    pub deposit_minor: i64,
    pub deposit_captured_minor: i64,
    pub revision: i64,
    pub created_at: i64,
    pub starts_at: Option<i64>,
    /// When the rented thing is due back; none for a rental without an agreed time.
    pub due_at: Option<i64>,
    #[serde(skip)]
    pub model_lock: Option<String>,
    pub currency: Option<String>,
    /// What decides whether the order of a reserved rental is over.
    #[serde(skip)]
    pub order: Option<Value>,
    /// Whether the part of the order it belongs to was withdrawn before the rented thing left.
    #[serde(skip)]
    pub withdrawn: bool,
    /// Why the rental needs attention: `overdue`, `needed` for a later booking, or `not_collected`.
    pub risk: Option<String>,
    /// When the first booking begins that cannot be served while the rented thing is out.
    pub needed_at: Option<i64>,
    #[serde(skip)]
    pub place: i64,
}

impl RentalRecord {
    /// Whether the order of the rental does not give the rented thing out any more.
    pub fn is_over(&self) -> bool {
        self.withdrawn || self.order.as_ref().is_some_and(over)
    }
}

/// An access right; one whose time is over reads as `expired`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementRecord {
    pub id: String,
    pub order_id: String,
    pub subject_id: String,
    pub holder_id: String,
    pub state: String,
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    pub max_uses: Option<i64>,
    pub used_count: i64,
    pub revision: i64,
    pub created_at: i64,
    #[serde(skip)]
    pub model_lock: Option<String>,
    /// State, payment, amount and withdrawals of the order the right belongs to.
    #[serde(skip)]
    pub order: Option<Value>,
    #[serde(skip)]
    pub place: i64,
}

impl EntitlementRecord {
    /// Whether the right may be used from now on: it no longer waits, its order unlocks it, or the merchant bound an agreement
    /// on it without an order.
    pub fn unlocked(&self) -> bool {
        self.state != "pending"
            || self
                .order
                .as_ref()
                .map_or(self.model_lock.is_some(), access_unlock::unlocks)
    }

    /// Whether the order of the right gives out nothing any more.
    pub fn is_over(&self) -> bool {
        self.order.as_ref().is_some_and(over)
    }
}

/// An agreement with the obligations that can be settled now.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgreementRecord {
    pub agreement_id: String,
    pub model_id: String,
    pub model_version: String,
    pub open_obligations: i64,
    pub status: String,
    pub revision: i64,
    pub created_at: i64,
    /// The order the agreement belongs to; none when the merchant bound it directly.
    pub order_id: Option<String>,
    pub ready: Vec<String>,
    #[serde(skip)]
    pub place: i64,
}

pub async fn count_rentals(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/record_lists/rentals_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        f.ends_from,
        f.ends_before,
        f.risks.as_deref(),
        &f.found
    )
    .fetch_one(conn)
    .await?)
}

pub async fn rentals(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<RentalRecord>> {
    let start = f.start()?;
    let total = count_rentals(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        RentalRecord,
        "src/store/record_lists/rentals.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        f.ends_from,
        f.ends_before,
        f.risks.as_deref(),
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

pub async fn count_entitlements(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/record_lists/entitlements_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        &f.found
    )
    .fetch_one(conn)
    .await?)
}

pub async fn entitlements(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<EntitlementRecord>> {
    let start = f.start()?;
    let total = count_entitlements(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        EntitlementRecord,
        "src/store/record_lists/entitlements.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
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

pub async fn count_agreements(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/record_lists/agreements_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        &f.found
    )
    .fetch_one(conn)
    .await?)
}

pub async fn agreements(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<AgreementRecord>> {
    let start = f.start()?;
    let total = count_agreements(&mut *conn, tenant, f).await?;
    let rows = sqlx::query_file_as!(
        AgreementRecord,
        "src/store/record_lists/agreements.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        start.as_ref().map(|start| start.place),
        start.as_ref().map(|start| start.id.as_str()),
        f.fetch(),
        &f.found
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        f.cursor(row.place, &row.agreement_id)
    }))
}
