//! Transactional PostgreSQL store for multi-provider settlement splits, verified payout releases and proportional refunds (C08, C09).
use crate::domain::payouts::SettlementSplit;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSettlementSplit {
    pub order_id: String,
    pub currency: String,
    pub currency_scale: i16,
    pub gross_minor: i64,
    pub shares: Value,
    pub released_parties: Value,
    pub refunded_minor: i64,
    pub revision: i64,
}

/// Validate and persist a multi-provider split for `order_id`.
pub async fn record_split(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    split: &SettlementSplit,
) -> Result<StoredSettlementSplit> {
    split.validate()?;
    let shares_val = serde_json::to_value(&split.shares).map_err(|e| bad(e.to_string()))?;
    let released_val = serde_json::json!([]);
    sqlx::query!(
        r#"INSERT INTO order_settlement_splits(
             tenant, order_id, currency, currency_scale, gross_minor, shares, released_parties
           ) VALUES($1, $2, $3, $4, $5, $6, $7)
           ON CONFLICT (tenant, order_id) DO NOTHING"#,
        tenant,
        order_id,
        split.currency,
        split.currency_scale,
        split.gross_minor,
        shares_val,
        released_val
    )
    .execute(&mut *tx)
    .await?;

    Ok(sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2"#,
        tenant,
        order_id
    )
    .fetch_one(&mut *tx)
    .await?)
}

/// Release a payout to `party_id` only if `provider_verified` is true and it has not already been released.
/// Returns `(currency, released_minor)`.
pub async fn release_party_payout(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    party_id: &str,
    revision: i64,
) -> Result<(String, i64)> {
    let row = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2 FOR UPDATE"#,
        tenant,
        order_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| bad("Unknown settlement split"))?;

    if row.revision != revision {
        return Err(conflict("Stale settlement split revision"));
    }

    let split = SettlementSplit {
        currency: row.currency.clone(),
        currency_scale: row.currency_scale,
        gross_minor: row.gross_minor,
        shares: serde_json::from_value(row.shares.clone()).map_err(|e| bad(e.to_string()))?,
    };
    let amount = split.release_payout(party_id)?;

    let mut released: Vec<String> =
        serde_json::from_value(row.released_parties.clone()).map_err(|e| bad(e.to_string()))?;
    if released.iter().any(|p| p == party_id) {
        return Err(conflict("Beneficiary payout already released"));
    }
    released.push(party_id.into());
    let next_released = serde_json::to_value(&released).map_err(|e| bad(e.to_string()))?;

    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET released_parties=$4, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        order_id,
        revision,
        next_released
    )
    .execute(&mut *tx)
    .await?;

    Ok((row.currency, amount))
}

/// Allocate and record a proportional refund split across all beneficiaries without losing a cent.
/// Returns `(currency, refund_parts)`.
pub async fn record_refund_split(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    refund_minor: i64,
    revision: i64,
) -> Result<(String, Vec<(String, i64)>)> {
    let row = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2 FOR UPDATE"#,
        tenant,
        order_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| bad("Unknown settlement split"))?;

    if row.revision != revision {
        return Err(conflict("Stale settlement split revision"));
    }
    let next_total_refunded = row
        .refunded_minor
        .checked_add(refund_minor)
        .ok_or_else(|| bad("Refund overflow"))?;
    if refund_minor <= 0 || next_total_refunded > row.gross_minor {
        return Err(conflict("Refund exceeds remaining gross settlement amount"));
    }

    let currency = row.currency;
    let split = SettlementSplit {
        currency: currency.clone(),
        currency_scale: row.currency_scale,
        gross_minor: row.gross_minor,
        shares: serde_json::from_value(row.shares).map_err(|e| bad(e.to_string()))?,
    };
    let parts = split.split_refund(refund_minor)?;

    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET refunded_minor=$4, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        order_id,
        revision,
        next_total_refunded
    )
    .execute(&mut *tx)
    .await?;

    Ok((currency, parts))
}

/// List recent multi-party settlement splits for `tenant`.
pub async fn list_splits(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<StoredSettlementSplit>> {
    Ok(sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits
           WHERE tenant=$1
           ORDER BY updated_at DESC, order_id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
