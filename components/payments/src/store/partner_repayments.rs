//! What partners paid back to the shop, one row for each amount with the person who recorded it, and what they still owe from other splits.
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::{Result, conflict};

/// A payout deducts what its partner owes from at most this many splits, the oldest first.
pub const DEBTS: i64 = 50;
/// A split names this many of the latest repayments of each partner.
const LATEST: i64 = 10;

/// An amount that came back from a partner of a split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repayment {
    /// The name of the request that recorded it.
    pub id: String,
    pub order_id: String,
    pub party_id: String,
    pub currency: String,
    pub currency_scale: i16,
    pub amount_minor: i64,
    /// What the merchant wrote down, such as the number of a bank statement.
    pub reference: Option<String>,
    /// The split whose payout it was deducted from; none when the partner paid it back.
    pub set_off_against: Option<String>,
    pub recorded_by: String,
}

/// Write one repayment down. Its name is taken once in a shop.
pub async fn add(conn: &mut PgConnection, tenant: &str, one: &Repayment) -> Result<()> {
    let added = sqlx::query!(
        r#"INSERT INTO order_settlement_repayments(tenant, id, order_id, party_id, currency, currency_scale, amount_minor,
             reference, set_off_against, recorded_by)
           VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (tenant, id) DO NOTHING"#,
        tenant,
        one.id,
        one.order_id,
        one.party_id,
        one.currency,
        one.currency_scale,
        one.amount_minor,
        one.reference,
        one.set_off_against,
        one.recorded_by
    )
    .execute(conn)
    .await?;
    if added.rows_affected() == 0 {
        return Err(conflict("Another repayment has this name already"));
    }
    Ok(())
}

/// The repayment a request recorded before.
pub async fn find(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<Repayment>> {
    Ok(sqlx::query_as!(
        Repayment,
        r#"SELECT id, order_id, party_id, currency, currency_scale, amount_minor, reference, set_off_against, recorded_by
           FROM order_settlement_repayments WHERE tenant=$1 AND id=$2"#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// One repayment as the shop reads it next to the share.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repaid {
    pub amount_minor: i64,
    /// In seconds since 1970, by the time of the shop.
    pub recorded_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The split whose payout it was deducted from; none when the partner paid it back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_off_against: Option<String>,
    /// The number of the order of that split.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_off_number: Option<String>,
    pub recorded_by: String,
    /// The name of that person while they are a member of the shop.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded_by_name: Option<String>,
}

/// What came back from one partner of a split: everything together and the latest amounts, newest first.
#[derive(Clone, Debug, Default)]
pub struct CameBack {
    pub total_minor: i64,
    pub latest: Vec<Repaid>,
}

/// What came back for these splits, by split and partner.
pub async fn of_splits(
    conn: &mut PgConnection,
    tenant: &str,
    splits: &[String],
) -> Result<BTreeMap<(String, String), CameBack>> {
    let rows = sqlx::query!(
        r#"SELECT r.order_id AS "order_id!", r.party_id AS "party_id!", r.amount_minor AS "amount_minor!", r.reference,
             r.set_off_against, r.recorded_by AS "recorded_by!", extract(epoch FROM r.recorded_at)::bigint AS "recorded_at!",
             r.total AS "total!"
           FROM (SELECT p.id, p.order_id, p.party_id, p.amount_minor, p.reference, p.set_off_against, p.recorded_by, p.recorded_at,
               (sum(p.amount_minor) OVER (PARTITION BY p.order_id, p.party_id))::bigint AS total,
               row_number() OVER (PARTITION BY p.order_id, p.party_id ORDER BY p.recorded_at DESC, p.id) AS place
             FROM order_settlement_repayments p WHERE p.tenant=$1 AND p.order_id=ANY($2)) r
           WHERE r.place<=$3 ORDER BY r.order_id, r.party_id, r.place"#,
        tenant,
        splits,
        LATEST
    )
    .fetch_all(conn)
    .await?;
    let mut back: BTreeMap<(String, String), CameBack> = BTreeMap::new();
    for row in rows {
        let one = back.entry((row.order_id, row.party_id)).or_default();
        one.total_minor = row.total;
        one.latest.push(Repaid {
            amount_minor: row.amount_minor,
            recorded_at: row.recorded_at,
            reference: row.reference,
            set_off_against: row.set_off_against,
            set_off_number: None,
            recorded_by: row.recorded_by,
            recorded_by_name: None,
        });
    }
    Ok(back)
}

/// What was deducted from the payouts of these splits, by split and partner.
pub async fn deducted(
    conn: &mut PgConnection,
    tenant: &str,
    splits: &[String],
) -> Result<BTreeMap<(String, String), i64>> {
    let rows = sqlx::query!(
        r#"SELECT set_off_against AS "split!", party_id, sum(amount_minor)::bigint AS "minor!" FROM order_settlement_repayments
           WHERE tenant=$1 AND set_off_against=ANY($2) GROUP BY set_off_against, party_id"#,
        tenant,
        splits
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| ((row.split, row.party_id), row.minor))
        .collect())
}

/// What a payout can deduct for each of these partners, by partner and currency: what they owe from the oldest splits.
pub async fn owed_by(
    conn: &mut PgConnection,
    tenant: &str,
    parties: &[String],
) -> Result<BTreeMap<(String, String), i64>> {
    let rows = sqlx::query!(
        r#"SELECT o.party AS "party!", o.currency AS "currency!", sum(o.minor)::bigint AS "minor!"
           FROM (SELECT d.key AS party, s.currency, d.value::bigint AS minor,
               row_number() OVER (PARTITION BY d.key, s.currency ORDER BY s.created_at, s.order_id) AS place
             FROM order_settlement_splits s CROSS JOIN LATERAL jsonb_each_text(s.owed_back) d
             WHERE s.tenant=$1 AND jsonb_path_exists(s.owed_back, '$.* ? (@ > 0)') AND d.key=ANY($2) AND d.value::bigint>0) o
           WHERE o.place<=$3 GROUP BY o.party, o.currency"#,
        tenant,
        parties,
        DEBTS
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| ((row.party, row.currency), row.minor))
        .collect())
}

/// What a partner owes for one split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Debt {
    pub order_id: String,
    pub owed_minor: i64,
}

/// What a partner owes in one currency, the oldest split first.
pub async fn debts(
    conn: &mut PgConnection,
    tenant: &str,
    party: &str,
    currency: &str,
) -> Result<Vec<Debt>> {
    Ok(sqlx::query_as!(
        Debt,
        r#"SELECT s.order_id, (s.owed_back->>$2)::bigint AS "owed_minor!"
           FROM order_settlement_splits s
           WHERE s.tenant=$1 AND jsonb_path_exists(s.owed_back, '$.* ? (@ > 0)') AND s.currency=$3
             AND coalesce((s.owed_back->>$2)::bigint, 0)>0
           ORDER BY s.created_at, s.order_id LIMIT $4"#,
        tenant,
        party,
        currency,
        DEBTS
    )
    .fetch_all(conn)
    .await?)
}
