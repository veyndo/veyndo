//! Who comes first at the settings row. PostgreSQL lets every new shared lock pass a change that waits for the row, so a shop that
//! sells without a pause would keep its own merchant waiting. A change therefore joins a queue, and purchases let it go first.
use sqlx::PgConnection;
use std::time::Duration;
use veyndo_core::Result;

/// How long a purchase lets a waiting change go first. Afterwards it goes on: two transactions that hold something the other
/// one needs would otherwise block each other. Purchases that began before the change are over by then.
const PATIENCE: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(10);

/// Taken by a change before it locks the settings row.
pub(super) async fn announce_change(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,7743))",
        tenant
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Taken before a shared lock on the settings row. The row itself keeps the two apart; this only decides who is first.
pub(super) async fn let_change_pass(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    let until = tokio::time::Instant::now() + PATIENCE;
    loop {
        let free = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_xact_lock_shared(hashtextextended($1,7743)) AS "free!""#,
            tenant
        )
        .fetch_one(&mut *conn)
        .await?;
        if free || tokio::time::Instant::now() >= until {
            return Ok(());
        }
        tokio::time::sleep(PAUSE).await;
    }
}
