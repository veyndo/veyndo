//! The custom types of a shop (`custom_types`): list, read, create, compatible update under revision CAS and delete. The definition was validated by `custom_fields` before it reaches this store. Columns checked at compile time.
use crate::custom_fields::Definition;
use crate::{Result, bad};
use serde_json::Value;
use sqlx::PgConnection;

/// A stored custom type.
pub struct Row {
    pub id: String,
    pub resources: Vec<String>,
    pub definition: Value,
    pub source: String,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// The shop's types, by id; with `resource` only those that apply to it.
pub async fn list(
    conn: &mut PgConnection,
    tenant: &str,
    resource: Option<&str>,
) -> Result<Vec<Row>> {
    Ok(sqlx::query_as!(
        Row,
        r#"SELECT id,resources,definition,source,revision,created_at::text AS "created_at!",updated_at::text AS "updated_at!" FROM custom_types WHERE tenant=$1 AND ($2::text IS NULL OR $2=ANY(resources)) ORDER BY id LIMIT 100"#,
        tenant,
        resource
    )
    .fetch_all(conn)
    .await?)
}

/// One type of the shop.
pub async fn get(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<Row>> {
    Ok(sqlx::query_as!(
        Row,
        r#"SELECT id,resources,definition,source,revision,created_at::text AS "created_at!",updated_at::text AS "updated_at!" FROM custom_types WHERE tenant=$1 AND id=$2"#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Serializes type changes of one shop for the rest of the transaction.
pub async fn lock(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('custom_types:'||$1,0))",
        tenant
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// How many types the shop holds.
pub async fn count(conn: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM custom_types WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(conn)
    .await?)
}

/// A new type.
pub struct New<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub resources: &'a [String],
    pub definition: &'a Value,
    pub source: &'a str,
    pub created_by: Option<&'a str>,
}

/// Stores a new type; false when the id is taken.
pub async fn insert(conn: &mut PgConnection, t: New<'_>) -> Result<bool> {
    Ok(sqlx::query!(
        "INSERT INTO custom_types(tenant,id,resources,definition,source,created_by) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
        t.tenant,
        t.id,
        t.resources,
        t.definition,
        t.source,
        t.created_by
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// Replaces a type at the expected revision; the new revision, or none on a stale revision.
pub async fn update(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    resources: &[String],
    definition: &Value,
    revision: i64,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "UPDATE custom_types SET resources=$3,definition=$4,revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 AND revision=$5 RETURNING revision",
        tenant,
        id,
        resources,
        definition,
        revision
    )
    .fetch_optional(conn)
    .await?)
}

/// Deletes a type at the expected revision; false on a stale revision or a missing type.
pub async fn delete(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    revision: i64,
) -> Result<bool> {
    Ok(sqlx::query!(
        "DELETE FROM custom_types WHERE tenant=$1 AND id=$2 AND revision=$3",
        tenant,
        id,
        revision
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// Admits an exact custom filter (`[{"field","value"}]` on indexed fields of one stored type that
/// applies to `resource`) and returns its containment document for `custom @> $doc`.
pub async fn admit_filter(
    conn: &mut PgConnection,
    tenant: &str,
    resource: &str,
    type_id: &str,
    filter: &str,
) -> Result<Value> {
    if filter.len() > 4000 {
        return Err(bad("Custom filter too long"));
    }
    let row = get(conn, tenant, type_id)
        .await?
        .ok_or(bad("Unknown custom type"))?;
    let d: Definition =
        serde_json::from_value(row.definition).map_err(|_| bad("Stored type unreadable"))?;
    if !d.applies(resource) {
        return Err(bad(format!(
            "Custom type {type_id} does not apply to {resource}"
        )));
    }
    let predicates: Value =
        serde_json::from_str(filter).map_err(|_| bad("Invalid custom filter"))?;
    d.filter(&predicates).map_err(bad)
}
