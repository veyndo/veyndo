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
pub async fn cancel_open(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<u64> {
    Ok(sqlx::query!(
        "UPDATE carts SET status='cancelled',revision=revision+1 WHERE tenant=$1 AND id=$2 AND status='open'",
        tenant,
        id
    )
    .execute(tx)
    .await?
    .rows_affected())
}

/// Whether the shop has this cart and it is open. It stays open for the rest of the transaction.
pub async fn lock_open(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id FROM carts WHERE tenant=$1 AND id=$2 AND status='open' FOR UPDATE"#,
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?
    .is_some())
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
/// whose order row exists are compacted, so the batch is idempotent and resumable. `after` is the
/// creation time the previous batch ended at: compacted carts stay in the partial index as dead
/// entries until VACUUM, and a cursor keeps each batch from rescanning them.
pub async fn compact_completed(
    a: &veyndo_core::State,
    after: Option<&str>,
    limit: i64,
) -> Result<(u64, Option<String>)> {
    let mut tx = a.db.begin().await?;
    let candidates = sqlx::query!(
        r#"SELECT c.tenant, c.id, c.data->'order'->>'id' AS order_id, c.created_at::text AS "created_at!"
           FROM carts c
           WHERE c.status='completed'
             AND (c.data->'order') ? 'cart' AND public.veyndo_shop_open(c.tenant)
             AND c.created_at < now() - interval '1 day'
             AND c.created_at >= coalesce($1::text::timestamptz, '-infinity')
           ORDER BY c.created_at LIMIT $2 FOR UPDATE OF c SKIP LOCKED"#,
        after,
        limit
    )
    .fetch_all(&mut *tx)
    .await?;
    if candidates.is_empty() {
        tx.commit().await?;
        return Ok((0, None));
    }
    let mut query_tenants = Vec::new();
    let mut query_order_ids = Vec::new();
    for c in &candidates {
        if let Some(order_id) = &c.order_id {
            query_tenants.push(c.tenant.clone());
            query_order_ids.push(order_id.clone());
        }
    }
    let existing: std::collections::HashSet<(String, String)> =
        veyndo_orders::store::references::existing_pairs(&mut tx, &query_tenants, &query_order_ids)
            .await?
            .into_iter()
            .collect();
    let mut update_tenants = Vec::new();
    let mut update_cart_ids = Vec::new();
    let mut last: Option<String> = None;
    for c in candidates {
        if let Some(order_id) = c.order_id
            && existing.contains(&(c.tenant.clone(), order_id))
        {
            update_tenants.push(c.tenant);
            update_cart_ids.push(c.id);
            last = Some(c.created_at);
        }
    }
    if update_cart_ids.is_empty() {
        tx.commit().await?;
        return Ok((0, None));
    }
    let compacted = sqlx::query!(
        r#"UPDATE carts c
           SET data = jsonb_set(c.data, '{order}', jsonb_build_object('id', c.data->'order'->'id', 'compact', true))
           FROM unnest($1::text[], $2::text[]) AS p(tenant, id)
           WHERE c.tenant = p.tenant AND c.id = p.id"#,
        &update_tenants,
        &update_cart_ids
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok((compacted, last))
}
