//! SQL of the businesses a shop took over: the signed head of each and the values of its units, which lie beside those of the release manifests under their digests.
use super::staging_documents::Tx;
use serde_json::Value;
use veyndo_core::Result;

/// A business as its publisher signed it. `head` is the canonical text `digest` was taken of.
#[derive(Clone, Debug)]
pub struct Origin {
    pub publisher: String,
    pub name: String,
    pub version: String,
    pub digest: String,
    pub head: String,
    pub signature: Value,
}

/// Every business the shop took over.
pub async fn list(tx: &mut Tx<'_>, t: &str) -> Result<Vec<Origin>> {
    Ok(sqlx::query_as!(
        Origin,
        "SELECT publisher,name,version,digest,head,signature FROM business_origins WHERE tenant=$1 ORDER BY publisher,name",
        t
    )
    .fetch_all(&mut **tx)
    .await?)
}

/// Keeps where a business came from; another version of it takes the place of the one before.
pub async fn keep(tx: &mut Tx<'_>, t: &str, origin: &Origin, actor: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO business_origins(tenant,publisher,name,version,digest,head,signature,actor) VALUES($1,$2,$3,$4,$5,$6,$7,$8)
         ON CONFLICT(tenant,publisher,name) DO UPDATE SET version=excluded.version,digest=excluded.digest,head=excluded.head,signature=excluded.signature,actor=excluded.actor,created_at=now()",
        t,
        origin.publisher,
        origin.name,
        origin.version,
        origin.digest,
        origin.head,
        origin.signature,
        actor
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets where a business came from; what it brought stays.
pub async fn remove(tx: &mut Tx<'_>, t: &str, publisher: &str, name: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM business_origins WHERE tenant=$1 AND publisher=$2 AND name=$3",
        t,
        publisher,
        name
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Copies the values with these digests from one shop to another that takes the same business over.
pub async fn copy_values(tx: &mut Tx<'_>, from: &str, to: &str, digests: &[String]) -> Result<()> {
    sqlx::query!(
        "INSERT INTO release_unit_values(tenant,digest,value) SELECT $2,digest,value FROM release_unit_values WHERE tenant=$1 AND digest=ANY($3) ON CONFLICT DO NOTHING",
        from,
        to,
        digests
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}
