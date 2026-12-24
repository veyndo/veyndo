//! Transactional PostgreSQL store for business-model definitions, version-pinned agreements, entitlements and rental lifecycles.
use crate::domain::record_steps::{
    access_after, has_use_left, is_valid_at, rental_after, time_from_start,
};
use crate::types::events::{EntitlementChanged, ModelCompiled, RentalMoved};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Error, Result, bad, conflict, economic_time};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAgreement {
    pub agreement_id: String,
    pub model_id: String,
    pub model_version: String,
    pub compiled_digest: String,
    pub providers: Value,
    pub obligations: Value,
    pub open_obligations: i64,
    pub status: String,
    pub revision: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredEntitlement {
    pub id: String,
    pub order_id: String,
    pub subject_id: String,
    pub holder_id: String,
    pub state: String,
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    pub max_uses: Option<i64>,
    pub used_count: i64,
    pub revision: i64,
}

impl StoredEntitlement {
    /// What the agreement of the order keeps about a step of the right.
    pub fn evidence(&self, action: &str) -> Value {
        json!({
            "entitlementId": self.id,
            "subjectId": self.subject_id,
            "action": action,
            "state": self.state,
            "validFrom": self.valid_from,
            "validUntil": self.valid_until,
            "usedCount": self.used_count,
            "revision": self.revision,
        })
    }

    /// The key of the one attestation that the right was granted.
    pub fn granted_key(&self) -> String {
        format!("access:{}:granted", self.id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredRental {
    pub id: String,
    pub order_id: String,
    pub resource_key: String,
    pub allocation_id: Option<String>,
    pub state: String,
    pub deposit_minor: i64,
    pub deposit_captured_minor: i64,
    pub revision: i64,
}

/// A published version is never replaced, whoever published it.
pub fn published_with_other_content(model_id: &str, version: &str) -> Error {
    conflict(&format!(
        "{model_id}@{version} is already published with other content; choose a new version"
    ))
}

/// Persist a compiled versioned business-model definition (N05) and announce it, so the knowledge
/// projection of the model follows in the same shop's outbox order. A version is published once: the
/// same content again changes nothing, other content under the same version is refused.
pub async fn save_model_definition(
    tx: &mut PgConnection,
    tenant: &str,
    model_id: &str,
    version: &str,
    compiled_digest: &str,
    definition: &Value,
) -> Result<()> {
    let saved = sqlx::query!(
        r#"INSERT INTO business_model_definitions(tenant, model_id, version, compiled_digest, definition)
           VALUES($1, $2, $3, $4, $5)
           ON CONFLICT (tenant, model_id, version) DO NOTHING"#,
        tenant,
        model_id,
        version,
        compiled_digest,
        definition
    )
    .execute(&mut *tx)
    .await?;
    if saved.rows_affected() == 0 {
        let published = sqlx::query!(
            r#"SELECT compiled_digest, definition FROM business_model_definitions
               WHERE tenant=$1 AND model_id=$2 AND version=$3"#,
            tenant,
            model_id,
            version
        )
        .fetch_one(&mut *tx)
        .await?;
        return if published.compiled_digest == compiled_digest
            || published.definition == *definition
        {
            Ok(())
        } else {
            Err(published_with_other_content(model_id, version))
        };
    }
    let compiled = ModelCompiled {
        model_id,
        version,
        digest: compiled_digest,
    };
    veyndo_core::events::emit(tx, tenant, &compiled).await
}

/// Bind an immutable version-pinned agreement in PostgreSQL (N06).
#[allow(clippy::too_many_arguments)]
pub async fn bind_agreement(
    tx: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
    model_id: &str,
    model_version: &str,
    compiled_digest: &str,
    providers: &Value,
    obligations: &Value,
    open_obligations: i64,
) -> Result<StoredAgreement> {
    let status = if open_obligations == 0 {
        "settled"
    } else {
        "open"
    };
    sqlx::query!(
        r#"INSERT INTO business_model_agreements(
             tenant, agreement_id, model_id, model_version, compiled_digest, providers, obligations, open_obligations, status
           ) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
        tenant,
        agreement_id,
        model_id,
        model_version,
        compiled_digest,
        providers,
        obligations,
        open_obligations,
        status
    )
    .execute(tx)
    .await?;
    Ok(StoredAgreement {
        agreement_id: agreement_id.into(),
        model_id: model_id.into(),
        model_version: model_version.into(),
        compiled_digest: compiled_digest.into(),
        providers: providers.clone(),
        obligations: obligations.clone(),
        open_obligations,
        status: status.into(),
        revision: 1,
    })
}

pub async fn get_agreement(
    tx: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
) -> Result<Option<StoredAgreement>> {
    Ok(sqlx::query_as!(
        StoredAgreement,
        r#"SELECT agreement_id, model_id, model_version, compiled_digest, providers, obligations, open_obligations, status, revision
           FROM business_model_agreements
           WHERE tenant=$1 AND agreement_id=$2"#,
        tenant,
        agreement_id
    )
    .fetch_optional(tx)
    .await?)
}

/// Decrement one settled obligation on a version-pinned agreement.
pub async fn settle_agreement_obligation(
    tx: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
    revision: i64,
) -> Result<StoredAgreement> {
    let updated = sqlx::query_as!(
        StoredAgreement,
        r#"UPDATE business_model_agreements
           SET open_obligations = open_obligations - 1,
               status = CASE WHEN open_obligations - 1 = 0 THEN 'settled' ELSE 'open' END,
               revision = revision + 1
           WHERE tenant=$1 AND agreement_id=$2 AND revision=$3 AND open_obligations > 0
           RETURNING agreement_id, model_id, model_version, compiled_digest, providers, obligations, open_obligations, status, revision"#,
        tenant,
        agreement_id,
        revision
    )
    .fetch_optional(tx)
    .await?;
    updated.ok_or_else(|| conflict("Agreement conflict or no remaining open obligations"))
}

/// Bring the row of an agreement in line with the open obligations its kernel agreement has.
/// A changed count is a new revision; an agreement without a row stays without one.
pub async fn project_open_obligations(
    tx: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
    open_obligations: i64,
) -> Result<()> {
    sqlx::query!(
        r#"UPDATE business_model_agreements
           SET open_obligations = $3,
               status = CASE WHEN $3 = 0 THEN 'settled' ELSE 'open' END,
               revision = revision + 1
           WHERE tenant=$1 AND agreement_id=$2 AND open_obligations <> $3"#,
        tenant,
        agreement_id,
        open_obligations
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Refuse provider retirement while any open agreement in PostgreSQL still pins `(provider, version)`.
pub async fn open_agreements_for_provider(
    tx: &mut PgConnection,
    tenant: &str,
    provider: &str,
    version: &str,
) -> Result<Vec<String>> {
    let rows = sqlx::query_scalar!(
        r#"SELECT agreement_id FROM business_model_agreements
           WHERE tenant=$1 AND status='open' AND (providers ->> $2) = $3"#,
        tenant,
        provider,
        version
    )
    .fetch_all(tx)
    .await?;
    Ok(rows)
}

/// Grant a customer entitlement (C01). Starts active when `paid`, otherwise pending payment.
#[allow(clippy::too_many_arguments)]
pub async fn grant_entitlement(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
    subject_id: &str,
    holder_id: &str,
    paid: bool,
    valid_from: Option<i64>,
    valid_until: Option<i64>,
    max_uses: Option<i64>,
) -> Result<StoredEntitlement> {
    let state = if paid { "active" } else { "pending" };
    let granted = sqlx::query!(
        r#"INSERT INTO order_entitlements(tenant, id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses)
           VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (tenant, id) DO NOTHING"#,
        tenant,
        id,
        order_id,
        subject_id,
        holder_id,
        state,
        valid_from,
        valid_until,
        max_uses
    )
    .execute(&mut *tx)
    .await?;
    if granted.rows_affected() == 0 {
        return Err(conflict("This access right is already recorded"));
    }
    let granted = StoredEntitlement {
        id: id.into(),
        order_id: order_id.into(),
        subject_id: subject_id.into(),
        holder_id: holder_id.into(),
        state: state.into(),
        valid_from,
        valid_until,
        max_uses,
        used_count: 0,
        revision: 1,
    };
    entitlement_changed(tx, tenant, &granted, "grant").await?;
    Ok(granted)
}

/// Tell the subscribers of the shop what happened to an access right.
async fn entitlement_changed(
    tx: &mut PgConnection,
    tenant: &str,
    entitlement: &StoredEntitlement,
    change: &str,
) -> Result<()> {
    let event = EntitlementChanged {
        entitlement_id: &entitlement.id,
        order_id: &entitlement.order_id,
        subject_id: &entitlement.subject_id,
        change,
        state: &entitlement.state,
        used_count: entitlement.used_count,
        valid_until: entitlement.valid_until,
        revision: entitlement.revision,
    };
    veyndo_core::events::emit(tx, tenant, &event).await
}

/// The order an access right belongs to.
pub async fn order_of_entitlement(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT order_id FROM order_entitlements WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?)
}

/// The state of an access right, locked for the step that follows.
pub async fn lock_entitlement_state(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<String> {
    sqlx::query_scalar!(
        "SELECT state FROM order_entitlements WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| bad("Unknown entitlement"))
}

/// An access right that has not started, with the revision a change of it names.
pub struct WaitingAccess {
    pub id: String,
    pub revision: i64,
}

/// The access rights of an order that have not started, locked for the step that follows.
pub async fn lock_waiting_access(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Vec<WaitingAccess>> {
    Ok(sqlx::query_as!(
        WaitingAccess,
        "SELECT id, revision FROM order_entitlements WHERE tenant=$1 AND order_id=$2 AND state='pending' ORDER BY id FOR UPDATE",
        tenant,
        order_id
    )
    .fetch_all(tx)
    .await?)
}

/// What a step does to the time of an access right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessTime {
    /// The dates stay as they are.
    Stays,
    /// The right lasts as long as agreed, from now on; not before `after` and not beyond `until`.
    AsAgreed {
        after: Option<i64>,
        until: Option<i64>,
    },
    /// A renewal states the new end; without one the end stays.
    Until(Option<i64>),
}

/// Transition entitlement state (`activate`, `redeem`, `suspend`, `revoke`, `renew`) with optimistic revision CAS.
pub async fn transition_entitlement(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    action: &str,
    revision: i64,
    time: AccessTime,
) -> Result<StoredEntitlement> {
    let cur = sqlx::query_as!(
        StoredEntitlement,
        r#"SELECT id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision
           FROM order_entitlements WHERE tenant=$1 AND id=$2 FOR UPDATE"#,
        tenant,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| bad("Unknown entitlement"))?;

    if cur.revision != revision {
        return Err(conflict("Stale entitlement revision"));
    }
    let next_state = access_after(&cur.state, action)
        .ok_or_else(|| conflict("Invalid entitlement state transition"))?;
    let now = economic_time::seconds(&mut *tx, tenant).await?;
    let mut next_uses = cur.used_count;
    match action {
        "redeem" if !is_valid_at(cur.valid_from, cur.valid_until, now) => {
            return Err(conflict("Entitlement is not active at this time"));
        }
        "redeem" if !has_use_left(cur.used_count, cur.max_uses) => {
            return Err(conflict("Entitlement redemption quota exhausted"));
        }
        "redeem" => next_uses += 1,
        _ => {}
    }
    let (from, until) = match time {
        AccessTime::Stays => (cur.valid_from, cur.valid_until),
        AccessTime::AsAgreed { after, until } => {
            let start = after.unwrap_or(now).max(now);
            let (from, end) = time_from_start(cur.valid_from, cur.valid_until, start);
            (from, end.into_iter().chain(until).min())
        }
        AccessTime::Until(end) => (cur.valid_from, end.or(cur.valid_until)),
    };

    let changed = sqlx::query_as!(
        StoredEntitlement,
        r#"UPDATE order_entitlements
           SET state=$4, used_count=$5, valid_from=$6, valid_until=$7, revision=revision+1
           WHERE tenant=$1 AND id=$2 AND revision=$3
           RETURNING id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision"#,
        tenant,
        id,
        revision,
        next_state,
        next_uses,
        from,
        until
    )
    .fetch_one(&mut *tx)
    .await?;
    entitlement_changed(tx, tenant, &changed, action).await?;
    Ok(changed)
}

/// Takes back the access rights of an order, or the one of them that is named; the ones it changed.
pub async fn revoke_entitlements(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
    right: Option<&str>,
) -> Result<Vec<StoredEntitlement>> {
    let revoked = sqlx::query_as!(
        StoredEntitlement,
        r#"UPDATE order_entitlements SET state='revoked', revision=revision+1
           WHERE tenant=$1 AND order_id=$2 AND state<>'revoked' AND ($3::text IS NULL OR id=$3)
           RETURNING id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision"#,
        tenant,
        order,
        right
    )
    .fetch_all(&mut *tx)
    .await?;
    for right in &revoked {
        entitlement_changed(&mut *tx, tenant, right, "revoke").await?;
    }
    Ok(revoked)
}

pub async fn list_entitlements_for_holder(
    tx: &mut PgConnection,
    tenant: &str,
    holder_id: &str,
) -> Result<Vec<StoredEntitlement>> {
    Ok(sqlx::query_as!(
        StoredEntitlement,
        r#"SELECT id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision
           FROM order_entitlements
           WHERE tenant=$1 AND holder_id=$2
           ORDER BY created_at DESC LIMIT 200"#,
        tenant,
        holder_id
    )
    .fetch_all(tx)
    .await?)
}

/// One entitlement as the customer who owns it reads it: without the holder key, expired once its time is over.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedEntitlement {
    pub id: String,
    pub order_id: String,
    pub subject_id: String,
    pub state: String,
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    pub max_uses: Option<i64>,
    pub used_count: i64,
}

/// The entitlements of one customer account, newest first: those of its own orders, and those a merchant
/// granted to its ID without an order. An existing order alone decides the owner, because the holder key of
/// a guest order is the client's session name.
pub async fn list_entitlements_for_customer(
    tx: &mut PgConnection,
    tenant: &str,
    customer: &str,
) -> Result<Vec<OwnedEntitlement>> {
    Ok(sqlx::query_as!(
        OwnedEntitlement,
        r#"SELECT e.id, e.order_id, e.subject_id,
                  CASE WHEN e.state='active' AND e.valid_until <= extract(epoch FROM economic_now())::bigint THEN 'expired' ELSE e.state END AS "state!",
                  e.valid_from, e.valid_until, e.max_uses, e.used_count
           FROM order_entitlements e
           WHERE e.tenant=$1 AND (
             e.order_id IN (SELECT o.id FROM orders o WHERE o.tenant=$1 AND (o.data->'orderCustomer'->>'customerId')=$2)
             OR (e.holder_id=$2 AND NOT EXISTS(SELECT 1 FROM orders o WHERE o.tenant=$1 AND o.id=e.order_id)))
           ORDER BY e.created_at DESC, e.id LIMIT 200"#,
        tenant,
        customer
    )
    .fetch_all(tx)
    .await?)
}

/// The newest orders of one customer account, for reads that other records are keyed by.
pub async fn order_ids_for_customer(
    tx: &mut PgConnection,
    tenant: &str,
    customer: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM orders WHERE tenant=$1 AND (data->'orderCustomer'->>'customerId')=$2 ORDER BY created_at DESC, id DESC LIMIT 200",
        tenant,
        customer
    )
    .fetch_all(tx)
    .await?)
}

/// List all entitlements bound to `order_id` for order-level reconciliation.
pub async fn list_entitlements_for_order(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Vec<StoredEntitlement>> {
    Ok(sqlx::query_as!(
        StoredEntitlement,
        r#"SELECT id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision
           FROM order_entitlements
           WHERE tenant=$1 AND order_id=$2
           ORDER BY created_at ASC LIMIT 200"#,
        tenant,
        order_id
    )
    .fetch_all(tx)
    .await?)
}

/// The entitlements of the order placed from `cart_id`.
pub async fn list_entitlements_for_cart(
    tx: &mut PgConnection,
    tenant: &str,
    cart_id: &str,
) -> Result<Vec<StoredEntitlement>> {
    Ok(sqlx::query_as!(
        StoredEntitlement,
        r#"SELECT id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision
           FROM order_entitlements
           WHERE tenant=$1 AND order_id=(SELECT id FROM orders WHERE tenant=$1 AND cart_id=$2)
           ORDER BY created_at ASC LIMIT 200"#,
        tenant,
        cart_id
    )
    .fetch_all(tx)
    .await?)
}

/// What is rented, the window that holds it and the time it was agreed for.
pub struct Rented<'a> {
    pub resource_key: &'a str,
    pub allocation_id: Option<&'a str>,
    /// Start and end in seconds since 1970.
    pub term: Option<(i64, i64)>,
}

/// Create a rental lifecycle record bound to an allocation & security deposit (C02).
pub async fn create_rental(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
    rented: &Rented<'_>,
    deposit_minor: i64,
) -> Result<StoredRental> {
    if deposit_minor < 0 {
        return Err(bad("Negative deposit not allowed"));
    }
    if rented.term.is_some_and(|(start, end)| end <= start) {
        return Err(bad("A rental ends after it starts"));
    }
    let (starts_at, ends_at) = rented.term.unzip();
    let created = sqlx::query!(
        r#"INSERT INTO order_rentals(tenant, id, order_id, resource_key, allocation_id, state, deposit_minor, starts_at, ends_at)
           VALUES($1, $2, $3, $4, $5, 'reserved', $6, $7, $8) ON CONFLICT (tenant, id) DO NOTHING"#,
        tenant,
        id,
        order_id,
        rented.resource_key,
        rented.allocation_id,
        deposit_minor,
        starts_at,
        ends_at
    )
    .execute(tx)
    .await?;
    if created.rows_affected() == 0 {
        return Err(conflict("This rental is already recorded"));
    }
    Ok(StoredRental {
        id: id.into(),
        order_id: order_id.into(),
        resource_key: rented.resource_key.into(),
        allocation_id: rented.allocation_id.map(str::to_string),
        state: "reserved".into(),
        deposit_minor,
        deposit_captured_minor: 0,
        revision: 1,
    })
}

/// The order a rental belongs to.
pub async fn order_of_rental(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT order_id FROM order_rentals WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(tx)
    .await?)
}

/// Advance rental lifecycle (`handover`, `return_clean`, `claim_damage`, `close`) with revision CAS.
pub async fn transition_rental(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    action: &str,
    revision: i64,
    damage_minor: i64,
) -> Result<StoredRental> {
    let cur = sqlx::query_as!(
        StoredRental,
        r#"SELECT id, order_id, resource_key, allocation_id, state, deposit_minor, deposit_captured_minor, revision
           FROM order_rentals WHERE tenant=$1 AND id=$2 FOR UPDATE"#,
        tenant,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| bad("Unknown rental"))?;

    if cur.revision != revision {
        return Err(conflict("Stale rental revision"));
    }
    let next_state = rental_after(&cur.state, action)
        .ok_or_else(|| conflict("Invalid rental state transition"))?;
    let captured = match action {
        "claim_damage" if damage_minor < 0 || damage_minor > cur.deposit_minor => {
            return Err(bad("Damage claim exceeds security deposit"));
        }
        "claim_damage" => damage_minor,
        "close" => cur.deposit_captured_minor,
        _ => 0,
    };

    let moved = sqlx::query_as!(
        StoredRental,
        r#"UPDATE order_rentals
           SET state=$4, deposit_captured_minor=$5, revision=revision+1
           WHERE tenant=$1 AND id=$2 AND revision=$3
           RETURNING id, order_id, resource_key, allocation_id, state, deposit_minor, deposit_captured_minor, revision"#,
        tenant,
        id,
        revision,
        next_state,
        captured
    )
    .fetch_one(&mut *tx)
    .await?;
    let kind = match (cur.state.as_str(), moved.state.as_str()) {
        (_, "handed_over") => "rental.handed_over",
        ("handed_over", _) => "rental.returned",
        _ => return Ok(moved),
    };
    let event = RentalMoved {
        rental_id: &moved.id,
        order_id: &moved.order_id,
        resource_key: &moved.resource_key,
        state: &moved.state,
        deposit_minor: moved.deposit_minor,
        deposit_captured_minor: moved.deposit_captured_minor,
        revision: moved.revision,
    };
    veyndo_core::events::emit_as(tx, tenant, kind, &event).await?;
    Ok(moved)
}

pub async fn list_rentals_for_order(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
) -> Result<Vec<StoredRental>> {
    Ok(sqlx::query_as!(
        StoredRental,
        r#"SELECT id, order_id, resource_key, allocation_id, state, deposit_minor, deposit_captured_minor, revision
           FROM order_rentals WHERE tenant=$1 AND order_id=$2 ORDER BY created_at ASC"#,
        tenant,
        order_id
    )
    .fetch_all(tx)
    .await?)
}

/// Stored compiled business-model definition summary for Studio & inspection views.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredModelDefinition {
    pub model_id: String,
    pub version: String,
    pub compiled_digest: String,
    pub definition: Value,
    /// When the version was published, in microseconds; all rows of one publication share it.
    #[serde(skip)]
    pub published_at: i64,
}

/// List recent compiled business-model definitions for `tenant`.
pub async fn list_model_definitions(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<StoredModelDefinition>> {
    Ok(sqlx::query_as!(
        StoredModelDefinition,
        r#"SELECT model_id, version, compiled_digest, definition,
                  (extract(epoch FROM created_at) * 1000000)::bigint AS "published_at!"
           FROM business_model_definitions
           WHERE tenant=$1
           ORDER BY created_at DESC, model_id ASC, version ASC"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}

/// The stored versions of one model, or of every model of the shop, latest compilation first.
pub async fn model_versions(
    tx: &mut PgConnection,
    tenant: &str,
    model: Option<&str>,
) -> Result<Vec<StoredModelDefinition>> {
    Ok(sqlx::query_as!(
        StoredModelDefinition,
        r#"SELECT model_id, version, compiled_digest, definition,
                  (extract(epoch FROM created_at) * 1000000)::bigint AS "published_at!"
           FROM business_model_definitions
           WHERE tenant=$1 AND ($2::text IS NULL OR model_id=$2)
           ORDER BY model_id ASC, created_at DESC, version DESC"#,
        tenant,
        model
    )
    .fetch_all(tx)
    .await?)
}

/// List recent version-pinned business-model agreements for `tenant`.
pub async fn list_agreements(tx: &mut PgConnection, tenant: &str) -> Result<Vec<StoredAgreement>> {
    Ok(sqlx::query_as!(
        StoredAgreement,
        r#"SELECT agreement_id, model_id, model_version, compiled_digest, providers, obligations, open_obligations, status, revision
           FROM business_model_agreements
           WHERE tenant=$1
           ORDER BY created_at DESC, agreement_id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}

/// List recent order entitlements for `tenant`.
pub async fn list_recent_entitlements(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<StoredEntitlement>> {
    Ok(sqlx::query_as!(
        StoredEntitlement,
        r#"SELECT id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision
           FROM order_entitlements
           WHERE tenant=$1
           ORDER BY created_at DESC, id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}

/// List recent rental handovers for `tenant`.
pub async fn list_recent_rentals(tx: &mut PgConnection, tenant: &str) -> Result<Vec<StoredRental>> {
    Ok(sqlx::query_as!(
        StoredRental,
        r#"SELECT id, order_id, resource_key, allocation_id, state, deposit_minor, deposit_captured_minor, revision
           FROM order_rentals
           WHERE tenant=$1
           ORDER BY created_at DESC, id ASC LIMIT 25"#,
        tenant
    )
    .fetch_all(tx)
    .await?)
}
