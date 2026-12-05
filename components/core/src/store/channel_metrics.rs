//! The persisted channel diagnostics: one bounded bulk add per flush interval (lifetime totals and the UTC hour bucket), the lifetime traffic read shared by operator overview, shop dossiers and infrastructure, and the windowed reads of the operations views.
use crate::Result;
use serde_json::{Value, json};
use veyndo_runtime::scoped_pool::ScopedPool;

/// One flush interval's counters, one entry per (tenant, channel).
pub struct Totals {
    pub tenants: Vec<String>,
    pub channels: Vec<&'static str>,
    pub calls: Vec<i64>,
    pub failures: Vec<i64>,
    pub total_ms: Vec<i64>,
    pub max_ms: Vec<i64>,
    pub responses: Vec<Value>,
}

/// Adds a flush interval's counters to the persisted totals.
pub async fn add(db: &ScopedPool, t: Totals) -> Result<()> {
    // The lifetime totals and the current UTC hour's bucket in one statement.
    sqlx::query!("WITH v AS (SELECT * FROM unnest($1::text[],$2::text[],$3::bigint[],$4::bigint[],$5::bigint[],$6::bigint[],$7::jsonb[]) AS v(t,ch,c,f,ms,mx,r)), hourly AS (INSERT INTO channel_metrics_hourly(tenant,channel,hour,calls,failures,timed_calls,total_ms,max_ms,response_counts) SELECT t,ch,date_trunc('hour',now()),c,f,c,ms,mx,r FROM v ON CONFLICT(tenant,channel,hour) DO UPDATE SET calls=channel_metrics_hourly.calls+EXCLUDED.calls,failures=channel_metrics_hourly.failures+EXCLUDED.failures,timed_calls=channel_metrics_hourly.timed_calls+EXCLUDED.timed_calls,total_ms=channel_metrics_hourly.total_ms+EXCLUDED.total_ms,max_ms=greatest(channel_metrics_hourly.max_ms,EXCLUDED.max_ms),response_counts=veyndo_merge_http_counts(channel_metrics_hourly.response_counts,EXCLUDED.response_counts)) INSERT INTO channel_metrics(tenant,channel,calls,failures,total_ms,max_ms,response_counts,timed_calls) SELECT t,ch,c,f,ms,mx,r,c FROM v ON CONFLICT(tenant,channel) DO UPDATE SET calls=channel_metrics.calls+EXCLUDED.calls,failures=channel_metrics.failures+EXCLUDED.failures,timed_calls=channel_metrics.timed_calls+EXCLUDED.timed_calls,total_ms=channel_metrics.total_ms+EXCLUDED.total_ms,max_ms=greatest(channel_metrics.max_ms,EXCLUDED.max_ms),response_counts=veyndo_merge_http_counts(channel_metrics.response_counts,EXCLUDED.response_counts),last_seen=now()",
        &t.tenants[..],
        t.channels.as_slice() as &[&str],
        &t.calls[..],
        &t.failures[..],
        &t.total_ms[..],
        &t.max_ms[..],
        &t.responses[..]
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn traffic(
    db: &ScopedPool,
    tenant: Option<&str>,
    exclude_staging: bool,
) -> Result<Vec<Value>> {
    // Status codes are a fixed, bounded vocabulary. Legacy totals are deliberately not guessed.
    let rows = sqlx::query!(r#"WITH scoped AS (SELECT * FROM channel_metrics m WHERE ($1::text IS NULL OR m.tenant=$1) AND (NOT $2 OR NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=m.tenant))), statuses AS (SELECT channel,key,sum(value::bigint) AS n FROM scoped CROSS JOIN LATERAL jsonb_each_text(response_counts) GROUP BY channel,key), codes AS (SELECT channel,jsonb_object_agg(key,n) AS responses FROM statuses GROUP BY channel) SELECT s.channel AS "channel!",sum(calls)::bigint AS "calls!",sum(failures)::bigint AS "failures!",sum(total_ms)::bigint AS "total_ms!",max(max_ms) AS "max_ms!",sum(timed_calls)::bigint AS "timed_calls!",max(last_seen)::text AS "seen!",coalesce(c.responses,'{}'::jsonb) AS "responses!" FROM scoped s LEFT JOIN codes c USING(channel) GROUP BY s.channel,c.responses ORDER BY s.channel"#, tenant, exclude_staging).fetch_all(db).await?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({
                "channel":r.channel, "calls":r.calls,
                "failures":r.failures, "timedCalls":r.timed_calls,
                "totalMs":r.total_ms, "maxMs":r.max_ms,
                "lastSeen":r.seen, "responses":r.responses
            })
        })
        .collect())
}

/// Windowed HTTP counters of one shop (all channels or one), from the hourly buckets.
#[derive(serde::Serialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub tenant: String,
    pub calls: i64,
    /// 4xx and 5xx responses.
    pub failures: i64,
    /// 5xx responses only.
    pub server_errors: i64,
    /// 429 responses (rate limit refusals).
    pub throttled: i64,
    pub timed_calls: i64,
    pub total_ms: i64,
    pub max_ms: i64,
}

/// Per-shop counters of the last `hours` hours (the current hour included), for `tenants` or all
/// shops with traffic; sandboxes are excluded when `exclude_staging` is set.
pub async fn windows(
    db: &ScopedPool,
    tenants: Option<&[String]>,
    hours: i64,
    exclude_staging: bool,
) -> Result<Vec<Window>> {
    let rows = sqlx::query!(
        r#"SELECT m.tenant AS "tenant!",sum(calls)::bigint AS "calls!",sum(failures)::bigint AS "failures!",
           coalesce(sum((SELECT sum(value::bigint) FROM jsonb_each_text(response_counts) WHERE key LIKE '5%')),0)::bigint AS "server!",
           coalesce(sum((response_counts->>'429')::bigint),0)::bigint AS "throttled!",
           sum(timed_calls)::bigint AS "timed!",sum(total_ms)::bigint AS "total!",max(max_ms)::bigint AS "max!"
           FROM channel_metrics_hourly m
           WHERE m.hour>date_trunc('hour',now())-make_interval(hours=>$2::int) AND ($1::text[] IS NULL OR m.tenant=ANY($1))
             AND (NOT $3 OR NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=m.tenant))
           GROUP BY m.tenant ORDER BY m.tenant"#,
        tenants,
        hours.clamp(1, 24 * 35) as i32,
        exclude_staging
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Window {
            tenant: r.tenant,
            calls: r.calls,
            failures: r.failures,
            server_errors: r.server,
            throttled: r.throttled,
            timed_calls: r.timed,
            total_ms: r.total,
            max_ms: r.max,
        })
        .collect())
}

/// One hour of one shop's traffic on one channel.
#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hour {
    pub hour: String,
    pub channel: String,
    pub calls: i64,
    pub failures: i64,
    pub timed_calls: i64,
    pub total_ms: i64,
    pub max_ms: i64,
    pub responses: Value,
}

/// The hourly buckets of one shop for the last `hours` hours, oldest first.
pub async fn hours(db: &ScopedPool, tenant: &str, hours: i64) -> Result<Vec<Hour>> {
    Ok(sqlx::query_as!(
        Hour,
        r#"SELECT to_char(hour AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:00:00"Z"') AS "hour!",channel,calls,failures,timed_calls,total_ms,max_ms,response_counts AS responses
           FROM channel_metrics_hourly WHERE tenant=$1 AND hour>date_trunc('hour',now())-make_interval(hours=>$2::int) ORDER BY hour,channel"#,
        tenant,
        hours.clamp(1, 24 * 35) as i32
    )
    .fetch_all(db)
    .await?)
}

/// Fleet requests per UTC day for the last `days` days (sandboxes included: they are served too).
pub async fn daily_requests(db: &ScopedPool, days: i64) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT to_char(date_trunc('day',hour) AT TIME ZONE 'UTC','YYYY-MM-DD') AS "day!",sum(calls)::bigint AS "calls!"
           FROM channel_metrics_hourly WHERE hour>=date_trunc('day',now())-make_interval(days=>$1::int) GROUP BY 1 ORDER BY 1"#,
        days.clamp(1, 35) as i32
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.day, r.calls))
    .collect())
}

/// Deletes hourly buckets older than 35 days; returns the rows removed.
pub async fn prune_hours(db: &ScopedPool) -> Result<u64> {
    Ok(
        sqlx::query!("DELETE FROM channel_metrics_hourly WHERE hour<now()-interval '35 days'")
            .execute(db)
            .await?
            .rows_affected(),
    )
}
