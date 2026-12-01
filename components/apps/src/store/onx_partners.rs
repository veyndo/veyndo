//! onX partner connections, their durable event queues and their write receipts: the only SQL on the three onx_* tables.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// One partner connection as Studio lists it and the onX server admits it; columns checked at compile time.
pub struct Partner {
    pub id: String,
    pub name: String,
    pub capabilities: Value,
    pub events: Value,
    pub sales_channel_id: Option<String>,
    pub locale: Option<String>,
    pub key_id: String,
    pub active: bool,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub pending: i64,
}

/// A partner to create: its credential is an integration key created in the same request.
pub struct NewPartner<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub name: &'a str,
    pub capabilities: &'a Value,
    pub events: &'a Value,
    pub sales_channel_id: Option<&'a str>,
    pub locale: Option<&'a str>,
    pub key_id: &'a str,
    pub credential_digest: &'a str,
}

/// The changeable settings of a partner at the revision the merchant saw.
pub struct PartnerUpdate<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub revision: i64,
    pub name: &'a str,
    pub events: &'a Value,
    pub sales_channel_id: Option<&'a str>,
    pub locale: Option<&'a str>,
    pub active: bool,
}

/// The shop's partners, newest first, with the number of events they have not acknowledged.
pub async fn list(a: &State, tenant: &str) -> Result<Vec<Partner>> {
    Ok(sqlx::query_as!(
        Partner,
        r#"SELECT p.id,p.name,p.capabilities,p.events,p.sales_channel_id,p.locale,p.key_id,p.active,p.revision,p.created_at::text AS "created_at!",p.updated_at::text AS "updated_at!",(SELECT count(*) FROM onx_deliveries d WHERE d.tenant=p.tenant AND d.partner_id=p.id AND d.state<>'acknowledged') AS "pending!" FROM onx_partners p WHERE p.tenant=$1 ORDER BY p.created_at DESC LIMIT 100"#,
        tenant
    )
    .fetch_all(&a.db)
    .await?)
}

/// One partner of the shop.
pub async fn get(a: &State, tenant: &str, id: &str) -> Result<Option<Partner>> {
    Ok(sqlx::query_as!(
        Partner,
        r#"SELECT p.id,p.name,p.capabilities,p.events,p.sales_channel_id,p.locale,p.key_id,p.active,p.revision,p.created_at::text AS "created_at!",p.updated_at::text AS "updated_at!",(SELECT count(*) FROM onx_deliveries d WHERE d.tenant=p.tenant AND d.partner_id=p.id AND d.state<>'acknowledged') AS "pending!" FROM onx_partners p WHERE p.tenant=$1 AND p.id=$2"#,
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?)
}

/// The partner a credential belongs to within the shop the request was admitted for.
pub async fn by_credential(a: &State, tenant: &str, digest: &str) -> Result<Option<Partner>> {
    Ok(sqlx::query_as!(
        Partner,
        r#"SELECT p.id,p.name,p.capabilities,p.events,p.sales_channel_id,p.locale,p.key_id,p.active,p.revision,p.created_at::text AS "created_at!",p.updated_at::text AS "updated_at!",0::bigint AS "pending!" FROM onx_partners p WHERE p.tenant=$1 AND p.credential_digest=$2"#,
        tenant,
        digest
    )
    .fetch_optional(&a.db)
    .await?)
}

/// How many partners the shop holds.
pub async fn count(tx: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM onx_partners WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(tx)
    .await?)
}

/// Stores a new partner.
pub async fn insert(tx: &mut PgConnection, p: NewPartner<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO onx_partners(tenant,id,name,capabilities,events,sales_channel_id,locale,key_id,credential_digest) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        p.tenant,
        p.id,
        p.name,
        p.capabilities,
        p.events,
        p.sales_channel_id,
        p.locale,
        p.key_id,
        p.credential_digest
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Saves a partner's settings when its revision is still the one the merchant saw; false when it moved.
pub async fn update(tx: &mut PgConnection, p: PartnerUpdate<'_>) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE onx_partners SET name=$4,events=$5,sales_channel_id=$6,locale=$7,active=$8,revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 AND revision=$3",
        p.tenant,
        p.id,
        p.revision,
        p.name,
        p.events,
        p.sales_channel_id,
        p.locale,
        p.active
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// Locks one partner for a capture or a revocation; `None` when it does not exist.
pub async fn lock(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<(bool, String)>> {
    Ok(sqlx::query!(
        "SELECT active,key_id FROM onx_partners WHERE tenant=$1 AND id=$2 FOR SHARE",
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?
    .map(|r| (r.active, r.key_id)))
}

/// Deactivates a partner for good after its key was revoked.
pub async fn deactivate(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE onx_partners SET active=false,revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Queues one outbox event for every active partner of the shop subscribed to its onX type; a replay inserts nothing.
pub async fn project(
    tx: &mut PgConnection,
    tenant: &str,
    event: i64,
    kind: &str,
    order_id: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO onx_deliveries(tenant,partner_id,event_id,type,order_id) SELECT tenant,id,$2,$3,$4 FROM onx_partners WHERE tenant=$1 AND active AND events ? $3 ON CONFLICT DO NOTHING",
        tenant,
        event,
        kind,
        order_id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// One queued partner event as the partner and the Studio event log read it.
pub struct Delivery {
    pub event_id: i64,
    pub r#type: String,
    pub order_id: Option<String>,
    pub state: String,
    pub attempts: i32,
    pub created_at: String,
    pub delivered_at: Option<String>,
    pub acknowledged_at: Option<String>,
}

/// Hands the partner its oldest unacknowledged events and counts the attempt; a lost response hands them out again.
pub async fn take(
    tx: &mut PgConnection,
    tenant: &str,
    partner: &str,
    limit: i64,
) -> Result<Vec<Delivery>> {
    Ok(sqlx::query_as!(
        Delivery,
        r#"WITH due AS (SELECT event_id FROM onx_deliveries WHERE tenant=$1 AND partner_id=$2 AND state<>'acknowledged' ORDER BY event_id LIMIT $3 FOR UPDATE)
        UPDATE onx_deliveries d SET state='delivered',attempts=attempts+1,delivered_at=now() FROM due WHERE d.tenant=$1 AND d.partner_id=$2 AND d.event_id=due.event_id
        RETURNING d.event_id,d.type AS "type",d.order_id,d.state,d.attempts,d.created_at::text AS "created_at!",d.delivered_at::text AS delivered_at,d.acknowledged_at::text AS acknowledged_at"#,
        tenant,
        partner,
        limit
    )
    .fetch_all(tx)
    .await?)
}

/// Acknowledges delivered events of the partner; an event acknowledged before stays acknowledged.
pub async fn acknowledge(
    tx: &mut PgConnection,
    tenant: &str,
    partner: &str,
    events: &[i64],
) -> Result<u64> {
    Ok(sqlx::query!(
        "UPDATE onx_deliveries SET state='acknowledged',acknowledged_at=now() WHERE tenant=$1 AND partner_id=$2 AND event_id=ANY($3) AND state='delivered'",
        tenant,
        partner,
        events
    )
    .execute(tx)
    .await?
    .rows_affected())
}

/// Queues one acknowledged or delivered event of the partner again; false when it does not exist.
pub async fn redeliver(
    tx: &mut PgConnection,
    tenant: &str,
    partner: &str,
    event: i64,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE onx_deliveries SET state='pending',acknowledged_at=NULL WHERE tenant=$1 AND partner_id=$2 AND event_id=$3",
        tenant,
        partner,
        event
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// The partner's event log, newest first, before an event ID when paging.
pub async fn log(
    a: &State,
    tenant: &str,
    partner: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Delivery>> {
    Ok(sqlx::query_as!(
        Delivery,
        r#"SELECT event_id,type AS "type",order_id,state,attempts,created_at::text AS "created_at!",delivered_at::text AS delivered_at,acknowledged_at::text AS acknowledged_at FROM onx_deliveries WHERE tenant=$1 AND partner_id=$2 AND ($3::bigint IS NULL OR event_id<$3) ORDER BY event_id DESC LIMIT $4"#,
        tenant,
        partner,
        before,
        limit
    )
    .fetch_all(&a.db)
    .await?)
}

/// The stored first response to a partner request key and the fingerprint of that request.
pub struct Receipt {
    pub fingerprint: String,
    pub response: Value,
}

/// The stored first response to a partner request key, if any.
pub async fn receipt(
    a: &State,
    tenant: &str,
    partner: &str,
    tool: &str,
    key: &str,
) -> Result<Option<Receipt>> {
    Ok(sqlx::query_as!(
        Receipt,
        "SELECT fingerprint,response FROM onx_receipts WHERE tenant=$1 AND partner_id=$2 AND tool=$3 AND request_key=$4",
        tenant,
        partner,
        tool,
        key
    )
    .fetch_optional(&a.db)
    .await?)
}

/// Stores the first response to a partner request key; a concurrent first response wins and is returned instead.
pub async fn remember(
    a: &State,
    tenant: &str,
    partner: &str,
    (tool, key): (&str, &str),
    fingerprint: &str,
    response: &Value,
) -> Result<Receipt> {
    sqlx::query!(
        "INSERT INTO onx_receipts(tenant,partner_id,tool,request_key,fingerprint,response) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
        tenant,
        partner,
        tool,
        key,
        fingerprint,
        response
    )
    .execute(&a.db)
    .await?;
    Ok(receipt(a, tenant, partner, tool, key)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?)
}

/// The onX return responses stored for the given return cases, by case ID.
pub async fn return_snapshots(
    a: &State,
    tenant: &str,
    cases: &[String],
) -> Result<Vec<(String, Value)>> {
    Ok(sqlx::query!(
        r#"SELECT response->'return'->>'id' AS "id!",response FROM onx_receipts WHERE tenant=$1 AND tool='create-return' AND response->'return'->>'id'=ANY($2)"#,
        tenant,
        cases
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.response))
    .collect())
}
