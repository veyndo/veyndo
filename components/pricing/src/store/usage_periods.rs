//! Pages of metered periods, open and rated ones together, with the exact number of matches and the units open periods counted.
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::record_page::{RecordFilter, RecordPage};
use veyndo_core::{Result, bad};

/// A metered period of a subscription; it is `open` until it is rated.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodRecord {
    pub subscription_id: String,
    pub period_key: String,
    pub state: String,
    pub total_units: i64,
    pub meter_unit: Option<String>,
    /// Where the readings of the period come from.
    pub source: Option<String>,
    pub included_units: Option<i64>,
    pub overage_units: Option<i64>,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub tariff_version: Option<String>,
    /// The terms the subscription's last rated period was closed with; only for an open period.
    #[serde(skip)]
    pub last_version: Option<String>,
    #[serde(skip)]
    pub last_currency: Option<String>,
    #[serde(skip)]
    pub last_terms: Option<Value>,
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
        .ok_or_else(|| bad("Unknown page"))
}

pub async fn count_periods(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    Ok(sqlx::query_file_scalar!(
        "src/store/usage_periods/totals.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        f.order.as_deref(),
        f.text.as_deref()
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
        f.order.as_deref(),
        f.text.as_deref(),
        period,
        subscription,
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        cursor(&row.period_key, &row.subscription_id)
    }))
}

pub async fn open_units(
    conn: &mut PgConnection,
    tenant: &str,
    models: Option<&[String]>,
) -> Result<Vec<OpenUnits>> {
    Ok(sqlx::query_file_as!(
        OpenUnits,
        "src/store/usage_periods/open_units.sql",
        tenant,
        models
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
