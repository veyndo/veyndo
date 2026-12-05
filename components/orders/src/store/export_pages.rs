//! Keyset pages of orders for bulk exports: the order document with its id, cart and custom fields, ordered by id, optionally narrowed by a custom-field containment document. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One exported row: its id (the keyset cursor) and its document.
pub struct Exported {
    pub id: String,
    pub doc: Value,
}

/// Orders after `after`, at most `limit`.
pub async fn orders(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
    custom: Option<&Value>,
) -> Result<Vec<Exported>> {
    Ok(sqlx::query_as!(
        Exported,
        r#"SELECT id,jsonb_build_object('id',id,'cartId',cart_id,'createdAt',created_at,'order',data,'custom',custom) AS "doc!" FROM orders WHERE tenant=$1 AND id>$2 AND ($4::jsonb IS NULL OR custom @> $4) ORDER BY id LIMIT $3"#,
        tenant,
        after,
        limit,
        custom
    )
    .fetch_all(conn)
    .await?)
}
