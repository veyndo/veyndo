//! The order rows the purchase transaction places and replays, written on the purchase connection, and the cart an order was placed from. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, conflict};

/// The order an idempotency key already placed.
pub struct Placed {
    pub data: Value,
    pub fingerprint: String,
    pub cart_id: String,
}

/// The order of the shop placed under this idempotency key, if any.
pub async fn placed(tx: &mut PgConnection, tenant: &str, key: &str) -> Result<Option<Placed>> {
    Ok(sqlx::query_as!(
        Placed,
        r#"SELECT data,fingerprint AS "fingerprint!",cart_id FROM orders WHERE tenant=$1 AND idempotency_key=$2"#,
        tenant,
        key
    )
    .fetch_optional(tx)
    .await?)
}

/// A new order row.
pub struct NewOrder<'a> {
    pub id: &'a str,
    pub tenant: &'a str,
    pub cart: &'a str,
    pub key: &'a str,
    pub fingerprint: &'a str,
    pub data: &'a Value,
}

/// Refuses to store an order that has no kernel agreement of its own yet.
/// Checkout binds it while the order is settled, every other way in calls `ensure_agreement` first.
pub(super) async fn require_agreement(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<()> {
    crate::ports::kernel()?
        .find_agreement(tx, tenant, order)
        .await?
        .filter(|agreement| crate::ports::order_of(agreement) == order)
        .map(drop)
        .ok_or_else(|| conflict("An order needs its kernel agreement before it is stored"))
}

/// Inserts the order with the custom values of its cart; the unique idempotency key rejects a concurrent duplicate.
/// The agreement of the order has to exist in this transaction.
pub async fn insert_order(tx: &mut PgConnection, o: &NewOrder<'_>) -> Result<()> {
    require_agreement(&mut *tx, o.tenant, o.id).await?;
    let custom = crate::ports::carts()?
        .custom(&mut *tx, o.tenant, o.cart)
        .await?;
    sqlx::query!(
        "INSERT INTO orders(id,tenant,cart_id,idempotency_key,fingerprint,data,custom) VALUES($1,$2,$3,$4,$5,$6,$7)",
        o.id,
        o.tenant,
        o.cart,
        o.key,
        o.fingerprint,
        o.data,
        custom
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Replaces the document of the order just inserted in this transaction.
pub async fn update_order(tx: &mut PgConnection, id: Option<&str>, data: &Value) -> Result<()> {
    sqlx::query!("UPDATE orders SET data=$1 WHERE id=$2", data, id)
        .execute(tx)
        .await?;
    Ok(())
}

/// The order a checkout session placed for this cart on this channel.
pub async fn session_order(
    tx: &mut PgConnection,
    tenant: &str,
    key: &str,
    cart: &str,
    channel: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!("SELECT data FROM orders WHERE tenant=$1 AND idempotency_key=$2 AND cart_id=$3 AND data->>'salesChannelId'=$4", tenant, key, cart, channel)
        .fetch_optional(tx)
        .await?)
}

/// The cart the shop's order was placed from.
pub async fn cart_of(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT cart_id FROM orders WHERE tenant=$1 AND id=$2",
        tenant,
        order
    )
    .fetch_optional(conn)
    .await?)
}
