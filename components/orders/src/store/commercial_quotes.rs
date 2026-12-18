//! Tenant-scoped immutable offer publications, quotes and replayable agreement receipts.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, conflict};

pub struct StoredLock {
    pub compiled_digest: String,
    pub model_lock: Value,
}

/// NULL locks belong to historical unverified releases and cannot create new agreements.
pub async fn model(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    version: Option<&str>,
) -> Result<Option<StoredLock>> {
    Ok(sqlx::query_as!(StoredLock,
        r#"SELECT compiled_digest, model_lock AS "model_lock!" FROM business_model_definitions
           WHERE tenant=$1 AND model_id=$2 AND ($3::text IS NULL OR version=$3) AND model_lock IS NOT NULL
           ORDER BY created_at DESC, version DESC LIMIT 1"#,tenant,id,version).fetch_optional(tx).await?)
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

pub async fn listed(tx: &mut PgConnection, tenant: &str, model_id: &str) -> Result<Vec<Offer>> {
    Ok(sqlx::query_as!(
        Offer,
        r#"SELECT DISTINCT ON (offer_id) digest, terms FROM business_model_offers
       WHERE tenant=$1 AND model_id=$2 ORDER BY offer_id, version DESC LIMIT 100"#,
        tenant,
        model_id
    )
    .fetch_all(tx)
    .await?)
}
