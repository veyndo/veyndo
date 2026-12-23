//! Custom field values of products, variants and categories (`custom` columns, catalog/0013): locked reads, writes that leave the object revision unchanged, exact filter pages and type usage. Columns checked at compile time.

/// The custom value document of one product, locked for update: none when the product does not exist, `Some(None)` when it has no custom values.
pub async fn product_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Option<Option<serde_json::Value>>> {
    Ok(sqlx::query_scalar!(
        "SELECT custom FROM products WHERE tenant=$1 AND id=$2 AND parent_id IS NULL FOR NO KEY UPDATE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Replaces (or with `None` removes) the custom value document of one product; its own revision and content stay unchanged.
pub async fn set_product_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
    custom: Option<&serde_json::Value>,
) -> veyndo_core::Result<()> {
    sqlx::query!(
        "UPDATE products SET custom=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        custom
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One page of product ids whose custom values contain the exact filter document, after a keyset cursor.
pub async fn product_custom_page(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    filter: &serde_json::Value,
    after: &str,
    limit: i64,
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT id,custom AS "custom!" FROM products WHERE tenant=$1 AND custom @> $2 AND id>$3 AND parent_id IS NULL ORDER BY id LIMIT $4"#, tenant, filter, after, limit)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.id, r.custom))
        .collect())
}

/// Whether any product of the shop still stores values of the type.
pub async fn product_type_in_use(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    type_id: &str,
) -> veyndo_core::Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND custom @> jsonb_build_object('type',$2::text)) AS "used!""#, tenant, type_id)
        .fetch_one(conn)
        .await?)
}

/// The custom value document of one variant, locked for update: none when the variant does not exist, `Some(None)` when it has no custom values.
pub async fn variant_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Option<Option<serde_json::Value>>> {
    Ok(sqlx::query_scalar!("SELECT custom FROM products WHERE tenant=$1 AND id=$2 AND parent_id IS NOT NULL FOR NO KEY UPDATE", tenant, id)
        .fetch_optional(conn)
        .await?)
}

/// Replaces (or with `None` removes) the custom value document of one variant; its own revision and content stay unchanged.
pub async fn set_variant_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
    custom: Option<&serde_json::Value>,
) -> veyndo_core::Result<()> {
    sqlx::query!(
        "UPDATE products SET custom=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        custom
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One page of variant ids whose custom values contain the exact filter document, after a keyset cursor.
pub async fn variant_custom_page(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    filter: &serde_json::Value,
    after: &str,
    limit: i64,
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT id,custom AS "custom!" FROM products WHERE tenant=$1 AND custom @> $2 AND id>$3 AND parent_id IS NOT NULL ORDER BY id LIMIT $4"#, tenant, filter, after, limit)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.id, r.custom))
        .collect())
}

/// Whether any variant of the shop still stores values of the type.
pub async fn variant_type_in_use(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    type_id: &str,
) -> veyndo_core::Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND custom @> jsonb_build_object('type',$2::text)) AS "used!""#, tenant, type_id)
        .fetch_one(conn)
        .await?)
}

/// The custom value document of one category, locked for update: none when the category does not exist, `Some(None)` when it has no custom values.
pub async fn category_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
) -> veyndo_core::Result<Option<Option<serde_json::Value>>> {
    Ok(sqlx::query_scalar!(
        "SELECT custom FROM categories WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Replaces (or with `None` removes) the custom value document of one category; its own revision and content stay unchanged.
pub async fn set_category_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    id: &str,
    custom: Option<&serde_json::Value>,
) -> veyndo_core::Result<()> {
    sqlx::query!(
        "UPDATE categories SET custom=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        custom
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One page of category ids whose custom values contain the exact filter document, after a keyset cursor.
pub async fn category_custom_page(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    filter: &serde_json::Value,
    after: &str,
    limit: i64,
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT id,custom AS "custom!" FROM categories WHERE tenant=$1 AND custom @> $2 AND id>$3 ORDER BY id LIMIT $4"#, tenant, filter, after, limit)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.id, r.custom))
        .collect())
}

/// Whether any category of the shop still stores values of the type.
pub async fn category_type_in_use(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    type_id: &str,
) -> veyndo_core::Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM categories WHERE tenant=$1 AND custom @> jsonb_build_object('type',$2::text)) AS "used!""#, tenant, type_id)
        .fetch_one(conn)
        .await?)
}

/// The stored custom values of the given families (roots and their variants), by root product id.
pub async fn family_custom(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    roots: &[String],
) -> veyndo_core::Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(r#"SELECT coalesce(parent_id,id) AS "root!",custom AS "custom!" FROM products WHERE tenant=$1 AND (id=ANY($2) OR parent_id=ANY($2)) AND custom IS NOT NULL"#, tenant, roots)
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(|r| (r.root, r.custom))
        .collect())
}
