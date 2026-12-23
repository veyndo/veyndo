//! The carts of a buyer account for the customers component: the sign-in binding and the detachment after access changes.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Error, Result, StatusCode};
use veyndo_shop::types::cart::{CartRow, StoredCart};

/// The cart of a context token under an update lock.
pub async fn lock_by_token(conn: &mut PgConnection, t: &str, token: &str) -> Result<StoredCart> {
    sqlx::query_as!(
        CartRow,
        r#"SELECT id,tenant,token,cart_document(tenant,status,data) AS "data!",revision,status FROM carts WHERE tenant=$1 AND token=$2 FOR UPDATE"#,
        t,
        token
    )
    .fetch_optional(conn)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Cart not found".into()))?
    .hydrate()
}

/// Stores the bound cart document and its new context token.
pub async fn bind(conn: &mut PgConnection, id: &str, data: &Value, token: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE carts SET data=$1,token=$2,revision=revision+1 WHERE id=$3",
        data,
        token,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Locks every cart of an account, or the carts of an address that may still become an order of a guest, in one order for
/// every caller. An order that exists already comes before its cart, as in every change of an order.
pub async fn hold(
    conn: &mut PgConnection,
    t: &str,
    customer: Option<&str>,
    email: &str,
) -> Result<()> {
    sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM carts WHERE tenant=$1 AND ($2::text IS NOT NULL AND (data->>'customer_id'=$2 OR data->>'email'=$3) OR $2::text IS NULL AND status='open' AND data->>'customer_id' IS NULL AND lower(data->>'email')=$3) ORDER BY id FOR UPDATE"#,
        t,
        customer,
        email
    )
    .fetch_all(conn)
    .await?;
    Ok(())
}

/// Removes a buyer from their carts and rotates the tokens with `salt`; returns the cart IDs. An account has the carts
/// bound to it, a guest those with their address and `ordered`, the carts of their orders.
/// A completed cart keeps the reference to its order and no copy of it, as after compaction.
pub async fn forget(
    conn: &mut PgConnection,
    t: &str,
    (customer, email): (Option<&str>, &str),
    ordered: &[String],
    salt: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"UPDATE carts SET token=md5(id||$1),data=data||'{"email":null,"customer_id":null,"group":"consumer","company":null,"buyer":null,"b2b":null,"checkout":null,"session":"erased"}'||CASE WHEN status='completed' THEN jsonb_build_object('order',jsonb_build_object('id',data->'order'->'id','compact',true)) ELSE '{}' END,revision=revision+1
           WHERE tenant=$2 AND ($3::text IS NOT NULL AND (data->>'customer_id'=$3 OR data->>'email'=$4)
             OR $3::text IS NULL AND data->>'customer_id' IS NULL AND (lower(data->>'email')=$4 OR id=ANY($5))) RETURNING id AS "id!""#,
        salt,
        t,
        customer,
        email,
        ordered
    )
    .fetch_all(conn)
    .await?)
}

/// Clears the account fields of the open carts of an email and rotates their tokens with `salt`; returns the cart IDs.
pub async fn detach(
    conn: &mut PgConnection,
    t: &str,
    email: &str,
    salt: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(r#"UPDATE carts SET token=md5(id||$1),data=jsonb_set(jsonb_set(jsonb_set(jsonb_set(data,'{email}','null'),'{customer_id}','null'),'{group}','"consumer"'),'{company}','null'),revision=revision+1 WHERE tenant=$2 AND data->>'email'=$3 AND status='open' RETURNING id AS "id!""#, salt, t, email)
        .fetch_all(conn)
        .await?)
}
