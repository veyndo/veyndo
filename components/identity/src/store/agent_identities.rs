//! Registered agent keys of a shop and the nonces of signed agent requests already accepted. Columns checked at compile time.
use crate::types::agent_identity::AgentKey;
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::Result;

/// The active key a signature names.
pub async fn active_key<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    scheme: &str,
    key_id: &str,
) -> Result<Option<AgentKey>> {
    Ok(sqlx::query_as!(
        AgentKey,
        r#"SELECT scheme,key_id,name,jwk,active,revision,extract(epoch FROM updated_at)::bigint AS "updated_at!" FROM agent_identity_keys WHERE tenant=$1 AND scheme=$2 AND key_id=$3 AND active"#,
        tenant,
        scheme,
        key_id
    )
    .fetch_optional(db)
    .await?)
}

/// Every key of a shop, newest first.
pub async fn list<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Vec<AgentKey>> {
    Ok(sqlx::query_as!(
        AgentKey,
        r#"SELECT scheme,key_id,name,jwk,active,revision,extract(epoch FROM updated_at)::bigint AS "updated_at!" FROM agent_identity_keys WHERE tenant=$1 ORDER BY updated_at DESC LIMIT 200"#,
        tenant
    )
    .fetch_all(db)
    .await?)
}

/// Registers or updates a key at its expected revision (0 creates); the new revision, or none on a stale write.
pub async fn save(
    tx: &mut PgConnection,
    tenant: &str,
    key: (&str, &str),
    fields: (&str, &Value, bool),
    expected: i64,
    actor: &str,
) -> Result<Option<i64>> {
    let (scheme, key_id) = key;
    let (name, jwk, active) = fields;
    Ok(sqlx::query_scalar!(
        "INSERT INTO agent_identity_keys(tenant,scheme,key_id,name,jwk,active,created_by) SELECT $1,$2,$3,$4,$5,$6,$7 WHERE $8::bigint=0 OR EXISTS(SELECT 1 FROM agent_identity_keys WHERE tenant=$1 AND scheme=$2 AND key_id=$3) ON CONFLICT (tenant,scheme,key_id) DO UPDATE SET name=EXCLUDED.name,jwk=EXCLUDED.jwk,active=EXCLUDED.active,revision=agent_identity_keys.revision+1,updated_at=now() WHERE agent_identity_keys.revision=$8::bigint RETURNING revision",
        tenant,
        scheme,
        key_id,
        name,
        jwk,
        active,
        actor,
        expected
    )
    .fetch_optional(tx)
    .await?)
}

/// Records a nonce once; false when the same key already used it inside its window.
pub async fn accept_nonce(
    tx: &mut PgConnection,
    tenant: &str,
    key: (&str, &str),
    nonce: &str,
    expires: i64,
) -> Result<bool> {
    let (scheme, key_id) = key;
    sqlx::query!(
        "DELETE FROM agent_signature_nonces WHERE tenant=$1 AND expires_at<now() - interval '1 minute'",
        tenant
    )
    .execute(&mut *tx)
    .await?;
    let fresh = sqlx::query_scalar!(
        "INSERT INTO agent_signature_nonces(tenant,scheme,key_id,nonce,expires_at) VALUES($1,$2,$3,$4,to_timestamp($5)) ON CONFLICT DO NOTHING RETURNING 1",
        tenant,
        scheme,
        key_id,
        nonce,
        expires as f64
    )
    .fetch_optional(tx)
    .await?;
    Ok(fresh.is_some())
}
