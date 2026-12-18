//! Compare-and-swap storefront deployments. An immutable approval points to a single candidate generation.
use crate::types::experiences::{Artifact, Review};
use sqlx::PgConnection;
use veyndo_core::{Error, Result, StatusCode, conflict, uid};

pub async fn preview(
    tx: &mut PgConnection,
    tenant: &str,
    author: &str,
    art: &Artifact,
) -> Result<String> {
    art.check()?;
    let revision = uid();
    sqlx::query!("INSERT INTO experience_revisions(tenant,profile_id,revision,artifact_digest,model_digest,html,metadata,author) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        tenant,art.profile_id,revision,art.artifact_digest,art.model_digest,art.html,art.metadata,author)
        .execute(tx).await?;
    Ok(revision)
}

pub async fn artifact(tx: &mut PgConnection, tenant: &str, revision: &str) -> Result<Artifact> {
    let art=sqlx::query_as!(Artifact,"SELECT profile_id,artifact_digest,model_digest,html,metadata FROM experience_revisions WHERE tenant=$1 AND revision=$2",
        tenant,revision).fetch_optional(tx).await?.ok_or(Error(StatusCode::NOT_FOUND,"Unknown preview".into()))?;
    art.check()?;
    Ok(art)
}

pub async fn active(
    tx: &mut PgConnection,
    tenant: &str,
    profile: &str,
) -> Result<Option<Artifact>> {
    let revision=sqlx::query_scalar!("SELECT revision FROM experience_deployments WHERE tenant=$1 AND profile_id=$2 AND environment='storefront' ORDER BY generation DESC LIMIT 1",tenant,profile).fetch_optional(&mut *tx).await?;
    match revision {
        Some(id) => Ok(Some(artifact(tx, tenant, &id).await?)),
        None => Ok(None),
    }
}

pub async fn review(
    tx: &mut PgConnection,
    tenant: &str,
    revision: &str,
    art: &Artifact,
) -> Result<Review> {
    let previous=sqlx::query!("SELECT d.generation,r.artifact_digest FROM experience_deployments d JOIN experience_revisions r ON r.tenant=d.tenant AND r.profile_id=d.profile_id AND r.revision=d.revision WHERE d.tenant=$1 AND d.profile_id=$2 AND d.environment='storefront' ORDER BY d.generation DESC LIMIT 1",
        tenant,art.profile_id).fetch_optional(&mut *tx).await?;
    let rollback=sqlx::query_scalar!("SELECT revision FROM experience_deployments WHERE tenant=$1 AND profile_id=$2 AND environment='storefront' AND revision=$3 LIMIT 1",
        tenant,art.profile_id,revision).fetch_optional(tx).await?.is_some();
    Ok(Review::new(
        tenant,
        revision,
        art,
        previous.map(|r| (r.generation, r.artifact_digest)),
        rollback,
    ))
}

pub async fn approve(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    r: &Review,
) -> Result<String> {
    let id = uid();
    sqlx::query!("INSERT INTO experience_approvals(tenant,profile_id,revision,id,actor,environment,diff_digest,generation,rollback) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        tenant,r.profile_id,r.revision,id,actor,r.environment,r.diff_digest,r.generation,r.rollback).execute(tx).await?;
    Ok(id)
}

/// Both first publication and rollback contend on the same unique next generation.
/// Expiry and actor are checked in the inserting statement. No approval is reusable.
pub async fn deploy(
    tx: &mut PgConnection,
    tenant: &str,
    actor: &str,
    r: &Review,
    id: &str,
) -> Result<()> {
    let n=sqlx::query!("INSERT INTO experience_deployments(tenant,profile_id,environment,generation,revision,approval_id)
        SELECT tenant,profile_id,environment,generation,revision,id FROM experience_approvals
        WHERE tenant=$1 AND profile_id=$2 AND revision=$3 AND id=$4 AND actor=$5 AND environment=$6
        AND diff_digest=$7 AND generation=$8 AND rollback=$9 AND expires_at>clock_timestamp()
        ON CONFLICT DO NOTHING",tenant,r.profile_id,r.revision,id,actor,r.environment,r.diff_digest,r.generation,r.rollback)
        .execute(tx).await?.rows_affected();
    if n != 1 {
        return Err(conflict("Stale deployment or invalid operator approval"));
    }
    Ok(())
}
