//! API v1 idempotency keys (`api_idempotency_keys`): reserve a key before the request runs, keep its sealed first answer, release it when the answer may not be replayed.
use crate::Result;
use veyndo_runtime::scoped_pool::ScopedPool;

/// How many expired rows one reservation removes, so cleanup never becomes a long statement.
const SWEEP: i64 = 50;

/// What a key already holds.
pub enum Held {
    /// This request reserved the key and must complete or release it.
    Reserved,
    /// Another request with the key is still running.
    Running { fingerprint: String },
    /// The key's first answer.
    Done {
        fingerprint: String,
        status: u16,
        content_type: Option<String>,
        sealed: String,
    },
}

/// Reserves `key` for this request, or returns what it holds; expired rows of the shop are swept first.
pub async fn reserve(
    db: &ScopedPool,
    (tenant, scope, key): (&str, &str, &str),
    route: &str,
    fingerprint: &str,
) -> Result<Held> {
    sqlx::query!(
        "DELETE FROM api_idempotency_keys WHERE ctid IN (SELECT ctid FROM api_idempotency_keys WHERE tenant=$1 AND expires_at<now() LIMIT $2)",
        tenant,
        SWEEP
    )
    .execute(db)
    .await?;
    let inserted = sqlx::query!(
        "INSERT INTO api_idempotency_keys(tenant,scope,key,route,fingerprint) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        tenant,
        scope,
        key,
        route,
        fingerprint
    )
    .execute(db)
    .await?
    .rows_affected();
    if inserted == 1 {
        return Ok(Held::Reserved);
    }
    let row = sqlx::query!(
        "SELECT fingerprint,status,content_type,response FROM api_idempotency_keys WHERE tenant=$1 AND scope=$2 AND key=$3",
        tenant,
        scope,
        key
    )
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        // Removed between the two statements (expired or released): this request may run.
        return Box::pin(reserve(db, (tenant, scope, key), route, fingerprint)).await;
    };
    Ok(match (row.status, row.response) {
        (Some(status), Some(sealed)) => Held::Done {
            fingerprint: row.fingerprint,
            status: u16::try_from(status).unwrap_or(500),
            content_type: row.content_type,
            sealed,
        },
        _ => Held::Running {
            fingerprint: row.fingerprint,
        },
    })
}

/// Keeps the sealed first answer of a reserved key.
pub async fn complete(
    db: &ScopedPool,
    (tenant, scope, key): (&str, &str, &str),
    status: u16,
    content_type: Option<&str>,
    sealed: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE api_idempotency_keys SET status=$4,content_type=$5,response=$6 WHERE tenant=$1 AND scope=$2 AND key=$3 AND status IS NULL",
        tenant,
        scope,
        key,
        i32::from(status),
        content_type,
        sealed
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Frees a reserved key whose answer is not final (a server error or a retryable refusal).
pub async fn release(db: &ScopedPool, (tenant, scope, key): (&str, &str, &str)) -> Result<()> {
    sqlx::query!(
        "DELETE FROM api_idempotency_keys WHERE tenant=$1 AND scope=$2 AND key=$3 AND status IS NULL",
        tenant,
        scope,
        key
    )
    .execute(db)
    .await?;
    Ok(())
}
