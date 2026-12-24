//! Bounded retirement of duplicate delivered payloads and unreferenced metadata through owner retention guards.
use crate::{PortFuture, Result, State};
use sqlx::PgConnection;
use std::collections::HashSet;

const PAYLOAD_BATCH: i64 = 100;
const PAYLOAD_PASSES: usize = 5;
const METADATA_BATCH: i64 = 1000;
const METADATA_PASSES: usize = 3;

/// Component-owned retention checks run inside core's row-locked transaction so core stays free of foreign tables.
pub trait RetentionGuard: Send + Sync {
    /// Event IDs among `candidates` that still have unsettled work and must keep their payload.
    fn unsettled_payloads<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>>;

    /// Event IDs among `candidates` still referenced by foreign keys or audit evidence.
    fn referenced_metadata<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>>;
}

/// True at most once a minute per process; the caller runs its retirement work only then.
pub fn due() -> bool {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    now.saturating_sub(last) >= 60
        && LAST
            .compare_exchange(
                last,
                now,
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
            )
            .is_ok()
}

/// Retire aged payloads and delete unreferenced metadata while holding `FOR UPDATE` locks on candidate outbox rows.
/// Holding `FOR UPDATE` blocks concurrent `FOR KEY SHARE` foreign-key inserts until the transaction commits.
pub async fn retire(
    a: &State,
    payload_days: i32,
    metadata_days: i32,
    guards: &[&dyn RetentionGuard],
) -> Result<()> {
    retire_payloads(a, payload_days, guards).await?;
    expire_metadata(a, metadata_days, guards).await?;
    Ok(())
}

async fn retire_payloads(
    a: &State,
    payload_days: i32,
    guards: &[&dyn RetentionGuard],
) -> Result<()> {
    let mut tx = a.db.begin().await?;
    let mut cursor: Option<(String, i64)> = None;
    let mut eligible = Vec::new();

    for _ in 0..PAYLOAD_PASSES {
        let rows: Vec<(i64, String)> = match &cursor {
            None => sqlx::query!(
                r#"SELECT id, delivered_at::text AS "delivered_at!" FROM outbox
                   WHERE delivered_at < now() - $1 * interval '1 day'
                     AND payload_retired_at IS NULL AND public.veyndo_shop_open(tenant)
                   ORDER BY delivered_at, id LIMIT $2 FOR UPDATE SKIP LOCKED"#,
                payload_days as f64,
                PAYLOAD_BATCH
            )
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|r| (r.id, r.delivered_at))
            .collect(),
            Some((delivered_at, id)) => sqlx::query!(
                r#"SELECT id, delivered_at::text AS "delivered_at!" FROM outbox
                   WHERE delivered_at < now() - $1 * interval '1 day'
                     AND payload_retired_at IS NULL AND public.veyndo_shop_open(tenant)
                     AND (delivered_at, id) > ($2::text::timestamptz, $3)
                   ORDER BY delivered_at, id LIMIT $4 FOR UPDATE SKIP LOCKED"#,
                payload_days as f64,
                delivered_at,
                id,
                PAYLOAD_BATCH
            )
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|r| (r.id, r.delivered_at))
            .collect(),
        };
        if rows.is_empty() {
            break;
        }
        let batch_len = rows.len() as i64;
        let ids: Vec<i64> = rows.iter().map(|(id, _)| *id).collect();
        let (last_id, last_delivered_at) = rows.last().unwrap().clone();
        cursor = Some((last_delivered_at, last_id));

        let mut held = HashSet::new();
        for guard in guards {
            for id in guard.unsettled_payloads(&mut tx, &ids).await? {
                held.insert(id);
            }
        }
        for id in ids {
            if !held.contains(&id) {
                eligible.push(id);
                if eligible.len() >= PAYLOAD_BATCH as usize {
                    break;
                }
            }
        }
        if eligible.len() >= PAYLOAD_BATCH as usize || batch_len < PAYLOAD_BATCH {
            break;
        }
    }

    drop_payloads(&mut tx, &eligible).await?;
    tx.commit().await?;
    Ok(())
}

async fn drop_payloads(conn: &mut PgConnection, events: &[i64]) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    sqlx::query!(
        "UPDATE outbox SET data = jsonb_build_object('retired', true), payload_retired_at = now() WHERE id = ANY($1)",
        events
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!("DELETE FROM projections WHERE event_id = ANY($1)", events)
        .execute(conn)
        .await?;
    Ok(())
}

/// The pattern that finds a person in stored documents: their account by its ID and their address as a whole, so that
/// `ann@shop.test` is not found in `joann@shop.test`. Without an address it finds the account only.
pub fn person_pattern(account: &str, email: Option<&str>) -> String {
    let account = format!(r#""customer_?id": "{}""#, literal(account));
    email.map_or(account.clone(), |email| {
        format!("{account}|{}", address_pattern(email))
    })
}

/// The pattern that finds a guest, who has no account: the orders they placed by ID and their address as a whole.
pub fn guest_pattern(orders: &[String], email: Option<&str>) -> String {
    let orders = orders
        .iter()
        .map(|order| format!(r#""order_?id": "{}""#, literal(order)));
    let parts: Vec<String> = orders.chain(email.map(address_pattern)).collect();
    if parts.is_empty() {
        // Nothing to look for matches nothing; an empty pattern would match every document.
        "(?!)".into()
    } else {
        parts.join("|")
    }
}

fn literal(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if !c.is_alphanumeric() {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// A line break before an address is written `\n` in the text of a document.
fn address_pattern(email: &str) -> String {
    format!(
        r"((?<![[:alnum:]._%+-])|\\[nrt]){}(?![[:alnum:]-]|\.[[:alnum:]])",
        literal(email)
    )
}

/// Retires at once every delivered payload of a shop that `pattern` finds a person in, whose data must go before
/// the retention ends. Events with unsettled work keep their payload until the retention retires them.
pub async fn retire_mentions(
    conn: &mut PgConnection,
    tenant: &str,
    pattern: &str,
    guards: &[&dyn RetentionGuard],
) -> Result<()> {
    let mut events = sqlx::query_scalar!(
        "SELECT id FROM outbox WHERE tenant = $1 AND delivered_at IS NOT NULL AND payload_retired_at IS NULL AND data::text ~* $2 ORDER BY id FOR UPDATE",
        tenant,
        pattern
    )
    .fetch_all(&mut *conn)
    .await?;
    for guard in guards {
        let held = guard.unsettled_payloads(&mut *conn, &events).await?;
        events.retain(|id| !held.contains(id));
    }
    drop_payloads(conn, &events).await
}

async fn expire_metadata(
    a: &State,
    metadata_days: i32,
    guards: &[&dyn RetentionGuard],
) -> Result<()> {
    // Metadata can expire only when no projection or module record still references it.
    // PostgreSQL foreign keys remain the final guard; never cascade away evidence or uncertain work.
    let mut tx = a.db.begin().await?;
    let mut cursor: Option<(String, i64)> = None;
    let mut eligible = Vec::new();

    for _ in 0..METADATA_PASSES {
        let rows: Vec<(i64, String)> = match &cursor {
            None => sqlx::query!(
                r#"SELECT e.id, e.delivered_at::text AS "delivered_at!" FROM outbox e
                   WHERE e.delivered_at < now() - $1 * interval '1 day'
                     AND e.payload_retired_at IS NOT NULL AND public.veyndo_shop_open(e.tenant)
                     AND NOT EXISTS (SELECT 1 FROM projections p WHERE p.event_id = e.id)
                   ORDER BY e.delivered_at, e.id LIMIT $2 FOR UPDATE OF e SKIP LOCKED"#,
                metadata_days as f64,
                METADATA_BATCH
            )
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|r| (r.id, r.delivered_at))
            .collect(),
            Some((delivered_at, id)) => sqlx::query!(
                r#"SELECT e.id, e.delivered_at::text AS "delivered_at!" FROM outbox e
                   WHERE e.delivered_at < now() - $1 * interval '1 day'
                     AND e.payload_retired_at IS NOT NULL AND public.veyndo_shop_open(e.tenant)
                     AND NOT EXISTS (SELECT 1 FROM projections p WHERE p.event_id = e.id)
                     AND (e.delivered_at, e.id) > ($2::text::timestamptz, $3)
                   ORDER BY e.delivered_at, e.id LIMIT $4 FOR UPDATE OF e SKIP LOCKED"#,
                metadata_days as f64,
                delivered_at,
                id,
                METADATA_BATCH
            )
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|r| (r.id, r.delivered_at))
            .collect(),
        };
        if rows.is_empty() {
            break;
        }
        let batch_len = rows.len() as i64;
        let ids: Vec<i64> = rows.iter().map(|(id, _)| *id).collect();
        let (last_id, last_delivered_at) = rows.last().unwrap().clone();
        cursor = Some((last_delivered_at, last_id));

        let mut held = HashSet::new();
        for guard in guards {
            for id in guard.referenced_metadata(&mut tx, &ids).await? {
                held.insert(id);
            }
        }
        for id in ids {
            if !held.contains(&id) {
                eligible.push(id);
                if eligible.len() >= METADATA_BATCH as usize {
                    break;
                }
            }
        }
        if eligible.len() >= METADATA_BATCH as usize || batch_len < METADATA_BATCH {
            break;
        }
    }

    if !eligible.is_empty() {
        sqlx::query!("DELETE FROM outbox WHERE id = ANY($1)", &eligible)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
