//! Reads of `pg_stat_statements` for the operator's statement view: whether the extension is installed and preloaded, and the slowest normalized statements of the commerce database (no parameter values), inside one read snapshot.
use sqlx::Row;
use veyndo_core::Result;
use veyndo_runtime::scoped_pool::ScopedPool;

// The view exists only where the extension is installed, so these statements are not checked at
// build time; `availability` decides first whether they may run.
const BY_TOTAL: &str = "SELECT queryid::text AS id,calls,total_exec_time AS total_ms,mean_exec_time AS mean_ms,max_exec_time AS max_ms,rows,shared_blks_read AS blocks_read,left(regexp_replace(query,'\\s+',' ','g'),400) AS statement FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query !~* '^\\s*(begin|commit|rollback|set|reset|savepoint|release|show)\\M' ORDER BY total_exec_time DESC LIMIT $1";
const BY_MEAN: &str = "SELECT queryid::text AS id,calls,total_exec_time AS total_ms,mean_exec_time AS mean_ms,max_exec_time AS max_ms,rows,shared_blks_read AS blocks_read,left(regexp_replace(query,'\\s+',' ','g'),400) AS statement FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND calls>=5 AND query !~* '^\\s*(begin|commit|rollback|set|reset|savepoint|release|show)\\M' ORDER BY mean_exec_time DESC LIMIT $1";
const SINCE: &str = "SELECT stats_reset::text FROM pg_stat_statements_info";

/// Whether the extension can collect here.
pub(crate) struct Availability {
    pub installed: bool,
    pub available: bool,
    pub preloaded: bool,
}

/// `current_setting('shared_preload_libraries')` is refused to the non-owner production role; `pg_settings`
/// hides that row instead, so an unprivileged role reports "not preloaded" rather than failing.
pub(crate) async fn availability(db: &ScopedPool) -> Result<Availability> {
    let state = sqlx::query!(
        r#"SELECT EXISTS(SELECT 1 FROM pg_extension WHERE extname='pg_stat_statements') AS "installed!",
           EXISTS(SELECT 1 FROM pg_available_extensions WHERE name='pg_stat_statements') AS "available!",
           EXISTS(SELECT 1 FROM pg_settings WHERE name='shared_preload_libraries' AND setting LIKE '%pg_stat_statements%') AS "preloaded!""#
    )
    .fetch_one(db)
    .await?;
    Ok(Availability {
        installed: state.installed,
        available: state.available,
        preloaded: state.preloaded,
    })
}

/// One normalized statement with its execution totals.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Statement {
    pub id: Option<String>,
    pub calls: i64,
    pub total_ms: f64,
    pub mean_ms: f64,
    pub max_ms: f64,
    pub rows: i64,
    pub blocks_read: i64,
    /// Without pg_read_all_stats the server hides other roles' text.
    pub statement: Option<String>,
}

/// The `limit` slowest statements by total (or, with `by_mean`, mean) time, and when the statistics were last reset.
/// Call only when [`availability`] reports the extension installed and preloaded.
pub(crate) async fn slowest(
    db: &ScopedPool,
    by_mean: bool,
    limit: i64,
) -> Result<(Vec<Statement>, Option<String>)> {
    let mut tx = db.begin_read_snapshot().await?;
    let rows = sqlx::query(if by_mean { BY_MEAN } else { BY_TOTAL })
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
    let since: Option<String> = sqlx::query_scalar(SINCE)
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten();
    tx.commit().await?;
    let statements = rows
        .iter()
        .map(|r| Statement {
            id: r.try_get::<Option<String>, _>("id").ok().flatten(),
            calls: r.try_get("calls").unwrap_or(0),
            total_ms: r.try_get("total_ms").unwrap_or(0.0),
            mean_ms: r.try_get("mean_ms").unwrap_or(0.0),
            max_ms: r.try_get("max_ms").unwrap_or(0.0),
            rows: r.try_get("rows").unwrap_or(0),
            blocks_read: r.try_get("blocks_read").unwrap_or(0),
            statement: r.try_get("statement").ok(),
        })
        .collect();
    Ok((statements, since))
}
