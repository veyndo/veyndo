//! Reads the recorded versions of one entity of a shop and the definition a revision of it held; compact versions are reconstructed by `entity_history_states`.
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Error, Result, State, StatusCode};
use veyndo_identity::store::shop_reads::actor_names;

/// The page size of a version listing.
const PAGE: usize = 30;

/// Up to thirty versions older than `before`, newest first, and whether older ones remain.
pub async fn versions(
    a: &State,
    t: &str,
    entity: &str,
    id: &str,
    before: Option<i64>,
) -> Result<(Vec<Value>, bool)> {
    // Versions are reconstructed from compact rows (`entity_history_states`) in one statement.
    let rows=sqlx::query!(r#"SELECT s.id AS "id!",s.actor,s.source AS "source!",s.reason,s.created_at::text AS "time!",s.before_state IS NOT NULL AS "restorable!",coalesce(s.after_state->'revision',s.after_state->'record'->'revision') AS "revision?" FROM entity_history_states($1,$2,$3,$4,31,true) s ORDER BY s.id DESC"#, t, entity, id, before.unwrap_or(i64::MAX)).fetch_all(&a.db).await?;
    let actors: Vec<String> = rows.iter().filter_map(|r| r.actor.clone()).collect();
    let names = actor_names(a, t, &actors).await?;
    let label = |actor: &Option<String>| actor.as_ref().map(|a| names.get(a).unwrap_or(a).clone());
    let elements=rows.iter().take(PAGE).map(|r|json!({"id":r.id,"actor":r.actor,"actorLabel":label(&r.actor),"source":r.source,"reason":r.reason,"createdAt":r.time,"revision":r.revision,"hasPrevious":r.restorable})).collect::<Vec<_>>();
    Ok((elements, rows.len() > PAGE))
}

/// Removes the recorded versions of some records of one kind; the versions of a document still hold what was taken out of it.
pub async fn forget_records(
    conn: &mut PgConnection,
    t: &str,
    entity: &str,
    ids: &[String],
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM entity_history WHERE tenant=$1 AND entity=$2 AND entity_id=ANY($3)",
        t,
        entity,
        ids
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Removes the recorded versions of a customer, who is filed under the email, and names them by account ID as the
/// actor of the versions other records keep.
pub async fn forget_customer(
    conn: &mut PgConnection,
    t: &str,
    id: &str,
    email: &str,
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM entity_history WHERE tenant=$1 AND entity='customer' AND entity_id=$2",
        t,
        email
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE entity_history SET actor=$1 WHERE tenant=$2 AND actor=$3",
        format!("customer:{id}"),
        t,
        format!("customer:{email}")
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// One version with the state before and after the change.
pub async fn record(a: &State, t: &str, entity: &str, id: &str, version: i64) -> Result<Value> {
    sqlx::query_scalar!(r#"SELECT jsonb_build_object('id',s.id,'before',s.before_state,'after',s.after_state) AS "record!" FROM entity_history_states($1,$2,$3,$4::bigint+1,1,false) s WHERE s.id=$4::bigint"#, t, entity, id, version).fetch_optional(&a.db).await?.ok_or(Error(StatusCode::NOT_FOUND,"History version unavailable".into()))
}

/// The document one definition had at an earlier revision, if one of the latest `within` recorded versions still holds
/// it. A rule's document is built from its columns, like everywhere else.
pub async fn definition(
    a: &State,
    t: &str,
    entity: &str,
    id: &str,
    revision: i64,
    within: i32,
) -> Result<Option<Value>> {
    let mut tx = a.db.begin().await?;
    let found = sqlx::query_scalar!(r#"SELECT CASE WHEN $2='rule' THEN jsonb_build_object('name',s.before_state->'name','condition',s.before_state->'condition','active',s.before_state->'active') ELSE s.before_state->'data' END AS "document?" FROM entity_history_states($1,$2,$3,9223372036854775807,$5,true) s WHERE s.before_state->'revision'=to_jsonb($4::bigint) LIMIT 1"#, t, entity, id, revision, within).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    Ok(found.flatten())
}
