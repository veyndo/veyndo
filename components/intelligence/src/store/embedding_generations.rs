//! Restart-safe model-change intake: short locked cursor batches reuse the canonical embedding queue.
use veyndo_core::{Result, State, bad};

/// The configured revision of the embedding model; raising it re-embeds every shop.
pub fn model_revision() -> i64 {
    static REVISION: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *REVISION.get_or_init(|| {
        let revision = std::env::var("EMBEDDING_MODEL_REVISION")
            .unwrap_or_else(|_| "0".into())
            .parse::<i64>()
            .expect("EMBEDDING_MODEL_REVISION must be a non-negative integer");
        assert!(
            revision >= 0,
            "EMBEDDING_MODEL_REVISION must be non-negative"
        );
        revision
    })
}

/// Moves one shop one batch further into the current model generation; false when nothing is left.
pub async fn advance(a: &State, model: &str, revision: i64) -> Result<bool> {
    if model.is_empty() || model.len() > 256 {
        return Err(bad("Embedding model must contain 1–256 bytes"));
    }
    let mut tx = a.db.begin().await?;
    let active = veyndo_core::store::tenants::active_all_ids(&mut *tx).await?;
    // At most one tenant enters a generation per tick; do not scan every product at startup.
    sqlx::query!(
        "WITH active_tenants(id) AS (SELECT * FROM unnest($3::text[]))
         INSERT INTO embedding_generations(tenant,model,model_revision)
         SELECT t.id,$1,$2 FROM active_tenants t LEFT JOIN embedding_generations g ON g.tenant=t.id
         WHERE g.tenant IS NULL OR g.model_revision<$2
         ORDER BY t.id LIMIT 1
         ON CONFLICT(tenant) DO UPDATE SET model=EXCLUDED.model,model_revision=EXCLUDED.model_revision,
             phase='product',cursor='',updated_at=now()
         WHERE embedding_generations.model_revision<EXCLUDED.model_revision",
        model,
        revision,
        &active
    )
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query!(
        "SELECT tenant,phase,cursor FROM embedding_generations
         WHERE model=$1 AND model_revision=$2 AND phase<>'complete'
         ORDER BY updated_at,tenant LIMIT 1 FOR UPDATE SKIP LOCKED",
        model,
        revision
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(false);
    };
    let (tenant, phase, cursor) = (row.tenant, row.phase, row.cursor);
    let keys = if phase == "product" {
        sqlx::query_scalar!(
            r#"SELECT id AS "key!" FROM products WHERE tenant=$1 AND id>$2 ORDER BY id LIMIT 256"#,
            tenant,
            cursor
        )
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar!(r#"SELECT document_id||':'||position AS "key!" FROM knowledge_chunks WHERE tenant=$1 AND document_id||':'||position>$2 ORDER BY document_id||':'||position LIMIT 256"#,
            tenant, cursor).fetch_all(&mut *tx).await?
    };
    if let Some(last) = keys.last() {
        // Changing the target model fences any in-flight old-model write before it can publish.
        sqlx::query!("INSERT INTO embedding_jobs(tenant,kind,object_id) SELECT $1,$2,unnest($3::text[]) ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,error_code=NULL,available_at=now(),lease=NULL,lease_until=NULL",
            tenant, phase, &keys).execute(&mut *tx).await?;
        sqlx::query!(
            "UPDATE embedding_generations SET cursor=$2,updated_at=now() WHERE tenant=$1",
            tenant,
            last
        )
        .execute(&mut *tx)
        .await?;
    } else {
        let next = if phase == "product" {
            "document"
        } else {
            "complete"
        };
        sqlx::query!(
            "UPDATE embedding_generations SET phase=$2,cursor='',updated_at=now() WHERE tenant=$1",
            tenant,
            next
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}
