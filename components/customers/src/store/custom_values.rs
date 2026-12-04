//! Custom field values of customers (`custom`, customers/0013): locked read, write without a revision change, exact filter pages and type usage. Columns checked at compile time.

/// The custom value document of one customer, locked for update: none when the customer does not exist, `Some(None)` when it has no custom values.
pub async fn customer_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Option<Option<serde_json::Value>>> {
    Ok(sqlx::query_scalar!(
        "SELECT custom FROM customers WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Replaces (or with `None` removes) the custom value document of one customer; its own revision and content stay unchanged.
pub async fn set_customer_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
    custom: Option<&serde_json::Value>,
) -> veyndo_core::Result<()> {
    sqlx::query!(
        "UPDATE customers SET custom=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        custom
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One page of customer ids whose custom values contain the exact filter document, after a keyset cursor.
pub async fn customer_custom_page(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    filter: &serde_json::Value,
    after: &str,
    limit: i64,
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT id,custom AS "custom!" FROM customers WHERE tenant=$1 AND custom @> $2 AND id>$3 ORDER BY id LIMIT $4"#, tenant, filter, after, limit)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.id, r.custom))
        .collect())
}

/// Whether any customer of the shop still stores values of the type.
pub async fn customer_type_in_use(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    type_id: &str,
) -> veyndo_core::Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM customers WHERE tenant=$1 AND custom @> jsonb_build_object('type',$2::text)) AS "used!""#, tenant, type_id)
        .fetch_one(conn)
        .await?)
}
