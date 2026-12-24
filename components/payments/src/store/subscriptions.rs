//! SQL of core-driven subscriptions: plan terms per product, payment consents, subscriptions and their billing cycles; the worker claims due rows with SKIP LOCKED. Columns checked at compile time.
use crate::domain::subscriptions::Plan;
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::{Result, conflict};

/// A product's plan as the merchant edits it.
pub struct PlanRow {
    pub product_id: String,
    pub product_name: Option<String>,
    pub interval_unit: String,
    pub interval_count: i32,
    pub trial_days: i32,
    pub retry_days: Vec<i32>,
    pub final_status: String,
    pub active: bool,
    pub revision: i64,
}

impl PlanRow {
    pub fn plan(&self) -> Plan {
        Plan {
            interval_unit: self.interval_unit.clone(),
            interval_count: self.interval_count,
            trial_days: self.trial_days,
            retry_days: self.retry_days.clone(),
            final_status: self.final_status.clone(),
            active: self.active,
        }
    }
}

/// The shop's plans with their product names.
pub async fn plans<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Vec<PlanRow>> {
    Ok(sqlx::query_as!(
        PlanRow,
        r#"SELECT s.product_id,p.name AS "product_name?",s.interval_unit,s.interval_count,s.trial_days,s.retry_days,s.final_status,s.active,s.revision FROM payment_subscription_plans s LEFT JOIN products p ON p.tenant=s.tenant AND p.id=s.product_id WHERE s.tenant=$1 ORDER BY s.product_id LIMIT 500"#,
        tenant
    )
    .fetch_all(db)
    .await?)
}

/// The active plans among the given products.
pub async fn plans_of(
    tx: &mut PgConnection,
    tenant: &str,
    products: &[String],
) -> Result<Vec<PlanRow>> {
    Ok(sqlx::query_as!(
        PlanRow,
        r#"SELECT s.product_id,NULL::text AS "product_name?",s.interval_unit,s.interval_count,s.trial_days,s.retry_days,s.final_status,s.active,s.revision FROM payment_subscription_plans s WHERE s.tenant=$1 AND s.product_id = ANY($2) AND s.active"#,
        tenant,
        products
    )
    .fetch_all(tx)
    .await?)
}

/// Creates or replaces a product's plan when the stored revision is still the expected one (0 creates).
pub async fn save_plan(
    tx: &mut PgConnection,
    tenant: &str,
    product: &str,
    plan: &Plan,
    revision: i64,
) -> Result<i64> {
    let product_exists = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND id=$2) AS "exists!""#,
        tenant,
        product
    )
    .fetch_one(&mut *tx)
    .await?;
    if !product_exists {
        return Err(veyndo_core::Error(
            veyndo_core::StatusCode::NOT_FOUND,
            "Product not found".into(),
        ));
    }
    let saved = if revision == 0 {
        sqlx::query_scalar!(
            "INSERT INTO payment_subscription_plans(tenant,product_id,interval_unit,interval_count,trial_days,retry_days,final_status,active) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING RETURNING revision",
            tenant, product, plan.interval_unit, plan.interval_count, plan.trial_days, &plan.retry_days, plan.final_status, plan.active
        )
        .fetch_optional(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar!(
            "UPDATE payment_subscription_plans SET interval_unit=$3,interval_count=$4,trial_days=$5,retry_days=$6,final_status=$7,active=$8,revision=revision+1,updated_at=now() WHERE tenant=$1 AND product_id=$2 AND revision=$9 RETURNING revision",
            tenant, product, plan.interval_unit, plan.interval_count, plan.trial_days, &plan.retry_days, plan.final_status, plan.active, revision
        )
        .fetch_optional(&mut *tx)
        .await?
    };
    saved.ok_or(conflict("Plan changed; reload it"))
}

/// A recorded payment consent.
pub struct NewConsent<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub customer: &'a str,
    pub instrument: &'a str,
    pub scope: &'a str,
    pub version: &'a str,
    pub channel: &'a str,
}

/// Records the consent of a saved instrument once.
pub async fn record_consent(tx: &mut PgConnection, c: &NewConsent<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO payment_consents(tenant,id,customer_id,instrument_id,scope,text_version,channel) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
        c.tenant, c.id, c.customer, c.instrument, c.scope, c.version, c.channel
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Revokes the instrument's consents; subscriptions charged through it need a new method.
pub async fn revoke_consents(tx: &mut PgConnection, tenant: &str, instrument: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_consents SET revoked_at=coalesce(revoked_at,now()) WHERE tenant=$1 AND instrument_id=$2",
        tenant,
        instrument
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Whether a subscription of the customer may still charge them.
pub async fn running(conn: &mut PgConnection, tenant: &str, customer: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM payment_subscriptions WHERE tenant=$1 AND customer_id=$2 AND status NOT IN ('cancelled','unpaid')) AS "running!""#,
        tenant,
        customer
    )
    .fetch_one(conn)
    .await?)
}

/// Whether a subscription, named by its id or by the order that started it, charges another period.
pub async fn goes_on(
    conn: &mut PgConnection,
    tenant: &str,
    id: Option<&str>,
    first_order: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM payment_subscriptions WHERE tenant=$1 AND (id=$2 OR initial_order_id=$3) AND NOT cancel_at_period_end AND status NOT IN ('cancelled','unpaid')) AS "goes_on!""#,
        tenant,
        id,
        first_order
    )
    .fetch_one(conn)
    .await?)
}

/// A new subscription created from its paid signup order.
pub struct NewSubscription<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub customer: &'a str,
    pub instrument: &'a str,
    pub consent: &'a str,
    pub order: &'a str,
    pub attempt: &'a str,
    pub product: &'a str,
    pub plan: &'a Value,
    pub status: &'a str,
    pub amount: i64,
    pub currency: &'a str,
    pub scale: i16,
    pub unit: &'a str,
    pub count: i32,
    pub start: &'a str,
    pub end: &'a str,
    pub trial_end: Option<&'a str>,
}

/// Inserts the subscription and its paid first cycle; a signup creates at most one subscription.
pub async fn create(tx: &mut PgConnection, s: &NewSubscription<'_>) -> Result<bool> {
    let inserted = sqlx::query!(
        "INSERT INTO payment_subscriptions(tenant,id,customer_id,instrument_id,consent_id,initial_order_id,initial_attempt_id,product_id,plan,status,amount_minor,currency,currency_scale,interval_unit,interval_count,current_period_start,current_period_end,trial_end) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16::text::timestamptz,$17::text::timestamptz,$18::text::timestamptz) ON CONFLICT (tenant,initial_attempt_id) DO NOTHING",
        s.tenant, s.id, s.customer, s.instrument, s.consent, s.order, s.attempt, s.product, s.plan, s.status, s.amount, s.currency, s.scale, s.unit, s.count, s.start, s.end, s.trial_end
    )
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if inserted {
        sqlx::query!(
            "INSERT INTO payment_subscription_cycles(tenant,subscription_id,sequence,period_start,period_end,amount_minor,status,order_id,attempt_id,attempts) VALUES($1,$2,1,$3::text::timestamptz,$4::text::timestamptz,$5,'paid',$6,$7,1)",
            s.tenant, s.id, s.start, s.end, s.amount, s.order, s.attempt
        )
        .execute(tx)
        .await?;
    }
    Ok(inserted)
}

/// One subscription as merchants and customers see it.
pub struct Subscription {
    pub id: String,
    pub customer_id: String,
    pub customer_email: Option<String>,
    pub instrument_id: String,
    pub instrument_active: bool,
    pub initial_order_id: String,
    pub product_id: String,
    pub product_name: Option<String>,
    pub plan: Value,
    pub status: String,
    pub amount_minor: i64,
    pub currency: String,
    pub currency_scale: i16,
    pub interval_unit: String,
    pub interval_count: i32,
    pub current_period_start: String,
    pub current_period_end: String,
    pub trial_end: Option<String>,
    pub cancel_at_period_end: bool,
    pub paused_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub sequence: i32,
    pub revision: i64,
    pub created_at: String,
}

/// The shop's subscriptions (or one customer's), newest first, at most 200.
pub async fn list<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    customer: Option<&str>,
) -> Result<Vec<Subscription>> {
    Ok(sqlx::query_as!(
        Subscription,
        r#"SELECT s.id,s.customer_id,c.email AS "customer_email?",s.instrument_id,(i.state='active') AS "instrument_active!",s.initial_order_id,s.product_id,p.name AS "product_name?",s.plan,s.status,s.amount_minor,s.currency,s.currency_scale,s.interval_unit,s.interval_count,to_jsonb(s.current_period_start)#>>'{}' AS "current_period_start!",to_jsonb(s.current_period_end)#>>'{}' AS "current_period_end!",to_jsonb(s.trial_end)#>>'{}' AS trial_end,s.cancel_at_period_end,to_jsonb(s.paused_at)#>>'{}' AS paused_at,to_jsonb(s.cancelled_at)#>>'{}' AS cancelled_at,s.sequence,s.revision,to_jsonb(s.created_at)#>>'{}' AS "created_at!"
           FROM payment_subscriptions s JOIN payment_instruments i ON i.tenant=s.tenant AND i.id=s.instrument_id LEFT JOIN customers c ON c.tenant=s.tenant AND c.id=s.customer_id LEFT JOIN products p ON p.tenant=s.tenant AND p.id=s.product_id
           WHERE s.tenant=$1 AND ($2::text IS NULL OR s.customer_id=$2) ORDER BY s.created_at DESC LIMIT 200"#,
        tenant,
        customer
    )
    .fetch_all(db)
    .await?)
}

/// One cycle of a subscription.
pub struct Cycle {
    pub sequence: i32,
    pub period_start: String,
    pub period_end: String,
    pub amount_minor: i64,
    pub status: String,
    pub order_id: Option<String>,
    pub attempt_id: Option<String>,
    pub attempts: i32,
    pub next_retry_at: Option<String>,
    pub decline_code: Option<String>,
    pub action_url: Option<String>,
}

/// The latest 50 cycles of a subscription, newest first.
pub async fn cycles<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    id: &str,
) -> Result<Vec<Cycle>> {
    Ok(sqlx::query_as!(
        Cycle,
        r#"SELECT sequence,to_jsonb(period_start)#>>'{}' AS "period_start!",to_jsonb(period_end)#>>'{}' AS "period_end!",amount_minor,status,order_id,attempt_id,attempts,to_jsonb(next_retry_at)#>>'{}' AS next_retry_at,decline_code,action_url FROM payment_subscription_cycles WHERE tenant=$1 AND subscription_id=$2 ORDER BY sequence DESC LIMIT 50"#,
        tenant,
        id
    )
    .fetch_all(db)
    .await?)
}

/// The fields a subscription command and the worker change.
pub struct Locked {
    pub tenant: String,
    pub id: String,
    pub customer_id: String,
    pub instrument_id: String,
    pub consent_id: String,
    pub initial_order_id: String,
    pub initial_attempt_id: String,
    pub plan: Value,
    pub status: String,
    pub amount_minor: i64,
    pub currency: String,
    pub interval_unit: String,
    pub interval_count: i32,
    pub current_period_end: String,
    pub cancel_at_period_end: bool,
    pub sequence: i32,
    pub revision: i64,
}

/// Locks one subscription of the shop (optionally of one customer).
pub async fn lock(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    customer: Option<&str>,
) -> Result<Option<Locked>> {
    Ok(sqlx::query_as!(
        Locked,
        r#"SELECT tenant,id,customer_id,instrument_id,consent_id,initial_order_id,initial_attempt_id,plan,status,amount_minor,currency,interval_unit,interval_count,to_jsonb(current_period_end)#>>'{}' AS "current_period_end!",cancel_at_period_end,sequence,revision FROM payment_subscriptions WHERE tenant=$1 AND id=$2 AND ($3::text IS NULL OR customer_id=$3) FOR UPDATE"#,
        tenant,
        id,
        customer
    )
    .fetch_optional(tx)
    .await?)
}

/// The subscriptions an order started, by id.
pub async fn of_order(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM payment_subscriptions WHERE tenant=$1 AND initial_order_id=$2 ORDER BY id",
        tenant,
        order
    )
    .fetch_all(conn)
    .await?)
}

/// Locks the subscription a signup order started.
pub async fn lock_of_order(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<Option<Locked>> {
    Ok(sqlx::query_as!(
        Locked,
        r#"SELECT tenant,id,customer_id,instrument_id,consent_id,initial_order_id,initial_attempt_id,plan,status,amount_minor,currency,interval_unit,interval_count,to_jsonb(current_period_end)#>>'{}' AS "current_period_end!",cancel_at_period_end,sequence,revision FROM payment_subscriptions WHERE tenant=$1 AND initial_order_id=$2 FOR UPDATE"#,
        tenant,
        order
    )
    .fetch_optional(tx)
    .await?)
}

/// Claims one subscription whose period ended (or whose pause ends) and that has no open cycle, of one shop or of all the
/// shared worker serves. One of a shop that moved here waits until the provider account of its payment method is connected
/// again, so no charge fails and no customer is reminded meanwhile.
pub async fn lock_due(tx: &mut PgConnection, shop: Option<&str>) -> Result<Option<Locked>> {
    Ok(sqlx::query_as!(
        Locked,
        r#"SELECT s.tenant,s.id,s.customer_id,s.instrument_id,s.consent_id,s.initial_order_id,s.initial_attempt_id,s.plan,s.status,s.amount_minor,s.currency,s.interval_unit,s.interval_count,to_jsonb(s.current_period_end)#>>'{}' AS "current_period_end!",s.cancel_at_period_end,s.sequence,s.revision
           FROM payment_subscriptions s
           WHERE ((s.status IN ('active','trialing') AND s.current_period_end <= economic_now()) OR (s.status='paused' AND s.resume_at <= economic_now()))
             AND CASE WHEN $1::text IS NULL THEN NOT keeps_own_time(s.tenant) ELSE s.tenant=$1 END
             AND NOT EXISTS(SELECT 1 FROM payment_subscription_cycles c WHERE c.tenant=s.tenant AND c.subscription_id=s.id AND c.status IN ('pending','charging','retrying','action_required'))
             AND public.veyndo_shop_open(s.tenant)
             AND NOT EXISTS(SELECT 1 FROM payment_instruments i JOIN payment_provider_accounts a ON a.tenant=i.tenant AND a.app=i.provider AND a.account_ref=i.account_ref WHERE i.tenant=s.tenant AND i.id=s.instrument_id AND a.data ? 'awaitingReconnect')
           ORDER BY s.current_period_end LIMIT 1 FOR UPDATE OF s SKIP LOCKED"#,
        shop
    )
    .fetch_optional(tx)
    .await?)
}

/// Stores a new state and period of a subscription.
pub struct Change<'a> {
    pub status: &'a str,
    pub period_start: Option<&'a str>,
    pub period_end: Option<&'a str>,
    pub sequence: i32,
    pub cancel_at_period_end: bool,
}

pub async fn update(tx: &mut PgConnection, tenant: &str, id: &str, c: &Change<'_>) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        "UPDATE payment_subscriptions SET status=$3,current_period_start=coalesce($4::text::timestamptz,current_period_start),current_period_end=coalesce($5::text::timestamptz,current_period_end),sequence=$6,cancel_at_period_end=$7,paused_at=CASE WHEN $3='paused' THEN coalesce(paused_at,economic_now()) END,resume_at=CASE WHEN $3='paused' THEN resume_at END,cancelled_at=CASE WHEN $3 IN ('cancelled','unpaid') THEN coalesce(cancelled_at,economic_now()) END,revision=revision+1,updated_at=now() WHERE tenant=$1 AND id=$2 RETURNING revision",
        tenant, id, c.status, c.period_start, c.period_end, c.sequence, c.cancel_at_period_end
    )
    .fetch_one(tx)
    .await?)
}

/// Opens the next cycle of a subscription as `charging` with its renewal order and attempt.
pub async fn open_cycle(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    sequence: i32,
    (start, end): (&str, &str),
    amount: i64,
    (order, attempt): (&str, &str),
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO payment_subscription_cycles(tenant,subscription_id,sequence,period_start,period_end,amount_minor,status,order_id,attempt_id,attempts) VALUES($1,$2,$3,$4::text::timestamptz,$5::text::timestamptz,$6,'charging',$7,$8,1)",
        tenant, id, sequence, start, end, amount, order, attempt
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Records a cycle that could not be charged because the saved instrument or its consent is gone.
pub async fn open_cycle_failed(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    sequence: i32,
    (start, end): (&str, &str),
    amount: i64,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO payment_subscription_cycles(tenant,subscription_id,sequence,period_start,period_end,amount_minor,status,decline_code) VALUES($1,$2,$3,$4::text::timestamptz,$5::text::timestamptz,$6,'failed','other')",
        tenant, id, sequence, start, end, amount
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// A cycle whose charge may have an outcome, with its attempt's ledger state.
pub struct Open {
    pub tenant: String,
    pub subscription_id: String,
    pub sequence: i32,
    pub period_start: String,
    pub period_end: String,
    pub status: String,
    pub order_id: Option<String>,
    pub attempt_id: Option<String>,
    pub attempts: i32,
    pub attempt_state: Option<String>,
    pub attempt_context: Option<Value>,
    pub approval_url: Option<String>,
    pub due: bool,
}

/// Claims one open cycle: a charge with a new ledger state, or a retry that is due, of one shop or of all the shared worker
/// serves.
pub async fn lock_open(tx: &mut PgConnection, shop: Option<&str>) -> Result<Option<Open>> {
    Ok(sqlx::query_as!(
        Open,
        r#"SELECT c.tenant,c.subscription_id,c.sequence,to_jsonb(c.period_start)#>>'{}' AS "period_start!",to_jsonb(c.period_end)#>>'{}' AS "period_end!",c.status,c.order_id,c.attempt_id,c.attempts,p.state AS "attempt_state?",p.provider_context AS "attempt_context?",p.approval_url AS "approval_url?",(c.status='retrying' AND c.next_retry_at<=economic_now()) AS "due!"
           FROM payment_subscription_cycles c LEFT JOIN payment_attempts p ON p.tenant=c.tenant AND p.id=c.attempt_id
           WHERE public.veyndo_shop_open(c.tenant) AND CASE WHEN $1::text IS NULL THEN NOT keeps_own_time(c.tenant) ELSE c.tenant=$1 END
              AND ((c.status='charging' AND (p.state IN ('captured','authorized','partially_captured','partially_refunded','refunded','cancelled','expired') OR (p.state='ready' AND p.provider_context->>'authenticationRequired'='true')))
              OR (c.status='action_required' AND p.state IN ('captured','authorized','partially_captured','partially_refunded','refunded','cancelled','expired'))
              OR (c.status='retrying' AND c.next_retry_at<=economic_now() AND NOT EXISTS(SELECT 1 FROM payment_subscriptions s JOIN payment_instruments i ON i.tenant=s.tenant AND i.id=s.instrument_id JOIN payment_provider_accounts a ON a.tenant=i.tenant AND a.app=i.provider AND a.account_ref=i.account_ref WHERE s.tenant=c.tenant AND s.id=c.subscription_id AND a.data ? 'awaitingReconnect')))
           ORDER BY c.updated_at LIMIT 1 FOR UPDATE OF c SKIP LOCKED"#,
        shop
    )
    .fetch_optional(tx)
    .await?)
}

/// Stores a cycle's new state.
pub struct CycleChange<'a> {
    pub status: &'a str,
    pub order: Option<&'a str>,
    pub attempt: Option<&'a str>,
    pub attempts: i32,
    pub next_retry_at: Option<&'a str>,
    pub decline_code: Option<&'a str>,
    pub action_url: Option<&'a str>,
}

pub async fn update_cycle(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    sequence: i32,
    c: &CycleChange<'_>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_subscription_cycles SET status=$4,order_id=coalesce($5,order_id),attempt_id=coalesce($6,attempt_id),attempts=$7,next_retry_at=$8::text::timestamptz,decline_code=$9,action_url=$10,updated_at=now() WHERE tenant=$1 AND subscription_id=$2 AND sequence=$3",
        tenant, id, sequence, c.status, c.order, c.attempt, c.attempts, c.next_retry_at, c.decline_code, c.action_url
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Voids the open cycles of a cancelled subscription; a charge already submitted still reconciles in the ledger.
pub async fn void_open_cycles(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_subscription_cycles SET status='void',next_retry_at=NULL,updated_at=now() WHERE tenant=$1 AND subscription_id=$2 AND status IN ('pending','retrying','action_required')",
        tenant,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The saved instrument a renewal charges, if still active, with its provider binding.
pub struct Charging {
    pub reference: String,
    pub provider: String,
    pub adapter_version: String,
    pub account_ref: String,
    pub environment: String,
    pub method: String,
    pub consent_active: bool,
}

pub async fn charging(
    tx: &mut PgConnection,
    tenant: &str,
    instrument: &str,
    consent: &str,
) -> Result<Option<Charging>> {
    Ok(sqlx::query_as!(
        Charging,
        r#"SELECT i.reference,i.provider,i.adapter_version,i.account_ref,i.environment,i.method,EXISTS(SELECT 1 FROM payment_consents k WHERE k.tenant=i.tenant AND k.id=$3 AND k.scope='off_session' AND k.revoked_at IS NULL) AS "consent_active!" FROM payment_instruments i WHERE i.tenant=$1 AND i.id=$2 AND i.state='active' FOR SHARE"#,
        tenant,
        instrument,
        consent
    )
    .fetch_optional(tx)
    .await?)
}

/// The order a subscription was signed up with.
pub async fn order(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<Value> {
    veyndo_orders::store::payment_ledger::order_document(tx, tenant, id).await
}

/// The cart a subscription's signup order was placed from.
pub async fn order_cart(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<String> {
    veyndo_orders::store::payment_ledger::order_cart_id(tx, tenant, id)
        .await?
        .ok_or_else(|| veyndo_core::Error::from(sqlx::Error::RowNotFound))
}

/// The provider context of the signup attempt, the template of every renewal attempt.
pub async fn attempt_context(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<(Value, String, i16)> {
    let r = sqlx::query!(
        "SELECT provider_context,currency,currency_scale FROM payment_attempts WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_one(tx)
    .await?;
    Ok((r.provider_context, r.currency, r.currency_scale))
}

/// Inserts a renewal attempt for its renewal order.
pub struct NewAttempt<'a> {
    pub id: &'a str,
    pub tenant: &'a str,
    pub order: &'a str,
    pub provider: &'a str,
    pub version: &'a str,
    pub amount: i64,
    pub currency: &'a str,
    pub environment: &'a str,
    pub context: &'a Value,
    pub scale: i16,
}

pub async fn insert_attempt(tx: &mut PgConnection, n: &NewAttempt<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,amount_minor,currency,environment,bn_code,provider_context,currency_scale) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'',$9,$10)",
        n.id, n.tenant, n.order, n.provider, n.version, n.amount, n.currency, n.environment, n.context, n.scale
    )
    .execute(tx)
    .await?;
    Ok(())
}
