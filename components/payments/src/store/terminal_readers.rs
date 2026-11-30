//! The card readers of the shop's POS channels as the provider reported them; a provider reader belongs to one shop and account. Columns checked at compile time.
use crate::service::account_rpc::Bound;
use crate::service::terminal::Reader;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::{Result, conflict, uid};

/// One stored reader.
pub struct Row {
    pub id: String,
    pub provider: String,
    pub environment: String,
    pub account_ref: String,
    pub channel: String,
    pub reader_ref: String,
    pub label: String,
    pub device_type: String,
    pub status: String,
    pub serial_number: Option<String>,
    pub removed: bool,
    pub updated_at: String,
}

/// Stores a newly registered reader; a provider reader already bound to another shop is refused.
pub async fn register(tx: &mut PgConnection, tenant: &str, b: &Bound, r: &Reader) -> Result<Row> {
    let id = uid();
    let row = sqlx::query_as!(
        Row,
        r#"INSERT INTO payment_terminal_readers(tenant,id,provider,adapter_version,environment,account_ref,channel,reader_ref,label,device_type,status,serial_number) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
           ON CONFLICT (provider,environment,account_ref,reader_ref) DO UPDATE SET label=EXCLUDED.label,device_type=EXCLUDED.device_type,status=EXCLUDED.status,serial_number=EXCLUDED.serial_number,channel=EXCLUDED.channel,removed_at=NULL,updated_at=now() WHERE payment_terminal_readers.tenant=EXCLUDED.tenant
           RETURNING id,provider,environment,account_ref,channel,reader_ref,label,device_type,status,serial_number,(removed_at IS NOT NULL) AS "removed!",to_jsonb(updated_at)#>>'{}' AS "updated_at!""#,
        tenant, id, b.app, b.version, b.environment, b.account_ref, b.channel, r.id, r.label, r.device_type, r.status, r.serial_number
    )
    .fetch_optional(tx)
    .await?;
    row.ok_or(conflict("Reader belongs to another shop"))
}

/// Updates the reported status of a known reader.
pub async fn observe(
    tx: &mut PgConnection,
    tenant: &str,
    b: &Bound,
    reader: &str,
    status: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_terminal_readers SET status=$6,updated_at=now() WHERE tenant=$1 AND provider=$2 AND environment=$3 AND account_ref=$4 AND reader_ref=$5",
        tenant, b.app, b.environment, b.account_ref, reader, status
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The channel's current readers.
pub async fn list<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    channel: &str,
) -> Result<Vec<Row>> {
    Ok(sqlx::query_as!(
        Row,
        r#"SELECT id,provider,environment,account_ref,channel,reader_ref,label,device_type,status,serial_number,(removed_at IS NOT NULL) AS "removed!",to_jsonb(updated_at)#>>'{}' AS "updated_at!" FROM payment_terminal_readers WHERE tenant=$1 AND channel=$2 AND removed_at IS NULL ORDER BY label LIMIT 100"#,
        tenant,
        channel
    )
    .fetch_all(db)
    .await?)
}

/// One reader of the shop.
pub async fn get<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    id: &str,
) -> Result<Option<Row>> {
    Ok(sqlx::query_as!(
        Row,
        r#"SELECT id,provider,environment,account_ref,channel,reader_ref,label,device_type,status,serial_number,(removed_at IS NOT NULL) AS "removed!",to_jsonb(updated_at)#>>'{}' AS "updated_at!" FROM payment_terminal_readers WHERE tenant=$1 AND id=$2"#,
        tenant,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Marks a reader removed.
pub async fn remove(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_terminal_readers SET removed_at=now(),updated_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}
