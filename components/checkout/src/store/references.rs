//! Where open carts refer to a method or a currency, and the cart lock of a consumer request, for the shipping, pricing and shop components.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Open carts that selected the method under `selection` or the older key `legacy`; with a channel, only that channel's carts.
pub async fn method_carts(
    tx: &mut PgConnection,
    tenant: &str,
    selection: &str,
    id: &str,
    channel: Option<&str>,
    legacy: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM carts WHERE tenant=$1 AND status='open' AND ($4::text IS NULL OR COALESCE(data->>'sales_channel','default')=$4) AND (data->'checkout'->>$2=$3 OR data->'checkout'->>$5=$3)"#, tenant, selection, id, channel, legacy)
        .fetch_one(tx)
        .await?)
}

/// Whether an open cart is priced in one of the currencies.
pub async fn currency_carts(tx: &mut PgConnection, tenant: &str, codes: &[String]) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM carts WHERE tenant=$1 AND status='open' AND data->>'currency'=ANY($2)) AS "used!""#, tenant, codes)
        .fetch_one(tx)
        .await?)
}

/// How many open carts hold each of these products.
pub async fn product_carts(
    tx: &mut PgConnection,
    tenant: &str,
    products: &[String],
) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT item->>'id' AS "id!",count(DISTINCT c.id) AS "count!" FROM carts c CROSS JOIN LATERAL jsonb_array_elements(c.data->'items') AS item
           WHERE c.tenant=$1 AND c.status='open' AND item->>'id'=ANY($2) GROUP BY 1"#,
        tenant,
        products
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.id, row.count))
    .collect())
}

/// How many open carts hold a line of each of these offers, by the name the line states.
pub async fn offer_carts(
    tx: &mut PgConnection,
    tenant: &str,
    offers: &[String],
) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT item->'offer'->>'offerId' AS "id!",count(DISTINCT c.id) AS "count!" FROM carts c CROSS JOIN LATERAL jsonb_array_elements(c.data->'items') AS item
           WHERE c.tenant=$1 AND c.status='open' AND item->'offer'->>'offerId'=ANY($2) GROUP BY 1"#,
        tenant,
        offers
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.id, row.count))
    .collect())
}

/// Locks a cart of the shop until the transaction ends; an unknown cart is an error.
pub async fn lock(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query_scalar!(
        "SELECT id FROM carts WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_one(tx)
    .await?;
    Ok(())
}
