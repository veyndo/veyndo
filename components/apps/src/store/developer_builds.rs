//! The developer builds of a shop: the latest app versions a generation must not repeat.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{Result, State};

/// The 30 latest builds as `{app, version}`.
pub async fn recent(a: &State, t: &str) -> Result<Value> {
    let rows = sqlx::query!(
        "SELECT app,version FROM developer_builds WHERE tenant=$1 ORDER BY created_at DESC LIMIT 30",
        t
    )
    .fetch_all(&a.db)
    .await?;
    Ok(json!(
        rows.iter()
            .map(|r| json!({"app":r.app,"version":r.version}))
            .collect::<Vec<_>>()
    ))
}

/// A stored build as a run names it.
pub struct SavedBuild {
    pub id: String,
    pub app: String,
    pub version: String,
    pub digest: String,
    pub manifest: Value,
    /// The retained prompt; it stays inside the host.
    pub prompt: String,
}
/// The versions of an app a model wrote for a workspace since a moment in database time, newest first.
pub async fn written_since(
    a: &State,
    t: &str,
    app: &str,
    environment: &str,
    since: &str,
) -> Result<Vec<SavedBuild>> {
    Ok(sqlx::query_as!(
        SavedBuild,
        "SELECT id,app,version,digest,manifest,prompt FROM developer_builds WHERE tenant=$1 AND app=$2 AND environment=$3 AND origin='model' AND created_at>=$4::text::timestamptz ORDER BY created_at DESC LIMIT 20",
        t,
        app,
        environment,
        since
    )
    .fetch_all(&a.db)
    .await?)
}
/// The contract a version came with, as it is stored. Only one that arrived from another shop has one.
pub async fn contract(conn: &mut sqlx::PgConnection, t: &str, id: &str) -> Result<Option<Value>> {
    let stored = sqlx::query_scalar!(
        "SELECT lineage->'contract' FROM developer_builds WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(conn)
    .await?;
    Ok(stored.flatten())
}
/// The contracts of all versions of a shop that came with one, by the id of the version.
pub async fn contracts(conn: &mut sqlx::PgConnection, t: &str) -> Result<BTreeMap<String, Value>> {
    let rows = sqlx::query!(
        r#"SELECT id, lineage->'contract' AS "contract!" FROM developer_builds WHERE tenant=$1 AND lineage ? 'contract'"#,
        t
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.contract)).collect())
}
/// One build of a shop, archived or not.
pub async fn one(conn: &mut sqlx::PgConnection, t: &str, id: &str) -> Result<Option<SavedBuild>> {
    Ok(sqlx::query_as!(
        SavedBuild,
        "SELECT id,app,version,digest,manifest,prompt FROM developer_builds WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(conn)
    .await?)
}
