//! The time a shop does business in: the system clock for a live shop, and for a private sandbox with a clock of its own
//! what that clock shows. SQL asks `public.economic_now()`, Rust asks [`now`]; both read the same row. Leases, sessions,
//! signed tickets, approvals and the outbox stay on the system clock. See docs/adr/0004-economic-time.md.
use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};

/// The name every sandbox begins with. `public.sandbox_clocks` accepts no other shop.
const SANDBOX: &str = "stage-";

/// The economic time of a shop. A live shop costs no query.
pub async fn now(db: impl PgExecutor<'_>, tenant: &str) -> sqlx::Result<DateTime<Utc>> {
    if !tenant.starts_with(SANDBOX) {
        return Ok(Utc::now());
    }
    let micros = sqlx::query_scalar!(
        r#"SELECT (EXTRACT(EPOCH FROM public.sandbox_time($1)) * 1000000)::bigint AS "micros!""#,
        tenant
    )
    .fetch_one(db)
    .await?;
    moment(micros)
}

fn moment(micros: i64) -> sqlx::Result<DateTime<Utc>> {
    DateTime::from_timestamp_micros(micros)
        .ok_or_else(|| sqlx::Error::Protocol("Invalid economic time".into()))
}

/// [`now`] in whole seconds since 1970, as terms and windows count it.
pub async fn seconds(db: impl PgExecutor<'_>, tenant: &str) -> sqlx::Result<i64> {
    Ok(now(db, tenant).await?.timestamp())
}

/// What the clock of a sandbox shows. A shop without a clock of its own has none.
pub async fn clock(db: impl PgExecutor<'_>, tenant: &str) -> sqlx::Result<Option<DateTime<Utc>>> {
    sqlx::query_scalar!(
        r#"SELECT (EXTRACT(EPOCH FROM stands_at) * 1000000)::bigint AS "micros!" FROM public.sandbox_clocks WHERE tenant = $1"#,
        tenant
    )
    .fetch_optional(db)
    .await?
    .map(moment)
    .transpose()
}

/// Set the clock of a private sandbox. The database refuses every other shop, a time before the one the clock shows, and
/// a time outside 2020 to 2099.
pub async fn set(conn: &mut PgConnection, tenant: &str, at: DateTime<Utc>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO public.sandbox_clocks (tenant, stands_at) VALUES ($1, 'epoch'::timestamptz + $2::bigint * interval '1 microsecond')
         ON CONFLICT (tenant) DO UPDATE SET stands_at = EXCLUDED.stands_at, set_at = now()",
        tenant,
        at.timestamp_micros()
    )
    .execute(conn)
    .await?;
    Ok(())
}
