//! Named app-record versions: a merchant-chosen name on a copy of one stored version, kept outside the bounded recent history so it is never pruned.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_app_storage::RecordKey;
use veyndo_app_storage::record_history::{ReadAuthority, readable};

/// At most this many named versions per record.
pub const LIMIT: i64 = 50;

/// One named version as the history lists it; columns checked at compile time.
pub struct Named {
    pub revision: i64,
    pub label: String,
    pub fields: Value,
    pub read_scopes: Value,
    pub actor: Option<String>,
    pub source: String,
    pub created_at: String,
}

/// The named versions of one record the reader may see today, newest first.
pub async fn list(
    tx: &mut PgConnection,
    key: RecordKey<'_>,
    authority: &impl ReadAuthority,
) -> Result<Vec<Named>, sqlx::Error> {
    use sqlx::Row;
    let rows = sqlx::query("SELECT revision,label,fields,read_scopes,actor,source,created_at::text AS created_at FROM app_record_named_versions WHERE tenant=$1 AND app=$2 AND entity=$3 AND record_id=$4 ORDER BY revision DESC LIMIT 50")
        .bind(key.scope.tenant).bind(key.scope.app).bind(key.entity).bind(key.id)
        .fetch_all(tx)
        .await?
        .into_iter()
        .map(|r| Named { revision: r.get("revision"), label: r.get("label"), fields: r.get("fields"), read_scopes: r.get("read_scopes"), actor: r.get("actor"), source: r.get("source"), created_at: r.get("created_at") })
        .collect::<Vec<_>>();
    Ok(rows
        .into_iter()
        .filter(|row| readable(&row.read_scopes, authority))
        .collect())
}

/// Names, renames or (with `None`) unnames one version. Naming copies a version that is still in the
/// recent history; `false` when there is no such version or the record already has `LIMIT` names.
pub async fn name(
    tx: &mut PgConnection,
    key: RecordKey<'_>,
    revision: i64,
    label: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let (t, app, entity, id) = (key.scope.tenant, key.scope.app, key.entity, key.id);
    let Some(label) = label else {
        let removed = sqlx::query("DELETE FROM app_record_named_versions WHERE tenant=$1 AND app=$2 AND entity=$3 AND record_id=$4 AND revision=$5").bind(t).bind(app).bind(entity).bind(id).bind(revision)
        .execute(&mut *tx)
        .await?;
        return Ok(removed.rows_affected() > 0);
    };
    let renamed = sqlx::query("UPDATE app_record_named_versions SET label=$6,named_at=now() WHERE tenant=$1 AND app=$2 AND entity=$3 AND record_id=$4 AND revision=$5").bind(t).bind(app).bind(entity).bind(id).bind(revision).bind(label)
    .execute(&mut *tx)
    .await?;
    if renamed.rows_affected() > 0 {
        return Ok(true);
    }
    let named: i64 = sqlx::query_scalar("SELECT count(*) FROM app_record_named_versions WHERE tenant=$1 AND app=$2 AND entity=$3 AND record_id=$4").bind(t).bind(app).bind(entity).bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if named >= LIMIT {
        return Ok(false);
    }
    let copied = sqlx::query("INSERT INTO app_record_named_versions(tenant,app,entity,record_id,revision,label,fields,read_scopes,actor,source,created_at) SELECT tenant,app,entity,record_id,revision,$6,fields,read_scopes,actor,source,created_at FROM app_record_versions WHERE tenant=$1 AND app=$2 AND entity=$3 AND record_id=$4 AND revision=$5").bind(t).bind(app).bind(entity).bind(id).bind(revision).bind(label)
    .execute(&mut *tx)
    .await?;
    Ok(copied.rows_affected() > 0)
}
