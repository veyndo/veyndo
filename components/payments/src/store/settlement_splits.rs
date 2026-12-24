//! Transactional PostgreSQL store for multi-provider settlement splits, verified payout releases, proportional refunds and what partners pay back.
use super::split_list::count_splits;
use crate::domain::payouts::{BeneficiaryShare, Course, PartnerChange, SettlementSplit};
use crate::types::events::{PayoutRecovered, PayoutReleased};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;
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
    /// What refunds took from a partner after the payout and the partner has not paid back, by partner.
    pub owed_back: Value,
    pub revision: i64,
}

fn stored<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T> {
    T::deserialize(value).map_err(|e| bad(e.to_string()))
}

impl StoredSettlementSplit {
    fn split(&self) -> Result<SettlementSplit> {
        Ok(SettlementSplit {
            currency: self.currency.clone(),
            currency_scale: self.currency_scale,
            gross_minor: self.gross_minor,
            shares: stored(&self.shares)?,
        })
    }

    fn happened(&self) -> Result<Happened> {
        Ok(Happened {
            refunded_minor: self.refunded_minor,
            released: stored(&self.released_parties)?,
            owed_back: stored(&self.owed_back)?,
        })
    }
}

/// What a stored split went through.
struct Happened {
    refunded_minor: i64,
    released: Vec<String>,
    owed_back: BTreeMap<String, i64>,
}

impl Happened {
    fn course(&self) -> Course<'_> {
        Course {
            refunded_minor: self.refunded_minor,
            released: &self.released,
            owed_back: &self.owed_back,
        }
    }
}

/// The split of an order, held for this transaction; none while its money is not divided.
async fn held(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Option<StoredSettlementSplit>> {
    Ok(sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, owed_back, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2 FOR UPDATE"#,
        tenant,
        order_id
    )
    .fetch_optional(tx)
    .await?)
}

/// The same split, as the caller has seen it.
async fn held_at(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    revision: i64,
) -> Result<StoredSettlementSplit> {
    let row = held(tx, tenant, order_id)
        .await?
        .ok_or_else(|| bad("Unknown settlement split"))?;
    if row.revision != revision {
        return Err(conflict("Stale settlement split revision"));
    }
    Ok(row)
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

    let row = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, owed_back, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2"#,
        tenant,
        order_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let known: Vec<BeneficiaryShare> = stored(&row.shares)?;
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
    if (&row.currency, row.currency_scale, row.gross_minor)
        != (&split.currency, split.currency_scale, split.gross_minor)
        || unflagged(&known) != unflagged(&split.shares)
    {
        return Err(conflict("This order is already divided differently"));
    }
    Ok(row)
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
    /// What the partner is due: its shares less what refunds took from them.
    pub share_minor: i64,
    /// What leaves the shop: the share less what is set off against it.
    pub released_minor: i64,
    /// Whether the partner had been paid before and gets money of the same split again.
    pub again: bool,
    /// No share of anybody else waits to be paid out.
    pub last: bool,
}

/// What a payout is asked for.
#[derive(Clone, Copy, Debug)]
pub struct Release<'a> {
    pub order_id: &'a str,
    pub party_id: &'a str,
    pub revision: i64,
    /// What the partner owes from other splits and gets deducted here. The caller records it on those splits.
    pub set_off_minor: i64,
}

/// Release what a partner gets of a split now, only if the server found a verified payout provider and it has not already been released.
pub async fn release_party_payout(
    tx: &mut PgConnection,
    tenant: &str,
    asked: Release<'_>,
    provider_verified: bool,
) -> Result<PaidShare> {
    let Release {
        order_id,
        party_id,
        revision,
        set_off_minor,
    } = asked;
    let row = held_at(&mut *tx, tenant, order_id, revision).await?;
    let split = row.split()?;
    let mut happened = row.happened()?;
    let share_minor = split.payout(party_id, happened.course(), provider_verified)?;
    if set_off_minor < 0 {
        return Err(bad("The amount to set off must not be negative"));
    }
    if set_off_minor > share_minor {
        return Err(conflict("This is more than the payout"));
    }
    let again = happened.released.iter().any(|party| party == party_id);
    if again {
        happened.owed_back.insert(party_id.into(), 0);
    } else {
        happened.released.push(party_id.into());
    }
    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET released_parties=$4, owed_back=$5, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        order_id,
        revision,
        serde_json::json!(happened.released),
        serde_json::json!(happened.owed_back)
    )
    .execute(&mut *tx)
    .await?;

    let last = split.is_paid(happened.course());
    let released_minor = share_minor - set_off_minor;
    let event = PayoutReleased {
        order_id,
        party_id,
        released_minor,
        currency: &row.currency,
        last,
        set_off_minor: (set_off_minor > 0).then_some(set_off_minor),
    };
    veyndo_core::events::emit(tx, tenant, &event).await?;
    Ok(PaidShare {
        currency: row.currency,
        share_minor,
        released_minor,
        again,
        last,
    })
}

/// Money that comes back from a partner.
#[derive(Clone, Copy, Debug)]
pub struct Recovery<'a> {
    pub order_id: &'a str,
    pub party_id: &'a str,
    pub amount_minor: i64,
    /// The split whose payout it is deducted from; none when the partner paid it back.
    pub set_off_against: Option<&'a str>,
}

/// What a partner still owes after money came back.
#[derive(Clone, Debug)]
pub struct Recovered {
    pub currency: String,
    pub currency_scale: i16,
    pub owed_minor: i64,
}

/// Take what came back off what the partner owes, never more than that. `revision` is the split as the person who records it
/// has seen it; a set-off has none, because it deducts what is owed now.
pub async fn recover(
    tx: &mut PgConnection,
    tenant: &str,
    back: Recovery<'_>,
    revision: Option<i64>,
) -> Result<Recovered> {
    let row = match revision {
        Some(revision) => held_at(&mut *tx, tenant, back.order_id, revision).await?,
        None => held(&mut *tx, tenant, back.order_id)
            .await?
            .ok_or_else(|| bad("Unknown settlement split"))?,
    };
    let happened = row.happened()?;
    let left = row
        .split()?
        .after_repayment(back.party_id, happened.course(), back.amount_minor)?;
    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET owed_back=$4, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        back.order_id,
        row.revision,
        serde_json::json!(left)
    )
    .execute(&mut *tx)
    .await?;
    let owed_minor = left.get(back.party_id).copied().unwrap_or(0);
    let event = PayoutRecovered {
        order_id: back.order_id,
        party_id: back.party_id,
        amount_minor: back.amount_minor,
        owed_minor,
        currency: &row.currency,
        set_off_against: back.set_off_against,
    };
    veyndo_core::events::emit(tx, tenant, &event).await?;
    Ok(Recovered {
        currency: row.currency,
        currency_scale: row.currency_scale,
        owed_minor,
    })
}

/// The currency of a split.
pub async fn currency_of(conn: &mut PgConnection, tenant: &str, order_id: &str) -> Result<String> {
    sqlx::query_scalar!(
        "SELECT currency FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2",
        tenant,
        order_id
    )
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| bad("Unknown settlement split"))
}

/// What a partner still owes for one split.
pub async fn owed_for(
    conn: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    party_id: &str,
) -> Result<i64> {
    let owed = sqlx::query_scalar!(
        r#"SELECT greatest(coalesce((owed_back->>$3)::bigint, 0), 0) AS "owed!"
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2"#,
        tenant,
        order_id,
        party_id
    )
    .fetch_optional(conn)
    .await?;
    Ok(owed.unwrap_or(0))
}

/// Hold the split of an order for this transaction, for a caller that changes several of them in one fixed order.
pub async fn hold_split(tx: &mut PgConnection, tenant: &str, order_id: &str) -> Result<()> {
    held(tx, tenant, order_id).await.map(drop)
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
    let row = held_at(&mut *tx, tenant, order_id, revision).await?;
    let next_total_refunded = row
        .refunded_minor
        .checked_add(refund_minor)
        .ok_or_else(|| bad("Refund overflow"))?;
    if refund_minor <= 0 || next_total_refunded > row.gross_minor {
        return Err(conflict("Refund exceeds remaining gross settlement amount"));
    }

    let parts = refunded_now(tx, tenant, &row, next_total_refunded).await?;
    Ok((row.currency, parts))
}

/// What one more refund of `refund_minor` will change for the partners of an order; nobody while its money is not divided yet.
pub async fn after_refund(
    conn: &mut PgConnection,
    tenant: &str,
    order_id: &str,
    refund_minor: i64,
) -> Result<Vec<PartnerChange>> {
    let row = sqlx::query_as!(
        StoredSettlementSplit,
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, owed_back, revision
           FROM order_settlement_splits WHERE tenant=$1 AND order_id=$2"#,
        tenant,
        order_id
    )
    .fetch_optional(conn)
    .await?;
    let Some(row) = row else {
        return Ok(Vec::new());
    };
    row.split()?
        .after_refund(row.happened()?.course(), refund_minor)
}

/// Write down how much of a split is refunded now. The answer is what the change takes from each party, or gives back where it
/// is negative; what it takes from a partner who was paid is owed back.
async fn refunded_now(
    tx: &mut PgConnection,
    tenant: &str,
    row: &StoredSettlementSplit,
    refunded_minor: i64,
) -> Result<Vec<(String, i64)>> {
    let split = row.split()?;
    let taken = split.split_refund(row.refunded_minor, refunded_minor - row.refunded_minor)?;
    let owed_back = split.owed_back_after(row.happened()?.course(), &taken)?;
    sqlx::query!(
        r#"UPDATE order_settlement_splits
           SET refunded_minor=$4, owed_back=$5, revision=revision+1, updated_at=now()
           WHERE tenant=$1 AND order_id=$2 AND revision=$3"#,
        tenant,
        row.order_id,
        row.revision,
        refunded_minor,
        serde_json::json!(owed_back)
    )
    .execute(&mut *tx)
    .await?;
    Ok(taken)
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
    let row = held(&mut *tx, tenant, order_id).await?;
    let Some(row) = row else {
        return Ok(Followed::NoSplit);
    };
    let refunded_minor = (row.gross_minor - paid_minor).clamp(0, row.gross_minor);
    if refunded_minor == row.refunded_minor {
        return Ok(Followed::AsBefore);
    }
    let taken = refunded_now(tx, tenant, &row, refunded_minor).await?;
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
        r#"SELECT order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, owed_back, revision
           FROM order_settlement_splits
           WHERE tenant=$1
           ORDER BY updated_at DESC, order_id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
