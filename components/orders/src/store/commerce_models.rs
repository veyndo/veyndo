//! Transactional PostgreSQL store for business-model definitions, version-pinned agreements, entitlements and rental lifecycles (N05, N06, C01, C02).
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict};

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

/// Persist a compiled versioned business-model definition (N05).
pub async fn save_model_definition(
    tx: &mut PgConnection,
    tenant: &str,
    model_id: &str,
    version: &str,
    compiled_digest: &str,
    definition: &Value,
    model_lock: &Value,
) -> Result<()> {
    let written=sqlx::query!(
        r#"INSERT INTO business_model_definitions(tenant, model_id, version, compiled_digest, definition, model_lock)
           VALUES($1, $2, $3, $4, $5, $6)
           ON CONFLICT (tenant, model_id, version) DO NOTHING"#,
        tenant,model_id,version,compiled_digest,definition,model_lock
    ).execute(&mut *tx).await?.rows_affected();
    if written == 0 {
        let old = super::commercial_quotes::model(tx, tenant, model_id, Some(version)).await?;
        if old
            .as_ref()
            .is_none_or(|m| m.compiled_digest != compiled_digest || m.model_lock != *model_lock)
        {
            return Err(conflict(
                "Model release already exists with different terms",
            ));
        }
    }
    Ok(())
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
    // An acceptance and its agreement become visible together. Read the agreement first
    // so a concurrent acceptance cannot appear between a negative lookup and UPDATE.
    if get_agreement(tx, tenant, agreement_id).await?.is_none() {
        return Err(conflict("Unknown agreement"));
    }
    if super::commercial_quotes::acceptance(tx, tenant, agreement_id)
        .await?
        .is_some()
    {
        return Err(conflict(
            "Quoted commitments require settlement by their owning module",
        ));
    }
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
    sqlx::query!(
        r#"INSERT INTO order_entitlements(tenant, id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses)
           VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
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
    .execute(tx)
    .await?;
    Ok(StoredEntitlement {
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
    })
}

/// Transition entitlement state (`activate`, `redeem`, `suspend`, `revoke`, `renew`) with optimistic revision CAS.
pub async fn transition_entitlement(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    action: &str,
    revision: i64,
    new_valid_until: Option<i64>,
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
    let (next_state, next_uses, next_until) = match action {
        "activate" if matches!(cur.state.as_str(), "pending" | "suspended") => {
            ("active", cur.used_count, cur.valid_until)
        }
        "redeem" if cur.state == "active" => {
            if cur.max_uses.is_some_and(|max| cur.used_count >= max) {
                return Err(conflict("Entitlement redemption quota exhausted"));
            }
            ("active", cur.used_count + 1, cur.valid_until)
        }
        "renew" if matches!(cur.state.as_str(), "active" | "suspended" | "pending") => {
            let until = new_valid_until.or(cur.valid_until);
            ("active", cur.used_count, until)
        }
        "suspend" if cur.state == "active" => ("suspended", cur.used_count, cur.valid_until),
        "revoke" if cur.state != "revoked" => ("revoked", cur.used_count, cur.valid_until),
        _ => return Err(conflict("Invalid entitlement state transition")),
    };

    Ok(sqlx::query_as!(
        StoredEntitlement,
        r#"UPDATE order_entitlements
           SET state=$4, used_count=$5, valid_until=$6, revision=revision+1
           WHERE tenant=$1 AND id=$2 AND revision=$3
           RETURNING id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision"#,
        tenant,
        id,
        revision,
        next_state,
        next_uses,
        next_until
    )
    .fetch_one(&mut *tx)
    .await?)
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

/// Create a rental lifecycle record bound to an allocation & security deposit (C02).
pub async fn create_rental(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    order_id: &str,
    resource_key: &str,
    allocation_id: Option<&str>,
    deposit_minor: i64,
) -> Result<StoredRental> {
    if deposit_minor < 0 {
        return Err(bad("Negative deposit not allowed"));
    }
    sqlx::query!(
        r#"INSERT INTO order_rentals(tenant, id, order_id, resource_key, allocation_id, state, deposit_minor)
           VALUES($1, $2, $3, $4, $5, 'reserved', $6)"#,
        tenant,
        id,
        order_id,
        resource_key,
        allocation_id,
        deposit_minor
    )
    .execute(tx)
    .await?;
    Ok(StoredRental {
        id: id.into(),
        order_id: order_id.into(),
        resource_key: resource_key.into(),
        allocation_id: allocation_id.map(str::to_string),
        state: "reserved".into(),
        deposit_minor,
        deposit_captured_minor: 0,
        revision: 1,
    })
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
    let (next_state, captured) = match action {
        "handover" if cur.state == "reserved" => ("handed_over", 0),
        "return_clean" if cur.state == "handed_over" => ("returned", 0),
        "claim_damage" if matches!(cur.state.as_str(), "handed_over" | "returned") => {
            if damage_minor < 0 || damage_minor > cur.deposit_minor {
                return Err(bad("Damage claim exceeds security deposit"));
            }
            ("damaged", damage_minor)
        }
        "close" if matches!(cur.state.as_str(), "returned" | "damaged") => {
            ("closed", cur.deposit_captured_minor)
        }
        _ => return Err(conflict("Invalid rental state transition")),
    };

    Ok(sqlx::query_as!(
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
    .await?)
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
}

/// List recent compiled business-model definitions for `tenant`.
pub async fn list_model_definitions(
    tx: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<StoredModelDefinition>> {
    Ok(sqlx::query_as!(
        StoredModelDefinition,
        r#"SELECT model_id, version, compiled_digest, definition
           FROM business_model_definitions
           WHERE tenant=$1
           ORDER BY created_at DESC, model_id ASC LIMIT 25"#,
        tenant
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

/// Count all tenant definitions and outstanding obligations in one snapshot, independent of UI pagination.
pub async fn release_totals(tx: &mut PgConnection, tenant: &str) -> Result<(i64, i64)> {
    let totals = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM business_model_definitions WHERE tenant=$1) AS "models!",
                  COALESCE(sum(open_obligations), 0)::bigint AS "outstanding!"
           FROM business_model_agreements WHERE tenant=$1 AND status='open'"#,
        tenant
    )
    .fetch_one(tx)
    .await?;
    Ok((totals.models, totals.outstanding))
}

/// Resolve the exact pinned transitive closure for a portable handover, irrespective of creation order.
pub async fn definitions_for(
    tx: &mut PgConnection,
    tenant: &str,
    pins: &[String],
) -> Result<Vec<StoredModelDefinition>> {
    Ok(sqlx::query_as!(
        StoredModelDefinition,
        r#"SELECT model_id, version, compiled_digest, definition
        FROM business_model_definitions
        WHERE tenant=$1 AND (model_id || '@' || version)=ANY($2) ORDER BY model_id,version"#,
        tenant,
        pins
    )
    .fetch_all(tx)
    .await?)
}
