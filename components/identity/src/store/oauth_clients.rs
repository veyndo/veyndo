//! OAuth 2.0 machine clients and their access tokens (`oauth_clients`, `oauth_tokens`): list, create, rotate with a bounded overlap, revoke, client authentication by secret digest and bounded token issuance. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// A client as the client list shows it; secrets are never stored, only their digests.
pub struct ClientRow {
    pub id: String,
    pub name: String,
    pub user_id: String,
    pub scopes: Value,
    pub token_lifetime_seconds: i32,
    pub expires_at: String,
    pub revoked_at: Option<String>,
    pub previous_expires_at: Option<String>,
    pub revision: i64,
    pub last_used_at: Option<String>,
    pub created_at: String,
}

/// The shop's clients, newest first (at most 100).
pub async fn list(conn: &mut PgConnection, tenant: &str) -> Result<Vec<ClientRow>> {
    Ok(sqlx::query_as!(
        ClientRow,
        r#"SELECT id,name,user_id,scopes,token_lifetime_seconds,expires_at::text AS "expires_at!",revoked_at::text AS revoked_at,CASE WHEN previous_expires_at>now() THEN previous_expires_at::text END AS previous_expires_at,revision,last_used_at::text AS last_used_at,created_at::text AS "created_at!" FROM oauth_clients WHERE tenant=$1 ORDER BY created_at DESC LIMIT 100"#,
        tenant
    )
    .fetch_all(conn)
    .await?)
}

/// How many usable clients the shop holds.
pub async fn active_count(conn: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM oauth_clients WHERE tenant=$1 AND revoked_at IS NULL AND expires_at>now()"#,
        tenant
    )
    .fetch_one(conn)
    .await?)
}

/// A client to create.
pub struct NewClient<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub name: &'a str,
    pub user: &'a str,
    pub scopes: &'a Value,
    pub digest: &'a str,
    pub lifetime: i32,
    pub days: i32,
}

pub async fn create(conn: &mut PgConnection, c: NewClient<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO oauth_clients(tenant,id,name,user_id,scopes,secret_digest,token_lifetime_seconds,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,now()+$8::int4*interval '1 day')",
        c.tenant,
        c.id,
        c.name,
        c.user,
        c.scopes,
        c.digest,
        c.lifetime,
        c.days
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Replaces the secret of a usable client; the previous secret stays valid for `grace` seconds. The new revision, or none.
pub async fn rotate(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    digest: &str,
    grace: i32,
) -> Result<Option<(i64, Value)>> {
    Ok(sqlx::query!(
        "UPDATE oauth_clients SET previous_secret_digest=CASE WHEN $4::int4>0 THEN secret_digest END,previous_expires_at=CASE WHEN $4::int4>0 THEN now()+$4::int4*interval '1 second' END,secret_digest=$3,revision=revision+1 WHERE tenant=$1 AND id=$2 AND revoked_at IS NULL AND expires_at>now() RETURNING revision,scopes",
        tenant,
        id,
        digest,
        grace
    )
    .fetch_optional(conn)
    .await?
    .map(|r| (r.revision, r.scopes)))
}

/// Revokes a client and deletes its tokens; the revision, or none when it was already revoked.
pub async fn revoke(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<(i64, Value)>> {
    let row = sqlx::query!(
        "UPDATE oauth_clients SET revoked_at=now(),revision=revision+1,previous_secret_digest=NULL,previous_expires_at=NULL WHERE tenant=$1 AND id=$2 AND revoked_at IS NULL RETURNING revision,scopes",
        tenant,
        id
    )
    .fetch_optional(&mut *conn)
    .await?;
    sqlx::query!(
        "DELETE FROM oauth_tokens WHERE tenant=$1 AND client_id=$2",
        tenant,
        id
    )
    .execute(conn)
    .await?;
    Ok(row.map(|r| (r.revision, r.scopes)))
}

/// A client the token endpoint authenticated.
pub struct Authenticated {
    pub tenant: String,
    pub user_id: String,
    pub scopes: Value,
    pub token_lifetime_seconds: i32,
    pub revision: i64,
    pub member: bool,
}

/// The usable client whose current (or still overlapping previous) secret has this digest, locked; with whether its creator is still an active member.
pub async fn authenticate(
    conn: &mut PgConnection,
    id: &str,
    digest: &str,
) -> Result<Option<Authenticated>> {
    Ok(sqlx::query_as!(
        Authenticated,
        r#"SELECT c.tenant,c.user_id,c.scopes,c.token_lifetime_seconds,c.revision,EXISTS(SELECT 1 FROM membership_grants m WHERE m.tenant=c.tenant AND m.user_id=c.user_id AND m.active) AS "member!" FROM oauth_clients c WHERE c.id=$1 AND c.revoked_at IS NULL AND c.expires_at>now() AND (c.secret_digest=$2 OR (c.previous_secret_digest=$2 AND c.previous_expires_at>now())) FOR UPDATE OF c"#,
        id,
        digest
    )
    .fetch_optional(conn)
    .await?)
}

/// Stores an access token, records the client's use and keeps at most 20 live tokens per client.
pub async fn issue(
    conn: &mut PgConnection,
    tenant: &str,
    client: &str,
    user: &str,
    digest: &str,
    scopes: &Value,
    lifetime: i32,
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM oauth_tokens WHERE tenant=$1 AND client_id=$2 AND expires_at<=now()",
        tenant,
        client
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "INSERT INTO oauth_tokens(digest,tenant,client_id,user_id,scopes,expires_at) VALUES($1,$2,$3,$4,$5,now()+$6::int4*interval '1 second')",
        digest,
        tenant,
        client,
        user,
        scopes,
        lifetime
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "DELETE FROM oauth_tokens WHERE tenant=$1 AND client_id=$2 AND digest IN (SELECT digest FROM oauth_tokens WHERE tenant=$1 AND client_id=$2 ORDER BY created_at DESC,digest OFFSET 20)",
        tenant,
        client
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE oauth_clients SET last_used_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        client
    )
    .execute(conn)
    .await?;
    Ok(())
}
