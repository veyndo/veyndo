//! Staged catalogue import jobs and their rows: chunked upload, worker leases, row verdicts and the error report. Checked against the schema at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// One import job as the API and the worker read it.
#[derive(Clone)]
pub struct Job {
    pub tenant: String,
    pub id: String,
    pub state: String,
    pub source: Option<String>,
    pub actor: Option<String>,
    pub approved_by: Option<String>,
    pub rows_total: i32,
    pub rows_valid: i32,
    pub rows_invalid: i32,
    pub rows_published: i32,
    pub reported_percent: i32,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

/// One unfinished row of an import.
pub struct Row {
    pub row_no: i32,
    pub product_id: Option<String>,
    pub product_number: Option<String>,
    pub parent_id: Option<String>,
    pub payload: Value,
}

/// A row's verdict: `None` errors means valid.
pub struct Verdict {
    pub row_no: i32,
    pub errors: Option<Vec<String>>,
}

/// Creates an empty job in `uploading`.
pub async fn create(
    a: &State,
    tenant: &str,
    id: &str,
    source: Option<&str>,
    actor: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO catalog_imports(tenant,id,source,actor) VALUES($1,$2,$3,$4)",
        tenant,
        id,
        source,
        actor
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// One job of the shop.
pub async fn get(a: &State, tenant: &str, id: &str) -> Result<Option<Job>> {
    Ok(sqlx::query_as!(Job, r#"SELECT tenant,id,state,source,actor,approved_by,rows_total,rows_valid,rows_invalid,rows_published,reported_percent,error,created_at::text AS "created_at!",updated_at::text AS "updated_at!",finished_at::text AS finished_at FROM catalog_imports WHERE tenant=$1 AND id=$2"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}

/// The shop's 20 newest jobs.
pub async fn recent(a: &State, tenant: &str) -> Result<Vec<Job>> {
    Ok(sqlx::query_as!(Job, r#"SELECT tenant,id,state,source,actor,approved_by,rows_total,rows_valid,rows_invalid,rows_published,reported_percent,error,created_at::text AS "created_at!",updated_at::text AS "updated_at!",finished_at::text AS finished_at FROM catalog_imports WHERE tenant=$1 ORDER BY created_at DESC,id LIMIT 20"#, tenant)
        .fetch_all(&a.db)
        .await?)
}

/// Stages rows `{row_no,product_id,product_number,parent_id,payload}` while the job is uploading;
/// a row uploaded again replaces the earlier one. `None` when the job is not uploading.
pub async fn stage(a: &State, tenant: &str, id: &str, rows: &Value) -> Result<Option<i32>> {
    let mut tx = a.db.begin().await?;
    let uploading = sqlx::query_scalar!(
        "SELECT state FROM catalog_imports WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .is_some_and(|s| s == "uploading");
    if !uploading {
        return Ok(None);
    }
    let added = sqlx::query_scalar!(
        r#"WITH staged AS (INSERT INTO catalog_import_rows(tenant,import_id,row_no,product_id,product_number,parent_id,payload) SELECT $1,$2,r.row_no,r.product_id,r.product_number,r.parent_id,r.payload FROM jsonb_to_recordset($3::jsonb) AS r(row_no integer,product_id text,product_number text,parent_id text,payload jsonb) ON CONFLICT(tenant,import_id,row_no) DO UPDATE SET product_id=EXCLUDED.product_id,product_number=EXCLUDED.product_number,parent_id=EXCLUDED.parent_id,payload=EXCLUDED.payload,state='staged',errors=NULL RETURNING (xmax=0) AS inserted)
UPDATE catalog_imports SET rows_total=rows_total+(SELECT count(*) FILTER (WHERE inserted) FROM staged)::integer,updated_at=now() WHERE tenant=$1 AND id=$2 RETURNING rows_total"#,
        tenant,
        id,
        rows
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(added))
}

/// Moves a job from one of `from` to `to`; `false` when it is in another state.
pub async fn transition(
    a: &State,
    tenant: &str,
    id: &str,
    from: &[&str],
    to: &str,
    approved_by: Option<&str>,
) -> Result<bool> {
    let from: Vec<String> = from.iter().map(|s| (*s).to_owned()).collect();
    Ok(sqlx::query!(
        "UPDATE catalog_imports SET state=$4,approved_by=coalesce($5,approved_by),lease=NULL,lease_until=NULL,updated_at=now(),finished_at=CASE WHEN $4 IN ('published','cancelled','failed') THEN now() END WHERE tenant=$1 AND id=$2 AND state=ANY($3) AND ($4<>'validating' OR rows_total>0)",
        tenant,
        id,
        &from,
        to,
        approved_by
    )
    .execute(&a.db)
    .await?
    .rows_affected()
        == 1)
}

/// Leases the runnable job that advanced least recently, so every shop's import takes turns.
pub async fn lease(a: &State, lease: &str) -> Result<Option<Job>> {
    Ok(sqlx::query_as!(Job, r#"UPDATE catalog_imports j SET lease=$1,lease_until=now()+interval '5 minutes',updated_at=now() FROM (SELECT tenant,id FROM catalog_imports WHERE state IN ('validating','publishing') AND (lease_until IS NULL OR lease_until<now()) ORDER BY updated_at LIMIT 1 FOR UPDATE SKIP LOCKED) c WHERE j.tenant=c.tenant AND j.id=c.id
RETURNING j.tenant,j.id,j.state,j.source,j.actor,j.approved_by,j.rows_total,j.rows_valid,j.rows_invalid,j.rows_published,j.reported_percent,j.error,j.created_at::text AS "created_at!",j.updated_at::text AS "updated_at!",j.finished_at::text AS finished_at"#, lease)
        .fetch_optional(&a.db)
        .await?)
}

/// Releases a lease; an error delays the next attempt by half a minute.
pub async fn release(
    a: &State,
    tenant: &str,
    id: &str,
    lease: &str,
    error: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE catalog_imports SET lease=NULL,lease_until=CASE WHEN $4::text IS NULL THEN NULL ELSE now()+interval '30 seconds' END,error=coalesce($4,error) WHERE tenant=$1 AND id=$2 AND lease=$3",
        tenant,
        id,
        lease,
        error
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// Locks the job for a step under the worker's lease; `false` when the lease was lost.
pub async fn hold(tx: &mut PgConnection, tenant: &str, id: &str, lease: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM catalog_imports WHERE tenant=$1 AND id=$2 AND lease=$3 FOR UPDATE) AS "held!""#,
        tenant,
        id,
        lease
    )
    .fetch_one(tx)
    .await?)
}

/// The next unfinished rows in `state`: main products before variants, then by row.
pub async fn next_rows(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    state: &str,
    limit: i64,
) -> Result<Vec<Row>> {
    Ok(sqlx::query_as!(Row, "SELECT row_no,product_id,product_number,parent_id,payload FROM catalog_import_rows WHERE tenant=$1 AND import_id=$2 AND state=$3 ORDER BY (parent_id IS NOT NULL),row_no LIMIT $4", tenant, id, state, limit)
        .fetch_all(tx)
        .await?)
}

/// Rows of the batch whose product ID or number an earlier row of the import already uses.
pub async fn duplicates(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    rows: &Value,
) -> Result<Vec<i32>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT r.row_no AS "row_no!" FROM jsonb_to_recordset($3::jsonb) AS r(row_no integer,product_id text,product_number text)
WHERE EXISTS(SELECT 1 FROM catalog_import_rows o WHERE o.tenant=$1 AND o.import_id=$2 AND o.product_id=r.product_id AND o.row_no<r.row_no)
   OR EXISTS(SELECT 1 FROM catalog_import_rows o WHERE o.tenant=$1 AND o.import_id=$2 AND o.product_number=r.product_number AND o.row_no<r.row_no)"#,
        tenant,
        id,
        rows
    )
    .fetch_all(tx)
    .await?)
}

/// Which of `ids` are main products staged in this import and not rejected.
pub async fn staged_parents(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    ids: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT product_id AS "id!" FROM catalog_import_rows WHERE tenant=$1 AND import_id=$2 AND product_id=ANY($3) AND parent_id IS NULL AND state<>'invalid'"#,
        tenant,
        id,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// Records the verdicts of validated rows and their counts.
pub async fn judge(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    verdicts: &[Verdict],
) -> Result<()> {
    let rows: Vec<Value> = verdicts
        .iter()
        .map(|v| serde_json::json!({"row_no":v.row_no,"errors":v.errors}))
        .collect();
    sqlx::query!(
        r#"WITH v AS (SELECT r.row_no,r.errors FROM jsonb_to_recordset($3::jsonb) AS r(row_no integer,errors jsonb)),
updated AS (UPDATE catalog_import_rows c SET state=CASE WHEN v.errors IS NULL OR v.errors='null' THEN 'valid' ELSE 'invalid' END,errors=CASE WHEN v.errors='null' THEN NULL ELSE v.errors END FROM v WHERE c.tenant=$1 AND c.import_id=$2 AND c.row_no=v.row_no AND c.state='staged' RETURNING c.state)
UPDATE catalog_imports SET rows_valid=rows_valid+(SELECT count(*) FILTER (WHERE state='valid') FROM updated)::integer,rows_invalid=rows_invalid+(SELECT count(*) FILTER (WHERE state='invalid') FROM updated)::integer,updated_at=now() WHERE tenant=$1 AND id=$2"#,
        tenant,
        id,
        serde_json::json!(rows)
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Removes the published rows and rejects the rows that failed at publication, with the counts.
pub async fn finish_rows(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    published: &[i32],
    rejected: &[Verdict],
) -> Result<()> {
    let rejected: Vec<Value> = rejected
        .iter()
        .map(|v| serde_json::json!({"row_no":v.row_no,"errors":v.errors}))
        .collect();
    sqlx::query!(
        r#"WITH gone AS (DELETE FROM catalog_import_rows WHERE tenant=$1 AND import_id=$2 AND row_no=ANY($3) AND state='valid' RETURNING row_no),
bad AS (UPDATE catalog_import_rows c SET state='invalid',errors=v.errors FROM jsonb_to_recordset($4::jsonb) AS v(row_no integer,errors jsonb) WHERE c.tenant=$1 AND c.import_id=$2 AND c.row_no=v.row_no AND c.state='valid' RETURNING c.row_no)
UPDATE catalog_imports SET rows_published=rows_published+(SELECT count(*) FROM gone)::integer,rows_valid=rows_valid-(SELECT count(*) FROM bad)::integer,rows_invalid=rows_invalid+(SELECT count(*) FROM bad)::integer,updated_at=now() WHERE tenant=$1 AND id=$2"#,
        tenant,
        id,
        published,
        serde_json::json!(rejected)
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Records that progress up to `percent` was announced.
pub async fn reported(tx: &mut PgConnection, tenant: &str, id: &str, percent: i32) -> Result<()> {
    sqlx::query!(
        "UPDATE catalog_imports SET reported_percent=$3 WHERE tenant=$1 AND id=$2",
        tenant,
        id,
        percent
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// One rejected row of the error report.
pub struct Rejected {
    pub row_no: i32,
    pub product_id: Option<String>,
    pub product_number: Option<String>,
    pub errors: Option<Value>,
}

/// Up to 100 rejected rows after `after`, by row.
pub async fn rejected(a: &State, tenant: &str, id: &str, after: i32) -> Result<Vec<Rejected>> {
    Ok(sqlx::query_as!(Rejected, "SELECT row_no,product_id,product_number,errors FROM catalog_import_rows WHERE tenant=$1 AND import_id=$2 AND state='invalid' AND row_no>$3 ORDER BY row_no LIMIT 100", tenant, id, after)
        .fetch_all(&a.db)
        .await?)
}

/// Records actor, source, reason and the history batch of the import for the history triggers.
pub async fn history_context(tx: &mut PgConnection, actor: &str, import: &str) -> Result<()> {
    sqlx::query!(
        "SELECT set_config('veyndo.actor',$1,true) AS actor,set_config('veyndo.source','import',true) AS source,set_config('veyndo.reason',$2,true) AS reason,set_config('veyndo.history_batch',$3,true) AS batch",
        actor,
        format!("catalog import {import}"),
        import
    )
    .fetch_one(tx)
    .await?;
    Ok(())
}
