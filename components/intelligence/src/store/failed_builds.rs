//! Development attempts that ended without a build: what a shop's next plan may know of them. The brief, the model's
//! answer and the person who asked are never stored; the problem text is scrubbed first.
use crate::domain::knowledge_projection::BuildFacts;
use crate::types::events::BuildFailed;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_cognition::inference::meter::Cost;
use veyndo_core::document::{lenient, view};
use veyndo_core::observability::diagnostics::redact;
use veyndo_core::{Error, Result, State, hash, uid};

/// A shop keeps this many attempts; older ones are removed.
const KEPT: i64 = 100;

/// One attempt that ended without a build.
pub struct Attempt<'a> {
    /// The run it belonged to; an attempt from App Studio has none.
    pub run: Option<&'a str>,
    /// The app it was for, when the request named one.
    pub app: Option<&'a str>,
    pub brief: &'a str,
    pub error: &'a Error,
    pub cost: &'a Cost,
}
/// The machine-readable part of a problem.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Problem {
    #[serde(deserialize_with = "lenient")]
    kind: String,
    #[serde(deserialize_with = "lenient")]
    pointer: Option<String>,
}

/// Records an attempt of a shop, removes its oldest ones and announces it to the knowledge projection.
pub async fn record(a: &State, shop: &str, attempt: &Attempt<'_>) -> Result<()> {
    let id = uid();
    let problem: Problem = view(&attempt.error.problem());
    let detail = redact(&attempt.error.1);
    let pointer = problem.pointer.as_deref().map(redact);
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        "INSERT INTO failed_builds(tenant,id,run_id,app,brief_digest,status,kind,pointer,detail,cost) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        shop,
        id,
        attempt.run,
        attempt.app,
        hash(attempt.brief.trim()),
        i32::from(attempt.error.0.as_u16()),
        problem.kind,
        pointer,
        detail,
        json!(attempt.cost)
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM failed_builds WHERE tenant=$1 AND id IN (SELECT id FROM failed_builds WHERE tenant=$1 ORDER BY created_at DESC,id OFFSET $2)",
        shop,
        KEPT
    )
    .execute(&mut *tx)
    .await?;
    veyndo_core::events::emit(&mut *tx, shop, &BuildFailed { id: &id }).await?;
    tx.commit().await?;
    Ok(())
}

/// A stored attempt.
pub struct FailedBuild {
    pub id: String,
    pub run_id: Option<String>,
    pub app: Option<String>,
    pub brief_digest: String,
    pub status: i32,
    pub kind: String,
    pub pointer: Option<String>,
    pub detail: Option<String>,
    pub cost: Value,
}
impl FailedBuild {
    /// The attempt as its projection reads it.
    pub fn facts(&self, repeated: usize) -> BuildFacts<'_> {
        BuildFacts {
            id: &self.id,
            run: self.run_id.as_deref(),
            app: self.app.as_deref(),
            status: self.status,
            kind: &self.kind,
            pointer: self.pointer.as_deref(),
            detail: self.detail.as_deref(),
            cost: &self.cost,
            repeated,
        }
    }
}
/// One attempt of a shop, or its latest ones.
pub async fn list(
    c: &mut PgConnection,
    shop: &str,
    only: Option<&str>,
    limit: i64,
) -> Result<Vec<FailedBuild>> {
    Ok(sqlx::query_as!(
        FailedBuild,
        "SELECT id,run_id,app,brief_digest,status,kind,pointer,detail,cost FROM failed_builds WHERE tenant=$1 AND ($2::text IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT $3",
        shop,
        only,
        limit
    )
    .fetch_all(c)
    .await?)
}
