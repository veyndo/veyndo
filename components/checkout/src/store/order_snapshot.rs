//! The order snapshot a cart keeps for its buyer and scoped cart lookups for orders/payments via ports.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// Replaces the cart's order snapshot with the order document.
pub async fn mirror(
    conn: &mut PgConnection,
    tenant: &str,
    cart: &str,
    order: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE carts SET data=jsonb_set(data,'{order}',$1) WHERE tenant=$2 AND id=$3",
        order,
        tenant,
        cart
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Replaces the cart's order snapshot unless the order snapshot is marked compact.
pub async fn mirror_if_not_compact(
    conn: &mut PgConnection,
    tenant: &str,
    cart: &str,
    order: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE carts SET data=jsonb_set(data,'{order}',$1) WHERE tenant=$2 AND id=$3 AND data->'order'->>'compact' IS DISTINCT FROM 'true'",
        order,
        tenant,
        cart
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Reads the optional custom field bag from a cart during order placement.
pub async fn custom(conn: &mut PgConnection, tenant: &str, cart: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT custom FROM carts WHERE tenant=$1 AND id=$2",
        tenant,
        cart
    )
    .fetch_optional(conn)
    .await?
    .flatten())
}

/// Reads the shopper email stored on a cart (legacy fallback when missing on the order).
pub async fn email_of(a: &State, tenant: &str, cart: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT data->>'email' FROM carts WHERE tenant=$1 AND id=$2",
        tenant,
        cart
    )
    .fetch_optional(&a.db)
    .await?
    .flatten())
}

/// Reads `(cart_id, email)` pairs for a page of orders lacking an order email.
pub async fn emails_of(
    a: &State,
    tenant: &str,
    carts: &[String],
) -> Result<Vec<(String, Option<String>)>> {
    if carts.is_empty() {
        return Ok(vec![]);
    }
    Ok(sqlx::query!(
        "SELECT id, data->>'email' AS email FROM carts WHERE tenant=$1 AND id=ANY($2)",
        tenant,
        carts
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.email))
    .collect())
}

/// Cart IDs whose stored email contains `text` case-insensitively.
pub async fn ids_matching_email(a: &State, tenant: &str, text: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM carts WHERE tenant=$1 AND strpos(lower(coalesce(data->>'email','')),lower($2))>0"#,
        tenant,
        text
    )
    .fetch_all(&a.db)
    .await?)
}

/// Cart IDs bound to `channel` (via `data->>'salesChannel'`, defaulting to `'default'`).
pub async fn ids_in_sales_channel(
    a: &State,
    tenant: &str,
    channel: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM carts WHERE tenant=$1 AND coalesce(data->>'salesChannel','default')=$2"#,
        tenant,
        channel
    )
    .fetch_all(&a.db)
    .await?)
}

/// How many carts among `carts` belong to snake-case `sales_channel` (default `'default'`).
pub async fn count_in_channel(
    tx: &mut PgConnection,
    tenant: &str,
    carts: &[String],
    channel: &str,
) -> Result<i64> {
    if carts.is_empty() {
        return Ok(0);
    }
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM carts WHERE tenant=$1 AND id=ANY($2) AND coalesce(data->>'sales_channel','default')=$3"#,
        tenant,
        carts,
        channel
    )
    .fetch_one(tx)
    .await?)
}

/// Whether `cart` matches non-admin/non-POS storefront guest `token`.
pub async fn is_storefront_guest_token(
    a: &State,
    tenant: &str,
    cart: &str,
    token: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM carts WHERE tenant=$1 AND id=$2 AND token=$3 AND data->>'admin_actor' IS NULL AND data->>'pos_actor' IS NULL) AS "ok!""#,
        tenant,
        cart,
        token
    )
    .fetch_one(&a.db)
    .await?)
}

/// Whether `cart` carries `token`.
pub async fn has_token(a: &State, tenant: &str, cart: &str, token: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM carts WHERE tenant=$1 AND id=$2 AND token=$3) AS "ok!""#,
        tenant,
        cart,
        token
    )
    .fetch_one(&a.db)
    .await?)
}
