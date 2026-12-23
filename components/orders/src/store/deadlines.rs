//! Obligations whose due moment has passed, and how far a shop is behind with what time has made due.
use crate::domain::kernel_steps::CAPTURE_PAYMENT;
use crate::domain::shown_facts::over;
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::Result;

/// A statement over the late obligations, named `late` with `tenant`, `id` and `since`; `$1` is the type of a payment.
///
/// One is late when it is its turn and its due moment has passed. A payment gets one more day, so that a transfer or a
/// checkout in progress can arrive; one the buyer authorised is not late, because its capture is the shop's own step.
macro_rules! late {
    ($macro:ident, $scope:literal, $select:literal, $($argument:expr),*) => {
        sqlx::$macro!(
            "WITH late AS (SELECT o.tenant, o.id, turn.since FROM kernel_obligations o "
                + "JOIN kernel_agreements a ON a.tenant = o.tenant AND a.id = o.agreement_id "
                + "LEFT JOIN orders placed ON placed.tenant = o.tenant "
                + "AND placed.id = substring(a.idempotency_key FROM '^checkout:order:(.+)$') "
                + "CROSS JOIN LATERAL (SELECT o.due_at + CASE WHEN o.type_uri = $1 THEN interval '1 day' "
                + "ELSE interval '0' END AS since) turn "
                + "WHERE o.state = 'ready' AND o.due_at <= (SELECT economic_now()) AND o.overdue_at IS NULL "
                + "AND turn.since <= (SELECT economic_now()) AND (o.type_uri <> $1 "
                + "OR COALESCE(placed.data->'payment'->>'state', '') <> 'authorized') AND "
                + $scope
                + ") "
                + $select,
            $($argument),*
        )
    };
}

/// The first shop after `after` in name order with a late obligation, so that shops take turns. A shop that keeps its own
/// time marks its obligations itself.
pub async fn shop_with_late(conn: &mut PgConnection, after: &str) -> Result<Option<String>> {
    Ok(late!(
        query_scalar,
        "o.tenant > $2 AND NOT keeps_own_time(o.tenant)",
        "SELECT min(tenant) AS \"tenant?\" FROM late",
        CAPTURE_PAYMENT,
        after
    )
    .fetch_one(conn)
    .await?)
}

/// Up to `limit` late obligations of a shop, those due longest first.
pub async fn late(conn: &mut PgConnection, tenant: &str, limit: i64) -> Result<Vec<String>> {
    Ok(late!(
        query_scalar,
        "o.tenant = $2",
        "SELECT id AS \"id!\" FROM late ORDER BY since, id LIMIT $3",
        CAPTURE_PAYMENT,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// Whether the order behind an agreement is over: it ended, or its whole contract was withdrawn.
pub async fn is_over(conn: &mut PgConnection, tenant: &str, agreement: &str) -> Result<bool> {
    let order = sqlx::query_scalar!(
        "SELECT o.data FROM kernel_agreements a JOIN orders o ON o.tenant = a.tenant
         AND o.id = substring(a.idempotency_key FROM '^checkout:order:(.+)$')
         WHERE a.tenant = $1 AND a.id = $2",
        tenant,
        agreement
    )
    .fetch_optional(conn)
    .await?;
    Ok(order.is_some_and(|order| over(&order)))
}

/// When an obligation is due by its agreement, and when the shop marked it overdue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moments {
    pub due_at: Option<i64>,
    pub overdue_at: Option<i64>,
}

/// The moments of every obligation of an agreement that has one, by its key.
pub async fn moments(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &str,
) -> Result<BTreeMap<String, Moments>> {
    let rows = sqlx::query!(
        r#"SELECT node_key AS "key!", extract(epoch FROM due_at)::bigint AS "due_at?",
                  extract(epoch FROM overdue_at)::bigint AS "overdue_at?"
           FROM kernel_obligations WHERE tenant = $1 AND agreement_id = $2 AND due_at IS NOT NULL"#,
        tenant,
        agreement
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let (due_at, overdue_at) = (row.due_at, row.overdue_at);
            (row.key, Moments { due_at, overdue_at })
        })
        .collect())
}

/// What a step has not done yet although it is due.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub due: i64,
    /// How long the longest of them has been due; nothing while none is.
    pub oldest_seconds: Option<i64>,
    /// How many of them could not be done in several attempts.
    pub failing: i64,
}

/// How far the shop is behind with what time has made due, for one shop or for all.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backlog {
    pub billing_periods: Waiting,
    /// Why the billing period that failed longest could not be closed.
    pub billing_error: Option<String>,
    pub overdue_marks: Waiting,
}

/// Count what is due and not done. `tenant` narrows it to one shop; without it the caller reads across
/// the shops the shared workers serve.
pub async fn backlog(conn: &mut PgConnection, tenant: Option<&str>) -> Result<Backlog> {
    let periods = sqlx::query!(
        r#"SELECT count(*) AS "due!", extract(epoch FROM economic_now() - min(close_at))::bigint AS "oldest?",
                  count(*) FILTER (WHERE attempts >= 3) AS "failing!",
                  (array_agg(last_error ORDER BY close_at) FILTER (WHERE last_error IS NOT NULL))[1] AS "error?"
           FROM kernel_billing_schedule WHERE close_at <= economic_now()
             AND CASE WHEN $1::text IS NULL THEN NOT keeps_own_time(tenant) AND public.veyndo_shop_open(tenant) ELSE tenant = $1 END"#,
        tenant
    )
    .fetch_one(&mut *conn)
    .await?;
    let marks = late!(
        query,
        "CASE WHEN $2::text IS NULL THEN NOT keeps_own_time(o.tenant) AND public.veyndo_shop_open(o.tenant) ELSE o.tenant = $2 END",
        "SELECT count(*) AS \"due!\", extract(epoch FROM economic_now() - min(since))::bigint AS \"oldest?\" FROM late",
        CAPTURE_PAYMENT,
        tenant
    )
    .fetch_one(conn)
    .await?;
    Ok(Backlog {
        billing_periods: Waiting {
            due: periods.due,
            oldest_seconds: periods.oldest,
            failing: periods.failing,
        },
        billing_error: periods.error,
        overdue_marks: Waiting {
            due: marks.due,
            oldest_seconds: marks.oldest,
            failing: 0,
        },
    })
}
