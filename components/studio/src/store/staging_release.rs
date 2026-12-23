//! SQL of environment listing and release: release locks, native unit writes into the live shop, baselines and the release log.
use super::staging_documents::Tx;
use serde_json::Value;
use veyndo_core::{Result, State, bad};

/// One private environment of a live shop.
pub struct Environment {
    pub tenant: String,
    pub name: String,
    pub created_at: String,
}

/// The live shop's private (non-preview) environments, newest first.
pub async fn environments(a: &State, t: &str) -> Result<Vec<Environment>> {
    Ok(
        veyndo_core::store::environments::private_environments(&a.db, t)
            .await?
            .into_iter()
            .map(|e| Environment {
                tenant: e.tenant,
                name: e.name,
                created_at: e.created_at,
            })
            .collect(),
    )
}

/// One published release.
pub struct ReleaseRecord {
    pub id: String,
    /// The sandbox it came from; a release that came with the shop from another installation has none here.
    pub environment: Option<String>,
    pub selections: Option<Value>,
    pub created_at: String,
    pub actor: String,
    /// The person behind the actor by name; the actor itself where it is no person.
    pub person: String,
    /// Whether a manifest states what the shop consisted of after it.
    pub recorded: bool,
}

/// The live shop's 30 most recent releases: those its history states, and older ones without recorded contents.
pub async fn releases(a: &State, t: &str) -> Result<Vec<ReleaseRecord>> {
    Ok(sqlx::query_as!(
        ReleaseRecord,
        r#"SELECT id AS "id!",environment AS "environment?",selections AS "selections?",created_at::text AS "created_at!",actor AS "actor!",coalesce((SELECT name FROM merchant_users WHERE id=actor),actor) AS "person!",recorded AS "recorded!" FROM (
             SELECT m.id,r.environment,r.selections,m.created_at,m.actor,true AS recorded
             FROM release_manifests m LEFT JOIN shop_releases r ON r.live_tenant=m.tenant AND r.id=m.id
             WHERE m.tenant=$1 AND m.origin='release'
             UNION ALL
             SELECT r.id,r.environment,r.selections,r.created_at,r.actor,false
             FROM shop_releases r
             WHERE r.live_tenant=$1 AND NOT EXISTS(SELECT 1 FROM release_manifests m WHERE m.tenant=r.live_tenant AND m.id=r.id)
           ) history ORDER BY created_at DESC LIMIT 30"#,
        t
    )
    .fetch_all(&a.db)
    .await?)
}

/// Keeps the category tree (726) and the product numbers (727) of a shop, after its settings: whoever saves a product
/// reads the settings first.
pub async fn lock_catalog(tx: &mut Tx<'_>, t: &str) -> Result<()> {
    veyndo_shop::store::staging::lock_settings(tx, t).await?;
    for lock in [726, 727] {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,$2))",
            t,
            lock as i64
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// Takes the fence every installation and activation in a shop takes before its package fence.
pub async fn lock_packages(tx: &mut Tx<'_>, t: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,543))", t)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Takes an app package fence (`<tenant>:<app>`).
pub async fn lock_package(tx: &mut Tx<'_>, key: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,7))", key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Takes an app record lock.
pub async fn lock_record(tx: &mut Tx<'_>, key: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,8))", key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Whether an active order is in a state outside the given workflow states.
pub async fn stranded_orders(tx: &mut Tx<'_>, t: &str, states: Vec<String>) -> Result<bool> {
    veyndo_orders::store::staging::stranded_orders(tx, t, states).await
}

/// Sets whether an installed app package is active.
pub async fn set_app_active(
    tx: &mut Tx<'_>,
    t: &str,
    app: &str,
    active: Option<bool>,
) -> Result<()> {
    veyndo_app_platform::store::staging::set_app_active(tx, t, app, active).await
}

/// The manifest of an installed app package.
pub async fn manifest(tx: &mut Tx<'_>, t: &str, app: &str) -> Result<Option<Value>> {
    veyndo_app_platform::store::staging::manifest(tx, t, app).await
}

/// Inserts or replaces a rule.
pub async fn upsert_rule(
    tx: &mut Tx<'_>,
    t: &str,
    id: &str,
    name: &Value,
    condition: &Value,
    active: Option<bool>,
) -> Result<()> {
    veyndo_marketing::store::staging::upsert_rule(tx, t, id, name, condition, active).await
}

/// Inserts or replaces a promotion, flow or channel document (`table` is one of their fixed tables).
pub async fn upsert_unit(
    tx: &mut Tx<'_>,
    table: &str,
    t: &str,
    id: &str,
    data: &Value,
) -> Result<()> {
    veyndo_marketing::store::staging::upsert_unit(tx, table, t, id, data).await
}

/// Replaces the settings or experience document (`table` is one of their fixed tables).
pub async fn replace_document(tx: &mut Tx<'_>, table: &str, t: &str, data: &Value) -> Result<()> {
    match table {
        "commerce_settings" => veyndo_shop::store::staging::replace_settings(tx, t, data).await,
        "experiences" => veyndo_intelligence::store::staging::replace_experience(tx, t, data).await,
        _ => Err(bad("Unsupported release unit")),
    }
}

/// The environment's baseline, locked; fails when the environment does not belong to the live shop.
pub async fn baseline(tx: &mut Tx<'_>, id: &str, live: &str) -> Result<Value> {
    veyndo_core::store::environments::baseline_locked(tx, id, live).await
}

/// Records a published release.
pub async fn insert_release(
    tx: &mut Tx<'_>,
    release: &str,
    live: &str,
    environment: &str,
    selections: &Value,
    actor: &str,
) -> Result<()> {
    sqlx::query!("INSERT INTO shop_releases(id,live_tenant,environment,selections,actor) VALUES($1,$2,$3,$4,$5)", release, live, environment, selections, actor).execute(&mut **tx).await?;
    Ok(())
}

/// The live settings document.
pub async fn settings(tx: &mut Tx<'_>, t: &str) -> Result<Value> {
    veyndo_shop::store::staging::settings(tx, t).await
}

/// Whether a channel has its own settings overrides.
pub async fn channel_configured(tx: &mut Tx<'_>, t: &str, channel: &str) -> Result<bool> {
    veyndo_shop::store::staging::channel_configured(tx, t, channel).await
}

/// A channel's settings overrides.
pub async fn channel_overrides(tx: &mut Tx<'_>, t: &str, channel: &str) -> Result<Value> {
    veyndo_shop::store::staging::channel_overrides(tx, t, channel).await
}
