//! Keyset pages of customers for bulk exports: explicit columns (never credentials) as one JSON document per row, ordered by id, optionally narrowed by a custom-field containment document. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One exported row: its id (the keyset cursor) and its document.
pub struct Exported {
    pub id: String,
    pub doc: Value,
}

/// Customers after `after`, at most `limit`.
pub async fn customers(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
    custom: Option<&Value>,
) -> Result<Vec<Exported>> {
    Ok(sqlx::query_as!(
        Exported,
        r#"SELECT id AS "id!",jsonb_build_object('id',id,'customerNumber',customer_number,'email',email,'company',company,'group',group_name,'profile',profile,'active',active,'salesChannelId',sales_channel_id,'languageId',language_id,'createdAt',created_at,'lastLogin',last_login,'revision',revision,'custom',custom) AS "doc!" FROM customers WHERE tenant=$1 AND id>$2 AND ($4::jsonb IS NULL OR custom @> $4) ORDER BY id LIMIT $3"#,
        tenant,
        after,
        limit,
        custom
    )
    .fetch_all(conn)
    .await?)
}
