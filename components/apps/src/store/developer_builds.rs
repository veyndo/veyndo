//! The developer builds of a shop: the latest app versions a generation must not repeat, and where a build was made for.
use serde_json::{Value, json};
use sqlx::PgConnection;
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

/// The private environment a build was made for.
pub async fn environment(conn: &mut PgConnection, t: &str, id: &str) -> Result<String> {
    Ok(sqlx::query_scalar!(
        "SELECT environment FROM developer_builds WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_one(conn)
    .await?)
}
