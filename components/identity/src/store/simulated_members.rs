//! The identities of a simulated business (`simulated_members`): issue one role's credential, end the credentials of a run. Columns checked at compile time.
use serde_json::Value;
use veyndo_core::{Result, State};

/// One role's credential as it is stored; only its digest is.
pub struct Credential<'a> {
    pub id: &'a str,
    pub run: &'a str,
    pub role: &'a str,
    pub digest: &'a str,
    /// The rights of a staff role; `None` marks a storefront visitor.
    pub permissions: Option<&'a Value>,
    pub seconds: i64,
}

/// Stores the credential of a role; a new one for the same run and role replaces the old one.
/// Expired identities of the sandbox leave in the same transaction. False when the shop is not a private sandbox.
pub async fn issue(a: &State, tenant: &str, member: Credential<'_>) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    if !veyndo_core::store::previews::private_sandbox_exec(&mut *tx, tenant).await? {
        return Ok(false);
    }
    sqlx::query!(
        "DELETE FROM simulated_members WHERE tenant=$1 AND expires_at<=now()",
        tenant
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO simulated_members(tenant,id,run_id,role,digest,permissions,expires_at) VALUES($1,$2,$3,$4,$5,$6,now()+make_interval(secs=>$7::bigint::double precision))
         ON CONFLICT (tenant,id) DO UPDATE SET digest=EXCLUDED.digest,permissions=EXCLUDED.permissions,expires_at=EXCLUDED.expires_at",
        tenant,
        member.id,
        member.run,
        member.role,
        member.digest,
        member.permissions,
        member.seconds
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Ends every credential of a run.
pub async fn end(a: &State, tenant: &str, run: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM simulated_members WHERE tenant=$1 AND run_id=$2",
        tenant,
        run
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// Ends the credentials with these digests; one that was issued since for the same role stays.
pub async fn withdraw(a: &State, tenant: &str, run: &str, digests: &[String]) -> Result<()> {
    sqlx::query!(
        "DELETE FROM simulated_members WHERE tenant=$1 AND run_id=$2 AND digest=ANY($3)",
        tenant,
        run,
        digests
    )
    .execute(&a.db)
    .await?;
    Ok(())
}
