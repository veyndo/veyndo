//! Whether what a transaction writes to the kernel is announced to the shop's subscribers.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Announce committed changes from here on in this transaction, or keep quiet about them. Returns what was in force
/// before, so the caller can put it back. The trigger on `kernel_state_events` reads the setting.
pub(crate) async fn announce(conn: &mut PgConnection, on: bool) -> Result<bool> {
    let row = sqlx::query!(
        r#"WITH before AS MATERIALIZED (SELECT COALESCE(current_setting('veyndo.kernel_events', true), '') <> 'off' AS announced)
           SELECT announced AS "announced!", set_config('veyndo.kernel_events', $1, true) AS now FROM before"#,
        if on { "on" } else { "off" }
    )
    .fetch_one(conn)
    .await?;
    Ok(row.announced)
}
