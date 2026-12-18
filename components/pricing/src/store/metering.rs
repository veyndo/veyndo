//! Transactional PostgreSQL store for metered usage ingestion and period tariff rating (C04, C05).
use crate::domain::metering::{RatedPeriod, UsageTariff};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use veyndo_core::{Result, bad};

/// Result of recording a metered usage event with DB-enforced idempotency.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedUsage {
    pub subscription_id: String,
    pub external_event_id: String,
    pub accepted_as_new: bool,
    pub period_total_units: i64,
}

/// Persisted rating breakdown for a metered period.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPeriodRating {
    pub subscription_id: String,
    pub period_key: String,
    pub tariff_version: String,
    pub currency: String,
    pub total_units: i64,
    pub rated: RatedPeriod,
}

/// Insert a verified usage reading once per `(tenant, subscription_id, external_event_id)`.
#[allow(clippy::too_many_arguments)]
pub async fn record_measurement(
    tx: &mut PgConnection,
    tenant: &str,
    subscription_id: &str,
    external_event_id: &str,
    source: &str,
    meter_unit: &str,
    quantity: i64,
    period_key: &str,
) -> Result<RecordedUsage> {
    if subscription_id.trim().is_empty()
        || external_event_id.trim().is_empty()
        || source.trim().is_empty()
        || meter_unit.trim().is_empty()
        || period_key.trim().is_empty()
        || quantity < 0
    {
        return Err(bad("Invalid metered usage measurement"));
    }

    let inserted = sqlx::query!(
        r#"INSERT INTO usage_measurements(tenant, subscription_id, external_event_id, source, meter_unit, quantity, period_key)
           VALUES($1, $2, $3, $4, $5, $6, $7)
           ON CONFLICT (tenant, subscription_id, external_event_id) DO NOTHING"#,
        tenant,
        subscription_id,
        external_event_id,
        source,
        meter_unit,
        quantity,
        period_key
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();

    let total: i64 = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(quantity), 0)::bigint AS "sum!"
           FROM usage_measurements
           WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3"#,
        tenant,
        subscription_id,
        period_key
    )
    .fetch_one(&mut *tx)
    .await?;

    Ok(RecordedUsage {
        subscription_id: subscription_id.into(),
        external_event_id: external_event_id.into(),
        accepted_as_new: inserted == 1,
        period_total_units: total,
    })
}

/// Rate all verified measurements of `(subscription_id, period_key)` through `UsageTariff` and persist the invoiceable period row.
#[allow(clippy::too_many_arguments)]
pub async fn rate_period(
    tx: &mut PgConnection,
    tenant: &str,
    subscription_id: &str,
    period_key: &str,
    tariff_version: &str,
    currency: &str,
    meter_unit: &str,
    tariff: &UsageTariff,
) -> Result<StoredPeriodRating> {
    if meter_unit.trim().is_empty() || tariff_version.trim().is_empty() || currency.len() != 3 {
        return Err(bad("Invalid tariff metadata"));
    }
    let mismatched_unit: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(
             SELECT 1 FROM usage_measurements
             WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3 AND meter_unit <> $4
           ) AS "exists!""#,
        tenant,
        subscription_id,
        period_key,
        meter_unit
    )
    .fetch_one(&mut *tx)
    .await?;
    if mismatched_unit {
        return Err(bad("Meter unit mismatch in usage measurements for period"));
    }

    let total_i64: i64 = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(quantity), 0)::bigint AS "sum!"
           FROM usage_measurements
           WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3"#,
        tenant,
        subscription_id,
        period_key
    )
    .fetch_one(&mut *tx)
    .await?;
    let total_units = u64::try_from(total_i64).map_err(|_| bad("Negative usage total"))?;
    let rated = tariff
        .rate(total_units)
        .map_err(|e| bad(e.to_string()))?;

    let inc_u = i64::try_from(tariff.included_units).map_err(|_| bad("Included overflow"))?;
    let over_u = i64::try_from(rated.billable_units).map_err(|_| bad("Billable units overflow"))?;
    sqlx::query!(
        r#"INSERT INTO usage_period_ratings(
             tenant, subscription_id, period_key, tariff_version, currency,
             base_minor, total_units, included_units, overage_units, overage_minor, total_minor
           ) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
           ON CONFLICT (tenant, subscription_id, period_key) DO UPDATE SET
             tariff_version = EXCLUDED.tariff_version,
             base_minor = EXCLUDED.base_minor,
             total_units = EXCLUDED.total_units,
             included_units = EXCLUDED.included_units,
             overage_units = EXCLUDED.overage_units,
             overage_minor = EXCLUDED.overage_minor,
             total_minor = EXCLUDED.total_minor,
             rated_at = now()"#,
        tenant,
        subscription_id,
        period_key,
        tariff_version,
        currency,
        rated.base_minor,
        total_i64,
        inc_u,
        over_u,
        rated.overage_minor,
        rated.total_minor
    )
    .execute(&mut *tx)
    .await?;

    Ok(StoredPeriodRating {
        subscription_id: subscription_id.into(),
        period_key: period_key.into(),
        tariff_version: tariff_version.into(),
        currency: currency.into(),
        total_units: total_i64,
        rated,
    })
}

/// Summary row for a rated metered billing period stored in PostgreSQL.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodRatingRow {
    pub subscription_id: String,
    pub period_key: String,
    pub tariff_version: String,
    pub currency: String,
    pub total_units: i64,
    pub overage_units: i64,
    pub total_minor: i64,
}

/// List recent metered period ratings for `tenant`.
pub async fn list_period_ratings(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<PeriodRatingRow>> {
    Ok(sqlx::query_as!(
        PeriodRatingRow,
        r#"SELECT subscription_id, period_key, tariff_version, currency, total_units, overage_units, total_minor
           FROM usage_period_ratings
           WHERE tenant=$1
           ORDER BY rated_at DESC, subscription_id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
