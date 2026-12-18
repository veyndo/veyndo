//! Privacy consent receipts (`privacy_consents`), consent change log (`privacy_consent_log`), and legal acknowledgements of carts.
use serde_json::Value;
use sqlx::PgExecutor;
use veyndo_core::Result;

/// The root receipt a cart's consent resolves to.
pub struct ConsentReceipt {
    pub cart_id: String,
    pub policy_version: String,
    pub data: Value,
    pub fresh: bool,
}

/// The root receipt of a cart in a channel, share-locked.
pub async fn receipt(
    e: impl PgExecutor<'_>,
    tenant: &str,
    cart: &str,
    channel: &str,
) -> Result<Option<ConsentReceipt>> {
    Ok(sqlx::query_as!(
        ConsentReceipt,
        r#"SELECT root.cart_id,root.policy_version,root.data,root.expires_at>now() AS "fresh!"
           FROM privacy_consents own
           JOIN privacy_consents root ON root.tenant=own.tenant AND root.channel_id=own.channel_id AND root.cart_id=coalesce(own.source_cart_id,own.cart_id) AND root.source_cart_id IS NULL
           WHERE own.tenant=$1 AND own.cart_id=$2 AND own.channel_id=$3 FOR SHARE OF root"#,
        tenant,
        cart,
        channel
    )
    .fetch_optional(e)
    .await?)
}

/// The unexpired receipt document of the owner under `policy`, row-locked.
pub async fn current_locked(
    e: impl PgExecutor<'_>,
    tenant: &str,
    owner: &str,
    channel: &str,
    policy: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM privacy_consents WHERE tenant=$1 AND cart_id=$2 AND channel_id=$3 AND policy_version=$4 AND expires_at>now() FOR UPDATE",
        tenant,
        owner,
        channel,
        policy
    )
    .fetch_optional(e)
    .await?)
}

/// Saves the owner's receipt, valid for `days` days.
pub async fn save(
    e: impl PgExecutor<'_>,
    tenant: &str,
    owner: &str,
    channel: &str,
    policy: &str,
    receipt: &Value,
    days: i32,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO privacy_consents(tenant,cart_id,channel_id,policy_version,data,expires_at) VALUES($1,$2,$3,$4,$5,now()+make_interval(days=>$6)) ON CONFLICT(tenant,cart_id,channel_id) DO UPDATE SET policy_version=EXCLUDED.policy_version,data=EXCLUDED.data,expires_at=EXCLUDED.expires_at",
        tenant,
        owner,
        channel,
        policy,
        receipt,
        days
    )
    .execute(e)
    .await?;
    Ok(())
}

/// The cart whose receipt this cart continues, if the cart has a receipt row.
pub async fn owner(
    e: impl PgExecutor<'_>,
    tenant: &str,
    cart: &str,
    channel: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT coalesce(source_cart_id,cart_id) AS "owner!" FROM privacy_consents WHERE tenant=$1 AND cart_id=$2 AND channel_id=$3"#,
        tenant,
        cart,
        channel
    )
    .fetch_optional(e)
    .await?)
}

/// The carts that share the owner's receipt.
pub async fn sharing_carts(
    e: impl PgExecutor<'_>,
    tenant: &str,
    channel: &str,
    owner: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT cart_id FROM privacy_consents WHERE tenant=$1 AND channel_id=$2 AND (cart_id=$3 OR source_cart_id=$3) ORDER BY cart_id",
        tenant,
        channel,
        owner
    )
    .fetch_all(e)
    .await?)
}

/// Points a successor cart at the source receipt; false when the cart already has one.
pub async fn alias(
    e: impl PgExecutor<'_>,
    tenant: &str,
    cart: &str,
    channel: &str,
    source: &str,
) -> Result<bool> {
    Ok(sqlx::query!(
        r#"INSERT INTO privacy_consents(tenant,cart_id,channel_id,policy_version,data,expires_at,source_cart_id) VALUES($1,$2,$3,'','{"choices":{},"decided":false}',now(),$4) ON CONFLICT(tenant,cart_id,channel_id) DO NOTHING"#,
        tenant,
        cart,
        channel,
        source
    )
    .execute(e)
    .await?
    .rows_affected()
        == 1)
}

/// Cart IDs with active affirmative analytics consent under `policy` for `channel`.
pub async fn analytics_carts(
    e: impl PgExecutor<'_>,
    tenant: &str,
    channel: &str,
    policy: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT cart_id FROM privacy_consents WHERE tenant=$1 AND channel_id=$2 AND expires_at>now() AND policy_version=$3 AND data->'choices'->>'analytics'='true'",
        tenant,
        channel,
        policy
    )
    .fetch_all(e)
    .await?)
}

/// `(channel_id, cart_id)` pairs with active affirmative analytics consent matching channel policies.
pub async fn analytics_carts_for_policies(
    e: impl PgExecutor<'_>,
    tenant: &str,
    policies: &Value,
) -> Result<Vec<(String, String)>> {
    let rows = sqlx::query!(
        "WITH p AS (SELECT * FROM jsonb_to_recordset($2::jsonb) AS p(channel text,days int,version text))
         SELECT c.channel_id, c.cart_id
         FROM privacy_consents c
         JOIN p ON p.channel=c.channel_id AND c.policy_version=p.version
         WHERE c.tenant=$1 AND c.expires_at>now() AND c.data->'choices'->>'analytics'='true'",
        tenant,
        policies
    )
    .fetch_all(e)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.channel_id, r.cart_id))
        .collect())
}

/// Consent changes of a receipt during the last day.
pub async fn changes_today(e: impl PgExecutor<'_>, tenant: &str, owner: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM privacy_consent_log WHERE tenant=$1 AND cart_id=$2 AND created_at>now()-interval '1 day'"#,
        tenant,
        owner
    )
    .fetch_one(e)
    .await?)
}

/// Appends an entry to the consent log.
pub async fn log(
    e: impl PgExecutor<'_>,
    tenant: &str,
    cart: &str,
    channel: &str,
    entry: &Value,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO privacy_consent_log(tenant,cart_id,channel_id,data) VALUES($1,$2,$3,$4)",
        tenant,
        cart,
        channel,
        entry
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Records the cart's legal acknowledgement, replacing an earlier one.
pub async fn accept_legal(
    e: impl PgExecutor<'_>,
    tenant: &str,
    cart: &str,
    data: &Value,
) -> Result<()> {
    sqlx::query!("INSERT INTO legal_acceptances(tenant,cart_id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,cart_id) DO UPDATE SET data=EXCLUDED.data",
        tenant, cart, data).execute(e).await?;
    Ok(())
}
