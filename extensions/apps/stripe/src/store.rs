//! PostgreSQL records of the Stripe service under forced tenant RLS: account bindings, attempt intents, performed captures/refunds, saved-method handles and webhook events.
use crate::failure::{Failure, Outcome};
use serde_json::Value;
use sqlx::Row;
use veyndo_connector_runtime::Store;
use veyndo_connector_runtime::store::Tx;

/// One Connect account binding of a shop channel.
#[derive(Clone, Debug)]
pub struct Account {
    pub tenant: String,
    pub reference: String,
    pub channel: String,
    pub account_id: Option<String>,
    pub onboarding: String,
    pub state: String,
}

fn account(r: &sqlx::postgres::PgRow) -> Account {
    Account {
        tenant: r.get("tenant"),
        reference: r.get("ref"),
        channel: r.get("channel"),
        account_id: r.get("account_id"),
        onboarding: r.get("onboarding"),
        state: r.get("state"),
    }
}

/// A static account query with its filter, so every statement stays a literal.
macro_rules! account_sql {
    ($tail:literal) => {
        concat!(
            "SELECT tenant,ref,channel,account_id,onboarding,state FROM connector_stripe_accounts ",
            $tail
        )
    };
}

/// The current (newest, not disconnected) binding of a channel.
pub async fn binding(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    channel: &str,
) -> Outcome<Option<Account>> {
    Ok(sqlx::query(account_sql!("WHERE tenant=$1 AND environment=$2 AND channel=$3 AND state<>'disconnected' ORDER BY updated_at DESC LIMIT 1"))
        .bind(t).bind(env).bind(channel)
        .fetch_optional(&mut **tx).await?.as_ref().map(account))
}

/// A binding by its opaque reference, whatever its state; old attempts keep their original account.
pub async fn account_by_ref(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    reference: &str,
) -> Outcome<Option<Account>> {
    Ok(sqlx::query(account_sql!(
        "WHERE tenant=$1 AND environment=$2 AND ref=$3"
    ))
    .bind(t)
    .bind(env)
    .bind(reference)
    .fetch_optional(&mut **tx)
    .await?
    .as_ref()
    .map(account))
}

/// The live binding of a Stripe account across tenants (system scope; webhooks only).
pub async fn account_by_stripe_id(
    store: &Store,
    env: &str,
    account_id: &str,
) -> Outcome<Option<Account>> {
    let mut tx = store.system().await?;
    Ok(sqlx::query(account_sql!("WHERE environment=$1 AND account_id=$2 ORDER BY (state<>'disconnected') DESC, updated_at DESC LIMIT 1"))
        .bind(env).bind(account_id)
        .fetch_optional(&mut *tx).await?.as_ref().map(account))
}

pub async fn insert_account(tx: &mut Tx<'_>, env: &str, a: &Account) -> Outcome<()> {
    sqlx::query("INSERT INTO connector_stripe_accounts(tenant,environment,ref,channel,account_id,onboarding,state) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(tenant,environment,ref) DO NOTHING")
        .bind(&a.tenant).bind(env).bind(&a.reference).bind(&a.channel).bind(&a.account_id).bind(&a.onboarding).bind(&a.state)
        .execute(&mut **tx).await.map_err(exclusive)?;
    Ok(())
}

pub async fn update_account(tx: &mut Tx<'_>, env: &str, a: &Account) -> Outcome<()> {
    sqlx::query("UPDATE connector_stripe_accounts SET account_id=$4,state=$5,updated_at=now() WHERE tenant=$1 AND environment=$2 AND ref=$3")
        .bind(&a.tenant).bind(env).bind(&a.reference).bind(&a.account_id).bind(&a.state)
        .execute(&mut **tx).await.map_err(exclusive)?;
    Ok(())
}

fn exclusive(e: sqlx::Error) -> Failure {
    if e.as_database_error()
        .is_some_and(|d| d.is_unique_violation())
    {
        Failure::Conflict("This Stripe account is already connected to another shop")
    } else {
        Failure::Storage
    }
}

/// The PaymentIntent created for a core attempt.
#[derive(Clone, Debug)]
pub struct Intent {
    pub tenant: String,
    pub attempt: String,
    pub intent_id: String,
    pub account_ref: String,
    pub account_id: String,
    pub adapter_version: String,
    pub data: Value,
}

fn intent(r: &sqlx::postgres::PgRow) -> Intent {
    Intent {
        tenant: r.get("tenant"),
        attempt: r.get("attempt_id"),
        intent_id: r.get("intent_id"),
        account_ref: r.get("account_ref"),
        account_id: r.get("account_id"),
        adapter_version: r.get("adapter_version"),
        data: r.get("data"),
    }
}

/// A static intent query with its filter, so every statement stays a literal.
macro_rules! intent_sql {
    ($tail:literal) => {
        concat!("SELECT tenant,attempt_id,intent_id,account_ref,account_id,adapter_version,data FROM connector_stripe_intents ", $tail)
    };
}

pub async fn intent_of(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    attempt: &str,
) -> Outcome<Option<Intent>> {
    Ok(sqlx::query(intent_sql!(
        "WHERE tenant=$1 AND environment=$2 AND attempt_id=$3"
    ))
    .bind(t)
    .bind(env)
    .bind(attempt)
    .fetch_optional(&mut **tx)
    .await?
    .as_ref()
    .map(intent))
}

/// The attempt of a PaymentIntent across tenants (system scope; webhooks only).
pub async fn intent_by_remote(
    store: &Store,
    env: &str,
    intent_id: &str,
) -> Outcome<Option<Intent>> {
    let mut tx = store.system().await?;
    Ok(
        sqlx::query(intent_sql!("WHERE environment=$1 AND intent_id=$2"))
            .bind(env)
            .bind(intent_id)
            .fetch_optional(&mut *tx)
            .await?
            .as_ref()
            .map(intent),
    )
}

/// Records the attempt's PaymentIntent; an existing different intent for the attempt is a conflict.
pub async fn insert_intent(tx: &mut Tx<'_>, env: &str, i: &Intent) -> Outcome<()> {
    sqlx::query("INSERT INTO connector_stripe_intents(tenant,environment,attempt_id,intent_id,account_ref,account_id,adapter_version,data) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(tenant,environment,attempt_id) DO NOTHING")
        .bind(&i.tenant).bind(env).bind(&i.attempt).bind(&i.intent_id).bind(&i.account_ref).bind(&i.account_id).bind(&i.adapter_version).bind(&i.data)
        .execute(&mut **tx).await?;
    let stored = intent_of(tx, &i.tenant, env, &i.attempt).await?;
    if stored.is_none_or(|s| s.intent_id != i.intent_id) {
        return Err(Failure::Conflict(
            "Attempt already has another PaymentIntent",
        ));
    }
    Ok(())
}

/// A capture or refund the service performed under one core request key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub request_key: String,
    pub object_id: String,
    pub amount: i64,
    pub seq: i32,
}

pub async fn operations(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    attempt: &str,
    kind: &str,
) -> Outcome<Vec<Operation>> {
    let rows = sqlx::query("SELECT request_key,object_id,amount_minor,seq FROM connector_stripe_operations WHERE tenant=$1 AND environment=$2 AND attempt_id=$3 AND kind=$4 ORDER BY seq")
        .bind(t).bind(env).bind(attempt).bind(kind)
        .fetch_all(&mut **tx).await?;
    Ok(rows
        .iter()
        .map(|r| Operation {
            request_key: r.get("request_key"),
            object_id: r.get("object_id"),
            amount: r.get("amount_minor"),
            seq: r.get("seq"),
        })
        .collect())
}

/// Reserves the next operation sequence for a request key, or returns the earlier reservation of the same key.
/// `scope` is the attempt's tenant, environment and id.
pub async fn reserve_operation(
    tx: &mut Tx<'_>,
    (t, env, attempt): (&str, &str, &str),
    kind: &str,
    key: &str,
    amount: i64,
    object: &str,
) -> Outcome<Operation> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,7311))")
        .bind(format!("{t}:{env}:{attempt}:{kind}"))
        .execute(&mut **tx)
        .await?;
    let all = operations(tx, t, env, attempt, kind).await?;
    if let Some(found) = all.iter().find(|o| o.request_key == key) {
        if found.amount != amount {
            return Err(Failure::Conflict("Request key reused with another amount"));
        }
        return Ok(found.clone());
    }
    let seq = all.last().map_or(1, |o| o.seq + 1);
    let object_id = object.replace("{seq}", &seq.to_string());
    sqlx::query("INSERT INTO connector_stripe_operations(tenant,environment,attempt_id,kind,request_key,object_id,amount_minor,seq) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(t).bind(env).bind(attempt).bind(kind).bind(key).bind(&object_id).bind(amount).bind(seq)
        .execute(&mut **tx).await?;
    Ok(Operation {
        request_key: key.into(),
        object_id,
        amount,
        seq,
    })
}

pub async fn set_operation_object(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    attempt: &str,
    kind: &str,
    key: &str,
    object: &str,
) -> Outcome<()> {
    sqlx::query("UPDATE connector_stripe_operations SET object_id=$6 WHERE tenant=$1 AND environment=$2 AND attempt_id=$3 AND kind=$4 AND request_key=$5")
        .bind(t).bind(env).bind(attempt).bind(kind).bind(key).bind(object)
        .execute(&mut **tx).await?;
    Ok(())
}

/// A saved payment method handle: the opaque reference the core stores and the Stripe objects behind it.
#[derive(Clone, Debug)]
pub struct Instrument {
    pub reference: String,
    pub account_id: String,
    pub customer_id: String,
    pub payment_method_id: String,
    pub consent_id: String,
    pub state: String,
}

pub async fn instrument(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    reference: &str,
) -> Outcome<Option<Instrument>> {
    let row = sqlx::query("SELECT reference,account_id,customer_id,payment_method_id,consent_id,state FROM connector_stripe_instruments WHERE tenant=$1 AND environment=$2 AND reference=$3")
        .bind(t).bind(env).bind(reference)
        .fetch_optional(&mut **tx).await?;
    Ok(row.map(|r| Instrument {
        reference: r.get("reference"),
        account_id: r.get("account_id"),
        customer_id: r.get("customer_id"),
        payment_method_id: r.get("payment_method_id"),
        consent_id: r.get("consent_id"),
        state: r.get("state"),
    }))
}

pub async fn insert_instrument(tx: &mut Tx<'_>, t: &str, env: &str, i: &Instrument) -> Outcome<()> {
    sqlx::query("INSERT INTO connector_stripe_instruments(tenant,environment,reference,account_id,customer_id,payment_method_id,consent_id,state) VALUES($1,$2,$3,$4,$5,$6,$7,'active') ON CONFLICT(tenant,environment,reference) DO NOTHING")
        .bind(t).bind(env).bind(&i.reference).bind(&i.account_id).bind(&i.customer_id).bind(&i.payment_method_id).bind(&i.consent_id)
        .execute(&mut **tx).await?;
    Ok(())
}

pub async fn revoke_instrument(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    reference: &str,
) -> Outcome<()> {
    sqlx::query("UPDATE connector_stripe_instruments SET state='revoked' WHERE tenant=$1 AND environment=$2 AND reference=$3")
        .bind(t).bind(env).bind(reference)
        .execute(&mut **tx).await?;
    Ok(())
}

/// Marks every handle of a detached or deactivated Stripe payment method revoked (system scope; webhooks only).
pub async fn revoke_payment_method(
    store: &Store,
    env: &str,
    account_id: &str,
    payment_method: &str,
) -> Outcome<u64> {
    let mut tx = store.system().await?;
    let done = sqlx::query("UPDATE connector_stripe_instruments SET state='revoked' WHERE environment=$1 AND account_id=$2 AND payment_method_id=$3 AND state='active'")
        .bind(env).bind(account_id).bind(payment_method)
        .execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    Ok(done)
}

/// Records a received event once; returns whether it was already forwarded.
pub async fn record_event(
    store: &Store,
    t: &str,
    env: &str,
    id: &str,
    kind: &str,
    account: &str,
) -> Outcome<bool> {
    let mut tx = store.tx(t).await?;
    sqlx::query("INSERT INTO connector_stripe_events(tenant,environment,event_id,type,account_id) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,environment,event_id) DO NOTHING")
        .bind(t).bind(env).bind(id).bind(kind).bind(account)
        .execute(&mut *tx).await?;
    let forwarded: bool = sqlx::query_scalar("SELECT forwarded_at IS NOT NULL FROM connector_stripe_events WHERE tenant=$1 AND environment=$2 AND event_id=$3")
        .bind(t).bind(env).bind(id)
        .fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(forwarded)
}

pub async fn finish_event(
    store: &Store,
    t: &str,
    env: &str,
    id: &str,
    outcome: &str,
) -> Outcome<()> {
    let mut tx = store.tx(t).await?;
    sqlx::query("UPDATE connector_stripe_events SET forwarded_at=now(),outcome=$4 WHERE tenant=$1 AND environment=$2 AND event_id=$3")
        .bind(t).bind(env).bind(id).bind(outcome)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Drops a reservation whose Stripe request was definitively refused, so it never counts as performed.
pub async fn delete_operation(
    tx: &mut Tx<'_>,
    t: &str,
    env: &str,
    attempt: &str,
    kind: &str,
    key: &str,
) -> Outcome<()> {
    sqlx::query("DELETE FROM connector_stripe_operations WHERE tenant=$1 AND environment=$2 AND attempt_id=$3 AND kind=$4 AND request_key=$5")
        .bind(t).bind(env).bind(attempt).bind(kind).bind(key)
        .execute(&mut **tx).await?;
    Ok(())
}

/// Drops capture reservations Stripe's captured total does not contain. A request older than a minute has either
/// arrived or never will, so its amount is free again.
pub async fn drop_missing_captures(
    tx: &mut Tx<'_>,
    (t, env, attempt): (&str, &str, &str),
    confirmed: &[String],
) -> Outcome<()> {
    sqlx::query("DELETE FROM connector_stripe_operations WHERE tenant=$1 AND environment=$2 AND attempt_id=$3 AND kind='capture' AND object_id<>ALL($4) AND created_at<now()-interval '60 seconds'")
        .bind(t).bind(env).bind(attempt).bind(confirmed)
        .execute(&mut **tx).await?;
    Ok(())
}
