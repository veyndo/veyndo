//! SQL of release manifests: the history of what a live shop consisted of, and the content of its units once per digest.
use super::staging_documents::Tx;
use veyndo_core::Result;

/// A stored manifest: `document` is the canonical text `digest` was taken of.
pub struct Stored {
    pub id: String,
    pub position: i64,
    pub origin: String,
    pub digest: String,
    pub document: String,
    pub created_at: String,
    pub actor: String,
}

/// The newest manifest of the shop.
pub async fn latest(tx: &mut Tx<'_>, t: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as!(Stored, r#"SELECT id,"position",origin,digest,document,actor,created_at::text AS "created_at!" FROM release_manifests WHERE tenant=$1 ORDER BY "position" DESC LIMIT 1"#, t).fetch_optional(&mut **tx).await?)
}

/// One manifest of the shop.
pub async fn manifest(tx: &mut Tx<'_>, t: &str, id: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as!(Stored, r#"SELECT id,"position",origin,digest,document,actor,created_at::text AS "created_at!" FROM release_manifests WHERE tenant=$1 AND id=$2"#, t, id).fetch_optional(&mut **tx).await?)
}

/// The name of the person behind an actor; the actor itself where it is no person.
pub async fn person(tx: &mut Tx<'_>, actor: &str) -> Result<String> {
    let name = sqlx::query_scalar!("SELECT name FROM merchant_users WHERE id=$1", actor);
    let name = name.fetch_optional(&mut **tx).await?;
    Ok(name.unwrap_or_else(|| actor.to_owned()))
}

/// The sandbox and the reviewed units of a release; a recorded live state has neither.
pub async fn release(
    tx: &mut Tx<'_>,
    t: &str,
    id: &str,
) -> Result<Option<(String, serde_json::Value)>> {
    Ok(sqlx::query!(
        "SELECT environment,selections FROM shop_releases WHERE live_tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(&mut **tx)
    .await?
    .map(|row| (row.environment, row.selections)))
}

/// Keeps the content of units the shop has not stored yet.
pub async fn insert_values(
    tx: &mut Tx<'_>,
    t: &str,
    digests: &[String],
    values: &[String],
) -> Result<()> {
    sqlx::query!("INSERT INTO release_unit_values(tenant,digest,value) SELECT $1,digest,value FROM unnest($2::text[],$3::text[]) AS unit(digest,value) ON CONFLICT DO NOTHING", t, digests, values).execute(&mut **tx).await?;
    Ok(())
}

/// A manifest to append to the history of the shop.
pub struct New<'a> {
    pub id: &'a str,
    pub position: i64,
    pub origin: &'a str,
    pub digest: &'a str,
    pub document: &'a str,
    pub actor: &'a str,
}

pub async fn insert(tx: &mut Tx<'_>, t: &str, manifest: &New<'_>) -> Result<()> {
    sqlx::query!(
        r#"INSERT INTO release_manifests(tenant,id,"position",origin,digest,document,actor) VALUES($1,$2,$3,$4,$5,$6,$7)"#,
        t,
        manifest.id,
        manifest.position,
        manifest.origin,
        manifest.digest,
        manifest.document,
        manifest.actor
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The stored content of units, by digest.
pub async fn values(tx: &mut Tx<'_>, t: &str, digests: &[String]) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT digest,value FROM release_unit_values WHERE tenant=$1 AND digest=ANY($2)",
        t,
        digests
    )
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|row| (row.digest, row.value))
    .collect())
}
