//! The offers of a shop to the other shops of this installation, the reviews of offered flows and models, and the
//! origin records of the shops that took one over. Everything here is a released field or names a place; the rows of
//! another shop are read under system scope only, by the service that hides whose they are.
use crate::store::developer_reviews::Review;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One offer as its owner sees it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub id: String,
    pub kind: String,
    pub source_id: String,
    pub source_version: String,
    #[serde(skip)]
    pub source_digest: String,
    pub name: String,
    pub version: String,
    pub digest: String,
    pub publisher: String,
    pub license: String,
    pub title: Value,
    pub description: Value,
    pub inputs: Value,
    #[serde(skip)]
    pub decisions: Value,
    #[serde(skip)]
    pub sentences: Vec<String>,
    /// The languages every text has; none for a document without translated texts.
    pub languages: Option<Vec<String>>,
    pub state: String,
    pub offered_by: String,
    pub offered_at: String,
    pub withdrawn_at: Option<String>,
}

/// An offer with the shop it belongs to. It never leaves the service that reads it.
pub struct Owned {
    pub tenant: String,
    pub offer: Offer,
    /// The embedding model of its point in the vector index, once that point is there.
    pub indexed: Option<String>,
}

/// Keeps a new offer.
pub async fn insert(conn: &mut PgConnection, t: &str, o: &Offer) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.shared_capabilities (
            tenant, id, kind, source_id, source_version, source_digest, name, version, digest, publisher,
            license, title, description, inputs, decisions, sentences, offered_by, languages
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
        "#,
        t,
        o.id,
        o.kind,
        o.source_id,
        o.source_version,
        o.source_digest,
        o.name,
        o.version,
        o.digest,
        o.publisher,
        o.license,
        o.title,
        o.description,
        o.inputs,
        o.decisions,
        &o.sentences,
        o.offered_by,
        o.languages.as_deref()
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The offers of one shop, newest first.
pub async fn of_shop(conn: &mut PgConnection, t: &str) -> Result<Vec<Offer>> {
    Ok(sqlx::query_as!(
        Offer,
        r#"
        SELECT id, kind, source_id, source_version, source_digest, name, version, digest, publisher, license,
            title, description, inputs, decisions, sentences, languages, state, offered_by, offered_at::text AS "offered_at!",
            withdrawn_at::text AS withdrawn_at
        FROM public.shared_capabilities WHERE tenant=$1 ORDER BY offered_at DESC, id
        "#,
        t
    )
    .fetch_all(conn)
    .await?)
}

/// The running offer of one version of a document, if there is one. An app has one per build: with the contract it got
/// later it is still the same version.
pub async fn running(
    conn: &mut PgConnection,
    t: &str,
    kind: &str,
    digest: &str,
    source_digest: &str,
) -> Result<Option<Offer>> {
    Ok(sqlx::query_as!(
        Offer,
        r#"
        SELECT id, kind, source_id, source_version, source_digest, name, version, digest, publisher, license,
            title, description, inputs, decisions, sentences, languages, state, offered_by, offered_at::text AS "offered_at!",
            withdrawn_at::text AS withdrawn_at
        FROM public.shared_capabilities WHERE tenant=$1 AND kind=$2 AND (digest=$3 OR (kind='app' AND source_digest=$4)) AND state='shared' LIMIT 1
        "#,
        t,
        kind,
        digest,
        source_digest
    )
    .fetch_optional(conn)
    .await?)
}

/// Ends an offer. `false` when this shop has no running offer of that id.
pub async fn withdraw(conn: &mut PgConnection, t: &str, id: &str, by: &str) -> Result<bool> {
    let done = sqlx::query!(
        "UPDATE public.shared_capabilities SET state='withdrawn', withdrawn_by=$3, withdrawn_at=now(), index_after=now() WHERE tenant=$1 AND id=$2 AND state='shared'",
        t,
        id,
        by
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The running offers of the installation with their shops, newest first, or the one with this id. System scope only.
pub async fn everywhere(
    conn: &mut PgConnection,
    id: Option<&str>,
    limit: i64,
) -> Result<Vec<Owned>> {
    Ok(sqlx::query!(
        r#"
        SELECT s.tenant, s.id, s.kind, s.source_id, s.source_version, s.source_digest, s.name, s.version, s.digest,
            s.publisher, s.license, s.title, s.description, s.inputs, s.decisions, s.sentences, s.languages, s.state,
            s.offered_by,
            s.offered_at::text AS "offered_at!",
            CASE WHEN s.index_state='published' THEN s.index_model END AS indexed
        FROM public.shared_capabilities s JOIN public.tenants t ON t.id=s.tenant AND t.status='active'
        WHERE s.state='shared' AND ($1::text IS NULL OR s.id=$1) ORDER BY s.offered_at DESC, s.id LIMIT $2
        "#,
        id,
        limit
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| Owned {
        tenant: r.tenant,
        indexed: r.indexed,
        offer: Offer {
            id: r.id,
            kind: r.kind,
            source_id: r.source_id,
            source_version: r.source_version,
            source_digest: r.source_digest,
            name: r.name,
            version: r.version,
            digest: r.digest,
            publisher: r.publisher,
            license: r.license,
            title: r.title,
            description: r.description,
            inputs: r.inputs,
            decisions: r.decisions,
            sentences: r.sentences,
            languages: r.languages,
            state: r.state,
            offered_by: r.offered_by,
            offered_at: r.offered_at,
            withdrawn_at: None,
        },
    })
    .collect())
}

/// The offers this installation knows among `ids`, each with whether it is still open to other shops. System scope only.
pub async fn offer_states(conn: &mut PgConnection, ids: &[String]) -> Result<Vec<(String, bool)>> {
    Ok(sqlx::query!(
        r#"
        SELECT s.id, s.state='shared' AND t.status='active' AS "running!"
        FROM public.shared_capabilities s JOIN public.tenants t ON t.id=s.tenant WHERE s.id=ANY($1)
        "#,
        ids
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|offer| (offer.id, offer.running))
    .collect())
}

/// Whether `t` cannot be the shop behind all of these offers: another one made one of them, or none of them is known
/// here, as after a move to another installation. System scope only.
pub async fn of_others(conn: &mut PgConnection, ids: &[String], t: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE(bool_or(tenant<>$2),true) AS "found!" FROM public.shared_capabilities WHERE id=ANY($1)"#,
        ids,
        t
    )
    .fetch_one(conn)
    .await?)
}

/// Work of the vector index: an offer whose released texts it lacks, or a withdrawn one it still holds.
pub struct Indexing {
    pub tenant: String,
    pub id: String,
    pub digest: String,
    pub sentences: Vec<String>,
    /// Whether the offer runs; the point of a withdrawn one goes.
    pub running: bool,
}

/// Takes the next offer the vector index has to follow; a shop on the move is left out. Another attempt waits, longer
/// after every failure. System scope only.
pub async fn next_to_index(conn: &mut PgConnection, model: &str) -> Result<Option<Indexing>> {
    Ok(sqlx::query_as!(
        Indexing,
        r#"
        WITH next AS (
            SELECT tenant, id FROM public.shared_capabilities
            WHERE index_after<=now() AND public.veyndo_shop_open(tenant) AND (
                state='shared' AND (index_state<>'published' OR index_model IS DISTINCT FROM $1)
                OR state='withdrawn' AND index_state<>'removed' AND index_model IS NOT NULL
            )
            ORDER BY index_after, id LIMIT 1 FOR UPDATE SKIP LOCKED
        )
        UPDATE public.shared_capabilities s SET index_attempts=s.index_attempts+1,
            index_after=now()+least(3600, 15*power(2, least(s.index_attempts, 8))::int)*interval '1 second',
            index_model=CASE WHEN s.state='shared' THEN $1 ELSE s.index_model END,
            index_state='waiting'
        FROM next WHERE s.tenant=next.tenant AND s.id=next.id
        RETURNING s.tenant, s.id, s.digest, s.sentences, s.state='shared' AS "running!"
        "#,
        model
    )
    .fetch_optional(conn)
    .await?)
}

/// Notes that the vector index follows an offer. One that changed meanwhile gets another turn.
pub async fn indexed(conn: &mut PgConnection, work: &Indexing, model: &str) -> Result<()> {
    sqlx::query!(
        r#"
        UPDATE public.shared_capabilities SET index_attempts=0, index_after=now(),
            index_state=CASE WHEN (state='shared')<>$4 OR $4 AND index_model IS DISTINCT FROM $3 THEN 'waiting'
                WHEN $4 THEN 'published' ELSE 'removed' END
        WHERE tenant=$1 AND id=$2
        "#,
        work.tenant,
        work.id,
        model,
        work.running
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The origin record of a version another shop offered.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Use {
    pub id: String,
    pub capability: String,
    pub kind: String,
    pub name: String,
    pub version: String,
    pub digest: String,
    pub publisher: String,
    pub license: String,
    pub title: Value,
    pub environment: String,
    /// The build, flow or model this shop got, with its digest here.
    pub target_id: String,
    pub target_digest: String,
    /// Named inputs without a value of this shop.
    pub open_inputs: Value,
    pub taken_by: String,
    pub taken_at: String,
}

/// Keeps where a capability of this shop came from and returns the id of the one record an offer has in an environment.
/// Taken again after a person deleted it, the record names the new copy.
pub async fn insert_use(conn: &mut PgConnection, t: &str, u: &Use) -> Result<String> {
    Ok(sqlx::query_scalar!(
        r#"
        INSERT INTO public.shared_capability_uses (
            tenant, id, capability, kind, name, version, digest, publisher, license, title, environment,
            target_id, target_digest, open_inputs, taken_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        ON CONFLICT (tenant, capability, environment) DO UPDATE SET target_id=excluded.target_id,
            target_digest=excluded.target_digest, open_inputs=excluded.open_inputs, taken_by=excluded.taken_by, taken_at=now()
        RETURNING id
        "#,
        t,
        u.id,
        u.capability,
        u.kind,
        u.name,
        u.version,
        u.digest,
        u.publisher,
        u.license,
        u.title,
        u.environment,
        u.target_id,
        u.target_digest,
        u.open_inputs,
        u.taken_by
    )
    .fetch_one(conn)
    .await?)
}

/// Ties what a shop took over to another running offer of the same version, after the first one was withdrawn.
pub async fn follow_offer(
    conn: &mut PgConnection,
    t: &str,
    used: &str,
    capability: &str,
) -> Result<()> {
    sqlx::query!(
        r#"
        UPDATE public.shared_capability_uses u SET capability=$3
        WHERE tenant=$1 AND id=$2 AND NOT EXISTS (
            SELECT 1 FROM public.shared_capability_uses o
            WHERE o.tenant=$1 AND o.capability=$3 AND o.environment=u.environment
        )
        "#,
        t,
        used,
        capability
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The stored version of an app of this shop.
pub struct StudioVersion {
    pub id: String,
    pub digest: String,
    pub environment: String,
    /// The contract it arrived with.
    pub contract: Option<Value>,
}
/// The version of an app in the App Studio of this shop.
pub async fn studio_version(
    conn: &mut PgConnection,
    t: &str,
    app: &str,
    version: &str,
) -> Result<Option<StudioVersion>> {
    Ok(sqlx::query_as!(
        StudioVersion,
        "SELECT id, digest, environment, lineage->'contract' AS contract FROM public.developer_builds WHERE tenant=$1 AND app=$2 AND version=$3",
        t,
        app,
        version
    )
    .fetch_optional(conn)
    .await?)
}

/// Everything a shop took over, newest first.
pub async fn uses(conn: &mut PgConnection, t: &str) -> Result<Vec<Use>> {
    Ok(sqlx::query_as!(
        Use,
        r#"
        SELECT id, capability, kind, name, version, digest, publisher, license, title, environment, target_id,
            target_digest, open_inputs, taken_by, taken_at::text AS "taken_at!"
        FROM public.shared_capability_uses WHERE tenant=$1 ORDER BY taken_at DESC, id
        "#,
        t
    )
    .fetch_all(conn)
    .await?)
}

/// Whether this shop got a document of that name from another shop.
pub async fn came_from_outside(
    conn: &mut PgConnection,
    t: &str,
    kind: &str,
    name: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM public.shared_capability_uses WHERE tenant=$1 AND kind=$2 AND (name=$3 OR target_id=$3)) AS "found!""#,
        t,
        kind,
        name
    )
    .fetch_one(conn)
    .await?)
}

/// A version of an app in the App Studio of this shop, by the id its reviews and offers use.
pub struct StudioBuild {
    pub id: String,
    pub app: String,
    pub version: String,
    pub title: Option<Value>,
}
/// The latest versions in the App Studio of this shop.
pub async fn studio_builds(
    conn: &mut PgConnection,
    t: &str,
    limit: i64,
) -> Result<Vec<StudioBuild>> {
    Ok(sqlx::query_as!(
        StudioBuild,
        r#"
        SELECT id, app, version, manifest->'name' AS title FROM public.developer_builds
        WHERE tenant=$1 ORDER BY created_at DESC, id LIMIT $2
        "#,
        t,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// What a review of a flow or a model is about.
#[derive(Clone, Debug)]
pub struct Subject<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub version: &'a str,
}

/// Adds one review run of a flow or a model.
pub async fn insert_review(
    conn: &mut PgConnection,
    t: &str,
    about: &Subject<'_>,
    r: &Review,
) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.shared_capability_reviews (
            tenant, id, kind, source_id, source_version, digest, role, outcome, judged_by, reviewer, author,
            instruction, instruction_sha256, findings, evidence, requested_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
        "#,
        t,
        r.id,
        about.kind,
        about.id,
        about.version,
        r.build_digest,
        r.role,
        r.outcome,
        r.judged_by,
        r.reviewer,
        r.author,
        r.instruction,
        r.instruction_sha256,
        r.findings,
        r.evidence,
        r.requested_by
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The latest review of each role for one digest of a flow or a model.
pub async fn latest_reviews(
    conn: &mut PgConnection,
    t: &str,
    kind: &str,
    digest: &str,
) -> Result<Vec<Review>> {
    Ok(sqlx::query_as!(
        Review,
        r#"
        SELECT DISTINCT ON (role) id, digest AS build_digest, role, outcome, judged_by, reviewer, author, instruction,
            instruction_sha256, findings, evidence, requested_by, created_at::text AS "created_at!"
        FROM public.shared_capability_reviews WHERE tenant=$1 AND kind=$2 AND digest=$3
        ORDER BY role, created_at DESC, id DESC
        "#,
        t,
        kind,
        digest
    )
    .fetch_all(conn)
    .await?)
}
