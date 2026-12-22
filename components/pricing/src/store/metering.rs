//! Transactional PostgreSQL store for metered usage readings and the invoiceable row of each billed period (C04, C05).
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::terms::{PeriodBill, RatedPosition};

/// Result of recording a metered usage event with DB-enforced idempotency.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedUsage {
    pub subscription_id: String,
    pub external_event_id: String,
    pub accepted_as_new: bool,
    pub period_total_units: i64,
}

/// The invoiceable row of a billed period: what the kernel charged for it with the terms of the agreement.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPeriodRating {
    pub subscription_id: String,
    pub period_key: String,
    /// The published model the tariff comes from, with the number of the amendment that changed it.
    pub tariff_version: String,
    pub currency: String,
    pub total_units: i64,
    pub rated: RatedPosition,
    /// Whether an agreement stated the tariff. Periods billed before agreements carried terms did not.
    #[serde(skip)]
    pub agreed: bool,
}

/// Serialize ingestion with close, including when there are no measurements to lock yet.
/// The subscription boundary also serializes retries that try to move an event to a new period.
async fn lock_meter(tx: &mut PgConnection, tenant: &str, subscription: &str) -> Result<()> {
    let key = serde_json::json!([tenant, subscription]).to_string();
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 7734))",
        key
    )
    .execute(tx)
    .await?;
    Ok(())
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

    lock_meter(tx, tenant, subscription_id).await?;
    let prior=sqlx::query!(
        "SELECT source, meter_unit, quantity, period_key FROM usage_measurements WHERE tenant=$1 AND subscription_id=$2 AND external_event_id=$3",
        tenant,subscription_id,external_event_id
    ).fetch_optional(&mut *tx).await?;
    if let Some(row) = prior {
        if row.source != source
            || row.meter_unit != meter_unit
            || row.quantity != quantity
            || row.period_key != period_key
        {
            return Err(conflict(
                "Usage event already recorded with different facts",
            ));
        }
    } else {
        let blocked=sqlx::query_scalar!(
            r#"SELECT (EXISTS(SELECT 1 FROM usage_period_ratings WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3)
                OR EXISTS(SELECT 1 FROM usage_measurements WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3
                    AND (source<>$4 OR meter_unit<>$5))) AS "blocked!""#,
            tenant,subscription_id,period_key,source,meter_unit
        ).fetch_one(&mut *tx).await?;
        if blocked {
            return Err(conflict("Meter period is closed or source and unit differ"));
        }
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

/// One recorded reading of a metered period.
#[derive(Clone, Debug)]
pub struct MeasurementRow {
    pub external_event_id: String,
    pub source: String,
    pub meter_unit: String,
    pub quantity: i64,
}

/// Every reading of a period in the order it arrived.
pub async fn period_measurements(
    tx: &mut PgConnection,
    tenant: &str,
    subscription_id: &str,
    period_key: &str,
) -> Result<Vec<MeasurementRow>> {
    Ok(sqlx::query_as!(
        MeasurementRow,
        r#"SELECT external_event_id, source, meter_unit, quantity
           FROM usage_measurements
           WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3
           ORDER BY recorded_at, external_event_id"#,
        tenant,
        subscription_id,
        period_key
    )
    .fetch_all(tx)
    .await?)
}

/// Wait for readings and other closes of a subscription, then return the row of the period if it is billed already.
pub async fn billed_period(
    tx: &mut PgConnection,
    tenant: &str,
    subscription_id: &str,
    period_key: &str,
) -> Result<Option<StoredPeriodRating>> {
    if subscription_id.trim().is_empty() || period_key.trim().is_empty() {
        return Err(bad("Name the subscription and the billing period"));
    }
    lock_meter(tx, tenant, subscription_id).await?;
    let Some(row) = sqlx::query!(
        "SELECT tariff_version, currency, base_minor, total_units, included_units, overage_units, overage_minor, total_minor, pricing_terms
         FROM usage_period_ratings WHERE tenant=$1 AND subscription_id=$2 AND period_key=$3",
        tenant,
        subscription_id,
        period_key
    )
    .fetch_optional(tx)
    .await?
    else {
        return Ok(None);
    };
    let terms = row.pricing_terms.unwrap_or_default();
    let bill = terms.get("bill").cloned();
    let agreed = bill.is_some();
    let rated = match bill {
        Some(bill) => single(&serde_json::from_value(bill).map_err(|e| bad(e.to_string()))?)?,
        None => {
            let units = |stored: i64| u64::try_from(stored).map_err(|_| bad("Negative usage"));
            RatedPosition {
                key: row.tariff_version.clone(),
                unit: terms.get("unit").and_then(Value::as_str).map(str::to_owned),
                units: units(row.total_units)?,
                base_minor: row.base_minor,
                included_units: units(row.included_units)?,
                billable_units: units(row.overage_units)?,
                overage_minor: row.overage_minor,
                tax_minor: 0,
                total_minor: row.total_minor,
            }
        }
    };
    Ok(Some(StoredPeriodRating {
        subscription_id: subscription_id.into(),
        period_key: period_key.into(),
        tariff_version: row.tariff_version,
        currency: row.currency,
        total_units: row.total_units,
        rated,
        agreed,
    }))
}

/// A subscription measures one unit per period, so its bill has one position.
fn single(bill: &PeriodBill) -> Result<RatedPosition> {
    match bill.rated.as_slice() {
        [only] => Ok(only.clone()),
        parts => Err(conflict(&format!(
            "A subscription period has one tariff position, its bill has {}",
            parts.len()
        ))),
    }
}

/// Keep what the kernel billed for a period as the invoiceable row of the subscription. Call it after [`billed_period`] found none.
pub async fn keep_billed_period(
    tx: &mut PgConnection,
    tenant: &str,
    subscription_id: &str,
    period_key: &str,
    tariff_version: &str,
    bill: &PeriodBill,
) -> Result<StoredPeriodRating> {
    let rated = single(bill)?;
    let column = |units: u64| i64::try_from(units).map_err(|_| bad("Usage is too large"));
    let total_units = column(rated.units)?;
    sqlx::query!(
        r#"INSERT INTO usage_period_ratings(
            tenant, subscription_id, period_key, tariff_version, currency, base_minor,
            total_units, included_units, overage_units, overage_minor, total_minor, pricing_terms
        ) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
        tenant,
        subscription_id,
        period_key,
        tariff_version,
        bill.currency,
        rated.base_minor,
        total_units,
        column(rated.included_units)?,
        column(rated.billable_units)?,
        rated.overage_minor,
        rated.total_minor,
        serde_json::json!({"unit": rated.unit, "bill": bill})
    )
    .execute(tx)
    .await?;
    Ok(StoredPeriodRating {
        subscription_id: subscription_id.into(),
        period_key: period_key.into(),
        tariff_version: tariff_version.into(),
        currency: bill.currency.clone(),
        total_units,
        rated,
        agreed: true,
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

/// The metered consumption of one subscription in one period; the charge exists once the period is rated.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePeriod {
    pub subscription_id: String,
    pub period_key: String,
    pub meter_unit: Option<String>,
    pub total_units: i64,
    pub included_units: Option<i64>,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
}

/// Recorded and rated usage of exactly the given subscriptions, newest period first.
pub async fn list_usage(
    tx: &mut PgConnection,
    tenant: &str,
    subscriptions: &[String],
) -> Result<Vec<UsagePeriod>> {
    Ok(sqlx::query_as!(
        UsagePeriod,
        r#"SELECT coalesce(m.subscription_id, r.subscription_id) AS "subscription_id!",
                  coalesce(m.period_key, r.period_key) AS "period_key!",
                  coalesce(m.meter_unit, r.pricing_terms->>'unit') AS "meter_unit?",
                  coalesce(m.total, r.total_units) AS "total_units!",
                  r.included_units AS "included_units?", r.total_minor AS "total_minor?", r.currency AS "currency?"
           FROM (SELECT subscription_id, period_key, max(meter_unit) AS meter_unit, sum(quantity)::bigint AS total
                 FROM usage_measurements WHERE tenant=$1 AND subscription_id=ANY($2) GROUP BY subscription_id, period_key) m
           FULL JOIN (SELECT subscription_id, period_key, pricing_terms, total_units, included_units, total_minor, currency
                      FROM usage_period_ratings WHERE tenant=$1 AND subscription_id=ANY($2)) r
             ON r.subscription_id=m.subscription_id AND r.period_key=m.period_key
           ORDER BY 2 DESC, 1 LIMIT 100"#,
        tenant,
        subscriptions
    )
    .fetch_all(tx)
    .await?)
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
