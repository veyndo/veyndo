//! Durable payment jobs: idempotent admission (one key, one fingerprint), the worker's lease, fence and outcome writes, all inside the caller's transaction. Columns checked at compile time.
use crate::domain::unclear::FOLLOWED;
use serde_json::Value;
use sqlx::{Executor, PgConnection, Postgres};
use veyndo_core::{Result, bad, conflict, hash};

/// The job a request key of the shop names.
pub fn id_of(tenant: &str, key: &str) -> String {
    hash(&format!("{tenant}:{key}"))
}

pub async fn enqueue_tx(
    tx: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
    op: &str,
    key: &str,
    v: &Value,
) -> Result<String> {
    if key.len() < 8 || key.len() > 128 {
        return Err(bad("Idempotency-Key must contain 8..128 characters"));
    }
    let fingerprint = hash(&format!("{id}:{op}:{v}"));
    let job = id_of(t, key);
    sqlx::query!("INSERT INTO payment_jobs(id,tenant,attempt_id,operation,request,fingerprint) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING", job, t, id, op, v, fingerprint).execute(&mut *tx).await?;
    let old: String = sqlx::query_scalar!(
        "SELECT fingerprint FROM payment_jobs WHERE tenant=$1 AND id=$2",
        t,
        job
    )
    .fetch_one(&mut *tx)
    .await?;
    if old != fingerprint {
        return Err(conflict(
            "Payment idempotency key used for a different operation",
        ));
    }
    Ok(job)
}

/// Records a provider event once; the count is 0 for a repeated event.
pub async fn record_inbox(
    tx: &mut PgConnection,
    (tenant, provider, event): (&str, &str, &str),
    data: &Value,
) -> Result<u64> {
    Ok(sqlx::query!("INSERT INTO payment_inbox(tenant,provider,event_id,data) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING", tenant, provider, event, data).execute(tx).await?.rows_affected())
}

/// A job as the merchant polls it.
pub struct JobStatus {
    pub id: String,
    pub state: String,
    pub error: Option<String>,
    pub attempt_id: String,
    /// The provider is still asked about its result.
    pub asking: bool,
}

/// One job of the shop.
pub async fn status<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    id: &str,
) -> Result<Option<JobStatus>> {
    Ok(sqlx::query_as!(
        JobStatus,
        r#"SELECT id,state,error,attempt_id,(state='uncertain' AND review_since IS NULL AND (unclear_since IS NOT NULL OR operation=ANY($3))) AS "asking!" FROM payment_jobs WHERE tenant=$1 AND id=$2"#,
        tenant,
        id,
        &followed()
    )
    .fetch_optional(db)
    .await?)
}

/// What a job has reached and, once it succeeded, the provider's own answer.
pub struct Outcome {
    pub id: String,
    pub attempt_id: String,
    pub operation: String,
    pub state: String,
    pub error: Option<String>,
    pub response: Option<Value>,
}

/// The outcome of one job of the shop, for a caller that reports it to another ledger.
pub async fn outcome<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    id: &str,
) -> Result<Option<Outcome>> {
    Ok(sqlx::query_as!(
        Outcome,
        "SELECT id,attempt_id,operation,state,error,response FROM payment_jobs WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// A due job the worker claims.
pub struct Due {
    pub id: String,
    pub attempt_id: String,
    pub operation: String,
    pub request: Value,
    pub attempts: i32,
    /// `queued`, `running` when its worker stopped, or `uncertain` when the provider is to be asked about it.
    pub state: String,
    pub checks: i32,
    pub refused: bool,
    /// Since how many seconds nobody knows its result.
    pub age_secs: i64,
    pub error: Option<String>,
}

/// The oldest due job of a locked attempt, locked and skipped by other workers.
pub async fn lock_due(tx: &mut PgConnection, attempt: &str) -> Result<Option<Due>> {
    Ok(sqlx::query_as!(
        Due,
        r#"SELECT id,attempt_id,operation,request,attempts,state,checks,refused,extract(epoch FROM now()-coalesce(unclear_since,now()))::bigint AS "age_secs!",error FROM payment_jobs WHERE attempt_id=$1 AND available_at<=now() AND (state='queued' OR state='running' AND lease_until<now() OR state='uncertain' AND review_since IS NULL AND (unclear_since IS NOT NULL OR operation=ANY($2)) AND (lease_until IS NULL OR lease_until<now())) ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED"#,
        attempt,
        &followed()
    )
    .fetch_optional(tx)
    .await?)
}

/// The operations that are asked about without a mark, because an earlier release left them unclear.
pub(super) fn followed() -> Vec<String> {
    FOLLOWED.map(str::to_owned).to_vec()
}

/// Leases a claimed job for sixty seconds under its new generation.
pub async fn lease(tx: &mut PgConnection, id: &str, generation: i32) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='running',attempts=$1,lease_until=now()+interval '60 seconds' WHERE id=$2", generation, id).execute(tx).await?;
    Ok(())
}

/// The lease fence of a job: its state and generation, row-locked.
pub struct Fence {
    pub state: String,
    pub attempts: i32,
    pub checks: i32,
}

/// Locks a job and reads its fence.
pub async fn lock_fence(tx: &mut PgConnection, id: &str) -> Result<Fence> {
    Ok(sqlx::query_as!(
        Fence,
        "SELECT state,attempts,checks FROM payment_jobs WHERE id=$1 FOR UPDATE",
        id
    )
    .fetch_one(tx)
    .await?)
}

/// Records a provider refund that is still pending; a repeated receipt is ignored.
pub async fn record_pending_refund(
    tx: &mut PgConnection,
    (tenant, job, attempt): (&str, &str, &str),
    remote: &str,
    amount: i64,
) -> Result<()> {
    sqlx::query!("INSERT INTO payment_refunds(tenant,job_id,attempt_id,provider_id,status,amount_minor) VALUES($1,$2,$3,$4,'pending',$5) ON CONFLICT DO NOTHING", tenant, job, attempt, remote, amount).execute(tx).await?;
    Ok(())
}

/// Puts a job the provider still works on back in the queue; the same operation asks for its result in ten seconds.
pub async fn requeue(tx: &mut PgConnection, id: &str) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='queued',available_at=now()+interval '10 seconds',lease_until=NULL WHERE id=$1", id).execute(tx).await?;
    Ok(())
}

/// Opens the savepoint that keeps a rejected remote receipt from partially mutating local state.
pub async fn begin_receipt(tx: &mut PgConnection) -> Result<()> {
    sqlx::query!("SAVEPOINT receipt").execute(tx).await?;
    Ok(())
}

/// Discards everything a rejected receipt wrote, keeping the claim.
pub async fn discard_receipt(tx: &mut PgConnection) -> Result<()> {
    sqlx::query!("ROLLBACK TO SAVEPOINT receipt")
        .execute(tx)
        .await?;
    Ok(())
}

/// Leases an unclear job for one question to the provider. The job stays unclear meanwhile, so it is never sent again
/// when this worker stops.
pub async fn lease_question(tx: &mut PgConnection, id: &str, checks: i32) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET checks=$1,unclear_since=coalesce(unclear_since,now()),lease_until=now()+interval '60 seconds' WHERE id=$2", checks, id).execute(tx).await?;
    Ok(())
}

/// Nobody knows whether the operation took place: the provider is asked about it in `wait` seconds.
pub async fn unclear(
    tx: &mut PgConnection,
    id: &str,
    error: &str,
    (refused, wait): (bool, i64),
) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='uncertain',error=$2,refused=$3,unclear_since=coalesce(unclear_since,now()),checks=0,review_since=NULL,available_at=now()+make_interval(secs => $4::bigint::double precision),lease_until=NULL WHERE id=$1", id, error, refused, wait).execute(tx).await?;
    Ok(())
}

/// The answer did not settle it; the provider is asked again in `wait` seconds.
pub async fn ask_again(tx: &mut PgConnection, id: &str, wait: i64) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET available_at=now()+make_interval(secs => $2::bigint::double precision),lease_until=NULL WHERE id=$1", id, wait).execute(tx).await?;
    Ok(())
}

/// The provider does not know the operation, so it is sent once more with its key.
pub async fn send_again(tx: &mut PgConnection, id: &str) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='queued',unclear_since=NULL,checks=0,refused=false,review_since=NULL,available_at=now(),lease_until=NULL WHERE id=$1", id).execute(tx).await?;
    Ok(())
}

/// Hands an unclear job to a person; the worker stops asking.
pub async fn hand_over(tx: &mut PgConnection, id: &str) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET review_since=now(),lease_until=NULL WHERE id=$1 AND state='uncertain'", id).execute(tx).await?;
    Ok(())
}

/// Ends an unclear job without effect. `response` names the person who found that out.
pub async fn not_executed(
    tx: &mut PgConnection,
    id: &str,
    error: &str,
    response: Option<&Value>,
) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='failed',error=$2,response=$3,lease_until=NULL,available_at=now() WHERE id=$1", id, error, response).execute(tx).await?;
    Ok(())
}

/// An unclear operation as the merchant sees it.
pub struct Unclear {
    pub id: String,
    pub attempt_id: String,
    pub order_id: String,
    pub provider: String,
    pub environment: String,
    pub operation: String,
    pub amount_minor: i64,
    pub currency: String,
    pub currency_scale: i16,
    pub since: String,
    pub checks: i32,
    pub next_check_at: Option<String>,
    pub review_since: Option<String>,
    pub age_secs: i64,
}

/// The unclear operations of the shop: those that wait for a person first, then the oldest. `id` picks one.
pub async fn unclear_of<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    id: Option<&str>,
) -> Result<Vec<Unclear>> {
    Ok(sqlx::query_as!(
        Unclear,
        r#"SELECT j.id,j.attempt_id,p.order_id,p.provider,p.environment,j.operation,coalesce((j.request->>'amountMinor')::bigint,p.amount_minor) AS "amount_minor!",p.currency,p.currency_scale,to_jsonb(coalesce(j.unclear_since,j.created_at))#>>'{}' AS "since!",j.checks,CASE WHEN j.review_since IS NULL THEN to_jsonb(j.available_at)#>>'{}' END AS next_check_at,to_jsonb(j.review_since)#>>'{}' AS review_since,extract(epoch FROM now()-coalesce(j.unclear_since,j.created_at))::bigint AS "age_secs!" FROM payment_jobs j JOIN payment_attempts p ON p.tenant=j.tenant AND p.id=j.attempt_id WHERE j.tenant=$1 AND j.state='uncertain' AND (j.unclear_since IS NOT NULL OR j.operation=ANY($2)) AND ($3::text IS NULL OR j.id=$3) ORDER BY j.review_since IS NULL,coalesce(j.unclear_since,j.created_at),j.id LIMIT 100"#,
        tenant,
        &followed(),
        id
    )
    .fetch_all(db)
    .await?)
}

/// Lets the worker ask about an unclear job at once.
pub async fn ask_now(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET review_since=NULL,unclear_since=coalesce(unclear_since,now()),available_at=now() WHERE tenant=$1 AND id=$2 AND state='uncertain'", tenant, id).execute(tx).await?;
    Ok(())
}

/// How many cancellations an attempt had. Each new try of its expiry is an operation of its own.
pub async fn cancellations(tx: &mut PgConnection, attempt: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM payment_jobs WHERE attempt_id=$1 AND operation='cancel'"#, attempt).fetch_one(tx).await?)
}

/// Marks a job uncertain that moves no money, with the provider's error.
pub async fn uncertain(tx: &mut PgConnection, id: &str, error: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_jobs SET state='uncertain',error=$1,lease_until=NULL WHERE id=$2",
        error,
        id
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Marks a job succeeded with the provider's response.
pub async fn succeeded(tx: &mut PgConnection, id: &str, response: &Value) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state='succeeded',response=$1,error=NULL,lease_until=NULL WHERE id=$2", response, id).execute(tx).await?;
    Ok(())
}

/// Drops the provider's answers and notices about the payments of these orders, which name the payer; every payment
/// keeps its amounts, states and references.
pub async fn forget_payer(tx: &mut PgConnection, tenant: &str, orders: &[String]) -> Result<()> {
    sqlx::query!(
        "UPDATE payment_jobs j SET response=NULL FROM payment_attempts p WHERE p.tenant=$1 AND p.order_id=ANY($2) AND j.tenant=p.tenant AND j.attempt_id=p.id AND j.state='succeeded' AND j.response IS NOT NULL",
        tenant,
        orders
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE payment_inbox i SET data='{}' FROM payment_attempts p WHERE p.tenant=$1 AND p.order_id=ANY($2) AND i.tenant=p.tenant AND i.provider=p.provider AND (i.data->>'attemptId'=p.id OR p.provider_order IN (i.data#>>'{resource,supplementary_data,related_ids,order_id}',i.data#>>'{resource,id}'))",
        tenant,
        orders
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Records a failed dispatch: `state` is `queued` for another try in two seconds, or the terminal `failed`/`uncertain`.
pub async fn failed(tx: &mut PgConnection, id: &str, state: &str, error: &str) -> Result<()> {
    sqlx::query!("UPDATE payment_jobs SET state=$1,error=$2,lease_until=NULL,available_at=now()+interval '2 seconds' WHERE id=$3", state, error, id).execute(tx).await?;
    Ok(())
}

/// A job of the shop's merchant overview.
pub struct Listed {
    pub id: String,
    pub attempt_id: String,
    pub operation: String,
    pub state: String,
    pub error: Option<String>,
}

/// The shop's latest 100 jobs, newest first.
pub async fn latest<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Vec<Listed>> {
    Ok(sqlx::query_as!(
        Listed,
        "SELECT id,attempt_id,operation,state,error FROM payment_jobs WHERE tenant=$1 ORDER BY created_at DESC LIMIT 100",
        tenant
    )
    .fetch_all(db)
    .await?)
}

/// A job of one attempt in the payment details.
pub struct OfAttempt {
    pub id: String,
    pub operation: String,
    pub state: String,
    pub created_at: String,
    pub attempts: i32,
    pub error: Option<String>,
    pub next_check_at: Option<String>,
    pub review: bool,
}

/// The latest 100 jobs of one attempt, newest first.
pub async fn of_attempt<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    attempt: &str,
) -> Result<Vec<OfAttempt>> {
    Ok(sqlx::query_as!(
        OfAttempt,
        r#"SELECT id,operation,state,to_jsonb(created_at)#>>'{}' AS "created_at!",attempts,error,CASE WHEN state='uncertain' AND review_since IS NULL AND (unclear_since IS NOT NULL OR operation=ANY($3)) THEN to_jsonb(available_at)#>>'{}' END AS next_check_at,(state='uncertain' AND review_since IS NOT NULL) AS "review!" FROM payment_jobs WHERE tenant=$1 AND attempt_id=$2 ORDER BY created_at DESC,id DESC LIMIT 100"#,
        tenant,
        attempt,
        &followed()
    )
    .fetch_all(db)
    .await?)
}
