//! The stored reviews of App Studio builds. Every run adds a row; for the release only the latest row of each role
//! for exactly the digest in question counts.
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One stored review run.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub build_digest: String,
    pub role: String,
    pub outcome: String,
    pub judged_by: String,
    pub reviewer: String,
    pub author: String,
    pub instruction: String,
    pub instruction_sha256: String,
    pub findings: Value,
    pub evidence: Value,
    pub requested_by: String,
    pub created_at: String,
}

/// A build as its reviews need it.
pub struct Reviewed {
    pub id: String,
    pub app: String,
    pub version: String,
    pub digest: String,
    pub manifest: Value,
    pub origin: Option<String>,
    pub provider: String,
    pub model: Option<String>,
    pub parent_digest: Option<String>,
    pub prompt: String,
}

/// The build a review is asked for.
pub async fn build(conn: &mut PgConnection, t: &str, id: &str) -> Result<Option<Reviewed>> {
    Ok(sqlx::query_as!(
        Reviewed,
        "SELECT id,app,version,digest,manifest,origin,provider,model,parent_digest,prompt FROM developer_builds WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// The build of this shop with exactly this digest, if App Studio stored one.
pub async fn build_with_digest(
    conn: &mut PgConnection,
    t: &str,
    digest: &str,
) -> Result<Option<Reviewed>> {
    Ok(sqlx::query_as!(
        Reviewed,
        "SELECT id,app,version,digest,manifest,origin,provider,model,parent_digest,prompt FROM developer_builds WHERE tenant=$1 AND digest=$2 ORDER BY created_at LIMIT 1",
        t,
        digest
    )
    .fetch_optional(conn)
    .await?)
}

/// Adds one review run of a build.
pub async fn insert(conn: &mut PgConnection, t: &str, b: &Reviewed, r: &Review) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.developer_reviews (
            tenant, id, build_id, build_digest, app, role, outcome, judged_by, reviewer, author,
            instruction, instruction_sha256, findings, evidence, requested_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        "#,
        t,
        r.id,
        b.id,
        r.build_digest,
        b.app,
        r.role,
        r.outcome,
        r.judged_by,
        r.reviewer,
        r.author,
        r.instruction,
        r.instruction_sha256,
        r.findings,
        r.evidence,
        r.requested_by
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// How many finished runs a role has for a digest.
pub async fn finished(conn: &mut PgConnection, t: &str, digest: &str, role: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM public.developer_reviews WHERE tenant=$1 AND build_digest=$2 AND role=$3"#,
        t,
        digest,
        role
    )
    .fetch_one(conn)
    .await?)
}

/// The definition an app is installed with, whether it is active or not.
pub async fn installed(conn: &mut PgConnection, t: &str, app: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT manifest FROM app_packages WHERE tenant=$1 AND id=$2",
        t,
        app
    )
    .fetch_optional(conn)
    .await?)
}

/// Whether App Studio stored any version of an app, archived ones included.
pub async fn has_builds(conn: &mut PgConnection, t: &str, app: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM developer_builds WHERE tenant=$1 AND app=$2) AS "found!""#,
        t,
        app
    )
    .fetch_one(conn)
    .await?)
}

/// The models that wrote any version of an app: none of them may judge it.
pub async fn authors(conn: &mut PgConnection, t: &str, app: &str) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT provider, model AS "model!" FROM developer_builds WHERE tenant=$1 AND app=$2 AND model IS NOT NULL"#,
        t,
        app
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|row| (row.provider, row.model))
    .collect())
}

/// The latest review of each role for a digest.
pub async fn latest(conn: &mut PgConnection, t: &str, digest: &str) -> Result<Vec<Review>> {
    Ok(sqlx::query_as!(
        Review,
        r#"
        SELECT DISTINCT ON (role)
               id, build_digest, role, outcome, judged_by, reviewer, author, instruction,
               instruction_sha256, findings, evidence, requested_by, created_at::text AS "created_at!"
        FROM public.developer_reviews
        WHERE tenant = $1 AND build_digest = $2
        ORDER BY role, created_at DESC, id DESC
        "#,
        t,
        digest
    )
    .fetch_all(conn)
    .await?)
}
