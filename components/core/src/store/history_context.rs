//! Transaction-local actor, source and reason that the history triggers record with every change; a reason may name the agent proposal behind it.
use crate::shop_scope::header;
use crate::{RequestContext, Result};

pub async fn context(
    conn: &mut sqlx::PgConnection,
    h: &RequestContext,
    source: &str,
) -> Result<()> {
    sqlx::query!(
        "SELECT set_config('veyndo.actor',$1,true) AS actor,set_config('veyndo.source',$2,true) AS source,set_config('veyndo.reason',$3,true) AS reason",
        header(h, "x-rac-user").unwrap_or(""),
        source,
        header(h, "x-rac-history-reason").unwrap_or("")
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}
pub async fn customer_context(conn: &mut sqlx::PgConnection, email: &str) -> Result<()> {
    sqlx::query!(
        "SELECT set_config('veyndo.actor',$1,true) AS actor,set_config('veyndo.source','customer',true) AS source",
        format!("customer:{email}")
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}
/// Names the personal agent of a link as the one who acts, by the principal that holds the limit of the link.
pub async fn agent_context(conn: &mut sqlx::PgConnection, limit: &str) -> Result<()> {
    sqlx::query!(
        "SELECT set_config('veyndo.actor',$1,true) AS actor,set_config('veyndo.source','agent',true) AS source",
        limit
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}
/// Replaces the transaction-local history reason, for example with the agent proposal an applied change came from.
pub async fn reason(conn: &mut sqlx::PgConnection, reason: &str) -> Result<()> {
    sqlx::query!(
        "SELECT set_config('veyndo.reason',$1,true) AS reason",
        reason
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}
