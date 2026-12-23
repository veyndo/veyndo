//! Cart rows behaviour, consent and legal services lock or read: the cart lock that serializes consent changes and observation erasure, the cart state of an acknowledgement and experiment exposure reads/writes.
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor};
use veyndo_core::Result;

/// The stored cart document and status.
pub struct CartState {
    pub data: Value,
    pub status: String,
}

/// A saved layout experiment exposure.
pub struct ExposureRow {
    pub variant: String,
    pub propensity: f64,
}

/// Locks the cart row so consent changes of one cart serialize.
pub async fn lock_cart(e: impl PgExecutor<'_>, tenant: &str, cart: &str) -> Result<()> {
    sqlx::query_scalar!(
        "SELECT revision FROM carts WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        cart
    )
    .fetch_one(e)
    .await?;
    Ok(())
}

/// Deletes the experiment exposure of a session.
pub async fn forget_exposure(e: impl PgExecutor<'_>, tenant: &str, session: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM exposures WHERE tenant=$1 AND session=$2",
        tenant,
        session
    )
    .execute(e)
    .await?;
    Ok(())
}

/// The stored cart, row-locked.
pub async fn cart_locked(e: impl PgExecutor<'_>, tenant: &str, id: &str) -> Result<CartState> {
    Ok(sqlx::query_as!(
        CartState,
        "SELECT data,status FROM carts WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_one(e)
    .await?)
}

/// Reads the saved exposure of a session.
pub async fn exposure(
    e: impl PgExecutor<'_>,
    tenant: &str,
    session: &str,
) -> Result<Option<ExposureRow>> {
    Ok(sqlx::query_as!(
        ExposureRow,
        "SELECT variant,propensity FROM exposures WHERE tenant=$1 AND session=$2",
        tenant,
        session
    )
    .fetch_optional(e)
    .await?)
}

/// Records the layout a session sees; returns `true` if it saw another one or none before. A purchase rewards the layout
/// that was shown before it, so another layout starts without a reward.
pub async fn record_exposure(
    tx: &mut PgConnection,
    tenant: &str,
    session: &str,
    variant: &str,
    propensity: f64,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"WITH before AS (SELECT variant FROM exposures WHERE tenant=$1 AND session=$2)
        INSERT INTO exposures AS seen(tenant,session,variant,propensity) VALUES($1,$2,$3,$4)
        ON CONFLICT(tenant,session) DO UPDATE SET variant=excluded.variant,propensity=excluded.propensity,
         rewarded=seen.rewarded AND seen.variant=excluded.variant,
         rewarded_order=CASE WHEN seen.variant=excluded.variant THEN seen.rewarded_order END
        RETURNING coalesce((SELECT variant FROM before)<>$3,true) AS "viewed!""#,
        tenant,
        session,
        variant,
        propensity
    )
    .fetch_one(tx)
    .await?)
}

/// Daily views and rewarded exposures for the last 7 UTC days.
pub async fn learning_timeline(e: impl PgExecutor<'_>, tenant: &str) -> Result<Value> {
    Ok(sqlx::query_scalar!(
        r#"WITH learning AS (
               SELECT d::date::text AS day,count(e.session) AS views,count(e.session) FILTER(WHERE e.rewarded) AS rewarded
               FROM generate_series(current_date-6,current_date,interval '1 day') d
               LEFT JOIN exposures e ON e.tenant=$1 AND e.created_at>=d AND e.created_at<d+interval '1 day'
               GROUP BY d ORDER BY d
           )
           SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb) AS "timeline!" FROM learning r"#,
        tenant
    )
    .fetch_one(e)
    .await?)
}
