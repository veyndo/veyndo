//! System-owned knowledge sources in storage: one source per origin record with its typed relations,
//! written only when its projected facts changed and archived when the origin retires. Runs inside the
//! cognition lane's transaction, so an effect and its acknowledgment are committed together and a
//! replayed event finds the same state. Checked against the schema at compile time.
use crate::domain::knowledge_projection::{
    self as projection, EDGE_KINDS, ExperimentFacts, OriginKind, Projection, RunFacts, document_id,
    experiment_result, origin_label,
};
use crate::store::failed_builds;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor, Postgres, Transaction};
use veyndo_core::store::environments::live_parent;
use veyndo_core::{Result, State, hash};

/// At most this many run experiences stay active per shop; the oldest are archived.
const RUNS: i64 = 100;
/// At most this many failed builds and as many ended runs reach a plan.
const ATTEMPTS: i64 = 6;

/// Serializes source writes of a shop, as merchant edits do.
async fn lock(tx: &mut PgConnection, t: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,15))", t)
        .execute(tx)
        .await?;
    Ok(())
}

/// Stores a projection; false when the stored one already says the same.
pub async fn apply(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    projected: &Projection,
) -> Result<bool> {
    lock(tx, t).await?;
    let origin = projected.origin.as_str();
    let digest = projected.digest();
    let stored = sqlx::query!(
        "SELECT origin_digest,archived FROM knowledge_documents WHERE tenant=$1 AND origin_kind=$2 AND origin_id=$3 FOR UPDATE",
        t,
        origin,
        projected.origin_id
    )
    .fetch_optional(&mut **tx)
    .await?;
    let unchanged = stored
        .as_ref()
        .is_some_and(|s| s.origin_digest.as_deref() == Some(&digest));
    if unchanged && stored.is_some_and(|s| !s.archived) {
        return Ok(false);
    }
    let id = document_id(projected.origin, &projected.origin_id);
    let content = projected.sections.join("\n\n");
    // Equal content of two origins stays two sources: the hash is bound to the origin.
    let content_hash = hash(&json!([origin, projected.origin_id, content]).to_string());
    sqlx::query!("INSERT INTO knowledge_documents(tenant,id,title,content_hash,content,visibility,source_type,kind,locale,domain,origin_kind,origin_id,origin_digest) VALUES($1,$2,$3,$4,$5,'private','projection',$6,'',$7,$8,$9,$10) ON CONFLICT(tenant,id) DO UPDATE SET title=EXCLUDED.title,content_hash=EXCLUDED.content_hash,content=EXCLUDED.content,kind=EXCLUDED.kind,domain=EXCLUDED.domain,origin_digest=EXCLUDED.origin_digest,archived=false,updated_at=now(),revision=knowledge_documents.revision+1",
        t, id, projected.title, content_hash, content, projected.kind, projected.domain().as_str(), origin, projected.origin_id, digest).execute(&mut **tx).await?;
    if !unchanged {
        sections(tx, t, &id, &projected.sections).await?;
    }
    relate(tx, t, projected, &digest).await?;
    Ok(true)
}

/// Replaces the chunks of a projection: one self-contained passage per section.
async fn sections(tx: &mut PgConnection, t: &str, id: &str, sections: &[String]) -> Result<()> {
    sqlx::query!(
        "DELETE FROM knowledge_chunks WHERE tenant=$1 AND document_id=$2",
        t,
        id
    )
    .execute(&mut *tx)
    .await?;
    for (position, text) in sections.iter().enumerate() {
        // The empty language admits the passage in every content language of the shop.
        sqlx::query!("INSERT INTO knowledge_chunks(tenant,document_id,position,text,locale) VALUES($1,$2,$3,$4,'')",
            t, id, position as i32, text).execute(&mut *tx).await?;
    }
    Ok(())
}

/// Replaces the relations of an origin.
async fn relate(tx: &mut PgConnection, t: &str, p: &Projection, digest: &str) -> Result<()> {
    let origin = origin_label(p.origin.as_str(), &p.origin_id);
    unrelate(&mut *tx, t, &origin).await?;
    let data = json!({"origin":origin,"originDigest":digest,"source":"system-projection"});
    for edge in &p.edges {
        sqlx::query!("INSERT INTO knowledge_relations(tenant,kind,source_kind,source_id,target_kind,target_id,state,data,actor) VALUES($1,$2,$3,$4,$5,$6,'evidenced',$7,'knowledge-projection') ON CONFLICT(tenant,kind,source_id,target_id) DO UPDATE SET source_kind=EXCLUDED.source_kind,target_kind=EXCLUDED.target_kind,state=EXCLUDED.state,data=EXCLUDED.data",
            t, edge.kind, edge.source_kind, edge.source_id, edge.target_kind, edge.target_id, data).execute(&mut *tx).await?;
    }
    Ok(())
}

async fn unrelate(e: impl PgExecutor<'_>, t: &str, origin: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM knowledge_relations WHERE tenant=$1 AND kind=ANY($2) AND data->>'origin'=$3",
        t,
        &kinds(),
        origin
    )
    .execute(e)
    .await?;
    Ok(())
}

fn kinds() -> Vec<String> {
    EDGE_KINDS.map(str::to_owned).to_vec()
}

/// Archives the projection of a retired origin and removes its relations; false when there is none.
pub async fn retire(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    origin: OriginKind,
    id: &str,
) -> Result<bool> {
    lock(tx, t).await?;
    let archived = sqlx::query!("UPDATE knowledge_documents SET archived=true,updated_at=now(),revision=revision+1 WHERE tenant=$1 AND origin_kind=$2 AND origin_id=$3 AND NOT archived",
        t, origin.as_str(), id).execute(&mut **tx).await?.rows_affected() == 1;
    if archived {
        unrelate(&mut **tx, t, &origin_label(origin.as_str(), id)).await?;
    }
    Ok(archived)
}

/// Archives every active projection of this kind whose origin is not in `current`.
pub async fn retire_missing(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    origin: OriginKind,
    current: &[String],
) -> Result<()> {
    let gone = sqlx::query_scalar!(
        r#"SELECT origin_id AS "origin!" FROM knowledge_documents WHERE tenant=$1 AND origin_kind=$2 AND NOT archived AND origin_id<>ALL($3) ORDER BY origin_id"#,
        t,
        origin.as_str(),
        current
    )
    .fetch_all(&mut **tx)
    .await?;
    for id in gone {
        retire(tx, t, origin, &id).await?;
    }
    Ok(())
}

/// Stores the projection of an origin, or archives it when the origin has nothing to say.
async fn settle(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    origin: OriginKind,
    id: &str,
    projected: Option<Projection>,
) -> Result<bool> {
    match projected {
        Some(projected) => {
            apply(tx, t, &projected).await?;
            Ok(true)
        }
        None => {
            retire(tx, t, origin, id).await?;
            Ok(false)
        }
    }
}

/// Projects one experiment, or every experiment of the shop.
pub async fn experiments(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    only: Option<&str>,
) -> Result<()> {
    let rows = sqlx::query!(
        r#"SELECT e.id,e.data,e.state,e.withdrawn,coalesce(e.final_report,'{}'::jsonb)||coalesce(r.data,'{}'::jsonb) AS "report!" FROM intelligence_experiments e LEFT JOIN knowledge_relations r ON r.tenant=e.tenant AND r.kind='EXPERIMENT_RESULT' AND r.source_id=e.id AND r.target_id=e.channel WHERE e.tenant=$1 AND ($2::text IS NULL OR e.id=$2) ORDER BY e.id"#,
        t,
        only
    )
    .fetch_all(&mut **tx)
    .await?;
    let mut current = Vec::new();
    for row in rows {
        let projected = projection::experiment(&ExperimentFacts {
            id: &row.id,
            design: &row.data,
            state: &row.state,
            withdrawn: row.withdrawn,
            report: Some(&row.report),
        });
        if settle(tx, t, OriginKind::Experiment, &row.id, projected).await? {
            current.push(row.id);
        }
    }
    remainder(tx, t, OriginKind::Experiment, only, &current).await
}

/// A run as its experience is read: every checkpoint is reduced to the models, their usage and the development
/// outcome, so no saved answer or prompt leaves the row.
struct EndedRun {
    id: String,
    state: String,
    request: Value,
    proposal: Value,
    run_error: Option<Value>,
    checkpoint: Option<Value>,
}
impl EndedRun {
    fn facts(&self) -> RunFacts<'_> {
        RunFacts {
            id: &self.id,
            state: &self.state,
            request: &self.request,
            proposal: &self.proposal,
            error: self.run_error.as_ref(),
            checkpoint: self.checkpoint.as_ref().unwrap_or(&Value::Null),
        }
    }
}
/// One run of a shop, or its latest ones that did not simply succeed; `scenarios` adds the customer scenarios and
/// the repaired proposals.
async fn ended_runs(
    c: &mut PgConnection,
    shops: &[String],
    only: Option<&str>,
    scenarios: bool,
    limit: i64,
) -> Result<Vec<EndedRun>> {
    Ok(sqlx::query_file_as!(
        EndedRun,
        "src/store/ended_runs.sql",
        shops,
        only,
        scenarios,
        limit
    )
    .fetch_all(c)
    .await?)
}

/// Projects one agent run, or the most recent runs of the shop that carry experience.
pub async fn runs(tx: &mut Transaction<'_, Postgres>, t: &str, only: Option<&str>) -> Result<()> {
    let rows = ended_runs(tx, &[t.to_owned()], only, true, RUNS).await?;
    let mut current = Vec::new();
    for row in rows {
        let projected = projection::run(&row.facts());
        if settle(tx, t, OriginKind::Run, &row.id, projected).await? {
            current.push(row.id);
        }
    }
    remainder(tx, t, OriginKind::Run, only, &current).await?;
    if only.is_some() {
        let old = sqlx::query_scalar!(
            r#"SELECT origin_id AS "origin!" FROM knowledge_documents WHERE tenant=$1 AND origin_kind='run' AND NOT archived ORDER BY updated_at DESC,id OFFSET $2"#,
            t,
            RUNS
        )
        .fetch_all(&mut **tx)
        .await?;
        for id in old {
            retire(tx, t, OriginKind::Run, &id).await?;
        }
    }
    Ok(())
}

/// Projects one development attempt that ended without a build, or the shop's kept ones.
pub async fn builds(tx: &mut Transaction<'_, Postgres>, t: &str, only: Option<&str>) -> Result<()> {
    let rows = failed_builds::list(tx, t, only, RUNS).await?;
    let mut current = Vec::new();
    for row in rows {
        let projected = projection::failed_build(&row.facts(1));
        if settle(tx, t, OriginKind::Build, &row.id, projected).await? {
            current.push(row.id);
        }
    }
    remainder(tx, t, OriginKind::Build, only, &current).await
}

/// The latest attempts of a shop that ended without a result, for the next plan: failed builds, and runs that
/// failed, were cancelled, refused or taken back. A private workspace also reads those of its live shop; nothing
/// in them is private to a person. `shown` says which index entries the reader may see.
pub async fn recent_attempts(
    a: &State,
    t: &str,
    shown: impl Fn(&str) -> bool + Send,
) -> Result<Vec<Value>> {
    let mut tx = a.db.begin_privileged().await?;
    let live = live_parent(&mut tx, t)
        .await?
        .unwrap_or_else(|| t.to_owned());
    let builds = failed_builds::list(&mut tx, &live, None, RUNS).await?;
    let shops = if live == t {
        vec![live]
    } else {
        vec![t.to_owned(), live]
    };
    let runs = ended_runs(&mut tx, &shops, None, false, 5 * ATTEMPTS).await?;
    tx.commit().await?;
    let repeated = |digest: &str| builds.iter().filter(|b| b.brief_digest == digest).count();
    let mut attempts = builds
        .iter()
        .take(ATTEMPTS as usize)
        .map(|b| projection::build_attempt(&b.facts(repeated(&b.brief_digest))))
        .collect::<Vec<_>>();
    // A run whose builds are listed above adds nothing, nor does one that does not say what it was about; both are
    // skipped before counting, so that they do not push out an attempt the next plan can learn from.
    attempts.extend(
        runs.iter()
            .filter(|run| builds.iter().all(|b| b.run_id.as_ref() != Some(&run.id)))
            .filter_map(|run| projection::run_attempt(&run.facts(), &shown))
            .take(ATTEMPTS as usize),
    );
    Ok(attempts)
}

/// Archives what is no longer among the current origins: one named origin, or all of the kind.
pub async fn remainder(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    origin: OriginKind,
    only: Option<&str>,
    current: &[String],
) -> Result<()> {
    match only {
        Some(id) if current.iter().any(|c| c == id) => Ok(()),
        Some(id) => retire(tx, t, origin, id).await.map(|_| ()),
        None => retire_missing(tx, t, origin, current).await,
    }
}

/// Records that the shop's projections are complete in the current format. Points of sources that
/// changed since the last pass are published once more: a worker of the previous release writes
/// them without their domain while both releases serve.
pub async fn completed(tx: &mut Transaction<'_, Postgres>, t: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO vector_index_queue(tenant,kind,object_id) SELECT c.tenant,'document',c.document_id||':'||c.position FROM knowledge_chunks c JOIN knowledge_documents d ON d.tenant=c.tenant AND d.id=c.document_id LEFT JOIN knowledge_projections p ON p.tenant=c.tenant WHERE c.tenant=$1 AND d.origin_kind IS NOT NULL AND NOT d.archived AND c.embedding IS NOT NULL AND d.updated_at>coalesce(p.completed_at,'-infinity') ON CONFLICT(tenant,kind,object_id) DO UPDATE SET updated_at=now(),revision=vector_index_queue.revision+1,lease=NULL,lease_until=NULL,attempts=0,error_code=NULL,available_at=now()",
        t
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query!(
        "INSERT INTO knowledge_projections(tenant,version,completed_at) VALUES($1,$2,now()) ON CONFLICT(tenant) DO UPDATE SET version=EXCLUDED.version,completed_at=EXCLUDED.completed_at",
        t,
        projection::VERSION
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Asks for a complete projection pass of one shop that needs it, through the shop's outbox: a shop
/// that never had one in this format (again after ten minutes, since a worker of the previous
/// release acknowledges the request without effect) or whose last pass is a day old. The daily
/// pass repairs whatever a lost or dead-lettered event left behind; it changes nothing otherwise.
pub async fn request_next(a: &State) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    let active = veyndo_core::store::tenants::active_scope_ids(&mut *tx).await?;
    let shop = sqlx::query_scalar!(
        r#"WITH active(id) AS (SELECT * FROM unnest($1::text[]))
           INSERT INTO knowledge_projections AS k(tenant,version,requested_at)
           SELECT s.id,0,now() FROM active s LEFT JOIN knowledge_projections p ON p.tenant=s.id
           WHERE p.tenant IS NULL
              OR (p.requested_at<now()-interval '10 minutes' AND p.version<$2)
              OR (p.requested_at<now()-interval '1 day' AND p.version>=$2)
           ORDER BY p.requested_at NULLS FIRST,s.id LIMIT 1
           ON CONFLICT(tenant) DO UPDATE SET requested_at=now()
           WHERE k.requested_at<now()-interval '10 minutes'
           RETURNING tenant"#,
        &active,
        projection::VERSION
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(shop) = &shop {
        veyndo_core::events::emit(
            &mut *tx,
            shop,
            &crate::types::events::ProjectionRequested {
                version: i64::from(projection::VERSION),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(shop.is_some())
}

/// What a shop's knowledge holds in one domain.
pub struct DomainStatus {
    pub domain: String,
    pub documents: i64,
    pub chunks: i64,
    /// Passages with a published vector of the current model.
    pub indexed: i64,
    /// Passages the indexing worker still has to embed or publish.
    pub pending: i64,
    /// The last change of an active source.
    pub updated_at: Option<Value>,
}

/// The counts and the last change of every domain, in the given order.
pub async fn domain_status(
    a: &State,
    t: &str,
    domains: &[String],
    model: &str,
) -> Result<Vec<DomainStatus>> {
    Ok(sqlx::query_file_as!(
        DomainStatus,
        "src/store/domain_status.sql",
        t,
        domains,
        model
    )
    .fetch_all(&a.db)
    .await?)
}

/// When the shop's projections were last completed in the current format; none while the first pass
/// is still outstanding, so an unbuilt domain is not mistaken for an empty one.
pub async fn projected_at(a: &State, t: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT to_jsonb(completed_at) FROM knowledge_projections WHERE tenant=$1 AND version>=$2",
        t,
        projection::VERSION
    )
    .fetch_optional(&a.db)
    .await?
    .flatten())
}

/// The relations of the origins behind retrieved sources (`kind:id` labels), at most 24.
pub async fn relations(a: &State, t: &str, origins: &[String]) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT jsonb_build_object('kind',kind,'sourceKind',source_kind,'sourceId',source_id,'targetKind',target_kind,'targetId',target_id) AS "edge!" FROM knowledge_relations WHERE tenant=$1 AND kind=ANY($2) AND state='evidenced' AND data->>'origin'=ANY($3) ORDER BY kind,source_id,target_id LIMIT 24"#,
        t,
        &kinds(),
        origins
    )
    .fetch_all(&a.db)
    .await?)
}

/// The latest experiment results of the shop in their allowed fields, or the named ones.
pub async fn experiment_results(a: &State, t: &str, only: Option<&[String]>) -> Result<Vec<Value>> {
    let rows = sqlx::query!(
        "SELECT source_id,target_id,data FROM knowledge_relations WHERE tenant=$1 AND kind='EXPERIMENT_RESULT' AND state='evidenced' AND valid_from<=now() AND (valid_until IS NULL OR valid_until>now()) AND ($2::text[] IS NULL OR source_id=ANY($2)) ORDER BY recorded_from DESC,source_id LIMIT 4",
        t,
        only
    )
    .fetch_all(&a.db)
    .await?;
    Ok(rows
        .iter()
        .filter_map(|r| experiment_result(&r.source_id, &r.target_id, &r.data))
        .collect())
}
