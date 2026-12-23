//! Product feed rows: feeds and their delivery cursors, per-product decisions, built items with their change sequence, the dirty queue, runs and enrichment suggestions. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// A feed row as stored.
pub struct FeedRow {
    pub id: String,
    pub channel_id: String,
    pub surface: String,
    pub name: String,
    pub enabled: bool,
    pub config: Value,
    pub revision: i64,
    pub digest: String,
    pub status: String,
    pub rebuild_cursor: String,
    pub url_secret: String,
    pub mapped_seq: i64,
    pub pushed_seq: i64,
    pub last_full_at: Option<String>,
    pub last_delta_at: Option<String>,
    pub last_diagnostics_at: Option<String>,
    pub last_error: Option<String>,
}

pub async fn list(a: &State, tenant: &str) -> Result<Vec<FeedRow>> {
    Ok(sqlx::query_as!(FeedRow, r#"SELECT id,channel_id,surface,name,enabled,config,revision,digest,status,rebuild_cursor,url_secret,mapped_seq,pushed_seq,
 to_char(last_full_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_full_at,
 to_char(last_delta_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_delta_at,
 to_char(last_diagnostics_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_diagnostics_at,
 last_error
 FROM product_feeds WHERE tenant=$1 ORDER BY created_at,id LIMIT 100"#, tenant)
    .fetch_all(&a.db)
    .await?)
}

pub async fn get(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lock: bool,
) -> Result<Option<FeedRow>> {
    let row = if lock {
        sqlx::query_as!(FeedRow, r#"SELECT id,channel_id,surface,name,enabled,config,revision,digest,status,rebuild_cursor,url_secret,mapped_seq,pushed_seq,
 to_char(last_full_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_full_at,
 to_char(last_delta_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_delta_at,
 to_char(last_diagnostics_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_diagnostics_at,
 last_error
 FROM product_feeds WHERE tenant=$1 AND id=$2 FOR UPDATE"#, tenant, id)
        .fetch_optional(conn)
        .await?
    } else {
        sqlx::query_as!(FeedRow, r#"SELECT id,channel_id,surface,name,enabled,config,revision,digest,status,rebuild_cursor,url_secret,mapped_seq,pushed_seq,
 to_char(last_full_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_full_at,
 to_char(last_delta_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_delta_at,
 to_char(last_diagnostics_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_diagnostics_at,
 last_error
 FROM product_feeds WHERE tenant=$1 AND id=$2"#, tenant, id)
        .fetch_optional(conn)
        .await?
    };
    Ok(row)
}

/// What creating or changing a feed writes.
pub struct FeedWrite<'a> {
    pub id: &'a str,
    pub channel_id: &'a str,
    pub surface: &'a str,
    pub name: &'a str,
    pub enabled: bool,
    pub config: &'a Value,
    pub digest: &'a str,
}

pub async fn count(tx: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM product_feeds WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(tx)
    .await?)
}

pub async fn insert(tx: &mut PgConnection, tenant: &str, f: &FeedWrite<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO product_feeds(tenant,id,channel_id,surface,name,enabled,config,digest) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
        tenant, f.id, f.channel_id, f.surface, f.name, f.enabled, f.config, f.digest
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Writes a change made against `revision`; a changed digest restarts the rebuild. Whether it applied.
pub async fn update(
    tx: &mut PgConnection,
    tenant: &str,
    revision: i64,
    f: &FeedWrite<'_>,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE product_feeds SET channel_id=$4,surface=$5,name=$6,enabled=$7,config=$8,
          status=CASE WHEN digest IS DISTINCT FROM $9 THEN 'building' ELSE status END,
          rebuild_cursor=CASE WHEN digest IS DISTINCT FROM $9 THEN '' ELSE rebuild_cursor END,
          digest=$9,revision=revision+1,retry_at=NULL,updated_at=clock_timestamp()
         WHERE tenant=$1 AND id=$2 AND revision=$3",
        tenant,
        f.id,
        revision,
        f.channel_id,
        f.surface,
        f.name,
        f.enabled,
        f.config,
        f.digest
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete(tx: &mut PgConnection, tenant: &str, id: &str, revision: i64) -> Result<bool> {
    Ok(sqlx::query!(
        "DELETE FROM product_feeds WHERE tenant=$1 AND id=$2 AND revision=$3",
        tenant,
        id,
        revision
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// A new URL secret: every earlier signed file URL stops working.
pub async fn rotate_secret(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE product_feeds SET url_secret=encode(gen_random_bytes(32),'hex'),revision=revision+1,updated_at=clock_timestamp() WHERE tenant=$1 AND id=$2",
        tenant, id
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// The shop with the oldest queued product change.
pub async fn next_dirty(a: &State) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar!("SELECT tenant FROM product_feed_dirty ORDER BY queued_at LIMIT 1")
            .fetch_optional(&a.db)
            .await?,
    )
}

/// Takes up to `limit` queued roots of a shop.
pub async fn take_dirty(tx: &mut PgConnection, tenant: &str, limit: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "WITH x AS MATERIALIZED (SELECT tenant,product_id FROM product_feed_dirty WHERE tenant=$1 ORDER BY queued_at,product_id LIMIT $2 FOR UPDATE SKIP LOCKED)
         DELETE FROM product_feed_dirty d USING x WHERE d.tenant=x.tenant AND d.product_id=x.product_id RETURNING d.product_id",
        tenant, limit
    )
    .fetch_all(tx)
    .await?)
}

/// A feed that is due for a rebuild step: `(tenant, id)`.
pub async fn next_building(a: &State) -> Result<Option<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT tenant,id FROM product_feeds WHERE status='building' AND public.veyndo_shop_open(tenant) ORDER BY updated_at LIMIT 1"
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.tenant, r.id)))
}

/// The feeds of a shop (for the dirty queue), with their configuration.
pub async fn of_shop(tx: &mut PgConnection, tenant: &str) -> Result<Vec<(String, String, Value)>> {
    Ok(sqlx::query!(
        "SELECT id,channel_id,config FROM product_feeds WHERE tenant=$1 ORDER BY id",
        tenant
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|r| (r.id, r.channel_id, r.config))
    .collect())
}

/// Up to `limit` root product IDs after `cursor`, in ID order (active or not: inactive roots are removed).
pub async fn roots_after(
    tx: &mut PgConnection,
    tenant: &str,
    cursor: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM products WHERE tenant=$1 AND parent_id IS NULL AND id>$2 ORDER BY id LIMIT $3",
        tenant, cursor, limit
    )
    .fetch_all(tx)
    .await?)
}

pub async fn set_cursor(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    cursor: &str,
    done: bool,
) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET rebuild_cursor=$3,status=CASE WHEN $4 THEN 'ready' ELSE status END,updated_at=clock_timestamp() WHERE tenant=$1 AND id=$2",
        tenant, id, cursor, done
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Items of a rebuilt feed whose product no longer exists (after the last rebuild step): tombstones.
pub async fn tombstone_missing(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<u64> {
    Ok(sqlx::query!(
        "UPDATE product_feed_items i SET deleted=true,valid=false,seq=nextval('product_feed_item_seq'),updated_at=clock_timestamp()
         WHERE i.tenant=$1 AND i.feed_id=$2 AND NOT i.deleted
           AND NOT EXISTS (SELECT 1 FROM products p WHERE p.tenant=i.tenant AND p.id=i.item_id AND p.active)",
        tenant, id
    )
    .execute(tx)
    .await?
    .rows_affected())
}

/// The effective name and description of products along a language chain, per field.
pub async fn texts(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    chain: &[String],
) -> Result<Vec<(String, String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT p.id AS "id!",
 coalesce((SELECT tr.name FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($3) AND tr.name IS NOT NULL ORDER BY array_position($3,tr.language_id) LIMIT 1),p.name) AS "name!",
 coalesce((SELECT tr.description FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($3) AND tr.description IS NOT NULL ORDER BY array_position($3,tr.language_id) LIMIT 1),p.description) AS "description!"
 FROM products p WHERE p.tenant=$1 AND p.id=ANY($2)"#,
        tenant, ids, chain
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name, r.description))
    .collect())
}

/// The direct category assignments of products.
pub async fn categories(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT product_id,category_id FROM product_categories WHERE tenant=$1 AND product_id=ANY($2)",
        tenant, ids
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|r| (r.product_id, r.category_id))
    .collect())
}

/// Products hidden in a sales channel.
pub async fn hidden(
    tx: &mut PgConnection,
    tenant: &str,
    channel: &str,
    ids: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT product_id FROM product_channel_visibility WHERE tenant=$1 AND channel_id=$2 AND product_id=ANY($3) AND NOT visible",
        tenant, channel, ids
    )
    .fetch_all(tx)
    .await?)
}

/// A stored per-product decision.
pub struct DecisionRow {
    pub product_id: String,
    pub included: Option<bool>,
    pub enable_search: Option<bool>,
    pub enable_checkout: Option<bool>,
    pub attributes: Value,
    pub revision: i64,
}

pub async fn decisions(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    ids: &[String],
) -> Result<Vec<DecisionRow>> {
    Ok(sqlx::query_as!(DecisionRow,
        "SELECT product_id,included,enable_search,enable_checkout,attributes,revision FROM product_feed_products WHERE tenant=$1 AND feed_id=$2 AND product_id=ANY($3)",
        tenant, feed, ids
    )
    .fetch_all(tx)
    .await?)
}

/// Writes a decision made against `revision` (`None`: no decision existed yet). Whether it applied.
pub async fn save_decision(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    d: &DecisionRow,
    expected: Option<i64>,
) -> Result<bool> {
    let applied = match expected {
        None => sqlx::query!(
            "INSERT INTO product_feed_products(tenant,feed_id,product_id,included,enable_search,enable_checkout,attributes) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
            tenant, feed, d.product_id, d.included, d.enable_search, d.enable_checkout, d.attributes
        )
        .execute(&mut *tx)
        .await?
        .rows_affected(),
        Some(revision) => sqlx::query!(
            "UPDATE product_feed_products SET included=$4,enable_search=$5,enable_checkout=$6,attributes=$7,revision=revision+1,updated_at=clock_timestamp() WHERE tenant=$1 AND feed_id=$2 AND product_id=$3 AND revision=$8",
            tenant, feed, d.product_id, d.included, d.enable_search, d.enable_checkout, d.attributes, revision
        )
        .execute(&mut *tx)
        .await?
        .rows_affected(),
    };
    if applied == 1 {
        sqlx::query!(
            "INSERT INTO product_feed_dirty(tenant,product_id) SELECT $1,coalesce(parent_id,id) FROM products WHERE tenant=$1 AND id=$2 ON CONFLICT DO NOTHING",
            tenant, d.product_id
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(applied == 1)
}

/// The stored hash and state of the items of the given root products.
pub async fn item_hashes(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    roots: &[String],
) -> Result<Vec<(String, String, bool)>> {
    Ok(sqlx::query!(
        "SELECT item_id,hash,deleted FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND product_id=ANY($3)",
        tenant, feed, roots
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|r| (r.item_id, r.hash, r.deleted))
    .collect())
}

/// Writes changed items (a JSON array of `{id, productId, hash, item, valid, errors}`); each takes a new sequence number.
pub async fn upsert_items(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    rows: &Value,
) -> Result<()> {
    sqlx::query!(
        r#"INSERT INTO product_feed_items AS i(tenant,feed_id,item_id,product_id,hash,item,valid,errors)
 SELECT $1,$2,r.id,r.product_id,r.hash,r.item,r.valid,r.errors
 FROM jsonb_to_recordset($3::jsonb) AS r(id text,product_id text,hash text,item jsonb,valid boolean,errors jsonb)
 ON CONFLICT (tenant,feed_id,item_id) DO UPDATE SET product_id=EXCLUDED.product_id,hash=EXCLUDED.hash,item=EXCLUDED.item,valid=EXCLUDED.valid,
  errors=EXCLUDED.errors,deleted=false,seq=nextval('product_feed_item_seq'),mapped_errors='[]',updated_at=clock_timestamp()"#,
        tenant, feed, rows
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Marks items as deleted (a tombstone with a new sequence number) unless they already are.
pub async fn tombstone(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    items: &[String],
) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feed_items SET deleted=true,valid=false,seq=nextval('product_feed_item_seq'),updated_at=clock_timestamp() WHERE tenant=$1 AND feed_id=$2 AND item_id=ANY($3) AND NOT deleted",
        tenant, feed, items
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// A feed that has valid items whose mapped row is not current, and is not waiting for a retry.
pub async fn next_unmapped(a: &State) -> Result<Option<(String, String, String)>> {
    Ok(sqlx::query!(
        "SELECT f.tenant,f.id,f.surface FROM product_feeds f WHERE f.enabled AND public.veyndo_shop_open(f.tenant) AND (f.retry_at IS NULL OR f.retry_at<now())
          AND EXISTS (SELECT 1 FROM product_feed_items i WHERE i.tenant=f.tenant AND i.feed_id=f.id AND i.valid AND NOT i.deleted AND i.mapped_hash IS DISTINCT FROM i.hash)
         ORDER BY f.updated_at LIMIT 1"
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.tenant, r.id, r.surface)))
}

/// Up to `limit` valid items whose mapped row is not current: `(item_id, hash, item)`.
pub async fn unmapped(
    a: &State,
    tenant: &str,
    feed: &str,
    limit: i64,
) -> Result<Vec<(String, String, Value)>> {
    Ok(sqlx::query!(
        "SELECT item_id,hash,item FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND valid AND NOT deleted AND mapped_hash IS DISTINCT FROM hash ORDER BY item_id LIMIT $3",
        tenant, feed, limit
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.item_id, r.hash, r.item))
    .collect())
}

/// Stores mapped rows (`[{id, hash, line, errors}]`) for items that still have that hash.
pub async fn save_mapped(a: &State, tenant: &str, feed: &str, rows: &Value) -> Result<()> {
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        r#"UPDATE product_feed_items i SET mapped_hash=r.hash,mapped_row=r.line,mapped_errors=r.errors
 FROM jsonb_to_recordset($3::jsonb) AS r(id text,hash text,line text,errors jsonb)
 WHERE i.tenant=$1 AND i.feed_id=$2 AND i.item_id=r.id AND i.hash=r.hash"#,
        tenant, feed, rows
    )
    .execute(&mut *tx)
    .await?;
    // A new file version for the public file cache.
    sqlx::query!(
        "UPDATE product_feeds SET mapped_seq=mapped_seq+1 WHERE tenant=$1 AND id=$2",
        tenant,
        feed
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// The version of a feed's public file: highest item sequence and mapping counter.
pub async fn file_version(a: &State, tenant: &str, feed: &str) -> Result<(i64, i64)> {
    let row = sqlx::query!(
        r#"SELECT coalesce((SELECT max(seq) FROM product_feed_items WHERE tenant=$1 AND feed_id=$2),0) AS "seq!",
 coalesce((SELECT mapped_seq FROM product_feeds WHERE tenant=$1 AND id=$2),0) AS "mapped!""#,
        tenant, feed
    )
    .fetch_one(&a.db)
    .await?;
    Ok((row.seq, row.mapped))
}

/// Records a failed surface call; the feed waits `minutes` before its next attempt. `None` clears it.
pub async fn set_retry(
    a: &State,
    tenant: &str,
    feed: &str,
    error: Option<&str>,
    minutes: i32,
) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET last_error=$3,retry_at=CASE WHEN $3::text IS NULL THEN NULL ELSE now()+make_interval(mins=>$4) END WHERE tenant=$1 AND id=$2",
        tenant, feed, error, minutes
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// One page of the published file: mapped rows of valid items after `cursor`, in item order.
pub async fn file_page(
    a: &State,
    tenant: &str,
    feed: &str,
    cursor: &str,
    limit: i64,
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT item_id,mapped_row AS "mapped_row!" FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND valid AND NOT deleted AND mapped_hash=hash AND mapped_row IS NOT NULL AND jsonb_array_length(mapped_errors)=0 AND item_id>$3 ORDER BY item_id LIMIT $4"#,
        tenant, feed, cursor, limit
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.item_id, r.mapped_row))
    .collect())
}

/// Items with a sequence number above `since`, in sequence order: valid ones and tombstones.
pub async fn changes(
    a: &State,
    tenant: &str,
    feed: &str,
    since: i64,
    limit: i64,
) -> Result<Vec<(i64, String, bool, Value)>> {
    Ok(sqlx::query!(
        "SELECT seq,item_id,deleted,item FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND seq>$3 AND (deleted OR valid) ORDER BY seq LIMIT $4",
        tenant, feed, since, limit
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.seq, r.item_id, r.deleted, r.item))
    .collect())
}

/// The highest sequence number of a feed's items (0 without items).
pub async fn high_water(a: &State, tenant: &str, feed: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT coalesce(max(seq),0) AS "seq!" FROM product_feed_items WHERE tenant=$1 AND feed_id=$2"#,
        tenant, feed
    )
    .fetch_one(&a.db)
    .await?)
}

/// A push feed whose delta or full publication is due: `(tenant, id, surface, full)`.
pub async fn next_push(a: &State) -> Result<Option<(String, String, String, bool)>> {
    Ok(sqlx::query!(
        r#"SELECT tenant,id,surface,
  (last_full_at IS NULL OR last_full_at < now()-make_interval(hours=>coalesce((config->'schedule'->>'fullHours')::int,24))) AS "full!"
 FROM product_feeds
 WHERE enabled AND public.veyndo_shop_open(tenant) AND status='ready' AND coalesce((config->'schedule'->>'push')::boolean,false) AND (retry_at IS NULL OR retry_at<now())
   AND (last_delta_at IS NULL OR last_delta_at < now()-make_interval(mins=>coalesce((config->'schedule'->>'deltaMinutes')::int,15))
        OR last_full_at IS NULL OR last_full_at < now()-make_interval(hours=>coalesce((config->'schedule'->>'fullHours')::int,24)))
 ORDER BY last_delta_at NULLS FIRST LIMIT 1"#
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.tenant, r.id, r.surface, r.full)))
}

/// Records a finished publication: the pushed cursor and its time.
pub async fn pushed(a: &State, tenant: &str, feed: &str, seq: i64, full: bool) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET pushed_seq=greatest(pushed_seq,$3),last_delta_at=now(),last_full_at=CASE WHEN $4 THEN now() ELSE last_full_at END,
          full_cursor=CASE WHEN $4 THEN NULL ELSE full_cursor END,last_error=NULL,retry_at=NULL WHERE tenant=$1 AND id=$2",
        tenant, feed, seq, full
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// Drops tombstones that every consumer has seen: pushed, or older than a week.
pub async fn purge_tombstones(a: &State, tenant: &str, feed: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM product_feed_items i USING product_feeds f WHERE f.tenant=$1 AND f.id=$2 AND i.tenant=f.tenant AND i.feed_id=f.id AND i.deleted
          AND ((coalesce((f.config->'schedule'->>'push')::boolean,false) AND i.seq<=f.pushed_seq) OR i.updated_at<now()-interval '7 days')",
        tenant, feed
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// A push feed whose diagnostics are older than `minutes`.
pub async fn next_diagnostics(a: &State, minutes: i32) -> Result<Option<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT tenant,id FROM product_feeds WHERE enabled AND public.veyndo_shop_open(tenant) AND pushed_seq>0 AND (retry_at IS NULL OR retry_at<now())
          AND (last_diagnostics_at IS NULL OR last_diagnostics_at<now()-make_interval(mins=>$1)) ORDER BY last_diagnostics_at NULLS FIRST LIMIT 1",
        minutes
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.tenant, r.id)))
}

/// The pushed item IDs whose diagnostics are oldest.
pub async fn diagnostic_targets(
    a: &State,
    tenant: &str,
    feed: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT i.item_id FROM product_feed_items i JOIN product_feeds f ON f.tenant=i.tenant AND f.id=i.feed_id WHERE i.tenant=$1 AND i.feed_id=$2 AND i.valid AND NOT i.deleted AND i.seq<=f.pushed_seq ORDER BY i.issues_at NULLS FIRST,i.item_id LIMIT $3",
        tenant, feed, limit
    )
    .fetch_all(&a.db)
    .await?)
}

/// Stores the surface's issues (`[{id, issues}]`) and the diagnostics time.
pub async fn save_issues(a: &State, tenant: &str, feed: &str, rows: &Value) -> Result<()> {
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        r#"UPDATE product_feed_items i SET issues=r.issues,issues_at=now()
 FROM jsonb_to_recordset($3::jsonb) AS r(id text,issues jsonb) WHERE i.tenant=$1 AND i.feed_id=$2 AND i.item_id=r.id"#,
        tenant, feed, rows
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE product_feeds SET last_diagnostics_at=now() WHERE tenant=$1 AND id=$2",
        tenant,
        feed
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Lets the next diagnostics round of a feed start a few seconds from now (the surface is still processing).
pub async fn diagnostics_soon(a: &State, tenant: &str, feed: &str, minutes: i32) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET last_diagnostics_at=now()-make_interval(mins=>$3)+interval '5 seconds' WHERE tenant=$1 AND id=$2",
        tenant, feed, minutes
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// One finished run as recorded.
pub struct RunRecord<'a> {
    pub kind: &'a str,
    pub status: &'a str,
    pub seqs: (i64, i64),
    pub counts: &'a Value,
    pub message: Option<&'a str>,
}

/// Records a run and keeps the latest fifty per feed.
pub async fn record_run(a: &State, tenant: &str, feed: &str, run: RunRecord<'_>) -> Result<()> {
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        "INSERT INTO product_feed_runs(tenant,feed_id,kind,status,from_seq,to_seq,counts,message,finished_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,clock_timestamp())",
        tenant, feed, run.kind, run.status, run.seqs.0, run.seqs.1, run.counts, run.message
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM product_feed_runs WHERE tenant=$1 AND feed_id=$2 AND id NOT IN (SELECT id FROM product_feed_runs WHERE tenant=$1 AND feed_id=$2 ORDER BY started_at DESC,id DESC LIMIT 50)",
        tenant, feed
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub struct RunRow {
    pub id: i64,
    pub kind: String,
    pub status: String,
    pub from_seq: i64,
    pub to_seq: i64,
    pub counts: Value,
    pub message: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

pub async fn runs(a: &State, tenant: &str, feed: &str) -> Result<Vec<RunRow>> {
    Ok(sqlx::query_as!(
        RunRow,
        r#"SELECT id,kind,status,from_seq,to_seq,counts,message,
 to_char(started_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS started_at,
 to_char(finished_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS finished_at
 FROM product_feed_runs WHERE tenant=$1 AND feed_id=$2 ORDER BY started_at DESC,id DESC LIMIT 20"#,
        tenant,
        feed
    )
    .fetch_all(&a.db)
    .await?)
}

/// Item counts of a feed: valid, with errors, deleted, mapped and with surface issues.
pub struct Counts {
    pub valid: i64,
    pub invalid: i64,
    pub deleted: i64,
    pub mapped: i64,
    pub surface_errors: i64,
    pub pending: i64,
}

pub async fn counts(a: &State, tenant: &str, feed: &str) -> Result<Counts> {
    Ok(sqlx::query_as!(Counts, r#"SELECT
 count(*) FILTER (WHERE valid AND NOT deleted) AS "valid!",
 count(*) FILTER (WHERE NOT valid AND NOT deleted) AS "invalid!",
 count(*) FILTER (WHERE deleted) AS "deleted!",
 count(*) FILTER (WHERE valid AND NOT deleted AND mapped_hash=hash AND jsonb_array_length(mapped_errors)=0) AS "mapped!",
 count(*) FILTER (WHERE NOT deleted AND EXISTS (SELECT 1 FROM jsonb_array_elements(mapped_errors||issues) x WHERE x->>'severity'='error')) AS "surface_errors!",
 (SELECT count(*) FROM product_feed_suggestions s WHERE s.tenant=$1 AND s.feed_id=$2 AND s.status='pending') AS "pending!"
 FROM product_feed_items WHERE tenant=$1 AND feed_id=$2"#, tenant, feed)
    .fetch_one(&a.db)
    .await?)
}

pub struct ItemRow {
    pub item_id: String,
    pub product_id: String,
    pub seq: i64,
    pub valid: bool,
    pub deleted: bool,
    pub item: Value,
    pub errors: Value,
    pub mapped_errors: Value,
    pub issues: Value,
    pub updated_at: Option<String>,
}

/// A page of a feed's items after `cursor` (item order); `problems` keeps items with errors or issues only.
pub async fn items(
    a: &State,
    tenant: &str,
    feed: &str,
    cursor: &str,
    problems: bool,
    search: &str,
    limit: i64,
) -> Result<Vec<ItemRow>> {
    Ok(sqlx::query_as!(
        ItemRow,
        r#"SELECT item_id,product_id,seq,valid,deleted,item,errors,mapped_errors,issues,
 to_char(updated_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
 FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND item_id>$3 AND NOT deleted
  AND (NOT $4 OR NOT valid OR jsonb_array_length(mapped_errors)>0 OR jsonb_array_length(issues)>0)
  AND ($5='' OR item_id ILIKE '%'||$5||'%' OR item->>'title' ILIKE '%'||$5||'%')
 ORDER BY item_id LIMIT $6"#,
        tenant,
        feed,
        cursor,
        problems,
        search,
        limit
    )
    .fetch_all(&a.db)
    .await?)
}

/// Root products of the feed's items with a given finding code, for enrichment.
pub async fn products_missing(
    a: &State,
    tenant: &str,
    feed: &str,
    ids: &[String],
) -> Result<Vec<(String, Value)>> {
    Ok(sqlx::query!(
        "SELECT DISTINCT ON (product_id) product_id,item FROM product_feed_items WHERE tenant=$1 AND feed_id=$2 AND product_id=ANY($3) AND NOT deleted ORDER BY product_id,item_id",
        tenant, feed, ids
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.product_id, r.item))
    .collect())
}

/// A model proposal for one attribute of one product.
pub struct NewSuggestion<'a> {
    pub product: &'a str,
    pub field: &'a str,
    pub value: &'a str,
    pub evidence: &'a str,
    pub source: &'a str,
}

/// Stores a pending suggestion unless the merchant already decided that field for that product.
pub async fn suggest(a: &State, tenant: &str, feed: &str, s: NewSuggestion<'_>) -> Result<bool> {
    Ok(sqlx::query!(
        "INSERT INTO product_feed_suggestions(tenant,feed_id,product_id,field,value,evidence,source) VALUES($1,$2,$3,$4,$5,$6,$7)
         ON CONFLICT (tenant,feed_id,product_id,field) DO UPDATE SET value=EXCLUDED.value,evidence=EXCLUDED.evidence,source=EXCLUDED.source,created_at=clock_timestamp()
         WHERE product_feed_suggestions.status='pending'",
        tenant, feed, s.product, s.field, s.value, s.evidence, s.source
    )
    .execute(&a.db)
    .await?
    .rows_affected()
        == 1)
}

pub struct SuggestionRow {
    pub product_id: String,
    pub field: String,
    pub value: String,
    pub evidence: String,
    pub source: String,
    pub status: String,
    pub created_at: Option<String>,
}

pub async fn suggestions(a: &State, tenant: &str, feed: &str) -> Result<Vec<SuggestionRow>> {
    Ok(sqlx::query_as!(SuggestionRow, r#"SELECT product_id,field,value,evidence,source,status,
 to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
 FROM product_feed_suggestions WHERE tenant=$1 AND feed_id=$2 ORDER BY status='pending' DESC,created_at DESC,product_id,field LIMIT 200"#, tenant, feed)
    .fetch_all(&a.db)
    .await?)
}

/// Locks a pending suggestion and returns its value when it still equals `value`.
pub async fn lock_suggestion(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    product: &str,
    field: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT value FROM product_feed_suggestions WHERE tenant=$1 AND feed_id=$2 AND product_id=$3 AND field=$4 AND status='pending' FOR UPDATE",
        tenant, feed, product, field
    )
    .fetch_optional(tx)
    .await?)
}

pub async fn decide_suggestion(
    tx: &mut PgConnection,
    tenant: &str,
    feed: &str,
    product: &str,
    field: &str,
    status: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feed_suggestions SET status=$5,decided_at=clock_timestamp() WHERE tenant=$1 AND feed_id=$2 AND product_id=$3 AND field=$4",
        tenant, feed, product, field, status
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The root and variant products of a family: `(id, parent_id)` existence check for decisions.
pub async fn product_exists(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM products WHERE tenant=$1 AND id=$2 AND parent_id IS NULL) AS "e!""#,
        tenant, id
    )
    .fetch_one(tx)
    .await?)
}

/// The feed of a public file request, by shop and ID (system read before the signature check).
pub async fn public_feed(
    a: &State,
    tenant: &str,
    id: &str,
) -> Result<Option<(String, String, bool)>> {
    Ok(sqlx::query!(
        "SELECT url_secret,surface,enabled FROM product_feeds WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.url_secret, r.surface, r.enabled)))
}

/// Queues every root product of the shop for a feed rebuild (after approved overrides change many).
pub async fn mark_products(tx: &mut PgConnection, tenant: &str, ids: &[String]) -> Result<()> {
    sqlx::query!(
        "INSERT INTO product_feed_dirty(tenant,product_id) SELECT $1,coalesce(parent_id,id) FROM products WHERE tenant=$1 AND id=ANY($2) ON CONFLICT DO NOTHING",
        tenant, ids
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Records the file framing (content type, header, footer) the surface app answered with.
pub async fn set_frame(a: &State, tenant: &str, feed: &str, frame: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET file_frame=$3,last_error=NULL,retry_at=NULL WHERE tenant=$1 AND id=$2",
        tenant, feed, frame
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

pub async fn frame(a: &State, tenant: &str, feed: &str) -> Result<Value> {
    Ok(sqlx::query_scalar!(
        "SELECT file_frame FROM product_feeds WHERE tenant=$1 AND id=$2",
        tenant,
        feed
    )
    .fetch_optional(&a.db)
    .await?
    .unwrap_or_default())
}

/// The delivery cursors of a push feed: `(pushed_seq, full_cursor)`.
pub async fn cursors(a: &State, tenant: &str, feed: &str) -> Result<Option<(i64, Option<i64>)>> {
    Ok(sqlx::query!(
        "SELECT pushed_seq,full_cursor FROM product_feeds WHERE tenant=$1 AND id=$2",
        tenant,
        feed
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.pushed_seq, r.full_cursor)))
}

/// Advances a publication that has more to send: the delta cursor, or the cursor of the running full publication.
pub async fn advance(a: &State, tenant: &str, feed: &str, seq: i64, full: bool) -> Result<()> {
    sqlx::query!(
        "UPDATE product_feeds SET pushed_seq=CASE WHEN $4 THEN pushed_seq ELSE greatest(pushed_seq,$3) END,
          full_cursor=CASE WHEN $4 THEN $3 ELSE full_cursor END WHERE tenant=$1 AND id=$2",
        tenant, feed, seq, full
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// Makes a feed's next publication due now; `full` restarts a full publication.
pub async fn due_now(tx: &mut PgConnection, tenant: &str, feed: &str, full: bool) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE product_feeds SET last_delta_at=NULL,retry_at=NULL,last_full_at=CASE WHEN $3 THEN NULL ELSE last_full_at END,full_cursor=CASE WHEN $3 THEN NULL ELSE full_cursor END WHERE tenant=$1 AND id=$2",
        tenant, feed, full
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}

/// The fleet-wide state of the feeds of one surface, for operators.
pub struct SurfaceHealth {
    pub surface: String,
    pub feeds: i64,
    pub enabled: i64,
    pub building: i64,
    pub failing: i64,
    pub waiting_retry: i64,
    pub failed_runs_24h: i64,
    pub oldest_delta_seconds: Option<f64>,
}

/// Feeds per surface across all shops (system read; no shop IDs or item data leave it).
pub async fn health(a: &State) -> Result<Vec<SurfaceHealth>> {
    Ok(sqlx::query_as!(SurfaceHealth, r#"SELECT f.surface AS "surface!",
 count(*) AS "feeds!",
 count(*) FILTER (WHERE f.enabled) AS "enabled!",
 count(*) FILTER (WHERE f.status='building') AS "building!",
 count(*) FILTER (WHERE f.enabled AND f.last_error IS NOT NULL) AS "failing!",
 count(*) FILTER (WHERE f.retry_at>now()) AS "waiting_retry!",
 coalesce(sum((SELECT count(*) FROM product_feed_runs r WHERE r.tenant=f.tenant AND r.feed_id=f.id AND r.status='failed' AND r.started_at>now()-interval '24 hours')),0)::bigint AS "failed_runs_24h!",
 max(extract(epoch FROM now()-f.last_delta_at)) FILTER (WHERE f.enabled AND coalesce((f.config->'schedule'->>'push')::boolean,false))::float8 AS oldest_delta_seconds
 FROM product_feeds f GROUP BY f.surface ORDER BY f.surface"#)
    .fetch_all(&a.db)
    .await?)
}

/// The queued product changes not yet applied to feeds, and the age of the oldest.
pub async fn dirty_backlog(a: &State) -> Result<(i64, Option<f64>)> {
    let row = sqlx::query!(
        r#"SELECT count(*) AS "n!", extract(epoch FROM now()-min(queued_at))::float8 AS age FROM product_feed_dirty"#
    )
    .fetch_one(&a.db)
    .await?;
    Ok((row.n, row.age))
}
