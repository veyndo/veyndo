//! Custom field values of carts and their line items (`custom`, checkout/0013): locked read, write that leaves the cart revision unchanged, exact filter pages and type usage. Columns checked at compile time.

/// The custom value document of one cart, locked for update: none when the cart does not exist, `Some(None)` when it has no custom values.
pub async fn cart_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Option<Option<serde_json::Value>>> {
    Ok(sqlx::query_scalar!(
        "SELECT custom FROM carts WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Replaces (or with `None` removes) the custom value document of one cart; its own revision and content stay unchanged.
pub async fn set_cart_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
    custom: Option<&serde_json::Value>,
) -> veyndo_core::Result<()> {
    sqlx::query!(
        "UPDATE carts SET custom=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        custom
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One page of cart ids whose custom values contain the exact filter document, after a keyset cursor.
pub async fn cart_custom_page(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    filter: &serde_json::Value,
    after: &str,
    limit: i64,
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT id,custom AS "custom!" FROM carts WHERE tenant=$1 AND custom @> $2 AND id>$3 ORDER BY id LIMIT $4"#, tenant, filter, after, limit)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.id, r.custom))
        .collect())
}

/// Whether any cart of the shop still stores values of the type.
pub async fn cart_type_in_use(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    type_id: &str,
) -> veyndo_core::Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM carts WHERE tenant=$1 AND custom @> jsonb_build_object('type',$2::text)) AS "used!""#, tenant, type_id)
        .fetch_one(conn)
        .await?)
}

/// The product ids of a cart's items, the keys line-item custom values may use.
pub async fn cart_line_items(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Vec<String>> {
    Ok(sqlx::query_scalar!(r#"SELECT i->>'id' AS "id!" FROM carts c CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN jsonb_typeof(c.data->'items')='array' THEN c.data->'items' ELSE '[]'::jsonb END) i WHERE c.tenant=$1 AND c.id=$2 AND i->>'id' IS NOT NULL"#, tenant, id)
        .fetch_all(conn)
        .await?)
}
