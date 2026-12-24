//! The stored reviews of App Studio builds. Every run adds a row; for the release one row of each role for exactly
//! the digest in question counts: the latest one, unless a model objected and no model has judged since.
use crate::domain::release_review::Judge;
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

/// The review that counts for a role. Fixed rules cannot answer an objection they were unable to raise, so a model's
/// objection stands until a model judges the same digest again or the instruction of the role changes.
pub fn standing(reviews: &[Review], role: &str) -> Option<Review> {
    let of_role = || reviews.iter().filter(|r| r.role == role);
    let latest = of_role().next()?;
    let objection = of_role()
        .find(|r| r.judged_by == Judge::Model.name())
        .filter(|r| {
            r.outcome == "failed"
                && latest.outcome != "failed"
                && r.instruction_sha256 == latest.instruction_sha256
        });
    Some(objection.unwrap_or(latest).clone())
}

/// The latest review of each role for a digest, one with a model and one without, newest first.
pub async fn latest(conn: &mut PgConnection, t: &str, digest: &str) -> Result<Vec<Review>> {
    Ok(sqlx::query_as!(
        Review,
        r#"
        SELECT id AS "id!", build_digest AS "build_digest!", role AS "role!", outcome AS "outcome!",
               judged_by AS "judged_by!", reviewer AS "reviewer!", author AS "author!",
               instruction AS "instruction!", instruction_sha256 AS "instruction_sha256!",
               findings AS "findings!", evidence AS "evidence!", requested_by AS "requested_by!",
               created_at::text AS "created_at!"
        FROM (
            SELECT DISTINCT ON (role, judged_by = 'model') *
            FROM public.developer_reviews
            WHERE tenant = $1 AND build_digest = $2
            ORDER BY role, judged_by = 'model', created_at DESC, id DESC
        ) run
        ORDER BY created_at DESC, id DESC
        "#,
        t,
        digest
    )
    .fetch_all(conn)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::{Review, standing};
    use serde_json::json;

    /// Reviews of one role, newest first.
    fn runs(rows: &[(&str, &str, &str)]) -> Vec<Review> {
        rows.iter()
            .enumerate()
            .map(|(n, (judge, outcome, instruction))| Review {
                id: n.to_string(),
                build_digest: "d".into(),
                role: "economics".into(),
                outcome: (*outcome).into(),
                judged_by: (*judge).into(),
                reviewer: String::new(),
                author: String::new(),
                instruction: String::new(),
                instruction_sha256: (*instruction).into(),
                findings: json!([]),
                evidence: json!({}),
                requested_by: String::new(),
                created_at: String::new(),
            })
            .collect()
    }

    #[test]
    fn an_objection_of_a_model_stands_until_a_model_judges_again() {
        let stands = |rows: &[(&str, &str, &str)]| standing(&runs(rows), "economics").unwrap().id;
        assert_eq!(
            stands(&[("rules", "passed", "a"), ("model", "failed", "a")]),
            "1"
        );
        assert_eq!(
            stands(&[("rules", "failed", "a"), ("model", "failed", "a")]),
            "0"
        );
        assert_eq!(
            stands(&[("rules", "passed", "a"), ("model", "passed", "a")]),
            "0"
        );
        assert_eq!(
            stands(&[("model", "passed", "a"), ("rules", "passed", "a")]),
            "0"
        );
        // A judgement by an earlier instruction proves nothing in either direction.
        assert_eq!(
            stands(&[("rules", "passed", "b"), ("model", "failed", "a")]),
            "0"
        );
        assert!(standing(&runs(&[("rules", "passed", "a")]), "security").is_none());
    }
}
