//! PostgreSQL ownership of Flow claims, cursor checkpoints and terminal results.
use serde_json::Value;
use veyndo_core::store::shop_activity;
use veyndo_core::{Result, State, conflict};

pub struct Claim {
    pub id: String,
    pub tenant: String,
    pub definition: Value,
    pub cursor: Option<String>,
    pub execution: Value,
    attempt: i32,
}

/// What a flow did with the events since a time.
pub struct FlowRuns {
    pub flow: String,
    /// FlowRuns that ended; what they did stays done.
    pub done: i64,
    /// FlowRuns that finish with the definition they started with.
    pub waiting: i64,
}

/// The runs of these flows on events since `since`.
pub async fn runs_since(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    flows: &[String],
    since: &str,
) -> Result<Vec<FlowRuns>> {
    Ok(sqlx::query_as!(
        FlowRuns,
        r#"SELECT j.flow,count(*) FILTER (WHERE j.state NOT IN ('queued','running','cancelled')) AS "done!",
             count(*) FILTER (WHERE j.state IN ('queued','running')) AS "waiting!"
           FROM flow_jobs j JOIN outbox e ON e.id=j.event_id
           WHERE j.tenant=$1 AND j.flow=ANY($2) AND e.created_at>=($3::text)::timestamptz GROUP BY j.flow"#,
        tenant,
        flows,
        since
    )
    .fetch_all(conn)
    .await?)
}

pub async fn claim(a: &State) -> Result<Option<Claim>> {
    // An expired claim can have dispatched an effect. Preserve uncertainty.
    sqlx::query!("UPDATE flow_jobs SET state='uncertain',error='Worker stopped before result confirmation' WHERE state='running' AND lease_until<now() AND public.veyndo_shop_open(tenant)").execute(&a.db).await?;
    // Only shops whose live shop is active run flows; the shops with ready jobs are checked by core first.
    let ready: Vec<String> = sqlx::query_scalar!(
        "SELECT DISTINCT tenant FROM flow_jobs WHERE state='queued' AND available_at<=now()"
    )
    .fetch_all(&a.db)
    .await?;
    if ready.is_empty() {
        return Ok(None);
    }
    let active = shop_activity::active(a, &ready).await?;
    let row = sqlx::query!(
        "WITH ready AS (
           SELECT id FROM flow_jobs
           WHERE state='queued' AND available_at<=now() AND tenant=ANY($1)
           ORDER BY available_at,event_id LIMIT 1 FOR UPDATE SKIP LOCKED
         )
         UPDATE flow_jobs j SET state='running',attempts=j.attempts+1,
           lease_until=now()+interval '5 minutes'
         FROM ready WHERE j.id=ready.id
         RETURNING j.id,j.tenant,j.definition,j.cursor,j.execution,j.attempts",
        &active
    )
    .fetch_optional(&a.db)
    .await?;
    Ok(row.map(|row| Claim {
        id: row.id.clone(),
        tenant: row.tenant.clone(),
        definition: row.definition.clone(),
        cursor: row.cursor.clone(),
        execution: row.execution.clone(),
        attempt: row.attempts,
    }))
}

impl Claim {
    pub async fn renew(&self, a: &State) -> Result<()> {
        let held = sqlx::query!(
            "UPDATE flow_jobs SET lease_until=now()+interval '5 minutes'
             WHERE id=$1 AND tenant=$2 AND attempts=$3 AND state='running' AND lease_until>=now()",
            &self.id,
            &self.tenant,
            self.attempt
        )
        .execute(&a.db)
        .await?;
        self.require_claim(held.rows_affected())
    }

    pub async fn checkpoint(&self, a: &State, next: Option<&str>, execution: Value) -> Result<()> {
        let saved = sqlx::query!(
            "UPDATE flow_jobs SET cursor=$4,execution=$5
             WHERE id=$1 AND tenant=$2 AND attempts=$3 AND state='running'",
            &self.id,
            &self.tenant,
            self.attempt,
            next,
            execution
        )
        .execute(&a.db)
        .await?;
        self.require_claim(saved.rows_affected())
    }

    pub async fn defer(
        &self,
        a: &State,
        next: Option<&str>,
        seconds: u64,
        execution: Value,
    ) -> Result<()> {
        let saved = sqlx::query!(
            "UPDATE flow_jobs SET state='queued',cursor=$4,execution=$5,
               available_at=now()+make_interval(secs=>$6),lease_until=NULL
             WHERE id=$1 AND tenant=$2 AND attempts=$3 AND state='running'",
            &self.id,
            &self.tenant,
            self.attempt,
            next,
            execution,
            seconds as f64
        )
        .execute(&a.db)
        .await?;
        self.require_claim(saved.rows_affected())
    }

    pub async fn finish(
        &self,
        tx: &mut sqlx::PgConnection,
        state: &str,
        result: &Option<Value>,
        error: Option<String>,
    ) -> Result<bool> {
        let saved = sqlx::query!(
            "UPDATE flow_jobs SET state=$4,result=$5,error=$6,lease_until=NULL
             WHERE id=$1 AND tenant=$2 AND attempts=$3 AND state='running'",
            &self.id,
            &self.tenant,
            self.attempt,
            state,
            result.as_ref(),
            error.as_deref()
        )
        .execute(tx)
        .await?;
        Ok(saved.rows_affected() == 1)
    }

    fn require_claim(&self, rows: u64) -> Result<()> {
        if rows == 1 {
            Ok(())
        } else {
            Err(conflict("Flow worker lost its lease"))
        }
    }
}
