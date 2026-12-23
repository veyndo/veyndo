//! Transactional PostgreSQL store for multi-provider settlement splits, verified payout releases and proportional refunds.
use super::split_list::count_splits;
use crate::domain::payouts::{BeneficiaryShare, SettlementSplit};
use crate::types::events::PayoutReleased;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::record_page::RecordFilter;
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

/// Validate and persist a multi-provider split for `order_id`. Every share carries whether the server found a verified
/// payout provider, for a release that still reads it from the row. `settled` names the parties that have their share
/// already. An order has one split: the same one again returns the stored row, another one is refused.
pub async fn record_split(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    split: &SettlementSplit,
    provider_verified: bool,
    settled: &[&str],
) -> Result<StoredSettlementSplit> {
    split.validate()?;
    let mut shares = split.shares.clone();
    for share in &mut shares {
        share.provider_verified = provider_verified;
    }
    let shares_val = serde_json::to_value(shares).map_err(|e| bad(e.to_string()))?;
    let released_val = serde_json::json!(settled);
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

    let stored = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2"#,
        tenant,
        order_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let known: Vec<BeneficiaryShare> =
        serde_json::from_value(stored.shares.clone()).map_err(|e| bad(e.to_string()))?;
    let unflagged = |shares: &[BeneficiaryShare]| -> Vec<BeneficiaryShare> {
        shares
            .iter()
            .cloned()
            .map(|share| BeneficiaryShare {
                provider_verified: false,
                ..share
            })
            .collect()
    };
    if (&stored.currency, stored.currency_scale, stored.gross_minor)
        != (&split.currency, split.currency_scale, split.gross_minor)
        || unflagged(&known) != unflagged(&split.shares)
    {
        return Err(conflict("This order is already divided differently"));
    }
    Ok(stored)
}

/// Whether a recorded share of the order still waits to be paid out.
pub async fn share_waits(tx: &mut PgConnection, tenant: &str, order_id: &str) -> Result<bool> {
    let open = RecordFilter {
        orders: Some(vec![order_id.into()]),
        states: Some(vec!["open".into()]),
        ..RecordFilter::default()
    };
    Ok(count_splits(tx, tenant, &open).await? > 0)
}

/// A share that was paid out.
#[derive(Clone, Debug)]
pub struct PaidShare {
    pub currency: String,
    pub released_minor: i64,
    /// No other share of the split waits to be paid out.
    pub last: bool,
}

/// Release what refunds left of the shares of `party_id`, only if the server found a verified payout provider and it has not already been released.
pub async fn release_party_payout(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    party_id: &str,
    revision: i64,
    provider_verified: bool,
) -> Result<PaidShare> {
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
    let amount = split.release_payout(party_id, row.refunded_minor, provider_verified)?;

    let mut released: Vec<String> =
        serde_json::from_value(row.released_parties.clone()).map_err(|e| bad(e.to_string()))?;
    if released.iter().any(|p| p == party_id) {
        return Err(conflict("Beneficiary payout already released"));
    }
    if row.refunded_minor > 0 && row.refunded_minor >= row.gross_minor {
        return Err(conflict("Refunds took back the whole amount"));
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

    let last = split
        .shares
        .iter()
        .all(|share| share.share_minor == 0 || released.contains(&share.party_id));
    let event = PayoutReleased {
        order_id,
        party_id,
        released_minor: amount,
        currency: &row.currency,
        last,
    };
    veyndo_core::events::emit(tx, tenant, &event).await?;
    Ok(PaidShare {
        currency: row.currency,
        released_minor: amount,
        last,
    })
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
    let parts = split.split_refund(row.refunded_minor, refund_minor)?;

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

/// What a split did when the money of its order changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The money of the order is not divided yet.
    NoSplit,
    AsBefore,
    /// What the change takes from each party, or gives back where it is negative, and the revision it changed.
    Changed {
        revision: i64,
        taken: Vec<(String, i64)>,
    },
}

/// Bring a split in line with what is left of the money it divided. A void takes everything back, and the payment after it
/// gives it again.
pub async fn follow_paid(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    paid_minor: i64,
) -> Result<Followed> {
    let row = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2 FOR UPDATE"#,
        tenant,
        order_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        return Ok(Followed::NoSplit);
    };
    let refunded_minor = (row.gross_minor - paid_minor).clamp(0, row.gross_minor);
    if refunded_minor == row.refunded_minor {
        return Ok(Followed::AsBefore);
    }
    let split = SettlementSplit {
        currency: row.currency,
        currency_scale: row.currency_scale,
        gross_minor: row.gross_minor,
        shares: serde_json::from_value(row.shares).map_err(|e| bad(e.to_string()))?,
    };
    let taken = split.split_refund(row.refunded_minor, refunded_minor - row.refunded_minor)?;
    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET refunded_minor=$4, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        order_id,
        row.revision,
        refunded_minor
    )
    .execute(&mut *tx)
    .await?;
    Ok(Followed::Changed {
        revision: row.revision,
        taken,
    })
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
