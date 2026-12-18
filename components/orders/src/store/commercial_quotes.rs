//! Tenant-scoped immutable offer publications, quotes and replayable agreement receipts.
use semver::{Version, VersionReq};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::{Result, conflict};

pub struct StoredLock {
    pub compiled_digest: String,
    pub model_lock: Value,
}

pub struct PublishedModel {
    pub model_id: String,
    pub version: String,
    pub compiled_digest: String,
}

/// Import order and lexicographic sorting cannot choose a model release. A
/// historical import must never implicitly downgrade a live model.
fn newest(rows: Vec<PublishedModel>) -> Result<Vec<PublishedModel>> {
    let mut models = BTreeMap::<String, (Version, PublishedModel)>::new();
    for row in rows {
        let version = Version::parse(&row.version)
            .map_err(|_| conflict("Invalid published model version"))?;
        // Match ModelRegistry::resolve("*"). A prerelease requires an explicit pin.
        if !VersionReq::STAR.matches(&version) {
            continue;
        }
        if models
            .get(&row.model_id)
            .is_none_or(|(current, _)| version > *current)
        {
            models.insert(row.model_id.clone(), (version, row));
        }
    }
    Ok(models.into_values().map(|(_, row)| row).collect())
}

/// Only published, verified releases are candidates for the storefront.
pub async fn current_models(
    tx: &mut PgConnection,
    tenant: &str,
    id: Option<&str>,
) -> Result<Vec<PublishedModel>> {
    newest(
        sqlx::query_as!(
            PublishedModel,
            r#"SELECT model_id, version, compiled_digest FROM business_model_definitions
           WHERE tenant=$1 AND ($2::text IS NULL OR model_id=$2) AND model_lock IS NOT NULL"#,
            tenant,
            id
        )
        .fetch_all(tx)
        .await?,
    )
}

/// An explicitly pinned version always wins for historical offers and agreements.
pub async fn model(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    version: Option<&str>,
) -> Result<Option<StoredLock>> {
    let current;
    let version = if let Some(version) = version {
        version
    } else {
        let Some(row) = current_models(tx, tenant, Some(id)).await?.pop() else {
            return Ok(None);
        };
        current = row.version;
        &current
    };
    Ok(sqlx::query_as!(
        StoredLock,
        r#"SELECT compiled_digest, model_lock AS "model_lock!" FROM business_model_definitions
           WHERE tenant=$1 AND model_id=$2 AND version=$3 AND model_lock IS NOT NULL"#,
        tenant,
        id,
        version
    )
    .fetch_optional(tx)
    .await?)
}

pub struct Offer {
    pub digest: String,
    pub terms: Value,
}

pub async fn offer(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    version: i64,
) -> Result<Option<Offer>> {
    Ok(sqlx::query_as!(Offer,"SELECT digest, terms FROM business_model_offers WHERE tenant=$1 AND offer_id=$2 AND version=$3",tenant,id,version).fetch_optional(tx).await?)
}

pub async fn publish_offer(
    tx: &mut PgConnection,
    tenant: &str,
    release: &crate::domain::commercial_quotes::OfferVersion,
    digest: &str,
    terms: &Value,
) -> Result<()> {
    let version = i64::from(release.offer_version);
    let count=sqlx::query!(r#"INSERT INTO business_model_offers(tenant,offer_id,version,model_id,model_version,digest,terms)
           VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (tenant,offer_id,version) DO NOTHING"#,
        tenant,release.offer_id,version,release.model_id,release.model_version,digest,terms)
        .execute(&mut *tx).await?.rows_affected();
    if count == 0
        && offer(tx, tenant, &release.offer_id, version)
            .await?
            .is_none_or(|o| o.digest != digest || o.terms != *terms)
    {
        return Err(conflict(
            "Offer version already exists with different terms",
        ));
    }
    Ok(())
}

pub struct Quote {
    pub quote_id: String,
    pub digest: String,
    pub terms: Value,
    pub expires_at: i64,
}

pub async fn now(tx: &mut PgConnection) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT floor(extract(epoch from clock_timestamp()))::bigint AS "now!""#
    )
    .fetch_one(tx)
    .await?)
}

pub async fn save_quote(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    release: &crate::domain::commercial_quotes::OfferVersion,
    q: &Quote,
) -> Result<()> {
    sqlx::query!(r#"INSERT INTO business_model_quotes(tenant,quote_id,offer_id,offer_version,actor,expires_at,digest,terms)
       VALUES($1,$2,$3,$4,$5,$6,$7,$8)"#,tenant,q.quote_id,release.offer_id,i64::from(release.offer_version),actor,q.expires_at,q.digest,q.terms)
       .execute(tx).await?;
    Ok(())
}

pub async fn lock_quote(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    id: &str,
) -> Result<Quote> {
    sqlx::query_as!(
        Quote,
        r#"SELECT quote_id, digest, terms, expires_at FROM business_model_quotes
        WHERE tenant=$1 AND quote_id=$2 AND actor=$3 FOR UPDATE"#,
        tenant,
        id,
        actor
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| conflict("Unknown quote for this actor"))
}

pub async fn replay(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    id: &str,
    key: &str,
) -> Result<Option<Value>> {
    let old = sqlx::query!(
        r#"SELECT quote_id, replay_key, receipt FROM business_model_acceptances
         WHERE tenant=$1 AND actor=$2 AND (quote_id=$3 OR replay_key=$4)"#,
        tenant,
        actor,
        id,
        key
    )
    .fetch_optional(tx)
    .await?;
    match old {
        Some(row) if row.quote_id == id && row.replay_key == key => Ok(Some(row.receipt)),
        Some(_) => Err(conflict("Already accepted or reused idempotency key")),
        None => Ok(None),
    }
}

pub async fn acceptance(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT receipt FROM business_model_acceptances WHERE tenant=$1 AND agreement_id=$2",
        tenant,
        agreement
    )
    .fetch_optional(tx)
    .await?)
}

/// Last write after reservation. A concurrent duplicate key or expired quote rolls back all effects.
pub async fn accept(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    id: &str,
    key: &str,
    agreement: &str,
    receipt: &Value,
) -> Result<()> {
    let count=sqlx::query!(r#"INSERT INTO business_model_acceptances(tenant,quote_id,agreement_id,actor,replay_key,receipt)
          SELECT tenant,quote_id,$5,actor,$4,$6 FROM business_model_quotes
          WHERE tenant=$1 AND actor=$2 AND quote_id=$3 AND expires_at>extract(epoch from clock_timestamp())
          ON CONFLICT DO NOTHING"#,tenant,actor,id,key,agreement,receipt).execute(tx).await?.rows_affected();
    if count != 1 {
        return Err(conflict("Quote expired or already accepted"));
    }
    Ok(())
}

pub async fn listed(
    tx: &mut PgConnection,
    tenant: &str,
    model_id: &str,
    model_version: &str,
    digest: &str,
) -> Result<Vec<Offer>> {
    Ok(sqlx::query_as!(
        Offer,
        r#"SELECT DISTINCT ON (offer_id) digest, terms FROM business_model_offers
       WHERE tenant=$1 AND model_id=$2 AND model_version=$3 AND terms #>> '{offer,compiledDigest}'=$4
       ORDER BY offer_id, version DESC LIMIT 100"#,
        tenant,
        model_id,
        model_version,
        digest
    )
    .fetch_all(tx)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::{PublishedModel, newest};
    #[test]
    fn backfilled_versions_never_downgrade_live_models() {
        let model = |id: &str, version: &str| PublishedModel {
            model_id: id.into(),
            version: version.into(),
            compiled_digest: format!("{id}@{version}"),
        };
        let latest = newest(vec![
            model("a", "1.10.0"),
            model("b", "2.1.0"),
            model("a", "1.10.0-rc.2"),
            model("a", "1.9.9"),
            model("b", "1.0.0"),
            model("b", "3.0.0-rc.1"),
            model("preview", "1.0.0-rc.1"),
        ])
        .unwrap();
        assert_eq!(latest.len(), 2);
        assert_eq!(latest[0].compiled_digest, "a@1.10.0");
        assert_eq!(latest[1].compiled_digest, "b@2.1.0");
        assert!(newest(vec![model("a", "broken")]).is_err());
    }
}
