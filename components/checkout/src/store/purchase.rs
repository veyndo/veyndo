//! Checkout's statements of the purchase transaction: the idempotency lock, the bounded stock lock wait, the completed cart and the experiment exposure reward, all inside the caller's transaction, plus the rewarded variant an order projection counts; order rows belong to `veyndo_orders::store::placement`. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// Serializes purchases with the same tenant-scoped idempotency key until the transaction ends.
pub async fn lock_key(tx: &mut PgConnection, key: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,0))", key)
        .execute(tx)
        .await?;
    Ok(())
}

/// Bounds how long the rest of this purchase transaction waits for any lock (`lock_timeout`).
pub async fn stock_lock_wait(tx: &mut PgConnection, wait: &str) -> Result<()> {
    sqlx::query_scalar!(
        r#"SELECT set_config('lock_timeout',$1,true) AS "set!""#,
        wait
    )
    .fetch_one(tx)
    .await?;
    Ok(())
}

/// Completes the cart with its order snapshot.
pub async fn complete_cart(tx: &mut PgConnection, id: &str, data: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE carts SET status='completed',data=$1,revision=revision+1 WHERE id=$2",
        data,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Marks the session's open experiment exposure rewarded by this order, once; the cognition
/// outbox lane counts the purchase for its variant when it projects the order's event.
pub async fn reward_exposure(
    tx: &mut PgConnection,
    tenant: &str,
    session: &str,
    order: &str,
) -> Result<()> {
    sqlx::query!("UPDATE exposures SET rewarded=true,rewarded_order=$3 WHERE tenant=$1 AND session=$2 AND rewarded=false", tenant, session, order)
        .execute(tx)
        .await?;
    Ok(())
}

/// The variant whose exposure this order, placed from `cart`, rewarded at checkout, if any:
/// cart -> session -> exposure by primary keys.
pub async fn rewarded_variant(
    tx: &mut PgConnection,
    tenant: &str,
    cart: &str,
    order: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!("SELECT e.variant FROM carts c JOIN exposures e ON e.tenant=c.tenant AND e.session=c.data->>'session' WHERE c.tenant=$1 AND c.id=$2 AND e.rewarded_order=$3", tenant, cart, order)
        .fetch_optional(tx)
        .await?)
}

/// Rewards the open experiment exposure of the session a cart belongs to; returns the variant whose purchase the policy counts.
pub async fn reward_cart_exposure(
    tx: &mut PgConnection,
    tenant: &str,
    cart: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!("UPDATE exposures SET rewarded=true WHERE tenant=$1 AND session=(SELECT data->>'session' FROM carts WHERE tenant=$1 AND id=$2) AND rewarded=false RETURNING variant", tenant, cart)
        .fetch_optional(tx)
        .await?)
}
