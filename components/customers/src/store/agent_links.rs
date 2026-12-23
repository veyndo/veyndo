//! Registered personal agents, the shopper's agent links (codes and tokens by digest only), the link customer session, and the consent and approval of purchases made under a link. What a link may still spend is counted by the kernel. Columns checked at compile time.
use crate::domain::agent_links::{Asked, Controls};
use serde::Serialize;
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::store::purchase_limits::{self, Mandate, agent_link_limit};
use veyndo_core::{Result, conflict};

/// Whether the shop lets shoppers link personal agents (off until the merchant turns it on) and the setting's revision.
pub async fn linking<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
) -> Result<(bool, i64)> {
    Ok(sqlx::query!(
        "SELECT linking,revision FROM agent_gateway_settings WHERE tenant=$1",
        t
    )
    .fetch_optional(db)
    .await?
    .map_or((false, 0), |r| (r.linking, r.revision)))
}

/// Switches account linking at the expected revision (0 creates); the new revision, or none on a stale write.
pub async fn save_linking(
    tx: &mut PgConnection,
    t: &str,
    enabled: bool,
    expected: i64,
    actor: &str,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO agent_gateway_settings(tenant,linking,updated_by) SELECT $1,$2,$3 WHERE $4::bigint=0 OR EXISTS(SELECT 1 FROM agent_gateway_settings WHERE tenant=$1) ON CONFLICT (tenant) DO UPDATE SET linking=EXCLUDED.linking,updated_by=EXCLUDED.updated_by,revision=agent_gateway_settings.revision+1,updated_at=now() WHERE agent_gateway_settings.revision=$4::bigint RETURNING revision",
        t,
        enabled,
        actor,
        expected
    )
    .fetch_optional(tx)
    .await?)
}

/// A personal agent a shop registered (an OAuth client).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub client_id: String,
    pub redirect_uris: Value,
    /// The verified agent identity (`web_bot_auth:<host>`, `visa_tap:<keyid>`) every link request must carry, if bound.
    pub identity: Option<String>,
    pub active: bool,
    pub revision: i64,
}

pub async fn agents<'e>(db: impl Executor<'e, Database = Postgres>, t: &str) -> Result<Vec<Agent>> {
    Ok(sqlx::query_as!(
        Agent,
        "SELECT id,name,client_id,redirect_uris,identity,active,revision FROM personal_agents WHERE tenant=$1 ORDER BY name,id LIMIT 200",
        t
    )
    .fetch_all(db)
    .await?)
}

pub async fn agent_by_client<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    client_id: &str,
) -> Result<Option<Agent>> {
    Ok(sqlx::query_as!(
        Agent,
        "SELECT id,name,client_id,redirect_uris,identity,active,revision FROM personal_agents WHERE tenant=$1 AND client_id=$2",
        t,
        client_id
    )
    .fetch_optional(db)
    .await?)
}

/// Registers or revises an agent at its expected revision (0 creates); the new revision, or none on a stale write or a client ID another agent holds.
pub async fn save_agent(
    tx: &mut PgConnection,
    t: &str,
    agent: &Agent,
    expected: i64,
    actor: &str,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO personal_agents(tenant,id,name,client_id,redirect_uris,identity,active,created_by) SELECT $1,$2,$3,$4,$5,$6,$7,$8 WHERE $9::bigint=0 OR EXISTS(SELECT 1 FROM personal_agents WHERE tenant=$1 AND id=$2) ON CONFLICT (tenant,id) DO UPDATE SET name=EXCLUDED.name,client_id=EXCLUDED.client_id,redirect_uris=EXCLUDED.redirect_uris,identity=EXCLUDED.identity,active=EXCLUDED.active,revision=personal_agents.revision+1,updated_at=now() WHERE personal_agents.revision=$9::bigint RETURNING revision",
        t,
        agent.id,
        agent.name,
        agent.client_id,
        agent.redirect_uris,
        agent.identity,
        agent.active,
        actor,
        expected
    )
    .fetch_optional(tx)
    .await?)
}

/// Records an authorization request that waits ten minutes for the shopper's consent.
pub async fn request(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    agent: &str,
    request: (&[String], &str, Option<&str>, &str),
) -> Result<()> {
    let (scopes, redirect, state, challenge) = request;
    sqlx::query!(
        "DELETE FROM agent_links WHERE tenant=$1 AND status='requested' AND request_expires_at<now() - interval '1 hour'",
        t
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO agent_links(tenant,id,agent_id,requested_scopes,redirect_uri,client_state,code_challenge,request_expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,now() + interval '10 minutes')",
        t,
        id,
        agent,
        scopes,
        redirect,
        state,
        challenge
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// An authorization request the shopper can still answer.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub agent_bound: bool,
    pub requested_scopes: Vec<String>,
    #[serde(skip)]
    pub redirect_uri: String,
    #[serde(skip)]
    pub client_state: Option<String>,
}

pub async fn pending<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    id: &str,
) -> Result<Option<Pending>> {
    Ok(sqlx::query_as!(
        Pending,
        r#"SELECT l.id,l.agent_id,a.name AS agent_name,(a.identity IS NOT NULL) AS "agent_bound!",l.requested_scopes,l.redirect_uri,l.client_state FROM agent_links l JOIN personal_agents a ON a.tenant=l.tenant AND a.id=l.agent_id WHERE l.tenant=$1 AND l.id=$2 AND l.status='requested' AND l.code_digest IS NULL AND l.request_expires_at>now() AND a.active"#,
        t,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The shopper's consent: binds the customer, the granted scopes and controls and issues the one-time code; false when the request was already answered or expired.
pub async fn consent(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    customer: &str,
    scopes: &[String],
    controls: &Controls,
    code_digest: &str,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE agent_links SET customer_id=$3,scopes=$4,order_limit_minor=$5,period=$6,period_limit_minor=$7,currency=$8,approval_mode=$9,code_digest=$10,code_expires_at=now() + interval '1 minute',updated_at=now() WHERE tenant=$1 AND id=$2 AND status='requested' AND code_digest IS NULL AND request_expires_at>now()",
        t,
        id,
        customer,
        scopes,
        controls.order_limit_minor,
        controls.period,
        controls.period_limit_minor,
        controls.currency,
        controls.approval_mode,
        code_digest
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// The shopper declined: the request is forgotten.
pub async fn decline(tx: &mut PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM agent_links WHERE tenant=$1 AND id=$2 AND status='requested' AND code_digest IS NULL",
        t,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// A code waiting for its token exchange.
#[derive(Debug)]
pub struct Code {
    pub id: String,
    pub agent_id: String,
    pub code_challenge: String,
    pub redirect_uri: String,
    pub customer_id: Option<String>,
    pub scopes: Vec<String>,
}

/// Takes the code: it can be exchanged once, within its minute.
pub async fn take_code(tx: &mut PgConnection, t: &str, code_digest: &str) -> Result<Option<Code>> {
    Ok(sqlx::query_as!(
        Code,
        "UPDATE agent_links SET code_digest=NULL,code_expires_at=NULL WHERE tenant=$1 AND code_digest=$2 AND status='requested' AND code_expires_at>now() RETURNING id,agent_id,code_challenge,redirect_uri,customer_id,scopes",
        t,
        code_digest
    )
    .fetch_optional(tx)
    .await?)
}

/// Issues a token pair to the link and opens its customer session under `session_digest` (the digest of a discarded random value); the previous session ends. False when the link is gone.
pub async fn issue(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    digests: (&str, &str, &str),
) -> Result<bool> {
    let (access_digest, refresh_digest, session_digest) = digests;
    let previous = sqlx::query!(
        "SELECT session_digest FROM agent_links WHERE tenant=$1 AND id=$2 AND status IN ('requested','active') FOR UPDATE",
        t,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(previous) = previous else {
        return Ok(false);
    };
    if let Some(old) = &previous.session_digest {
        close_session(&mut *tx, t, old).await?;
    }
    let customer = sqlx::query_scalar!(
        "UPDATE agent_links SET status='active',access_digest=$3,refresh_digest=$4,session_digest=$5,access_expires_at=now() + interval '1 hour',linked_at=COALESCE(linked_at,now()),updated_at=now() WHERE tenant=$1 AND id=$2 RETURNING customer_id",
        t,
        id,
        access_digest,
        refresh_digest,
        session_digest
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO customer_sessions(digest,tenant,email,expires_at) SELECT $1,c.tenant,c.email,now() + interval '1 hour' FROM customers c WHERE c.tenant=$2 AND c.id=$3 AND c.active",
        session_digest,
        t,
        customer
    )
    .execute(&mut *tx)
    .await?;
    Ok(true)
}

/// The active link of a refresh token, locked for rotation.
pub async fn by_refresh(
    tx: &mut PgConnection,
    t: &str,
    refresh_digest: &str,
) -> Result<Option<(String, String, Vec<String>)>> {
    Ok(sqlx::query!(
        "SELECT id,agent_id,scopes FROM agent_links WHERE tenant=$1 AND refresh_digest=$2 AND status='active' FOR UPDATE",
        t,
        refresh_digest
    )
    .fetch_optional(tx)
    .await?
    .map(|r| (r.id, r.agent_id, r.scopes)))
}

/// What a link token admits on this request.
#[derive(Debug, Clone)]
pub struct Grant {
    pub id: String,
    /// The link's customer session; set on the request as a server-side buyer, never as a client token.
    pub session_digest: String,
    pub agent_id: String,
    pub agent_name: String,
    pub agent_identity: Option<String>,
    pub customer_id: String,
    pub scopes: Vec<String>,
    pub approval_mode: String,
}

/// The unexpired active link of an access token whose agent and customer are still active.
pub async fn grant<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    access_digest: &str,
) -> Result<Option<Grant>> {
    Ok(sqlx::query_as!(
        Grant,
        r#"SELECT l.id,l.session_digest AS "session_digest!",l.agent_id,a.name AS agent_name,a.identity AS agent_identity,l.customer_id AS "customer_id!",l.scopes,l.approval_mode FROM agent_links l JOIN personal_agents a ON a.tenant=l.tenant AND a.id=l.agent_id JOIN customers c ON c.tenant=l.tenant AND c.id=l.customer_id WHERE l.tenant=$1 AND l.access_digest=$2 AND l.status='active' AND l.access_expires_at>now() AND l.session_digest IS NOT NULL AND a.active AND c.active"#,
        t,
        access_digest
    )
    .fetch_optional(db)
    .await?)
}

/// Marks the link used, at most once a minute.
pub async fn touch<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    id: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE agent_links SET last_used_at=now() WHERE tenant=$1 AND id=$2 AND (last_used_at IS NULL OR last_used_at<now() - interval '1 minute')",
        t,
        id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Ends a link customer session.
pub async fn close_session(tx: &mut PgConnection, t: &str, digest: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM customer_sessions WHERE tenant=$1 AND digest=$2",
        t,
        digest
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Revokes a link (of this customer, when given): tokens and the session end at once; the link stays visible as revoked.
pub async fn revoke(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    customer: Option<&str>,
) -> Result<bool> {
    let old = sqlx::query!(
        "UPDATE agent_links l SET status='revoked',revoked_at=now(),updated_at=now(),access_digest=NULL,refresh_digest=NULL,session_digest=NULL,access_expires_at=NULL,code_digest=NULL,revision=l.revision+1 FROM (SELECT id,session_digest FROM agent_links WHERE tenant=$1 AND id=$2 AND ($3::text IS NULL OR customer_id=$3) AND status='active' FOR UPDATE) o WHERE l.tenant=$1 AND l.id=o.id RETURNING o.session_digest",
        t,
        id,
        customer
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(old) = old else {
        return Ok(false);
    };
    if let Some(digest) = old.session_digest {
        close_session(tx, t, &digest).await?;
    }
    Ok(true)
}

/// RFC 7009: the link a presented access or refresh token belongs to, for revocation.
pub async fn by_token<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    digest: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM agent_links WHERE tenant=$1 AND (access_digest=$2 OR refresh_digest=$2) AND status='active'",
        t,
        digest
    )
    .fetch_optional(db)
    .await?)
}

/// Deletes the shopper's agent profile: the link, its purchases' approval records and its session. Orders stay.
pub async fn delete(tx: &mut PgConnection, t: &str, id: &str, customer: &str) -> Result<bool> {
    let old = sqlx::query!(
        "DELETE FROM agent_links WHERE tenant=$1 AND id=$2 AND customer_id=$3 RETURNING session_digest",
        t,
        id,
        customer
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(old) = old else {
        return Ok(false);
    };
    if let Some(digest) = old.session_digest {
        close_session(tx, t, &digest).await?;
    }
    Ok(true)
}

/// One link as its shopper (or, with the email only under PII permission, the merchant) sees it.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub agent_bound: bool,
    pub status: String,
    pub scopes: Vec<String>,
    pub order_limit_minor: Option<i64>,
    pub period: String,
    pub period_limit_minor: Option<i64>,
    pub currency: Option<String>,
    pub approval_mode: String,
    pub revision: i64,
    pub linked_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_email: Option<String>,
    pub purchases: i64,
    /// What the limit has bound in the current period, in the currency of the limits. None for a link without a currency, and until its limit stands in the kernel.
    pub spent_minor: Option<i64>,
    /// What is left of the limit per period, if there is one.
    pub left_minor: Option<i64>,
}

/// The customer's linked agents, newest first.
pub async fn customer_links<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    customer: &str,
) -> Result<Vec<Link>> {
    Ok(sqlx::query_as!(
        Link,
        r#"SELECT l.id,l.agent_id,a.name AS agent_name,(a.identity IS NOT NULL) AS "agent_bound!",l.status,l.scopes,l.order_limit_minor,l.period,l.period_limit_minor,l.currency,l.approval_mode,l.revision,extract(epoch FROM l.linked_at)::bigint AS linked_at,extract(epoch FROM l.last_used_at)::bigint AS last_used_at,extract(epoch FROM l.revoked_at)::bigint AS revoked_at,NULL::text AS customer_id,NULL::text AS customer_email,(SELECT count(*) FROM agent_link_purchases p WHERE p.tenant=l.tenant AND p.link_id=l.id AND p.status='placed') AS "purchases!",b.bound AS "spent_minor?",CASE WHEN l.period_limit_minor IS NOT NULL AND b.bound IS NOT NULL THEN GREATEST(l.period_limit_minor-b.bound,0) END AS left_minor FROM agent_links l JOIN personal_agents a ON a.tenant=l.tenant AND a.id=l.agent_id CROSS JOIN LATERAL (SELECT CASE WHEN l.currency IS NOT NULL THEN public.kernel_mandate_bound(l.tenant,'agent-link:'||l.id) END AS bound) b WHERE l.tenant=$1 AND l.customer_id=$2 AND l.status<>'requested' ORDER BY l.created_at DESC LIMIT 100"#,
        t,
        customer
    )
    .fetch_all(db)
    .await?)
}

/// Every link of the shop for merchant visibility, newest first.
pub async fn merchant_links<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
) -> Result<Vec<Link>> {
    Ok(sqlx::query_as!(
        Link,
        r#"SELECT l.id,l.agent_id,a.name AS agent_name,(a.identity IS NOT NULL) AS "agent_bound!",l.status,l.scopes,l.order_limit_minor,l.period,l.period_limit_minor,l.currency,l.approval_mode,l.revision,extract(epoch FROM l.linked_at)::bigint AS linked_at,extract(epoch FROM l.last_used_at)::bigint AS last_used_at,extract(epoch FROM l.revoked_at)::bigint AS revoked_at,l.customer_id,c.email AS "customer_email?",(SELECT count(*) FROM agent_link_purchases p WHERE p.tenant=l.tenant AND p.link_id=l.id AND p.status='placed') AS "purchases!",b.bound AS "spent_minor?",CASE WHEN l.period_limit_minor IS NOT NULL AND b.bound IS NOT NULL THEN GREATEST(l.period_limit_minor-b.bound,0) END AS left_minor FROM agent_links l JOIN personal_agents a ON a.tenant=l.tenant AND a.id=l.agent_id CROSS JOIN LATERAL (SELECT CASE WHEN l.currency IS NOT NULL THEN public.kernel_mandate_bound(l.tenant,'agent-link:'||l.id) END AS bound) b LEFT JOIN customers c ON c.tenant=l.tenant AND c.id=l.customer_id WHERE l.tenant=$1 AND l.status<>'requested' ORDER BY l.created_at DESC LIMIT 200"#,
        t
    )
    .fetch_all(db)
    .await?)
}

/// The shopper changes a link's controls at its expected revision; the new revision, or none.
pub async fn save_controls(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    customer: &str,
    controls: &Controls,
    expected: i64,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "UPDATE agent_links SET order_limit_minor=$4,period=$5,period_limit_minor=$6,currency=$7,approval_mode=$8,revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 AND customer_id=$3 AND status='active' AND revision=$9 RETURNING revision",
        t,
        id,
        customer,
        controls.order_limit_minor,
        controls.period,
        controls.period_limit_minor,
        controls.currency,
        controls.approval_mode,
        expected
    )
    .fetch_optional(tx)
    .await?)
}

/// Locks an active link and reads its approval mode before a purchase is judged; none when it was revoked.
pub async fn lock_active(tx: &mut PgConnection, t: &str, id: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT approval_mode FROM agent_links WHERE tenant=$1 AND id=$2 AND status='active' FOR UPDATE",
        t,
        id
    )
    .fetch_optional(tx)
    .await?)
}

/// The kernel's limit of a link with what it has bound in the current period, held until the transaction ends. The link of a shop that was moving while the limits were taken over gets it here.
pub async fn limit(tx: &mut PgConnection, t: &str, link: &str) -> Result<Mandate> {
    let name = agent_link_limit(link);
    if let Some(limit) = purchase_limits::standing(tx, t, &name, true).await? {
        return Ok(limit);
    }
    sqlx::query!(
        "SELECT public.customers_keep_link_limit(l, l.status='active') FROM agent_links l WHERE l.tenant=$1 AND l.id=$2",
        t,
        link
    )
    .fetch_optional(&mut *tx)
    .await?;
    purchase_limits::standing(tx, t, &name, true)
        .await?
        .ok_or(conflict("The limit of this link is not available"))
}

/// What is recorded about the purchase of a cart revision.
#[derive(Debug)]
pub struct Known {
    pub id: String,
    pub status: String,
    pub amount_minor: i64,
    pub currency: String,
}

impl Known {
    /// Whether it still answers what is asked now: it is about this amount, its order did not end, and it is no approval of a shopper who meanwhile chose never to be asked.
    pub fn stands(&self, asked: &Asked<'_>, mode: &str) -> bool {
        (self.amount_minor, self.currency.as_str()) == (asked.amount_minor, asked.currency)
            && self.status != "released"
            && !(self.status == "approved" && mode == "never")
    }
}

/// The purchase record of a cart revision under a link, if any.
pub async fn purchase_for_cart(
    tx: &mut PgConnection,
    t: &str,
    link: &str,
    cart: (&str, i64),
) -> Result<Option<Known>> {
    Ok(sqlx::query_as!(
        Known,
        "SELECT id,status,amount_minor,currency FROM agent_link_purchases WHERE tenant=$1 AND link_id=$2 AND cart_id=$3 AND cart_revision=$4 FOR UPDATE",
        t,
        link,
        cart.0,
        cart.1
    )
    .fetch_optional(tx)
    .await?)
}

/// The state a purchase under a link is recorded in.
#[derive(Clone, Copy, Debug)]
pub enum Purchased<'a> {
    /// The shopper has to approve it, for this reason.
    Waits(&'a str),
    /// It counts against the limit, for this order.
    Placed(&'a str),
}

/// Records a purchase under a link: waiting for approval with its reason, or placed with its order.
pub async fn insert_purchase(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    link: &str,
    asked: &Asked<'_>,
    state: Purchased<'_>,
) -> Result<()> {
    let (status, reason, order) = match state {
        Purchased::Waits(reason) => ("awaiting_approval", Some(reason), None),
        Purchased::Placed(order) => ("placed", None, Some(order)),
    };
    sqlx::query!(
        "INSERT INTO agent_link_purchases(tenant,id,link_id,cart_id,cart_revision,amount_minor,currency,status,reason,summary,order_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        t,
        id,
        link,
        asked.cart.0,
        asked.cart.1,
        asked.amount_minor,
        asked.currency,
        status,
        reason,
        asked.summary,
        order
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Forgets a purchase record that no order references (released, or decided for another amount) before the cart revision is judged again.
pub async fn forget(tx: &mut PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM agent_link_purchases WHERE tenant=$1 AND id=$2 AND order_id IS NULL AND status<>'placed'",
        t,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Notes the order of an approved purchase, or of one the previous release reserved.
pub async fn place(tx: &mut PgConnection, t: &str, id: &str, order: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE agent_link_purchases SET status='placed',order_id=$3,updated_at=now() WHERE tenant=$1 AND id=$2 AND status IN ('approved','reserved')",
        t,
        id,
        order
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The purchase of an order that still counts, as the limit and the reference it counts under.
pub async fn counted(
    tx: &mut PgConnection,
    t: &str,
    order: &str,
) -> Result<Option<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT link_id,id FROM agent_link_purchases WHERE tenant=$1 AND order_id=$2 AND status IN ('reserved','placed') FOR UPDATE",
        t,
        order
    )
    .fetch_optional(tx)
    .await?
    .map(|r| (agent_link_limit(&r.link_id), r.id)))
}

/// Notes that the purchase of an ended order no longer counts.
pub async fn release(tx: &mut PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE agent_link_purchases SET status='released',updated_at=now() WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// One purchase under a link, for the shopper's review and approval.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LinkPurchase {
    pub id: String,
    pub link_id: String,
    pub agent_name: String,
    pub status: String,
    pub reason: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub summary: Value,
    pub order_id: Option<String>,
    pub created_at: i64,
}

/// The customer's recent purchases under their links, pending approvals first. One whose order ended stays in the list as `released`.
pub async fn customer_purchases<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    customer: &str,
) -> Result<Vec<LinkPurchase>> {
    Ok(sqlx::query_as!(
        LinkPurchase,
        r#"SELECT p.id,p.link_id,a.name AS agent_name,p.status,p.reason,p.amount_minor,p.currency,p.summary,p.order_id,extract(epoch FROM p.created_at)::bigint AS "created_at!" FROM agent_link_purchases p JOIN agent_links l ON l.tenant=p.tenant AND l.id=p.link_id JOIN personal_agents a ON a.tenant=l.tenant AND a.id=l.agent_id WHERE p.tenant=$1 AND l.customer_id=$2 AND (p.status IN ('awaiting_approval','approved','declined','placed') OR (p.status='released' AND p.order_id IS NOT NULL)) ORDER BY (p.status='awaiting_approval') DESC,p.created_at DESC LIMIT 100"#,
        t,
        customer
    )
    .fetch_all(db)
    .await?)
}

/// The shopper approves or declines a waiting purchase of one of their links; false when it no longer waits.
pub async fn decide<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    id: &str,
    customer: &str,
    approve: bool,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE agent_link_purchases p SET status=CASE WHEN $4 THEN 'approved' ELSE 'declined' END,decided_at=now(),updated_at=now() FROM agent_links l WHERE p.tenant=$1 AND p.id=$2 AND l.tenant=p.tenant AND l.id=p.link_id AND l.customer_id=$3 AND l.status='active' AND p.status='awaiting_approval'",
        t,
        id,
        customer,
        approve
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// The customer's ID of an email, for the signed-in shopper.
pub async fn customer_id<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    email: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM customers WHERE tenant=$1 AND email=$2 AND active",
        t,
        email
    )
    .fetch_optional(db)
    .await?)
}

/// The email of an active customer ID, for reads a link scope admits.
pub async fn customer_email<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    id: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT email FROM customers WHERE tenant=$1 AND id=$2 AND active",
        t,
        id
    )
    .fetch_optional(db)
    .await?)
}
