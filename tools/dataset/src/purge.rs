//! Drops exactly one dataset shop: every row whose `tenant` is that shop, in foreign-key order and bounded batches, first under its own tenant scope, then the tenant row itself. Refuses any shop that is not a marked dataset shop.
use crate::load::{Failure, begin_owner};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, Row};
use std::collections::{BTreeMap, BTreeSet};

/// Only shops created by this tool qualify: id prefix `r1-` and the dataset name marker.
pub async fn guard(c: &mut PgConnection, shop: &str) -> Result<bool, Failure> {
    if !shop.starts_with("r1-") {
        return Err(format!("Refusing to purge {shop}: dataset shops start with r1-").into());
    }
    let mut tx = c.begin().await?;
    tx.execute("SET LOCAL rac.system='on'").await?;
    let name: Option<String> = sqlx::query_scalar("SELECT name FROM tenants WHERE id=$1")
        .bind(shop)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    match name {
        None => Ok(false),
        Some(n) if n.starts_with("R1 dataset") => Ok(true),
        Some(n) => {
            Err(format!("Refusing to purge {shop}: its name {n:?} is not a dataset marker").into())
        }
    }
}

/// Referencing columns and referenced columns of one self-reference.
type SelfReference = (Vec<String>, Vec<String>);

struct Table {
    name: String,
    /// Self-references: (referencing columns, referenced columns).
    own: Vec<SelfReference>,
}

/// Public tables with a `tenant` column, ordered so referencing rows go before referenced ones.
async fn tables(c: &mut PgConnection) -> Result<Vec<Table>, Failure> {
    let names: Vec<String> = sqlx::query_scalar("SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace JOIN pg_attribute a ON a.attrelid=c.oid AND a.attname='tenant' AND NOT a.attisdropped WHERE n.nspname='public' AND c.relkind IN ('r','p') ORDER BY 1").fetch_all(&mut *c).await?;
    let set: BTreeSet<String> = names.iter().cloned().collect();
    // Edges whose delete action resolves itself (cascade, set null/default) do not constrain the order.
    let edges = sqlx::query("SELECT cl.relname::text AS child, pl.relname::text AS parent, con.confdeltype::text AS action, ARRAY(SELECT attname::text FROM unnest(con.conkey) WITH ORDINALITY k(n,o) JOIN pg_attribute ON attrelid=con.conrelid AND attnum=k.n ORDER BY o) AS cols, ARRAY(SELECT attname::text FROM unnest(con.confkey) WITH ORDINALITY k(n,o) JOIN pg_attribute ON attrelid=con.confrelid AND attnum=k.n ORDER BY o) AS refs FROM pg_constraint con JOIN pg_class cl ON cl.oid=con.conrelid JOIN pg_class pl ON pl.oid=con.confrelid JOIN pg_namespace n ON n.oid=cl.relnamespace WHERE con.contype='f' AND n.nspname='public'").fetch_all(&mut *c).await?;
    let mut before: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); // parent -> children that must go first
    let mut own: BTreeMap<String, Vec<SelfReference>> = BTreeMap::new();
    for e in edges {
        let (child, parent, action): (String, String, String) =
            (e.get("child"), e.get("parent"), e.get("action"));
        if child == parent {
            own.entry(child)
                .or_default()
                .push((e.get("cols"), e.get("refs")));
            continue;
        }
        if !matches!(action.as_str(), "a" | "r") || !set.contains(&child) || !set.contains(&parent)
        {
            continue;
        }
        before.entry(parent).or_default().insert(child);
    }
    let mut ordered = vec![];
    let mut done = BTreeSet::new();
    let mut pending: Vec<String> = names.clone();
    while !pending.is_empty() {
        let ready: Vec<String> = pending
            .iter()
            .filter(|t| {
                before
                    .get(*t)
                    .is_none_or(|cs| cs.iter().all(|c| done.contains(c) || c == *t))
            })
            .cloned()
            .collect();
        if ready.is_empty() {
            return Err(format!("Foreign-key cycle among {pending:?}").into());
        }
        for t in ready {
            done.insert(t.clone());
            pending.retain(|p| p != &t);
            ordered.push(Table {
                own: own.remove(&t).unwrap_or_default(),
                name: t,
            });
        }
    }
    // The operator audit trail outlives the shop it describes.
    ordered.retain(|t| t.name != "platform_audit");
    // History rows written by the deletes themselves are removed after everything else.
    // Derived counters go after the rows whose delete triggers update them.
    ordered.sort_by_key(|t| match t.name.as_str() {
        "knowledge_index_status" => 1,
        "entity_history" => 2,
        _ => 0,
    });
    Ok(ordered)
}

fn ident(s: &str) -> Result<&str, Failure> {
    if s.chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        Ok(s)
    } else {
        Err(format!("Unexpected identifier {s}").into())
    }
}

/// Deletes the shop's rows table by table in batches; returns rows deleted per table.
pub async fn purge(url: &str, shop: &str) -> Result<Vec<(String, u64)>, Failure> {
    let mut c = PgConnection::connect(url).await?;
    c.execute("SET statement_timeout = 0").await?;
    if !guard(&mut c, shop).await? {
        return Ok(vec![]);
    }
    let order = tables(&mut c).await?;
    let mut report = vec![];
    for system in [false, true] {
        for t in &order {
            let name = ident(&t.name)?;
            // Rows still referenced by another row of the same table wait for a later batch.
            let mut keep = String::new();
            for (cols, refs) in &t.own {
                let pairs: Result<Vec<String>, Failure> = cols
                    .iter()
                    .zip(refs)
                    .map(|(c, r)| Ok(format!("y.{}=x.{}", ident(c)?, ident(r)?)))
                    .collect();
                keep.push_str(&format!(
                    " AND NOT EXISTS (SELECT 1 FROM {name} y WHERE {})",
                    pairs?.join(" AND ")
                ));
            }
            let sql = format!(
                "DELETE FROM {name} WHERE ctid IN (SELECT x.ctid FROM {name} x WHERE x.tenant=$1{keep} LIMIT 5000)"
            );
            let mut total = 0;
            loop {
                let mut tx = begin_owner(&mut c, shop, "r1-dataset purge").await?;
                if system {
                    tx.execute("SET LOCAL rac.system='on'").await?;
                }
                // The pending counter is derived from the embedding jobs, but other writers (the embedding worker re-enqueueing
                // jobs) currently add rows without counting them, so a batch can delete more rows than the counter holds.
                // The counter row of a shop being dropped is deleted at the end; until then it gets head-room per batch.
                sqlx::query("INSERT INTO knowledge_index_status(tenant,pending_jobs) SELECT $1,count(*)+100000 FROM embedding_jobs WHERE tenant=$1 AND $2::boolean HAVING count(*)>0 ON CONFLICT(tenant) DO UPDATE SET pending_jobs=excluded.pending_jobs").bind(shop).bind(name != "knowledge_index_status").execute(&mut *tx).await?;
                let n = sqlx::query(AssertSqlSafe(sql.clone()))
                    .bind(shop)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("{name}: {e}"))?
                    .rows_affected();
                tx.commit()
                    .await
                    .map_err(|e| format!("{name} commit: {e}"))?;
                total += n;
                if n == 0 {
                    break;
                }
            }
            if total > 0 {
                eprintln!(
                    "  purged {total} rows from {name}{}",
                    if system { " (system sweep)" } else { "" }
                );
                report.push((t.name.clone(), total));
            }
        }
    }
    let mut tx = c.begin().await?;
    tx.execute("SET LOCAL rac.system='on'").await?;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM entity_history WHERE tenant=$1")
        .bind(shop)
        .fetch_one(&mut *tx)
        .await?;
    if left > 0 {
        sqlx::query("DELETE FROM entity_history WHERE tenant=$1")
            .bind(shop)
            .execute(&mut *tx)
            .await?;
    }
    let n = sqlx::query("DELETE FROM tenants WHERE id=$1 AND name LIKE 'R1 dataset%'")
        .bind(shop)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    report.push(("tenants".into(), n));
    Ok(report)
}

/// Rows left anywhere for the shop (0 after a complete purge).
pub async fn remaining(url: &str, shop: &str) -> Result<i64, Failure> {
    let mut c = PgConnection::connect(url).await?;
    let order = tables(&mut c).await?;
    let mut tx = c.begin().await?;
    tx.execute("SET LOCAL rac.system='on'").await?;
    let mut sum = 0;
    for t in order {
        let n: i64 = sqlx::query(AssertSqlSafe(format!(
            "SELECT count(*) FROM {} WHERE tenant=$1",
            ident(&t.name)?
        )))
        .bind(shop)
        .fetch_one(&mut *tx)
        .await?
        .get(0);
        sum += n;
    }
    tx.commit().await?;
    Ok(sum)
}
