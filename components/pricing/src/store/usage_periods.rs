//! Pages of metered periods, open and rated ones together, with the exact number of matches and the units open periods counted.
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::record_page::{RecordFilter, RecordPage, unknown_page};

/// A metered period of a subscription; it is `open` until it is rated.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodRecord {
    pub subscription_id: String,
    pub period_key: String,
    pub state: String,
    pub total_units: i64,
    /// The unit of the readings; none when the period counts several.
    pub meter_unit: Option<String>,
    /// Where the readings of the period come from; none when it has several sources.
    pub source: Option<String>,
    /// What each source and unit counted, as `{source, unit, units}`.
    pub meters: Value,
    pub included_units: Option<i64>,
    pub overage_units: Option<i64>,
    pub total_minor: Option<i64>,
    /// What the buyer has paid of the bill; none while the agreement of the subscription has not billed the period.
    pub paid_minor: Option<i64>,
    pub currency: Option<String>,
    pub tariff_version: Option<String>,
    /// What each tariff line of a rated period charged; none for a period billed before agreements carried terms.
    pub positions: Option<Value>,
    /// Who closed the period: `shop` when it was over and nobody had closed it, else `member`. The history says it.
    pub closed_by: Option<String>,
    /// Whether the agreement of the subscription states a tariff; without one its periods cannot be billed.
    pub priced: bool,
    #[serde(skip)]
    pub model_lock: Option<String>,
}

/// Units counted in open periods, per unit of the meters.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenUnits {
    pub meter_unit: String,
    pub units: i64,
}

/// The place after a period in the list. Both names are free text, so the length of the first one is part of it.
fn cursor(period: &str, subscription: &str) -> String {
    format!("{}:{period}{subscription}", period.len())
}

fn place(cursor: &str) -> Result<(&str, &str)> {
    cursor
        .split_once(':')
        .and_then(|(length, names)| names.split_at_checked(length.parse().ok()?))
        .ok_or_else(unknown_page)
}

pub async fn count_periods(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/usage_periods/totals.sql",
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

pub async fn periods(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<PeriodRecord>> {
    let total = count_periods(&mut *conn, tenant, f).await?;
    let (period, subscription) = f.after.as_deref().map(place).transpose()?.unzip();
    let rows = sqlx::query_file_as!(
        PeriodRecord,
        "src/store/usage_periods/periods.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.orders.as_deref(),
        f.text.as_deref(),
        period,
        subscription,
        f.fetch(),
        &f.found
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        cursor(&row.period_key, &row.subscription_id)
    }))
}

/// How many units one page of [`open_units`] names.
pub const UNITS: i64 = 20;

/// What the open periods counted per unit, by the name of the unit, and the unit the next page starts after.
pub async fn open_units(
    conn: &mut PgConnection,
    tenant: &str,
    models: Option<&[String]>,
    after: Option<&str>,
) -> Result<(Vec<OpenUnits>, Option<String>)> {
    let mut rows = sqlx::query_file_as!(
        OpenUnits,
        "src/store/usage_periods/open_units.sql",
        tenant,
        models,
        after,
        UNITS + 1
    )
    .fetch_all(conn)
    .await?;
    let size = usize::try_from(UNITS).unwrap_or(0);
    let more = rows.len() > size;
    rows.truncate(size);
    let next = rows
        .last()
        .filter(|_| more)
        .map(|row| row.meter_unit.clone());
    Ok((rows, next))
}

/// Subscriptions with readings nobody billed yet and no agreement.
pub async fn subscriptions_without_agreement(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT u.subscription_id FROM usage_measurements u
           WHERE u.tenant=$1 AND NOT EXISTS(
             SELECT 1 FROM usage_period_ratings r
             WHERE r.tenant=$1 AND r.subscription_id=u.subscription_id AND r.period_key=u.period_key)
           AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=u.subscription_id OR k.idempotency_key IN (
               u.subscription_id, 'subscription:'||u.subscription_id, 'checkout:order:'||u.subscription_id,
               'checkout:order:'||regexp_replace(u.subscription_id,'^agr_',''),
               'checkout:order:'||(SELECT s.initial_order_id FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=u.subscription_id))))
           ORDER BY u.subscription_id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_returns_both_names_whatever_they_contain() {
        for (period, subscription) in [
            ("2026-11", "ord-1"),
            ("3:a", "7:b"),
            ("Übergang", ""),
            ("", "x"),
        ] {
            assert_eq!(
                place(&cursor(period, subscription)).unwrap(),
                (period, subscription)
            );
        }
        for unknown in ["", "2026-11", "9:short", "2:ü1x", "-1:a", "1:ü"] {
            assert_eq!(place(unknown).is_err(), unknown != "2:ü1x", "{unknown}");
        }
    }
}
