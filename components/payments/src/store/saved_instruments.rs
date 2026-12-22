//! Customer-owned saved instruments expose only redacted metadata; immediate revocation and provider cleanup share payment jobs.
use crate::store::jobs::enqueue_tx;
use crate::types::events::InstrumentRevoked;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, Result, State, StatusCode, conflict};

/// The provider methods of an installed manifest.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct VaultManifest {
    id: Value,
    #[serde(deserialize_with = "lenient")]
    payment_provider: VaultProvider,
}

/// The methods of a payment provider contract.
#[derive(Deserialize, Default)]
#[serde(default)]
struct VaultProvider {
    methods: Value,
}

/// A provider method and its capabilities.
#[derive(Deserialize, Default)]
#[serde(default)]
struct VaultMethod {
    id: Value,
    capabilities: Value,
}

pub async fn list(a: &State, t: &str, customer: &str) -> Result<Value> {
    let rows=sqlx::query!("SELECT id,provider,method,environment,metadata,created_at::text FROM payment_instruments WHERE tenant=$1 AND customer_id=$2 AND state='active' ORDER BY created_at DESC LIMIT 32", t, customer).fetch_all(&a.db).await?;
    let manifests:Vec<Value>=sqlx::query_scalar!("SELECT manifest FROM app_packages WHERE tenant=$1 AND active AND manifest->'paymentProvider' IS NOT NULL", t).fetch_all(&a.db).await?;
    let methods = vault_methods(&manifests, &["vault"]);
    // Off-session (subscription) consent is offered only for methods that can also charge merchant-initiated.
    let recurring = vault_methods(&manifests, &["vault", "recurring"]);
    Ok(
        json!({"supportedMethods":methods,"recurringMethods":recurring,"elements":rows.iter().map(|r|json!({"id":r.id,"provider":r.provider,"method":r.method,"environment":r.environment,"metadata":r.metadata,"createdAt":r.created_at})).collect::<Vec<_>>() }),
    )
}

/// The checkout ids of installed methods that declare every listed capability.
fn vault_methods(manifests: &[Value], required: &[&str]) -> Vec<String> {
    manifests
        .iter()
        .map(view::<VaultManifest>)
        .flat_map(|m| {
            m.payment_provider
                .methods
                .as_array()
                .into_iter()
                .flatten()
                .map(view::<VaultMethod>)
                .filter(|method| {
                    method
                        .capabilities
                        .as_array()
                        .is_some_and(|v| required.iter().all(|r| v.iter().any(|c| c == *r)))
                })
                .filter_map(|method| {
                    Some(format!(
                        "{}-{}",
                        m.id.as_str()?.replace('_', "-"),
                        method.id.as_str()?.replace('_', "-")
                    ))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
/// Revokes one instrument of a customer and queues its removal at the provider.
pub async fn revoke(a: &State, t: &str, customer: &str, id: &str, key: &str) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    let revoked = revoke_tx(&mut tx, t, customer, id, key).await?;
    tx.commit().await?;
    Ok(revoked)
}

/// Revokes every active instrument of a customer; refuses while a subscription still charges one.
pub async fn revoke_all(tx: &mut PgConnection, t: &str, customer: &str) -> Result<()> {
    if crate::store::subscriptions::running(&mut *tx, t, customer).await? {
        return Err(conflict(
            "This customer has a running subscription; end it first",
        ));
    }
    let active = sqlx::query_scalar!(
        "SELECT id FROM payment_instruments WHERE tenant=$1 AND customer_id=$2 AND state='active' ORDER BY id",
        t,
        customer
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in active {
        revoke_tx(&mut *tx, t, customer, &id, &format!("erasure:{id}")).await?;
    }
    Ok(())
}

async fn revoke_tx(
    tx: &mut PgConnection,
    t: &str,
    customer: &str,
    id: &str,
    key: &str,
) -> Result<Value> {
    let attempt: Option<String> = sqlx::query_scalar!(
        "SELECT attempt_id FROM payment_instruments WHERE tenant=$1 AND customer_id=$2 AND id=$3",
        t,
        customer,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let attempt = attempt.ok_or(Error(
        StatusCode::NOT_FOUND,
        "Saved payment method unavailable".into(),
    ))?;
    sqlx::query!(
        "SELECT id FROM payment_attempts WHERE tenant=$1 AND id=$2 FOR UPDATE",
        t,
        attempt
    )
    .fetch_one(&mut *tx)
    .await?;

    let row=sqlx::query!("SELECT attempt_id,reference,state FROM payment_instruments WHERE tenant=$1 AND customer_id=$2 AND id=$3 FOR UPDATE", t, customer, id).fetch_optional(&mut *tx).await?.ok_or(Error(StatusCode::NOT_FOUND,"Saved payment method unavailable".into()))?;
    sqlx::query!("UPDATE payment_instruments SET state='revoked',revoked_at=coalesce(revoked_at,now()) WHERE tenant=$1 AND id=$2", t, id).execute(&mut *tx).await?;
    crate::store::subscriptions::revoke_consents(&mut *tx, t, id).await?;
    let job = enqueue_tx(
        &mut *tx,
        t,
        &row.attempt_id,
        "vault_revoke",
        key,
        &json!({"instrumentId":id,"reference":row.reference}),
    )
    .await?;
    if row.state == "active" {
        let revoked = InstrumentRevoked { instrument_id: id };
        veyndo_core::events::emit(&mut *tx, t, &revoked).await?;
    }
    Ok(json!({"id":id,"state":"revoked","jobId":job}))
}
