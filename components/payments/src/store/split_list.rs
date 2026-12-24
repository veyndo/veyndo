//! Pages of settlement splits with the exact number of matches, and the shares that wait to be paid out.
use crate::domain::payouts::{Course, SettlementSplit, Standing};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::record_page::{RecordFilter, RecordPage};
use veyndo_core::{Result, bad};

/// A stored split with the state `settlement_split_state` gives it.
#[derive(Clone, Debug)]
pub struct SplitRecord {
    pub order_id: String,
    pub currency: String,
    pub currency_scale: i16,
    pub gross_minor: i64,
    pub shares: Value,
    pub released_parties: Value,
    pub refunded_minor: i64,
    pub owed_back: Value,
    pub revision: i64,
    pub state: String,
    pub created_at: i64,
    pub model_lock: Option<String>,
    pub place: i64,
}

impl SplitRecord {
    /// The split and where each of its shares stands.
    pub fn settled(&self) -> Result<(SettlementSplit, Vec<Standing>)> {
        fn stored<T: DeserializeOwned>(value: &Value) -> Result<T> {
            T::deserialize(value).map_err(|error| bad(error.to_string()))
        }
        let split = SettlementSplit {
            currency: self.currency.clone(),
            currency_scale: self.currency_scale,
            gross_minor: self.gross_minor,
            shares: stored(&self.shares)?,
        };
        let released: Vec<String> = stored(&self.released_parties)?;
        let owed_back: BTreeMap<String, i64> = stored(&self.owed_back)?;
        let standings = split.standings(Course {
            refunded_minor: self.refunded_minor,
            released: &released,
            owed_back: &owed_back,
        })?;
        Ok((split, standings))
    }
}

/// What waits to be paid out to others in one currency.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuePayouts {
    pub currency: String,
    pub currency_scale: i16,
    pub shares: i64,
    pub amount_minor: i64,
}

/// The splits that divide money of these orders: the one of the order itself and those of its billed periods, whose
/// payments name them.
async fn of_orders(
    conn: &mut PgConnection,
    tenant: &str,
    orders: Option<&[String]>,
) -> Result<Option<Vec<String>>> {
    let Some(orders) = orders else {
        return Ok(None);
    };
    let periods = sqlx::query_scalar!(
        r#"SELECT DISTINCT f.evidence->>'reference' AS "reference!" FROM kernel_agreement_names m
           JOIN kernel_attestations f ON f.tenant=$1 AND f.agreement_id=m.agreement_id AND f.attestation_type='usage.paid'
           WHERE m.tenant=$1 AND m.name=ANY($2) AND m.rank<=1 AND f.evidence->>'reference' IS NOT NULL"#,
        tenant,
        orders
    )
    .fetch_all(conn)
    .await?;
    Ok(Some(orders.iter().cloned().chain(periods).collect()))
}

pub async fn count_splits(conn: &mut PgConnection, tenant: &str, f: &RecordFilter) -> Result<i64> {
    let orders = of_orders(&mut *conn, tenant, f.orders.as_deref()).await?;
    Ok(sqlx::query_file_scalar!(
        "src/store/split_list/splits_total.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        orders.as_deref(),
        f.text.as_deref(),
        f.party.as_deref()
    )
    .fetch_one(conn)
    .await?)
}

pub async fn splits(
    conn: &mut PgConnection,
    tenant: &str,
    f: &RecordFilter,
) -> Result<RecordPage<SplitRecord>> {
    let start = f.start()?;
    let total = count_splits(&mut *conn, tenant, f).await?;
    let orders = of_orders(&mut *conn, tenant, f.orders.as_deref()).await?;
    let rows = sqlx::query_file_as!(
        SplitRecord,
        "src/store/split_list/splits.sql",
        tenant,
        f.models.as_deref(),
        f.states.as_deref(),
        orders.as_deref(),
        f.text.as_deref(),
        f.party.as_deref(),
        f.sorted.sign(),
        f.is_newest_first(),
        start.as_ref().map(|start| start.place),
        start.as_ref().map(|start| start.id.as_str()),
        f.fetch()
    )
    .fetch_all(conn)
    .await?;
    Ok(RecordPage::new(rows, total, f, |row| {
        f.cursor(row.place, &row.order_id)
    }))
}

/// What waits to be paid out to others per currency, less what refunds took back; the shop's own share is not owed.
pub async fn due(
    conn: &mut PgConnection,
    tenant: &str,
    models: Option<&[String]>,
) -> Result<Vec<DuePayouts>> {
    let mut due: BTreeMap<String, DuePayouts> =
        sqlx::query_file_as!(DuePayouts, "src/store/split_list/due.sql", tenant, models)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|row| (row.currency.clone(), row))
            .collect();
    // Where a refund is borne by more than those who still wait, only its exact parts tell what they get.
    let partly = sqlx::query_file!("src/store/split_list/due_partly.sql", tenant, models)
        .fetch_all(conn)
        .await?;
    for row in partly {
        let parse = |error: serde_json::Error| bad(error.to_string());
        let split = SettlementSplit {
            currency: row.currency,
            currency_scale: row.currency_scale,
            gross_minor: row.gross_minor,
            shares: serde_json::from_value(row.shares).map_err(parse)?,
        };
        let paid: Vec<String> = serde_json::from_value(row.released_parties).map_err(parse)?;
        let refunded = split.refunded_parts(row.refunded_minor)?;
        let sum = due
            .entry(split.currency.clone())
            .or_insert_with(|| DuePayouts {
                currency: split.currency.clone(),
                currency_scale: split.currency_scale,
                shares: 0,
                amount_minor: 0,
            });
        for (share, back) in split.shares.iter().zip(refunded) {
            if share.is_paid_out() && !paid.contains(&share.party_id) {
                sum.shares += 1;
                sum.amount_minor += share.share_minor - back;
            }
        }
    }
    Ok(due.into_values().collect())
}

/// Orders with a share that waits to be paid out and no agreement.
pub async fn splits_without_agreement(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT s.order_id FROM order_settlement_splits s
           CROSS JOIN LATERAL (SELECT split_part(s.order_id,':usage:',1) AS id) o
           WHERE s.tenant=$1 AND settlement_split_state(s.gross_minor,s.refunded_minor,s.shares,s.released_parties,s.owed_back)='open'
             AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=o.id OR k.idempotency_key IN (
               o.id, 'checkout:order:'||o.id, 'checkout:order:'||regexp_replace(o.id,'^agr_',''))))
           ORDER BY s.order_id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}
