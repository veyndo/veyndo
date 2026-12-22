//! Descriptors of native modules handed in from outside. Storing one installs nothing; the running server decides
//! by its own source hashes whether the module it describes is part of it.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_runtime::scoped_pool::ScopedPool;

/// A stored descriptor.
pub struct Descriptor {
    pub module: String,
    pub source_sha256: String,
    pub contract_digest: String,
    pub descriptor: Value,
    pub created_by: String,
    pub created_at: String,
}

/// Keeps a descriptor; the same source of a module is stored once.
pub async fn store(conn: &mut PgConnection, t: &str, d: &Descriptor) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.developer_modules (tenant, module, source_sha256, contract_digest, descriptor, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (tenant, module, source_sha256) DO UPDATE
        SET contract_digest = excluded.contract_digest, descriptor = excluded.descriptor,
            created_by = excluded.created_by, created_at = now()
        "#,
        t,
        d.module,
        d.source_sha256,
        d.contract_digest,
        d.descriptor,
        d.created_by
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The descriptors of a shop, newest first.
pub async fn list(conn: &mut PgConnection, t: &str) -> Result<Vec<Descriptor>> {
    Ok(sqlx::query_as!(
        Descriptor,
        r#"SELECT module,source_sha256,contract_digest,descriptor,created_by,created_at::text AS "created_at!" FROM public.developer_modules WHERE tenant=$1 ORDER BY developer_modules.created_at DESC, module LIMIT 100"#,
        t
    )
    .fetch_all(conn)
    .await?)
}

/// Which of these tables exist, and whether a table with a tenant column forces row security. A contract names the
/// schema of tables that live outside of `public`; the native authority keeps its own.
pub async fn tables(db: &ScopedPool, names: &[String]) -> Result<Vec<(String, bool)>> {
    let mut tx = db.begin().await?;
    let found = sqlx::query!(
        r#"
        SELECT c.relname::text AS "name!",
               (c.relforcerowsecurity OR NOT EXISTS (
                   SELECT 1 FROM pg_attribute a
                   WHERE a.attrelid = c.oid AND a.attname = 'tenant' AND NOT a.attisdropped
               )) AS "guarded!"
        FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p') AND c.relname = ANY($1)
        UNION ALL
        SELECT n.nspname::text, true FROM pg_namespace n WHERE n.nspname = ANY($1)
        "#,
        names
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(found.into_iter().map(|r| (r.name, r.guarded)).collect())
}
