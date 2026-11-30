//! Locked cart reads and token rotation of the checkout transaction, hydrated as the shared `StoredCart` contract. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, bad};
use veyndo_shop::types::cart::{StoredCart, upgrade_cart};

/// A complete cart row before its document is hydrated.
pub struct CartRow {
    pub id: String,
    pub tenant: String,
    pub token: String,
    pub data: Value,
    pub revision: i64,
    pub status: String,
}

impl CartRow {
    /// The shared cart contract; older stored shapes are upgraded on the way, as `veyndo_shop::types::cart::stored` does.
    pub fn into_cart(self) -> Result<StoredCart> {
        let mut data = self.data;
        upgrade_cart(&mut data);
        Ok(StoredCart {
            id: self.id,
            tenant: self.tenant,
            token: self.token,
            data: serde_json::from_value(data).map_err(|e| bad(e.to_string()))?,
            revision: self.revision,
            status: self.status,
        })
    }
}

/// The request's cart by its token, row-locked for the rest of the transaction.
pub async fn lock_by_token(
    tx: &mut PgConnection,
    tenant: &str,
    token: &str,
) -> Result<Option<CartRow>> {
    Ok(sqlx::query_as!(
        CartRow,
        r#"SELECT id,tenant,token,cart_document(tenant,status,data) AS "data!",revision,status FROM carts WHERE tenant=$1 AND token=$2 FOR UPDATE"#,
        tenant,
        token
    )
    .fetch_optional(tx)
    .await?)
}

/// Gives the cart a fresh token, fencing every holder of the old one.
pub async fn rotate_token(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    token: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE carts SET token=$1,revision=revision+1 WHERE tenant=$2 AND id=$3",
        token,
        tenant,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Gives the cart a fresh token and returns the updated row.
pub async fn rotate_token_returning(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    token: &str,
) -> Result<CartRow> {
    Ok(sqlx::query_as!(
        CartRow,
        r#"UPDATE carts SET token=$1,revision=revision+1 WHERE tenant=$2 AND id=$3 RETURNING id,tenant,token,cart_document(tenant,status,data) AS "data!",revision,status"#,
        token,
        tenant,
        id
    )
    .fetch_one(tx)
    .await?)
}

/// Cancels an open cart; the number of carts changed (0 when it is no longer open).
pub async fn cancel_open(a: &veyndo_core::State, id: &str) -> veyndo_core::Result<u64> {
    Ok(sqlx::query!(
        "UPDATE carts SET status='cancelled',revision=revision+1 WHERE id=$1 AND status='open'",
        id
    )
    .execute(&a.db)
    .await?
    .rows_affected())
}

/// The document of a completed cart, the template a subscription renewal copies.
pub async fn completed_data(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT cart_document(tenant,status,data) AS "data!" FROM carts WHERE tenant=$1 AND id=$2 AND status='completed'"#,
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?)
}

/// Replaces the order copy of up to `limit` completed carts older than a day with a reference to
/// the order row (`{"id":…,"compact":true}`); `cart_document` restores it on every read. Only carts
/// whose order row exists are compacted, so the batch is idempotent and resumable.
pub async fn compact_completed(a: &veyndo_core::State, limit: i64) -> Result<u64> {
    Ok(sqlx::query!(
        r#"WITH picked AS (SELECT c.tenant,c.id FROM carts c WHERE c.status='completed' AND (c.data->'order') ? 'cart' AND c.created_at<now()-interval '1 day' AND EXISTS(SELECT 1 FROM orders o WHERE o.tenant=c.tenant AND o.id=c.data->'order'->>'id') ORDER BY c.created_at LIMIT $1 FOR UPDATE OF c SKIP LOCKED)
UPDATE carts c SET data=jsonb_set(c.data,'{order}',jsonb_build_object('id',c.data->'order'->'id','compact',true)) FROM picked p WHERE c.tenant=p.tenant AND c.id=p.id"#,
        limit
    )
    .execute(&a.db)
    .await?
    .rows_affected())
}
