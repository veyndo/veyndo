//! Goals in storage: the structured goal, the id of its kernel mandate and its state. Columns checked at compile time.
use crate::domain::goal::Goal;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor};
use veyndo_core::{Result, bad};

/// A shop keeps at most this many goals.
const KEPT: i64 = 100;

/// A goal as stored.
pub struct GoalRow {
    pub id: String,
    pub data: Value,
    pub revision: i64,
    /// `open` or `closed`.
    pub state: String,
    pub mandate_id: String,
    pub created_at: String,
    pub closed_at: Option<String>,
    /// Whether its deadline has passed.
    pub over: bool,
}

impl GoalRow {
    /// The structured goal.
    pub fn goal(&self) -> Result<Goal> {
        serde_json::from_value(self.data.clone()).map_err(|_| bad("Invalid stored goal"))
    }

    /// Whether a new step may start under it.
    pub fn open(&self) -> bool {
        self.state == "open" && !self.over
    }
}

/// A new goal with the mandate that is its budget.
pub struct NewGoal<'a> {
    pub id: &'a str,
    pub goal: &'a Goal,
    pub mandate: &'a str,
    pub actor: &'a str,
}

/// Saves a goal; it never changes afterwards.
pub async fn insert(tx: &mut PgConnection, t: &str, g: NewGoal<'_>) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,32))", t)
        .execute(&mut *tx)
        .await?;
    let count = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intelligence_goals WHERE tenant=$1"#,
        t
    )
    .fetch_one(&mut *tx)
    .await?;
    if count >= KEPT {
        return Err(bad("Goal history limit reached"));
    }
    sqlx::query!(
        "INSERT INTO intelligence_goals(tenant,id,channel,data,state,mandate_id,actor,ends_at) VALUES($1,$2,$3,$4,'open',$5,$6,$7::text::timestamptz)",
        t,
        g.id,
        g.goal.channel,
        json!(g.goal),
        g.mandate,
        g.actor,
        g.goal.ends_at().to_rfc3339()
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// One goal of the shop.
pub async fn one(e: impl PgExecutor<'_>, t: &str, id: &str) -> Result<Option<GoalRow>> {
    Ok(sqlx::query_as!(
        GoalRow,
        r#"SELECT id,data,revision,state,mandate_id,created_at::text AS "created_at!",closed_at::text,ends_at<=now() AS "over!" FROM intelligence_goals WHERE tenant=$1 AND id=$2"#,
        t,
        id
    )
    .fetch_optional(e)
    .await?)
}

/// Every goal of the shop, open ones first, then newest first.
pub async fn list(e: impl PgExecutor<'_>, t: &str) -> Result<Vec<GoalRow>> {
    Ok(sqlx::query_as!(
        GoalRow,
        r#"SELECT id,data,revision,state,mandate_id,created_at::text AS "created_at!",closed_at::text,ends_at<=now() AS "over!" FROM intelligence_goals WHERE tenant=$1 ORDER BY state DESC,created_at DESC,id LIMIT 100"#,
        t
    )
    .fetch_all(e)
    .await?)
}

/// Closes an open goal at the expected revision; false when it changed or is closed already.
pub async fn close(tx: &mut PgConnection, t: &str, id: &str, revision: i64) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE intelligence_goals SET state='closed',closed_at=now(),revision=revision+1 WHERE tenant=$1 AND id=$2 AND revision=$3 AND state='open'",
        t,
        id,
        revision
    )
    .execute(tx)
    .await?
    .rows_affected()
        == 1)
}
