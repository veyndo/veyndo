//! Distinct live agreement dependencies for host admission, including retained data after removal.
use sqlx::PgConnection;
use veyndo_core::Result;

pub struct ProviderPin {
    pub instance: String,
    pub version: String,
    pub digest: Option<String>,
}

/// A minimal database need not contain the orders installation at all. Read only the
/// schema catalog in that case, never prepare an operation against absent tables.
pub async fn has_locked_agreements(tx: &mut PgConnection) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (
            SELECT 1 FROM pg_catalog.pg_attribute
            WHERE attrelid = to_regclass('public.business_model_definitions')
              AND attname = 'model_lock' AND NOT attisdropped
        ) AS "installed!""#
    )
    .fetch_one(tx)
    .await?)
}

/// Legacy rows have no authenticated ModelLock and cannot supply authoritative provider pins.
/// One extra result lets the caller fail closed rather than trusting a truncated dependency list.
pub async fn open_provider_pins(tx: &mut PgConnection, tenant: &str) -> Result<Vec<ProviderPin>> {
    Ok(sqlx::query_as!(
        ProviderPin,
        r#"SELECT DISTINCT p.key AS "instance!", p.value AS "version!",
                 d.model_lock -> 'providerDigests' ->> p.key AS "digest?"
           FROM business_model_agreements a
           JOIN business_model_definitions d ON d.tenant=a.tenant AND d.model_id=a.model_id
             AND d.version=a.model_version AND d.compiled_digest=a.compiled_digest
           CROSS JOIN LATERAL jsonb_each_text(a.providers) p
           WHERE a.tenant=$1 AND a.status='open' AND a.open_obligations>0
             AND d.model_lock IS NOT NULL
           LIMIT 257"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
