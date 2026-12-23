//! Stored page media: shop-bound images for designed pages, listed without their bytes.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// One stored image without its bytes.
pub struct Listed {
    pub id: String,
    pub filename: String,
    pub mime: String,
    pub digest: String,
    pub bytes: i32,
}
/// One image with its bytes for delivery.
pub struct Delivered {
    pub mime: String,
    pub content: Vec<u8>,
}

/// One image without its bytes, for object delivery.
pub struct DeliveredObject {
    pub mime: String,
    pub digest: String,
    pub object_key: Option<String>,
}

/// The object copies of a shop's files.
pub async fn object_keys(a: &State, tenant: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT object_key AS "key!" FROM page_media WHERE tenant=$1 AND object_key IS NOT NULL ORDER BY 1"#,
        tenant
    )
    .fetch_all(&a.db)
    .await?)
}

/// The newest images of a shop, without content.
pub async fn list(a: &State, tenant: &str, limit: i64) -> Result<Vec<Listed>> {
    Ok(sqlx::query_as!(Listed, r#"SELECT id,filename,mime,digest,octet_length(content) AS "bytes!" FROM page_media WHERE tenant=$1 ORDER BY created_at DESC, id LIMIT $2"#, tenant, limit)
        .fetch_all(&a.db)
        .await?)
}
/// How many images a shop holds; the caller has locked the shop's media.
pub async fn count(c: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM page_media WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(c)
    .await?)
}
/// Serializes uploads of one shop so its image limit holds under concurrency.
pub async fn lock(c: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,951))",
        tenant
    )
    .execute(c)
    .await?;
    Ok(())
}
pub async fn insert(
    c: &mut PgConnection,
    tenant: &str,
    id: &str,
    (filename, mime, content): (&str, &str, &[u8]),
    digest: &str,
    actor: Option<&str>,
) -> Result<()> {
    sqlx::query!("INSERT INTO page_media(tenant,id,filename,mime,content,digest,created_by) VALUES($1,$2,$3,$4,$5,$6,$7)",
        tenant, id, filename, mime, content, digest, actor)
        .execute(c)
        .await?;
    Ok(())
}
/// An image for delivery.
pub async fn delivered(a: &State, tenant: &str, id: &str) -> Result<Option<Delivered>> {
    Ok(sqlx::query_as!(
        Delivered,
        "SELECT mime,content FROM page_media WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?)
}
/// An image for object delivery, without its bytes.
pub async fn delivered_object(
    a: &State,
    tenant: &str,
    id: &str,
) -> Result<Option<DeliveredObject>> {
    Ok(sqlx::query_as!(
        DeliveredObject,
        "SELECT mime,digest,object_key FROM page_media WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?)
}
/// Records the object copy of an image whose content still has `digest`.
pub async fn set_object_key(
    a: &State,
    tenant: &str,
    id: &str,
    digest: &str,
    key: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE page_media SET object_key=$4 WHERE tenant=$1 AND id=$2 AND digest=$3",
        tenant,
        id,
        digest,
        key
    )
    .execute(&a.db)
    .await?;
    Ok(())
}
/// Every image of a shop as a release unit (identity and digest, never the bytes).
pub async fn snapshot(c: &mut PgConnection, tenant: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar!(r#"SELECT jsonb_build_object('id',id,'filename',filename,'mime',mime,'digest',digest) AS "data!" FROM page_media WHERE tenant=$1 ORDER BY id"#, tenant)
        .fetch_all(c)
        .await?)
}
/// Copies one staged image into the live shop; an existing identical image stays.
pub async fn publish(c: &mut PgConnection, live: &str, stage: &str, id: &str) -> Result<()> {
    sqlx::query!("INSERT INTO page_media(tenant,id,filename,mime,content,digest,created_by) SELECT $1,id,filename,mime,content,digest,created_by FROM page_media WHERE tenant=$2 AND id=$3 ON CONFLICT(tenant,id) DO NOTHING",
        live, stage, id)
        .execute(c)
        .await?;
    Ok(())
}
/// Whether the live shop holds an image.
pub async fn exists(c: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM page_media WHERE tenant=$1 AND id=$2) AS "found!""#,
        tenant,
        id
    )
    .fetch_one(c)
    .await?)
}
