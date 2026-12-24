//! Rows of the five configuration kinds (rules, promotions, flows, channels, named inputs): listing, single definitions, locked revisions, revisioned upserts and deletion, and the settings and promotion reads their saves check against. Each kind's table has its own checked query.
use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_core::{Result, State, bad, conflict};
use veyndo_shop::store::{channel_settings, settings};

/// One definition with its document and revision.
pub struct ConfigurationRow {
    pub id: String,
    pub data: Value,
    pub revision: i64,
}

/// The first hundred definitions of one kind by id, or every named input; a rule's document is built from its columns.
pub async fn list(a: &State, tenant: &str, kind: &str) -> Result<Vec<ConfigurationRow>> {
    let rows = match kind {
        "rules" => sqlx::query_as!(ConfigurationRow, r#"SELECT id,jsonb_build_object('name',name,'condition',condition,'active',active) AS "data!",revision FROM commerce_rules WHERE tenant=$1 ORDER BY id LIMIT 100"#, tenant).fetch_all(&a.db).await?,
        "promotions" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM commerce_promotions WHERE tenant=$1 ORDER BY id LIMIT 100", tenant).fetch_all(&a.db).await?,
        "flows" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM commerce_flows WHERE tenant=$1 ORDER BY id LIMIT 100", tenant).fetch_all(&a.db).await?,
        "channels" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM sales_channels WHERE tenant=$1 ORDER BY id LIMIT 100", tenant).fetch_all(&a.db).await?,
        "inputs" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM automation_inputs WHERE tenant=$1 ORDER BY id", tenant).fetch_all(&a.db).await?,
        _ => return Err(bad("Unknown configuration type")),
    };
    Ok(rows)
}

/// One definition with its document and revision; a rule's document is built from its columns.
pub async fn definition(
    conn: &mut PgConnection,
    tenant: &str,
    kind: &str,
    id: &str,
) -> Result<Option<ConfigurationRow>> {
    let row = match kind {
        "rules" => sqlx::query_as!(ConfigurationRow, r#"SELECT id,jsonb_build_object('name',name,'condition',condition,'active',active) AS "data!",revision FROM commerce_rules WHERE tenant=$1 AND id=$2"#, tenant, id).fetch_optional(conn).await?,
        "promotions" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM commerce_promotions WHERE tenant=$1 AND id=$2", tenant, id).fetch_optional(conn).await?,
        "flows" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM commerce_flows WHERE tenant=$1 AND id=$2", tenant, id).fetch_optional(conn).await?,
        "channels" => sqlx::query_as!(ConfigurationRow, "SELECT id,data,revision FROM sales_channels WHERE tenant=$1 AND id=$2", tenant, id).fetch_optional(conn).await?,
        _ => return Err(bad("Unknown configuration type")),
    };
    Ok(row)
}

/// The revision of one definition, `FOR UPDATE` when `locked`.
pub async fn revision(
    conn: &mut PgConnection,
    tenant: &str,
    kind: &str,
    id: &str,
    locked: bool,
) -> Result<Option<i64>> {
    let revision = match (kind, locked) {
        ("rules", false) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_rules WHERE tenant=$1 AND id=$2",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("rules", true) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_rules WHERE tenant=$1 AND id=$2 FOR UPDATE",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("promotions", false) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_promotions WHERE tenant=$1 AND id=$2",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("promotions", true) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_promotions WHERE tenant=$1 AND id=$2 FOR UPDATE",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("flows", false) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_flows WHERE tenant=$1 AND id=$2",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("flows", true) => {
            sqlx::query_scalar!(
                "SELECT revision FROM commerce_flows WHERE tenant=$1 AND id=$2 FOR UPDATE",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("channels", false) => {
            sqlx::query_scalar!(
                "SELECT revision FROM sales_channels WHERE tenant=$1 AND id=$2",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("channels", true) => {
            sqlx::query_scalar!(
                "SELECT revision FROM sales_channels WHERE tenant=$1 AND id=$2 FOR UPDATE",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("inputs", false) => {
            sqlx::query_scalar!(
                "SELECT revision FROM automation_inputs WHERE tenant=$1 AND id=$2",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        ("inputs", true) => {
            sqlx::query_scalar!(
                "SELECT revision FROM automation_inputs WHERE tenant=$1 AND id=$2 FOR UPDATE",
                tenant,
                id
            )
            .fetch_optional(conn)
            .await?
        }
        _ => return Err(bad("Unknown configuration type")),
    };
    Ok(revision)
}

/// Takes the transaction advisory lock `key` (namespace 17, shared with the shop's automation lock).
pub async fn advisory_lock(conn: &mut PgConnection, key: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,17))", key)
        .execute(conn)
        .await?;
    Ok(())
}

/// The shop settings document, `FOR UPDATE` when `locked`.
pub async fn settings(conn: &mut PgConnection, tenant: &str, locked: bool) -> Result<Value> {
    if locked {
        settings::basis_for_update(conn, tenant).await
    } else {
        settings::basis(conn, tenant).await
    }
}

/// Locks the shop settings row so a channel save and checkout see the same settings.
pub async fn lock_settings(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    channel_settings::lock_basis(conn, tenant).await
}

/// Whether a campaign ends after it starts, an open end counting as later; `None` when PostgreSQL reads one of the two
/// as no timestamp. A transaction stays usable in every case.
pub async fn campaign<'e>(
    conn: impl sqlx::PgExecutor<'e>,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<Option<bool>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT CASE WHEN coalesce(pg_input_is_valid($1::text,'timestamptz'),true)
             AND coalesce(pg_input_is_valid($2::text,'timestamptz'),true)
           THEN coalesce($1::text::timestamptz <= $2::text::timestamptz,true) END AS ordered"#,
        start,
        end
    )
    .fetch_one(conn)
    .await?)
}

/// The stored document of one promotion.
pub async fn promotion<'e>(
    conn: impl sqlx::PgExecutor<'e>,
    tenant: &str,
    id: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM commerce_promotions WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Whether another promotion of the shop already uses `code`.
pub async fn code_taken(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    code: Option<&str>,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM commerce_promotions WHERE tenant=$1 AND id<>$2 AND data->>'code'=$3) AS "taken!""#, tenant, id, code)
        .fetch_one(conn)
        .await?)
}

/// The columns of a rule.
pub struct RuleColumns<'a> {
    pub name: &'a Value,
    pub condition: &'a Value,
    pub active: Option<bool>,
}

/// Inserts or revises a rule from its columns.
pub async fn write_rule(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &str,
    id: &str,
    rule: RuleColumns<'_>,
) -> Result<()> {
    sqlx::query!("INSERT INTO commerce_rules(tenant,id,name,condition,active) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,id) DO UPDATE SET name=EXCLUDED.name,condition=EXCLUDED.condition,active=EXCLUDED.active,revision=commerce_rules.revision+1",
        tenant, id, rule.name, rule.condition, rule.active as _)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Inserts or revises a promotion, flow, channel or named input document.
pub async fn write_document(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &str,
    kind: &str,
    id: &str,
    data: &Value,
) -> Result<()> {
    match kind {
        "promotions" => sqlx::query!("INSERT INTO commerce_promotions(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=commerce_promotions.revision+1", tenant, id, data).execute(&mut **tx).await?,
        "flows" => sqlx::query!("INSERT INTO commerce_flows(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=commerce_flows.revision+1", tenant, id, data).execute(&mut **tx).await?,
        "channels" => sqlx::query!("INSERT INTO sales_channels(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=sales_channels.revision+1", tenant, id, data).execute(&mut **tx).await?,
        "inputs" => sqlx::query!("INSERT INTO automation_inputs(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=automation_inputs.revision+1", tenant, id, data).execute(&mut **tx).await?,
        _ => return Err(bad("Unknown configuration type")),
    };
    Ok(())
}

/// Deletes a definition at `revision`; a reference that appeared meanwhile turns the foreign-key failure into a conflict.
pub async fn delete(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &str,
    kind: &str,
    id: &str,
    revision: i64,
) -> Result<()> {
    let deleted = match kind {
        "rules" => {
            sqlx::query!(
                "DELETE FROM commerce_rules WHERE tenant=$1 AND id=$2 AND revision=$3",
                tenant,
                id,
                revision
            )
            .execute(&mut **tx)
            .await
        }
        "promotions" => {
            sqlx::query!(
                "DELETE FROM commerce_promotions WHERE tenant=$1 AND id=$2 AND revision=$3",
                tenant,
                id,
                revision
            )
            .execute(&mut **tx)
            .await
        }
        "flows" => {
            sqlx::query!(
                "DELETE FROM commerce_flows WHERE tenant=$1 AND id=$2 AND revision=$3",
                tenant,
                id,
                revision
            )
            .execute(&mut **tx)
            .await
        }
        "channels" => {
            sqlx::query!(
                "DELETE FROM sales_channels WHERE tenant=$1 AND id=$2 AND revision=$3",
                tenant,
                id,
                revision
            )
            .execute(&mut **tx)
            .await
        }
        "inputs" => {
            sqlx::query!(
                "DELETE FROM automation_inputs WHERE tenant=$1 AND id=$2 AND revision=$3",
                tenant,
                id,
                revision
            )
            .execute(&mut **tx)
            .await
        }
        _ => return Err(bad("Unknown configuration type")),
    };
    deleted.map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => {
            conflict("Configuration gained a dependency; reload and deactivate it instead")
        }
        _ => e.into(),
    })?;
    Ok(())
}
