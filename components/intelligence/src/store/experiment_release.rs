//! Page experiments as release units: a sandbox prepares the immutable design; the reviewed release registers it in the live shop as a draft that still needs its own approved start.
use crate::domain::experiment_model::Design;
use crate::types::events::ExperimentChanged;
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};
use veyndo_core::{Result, bad, conflict};

/// Every page experiment of a shop by id, as its design only: state, counters and readouts never travel.
pub async fn snapshot(tx: &mut Transaction<'_, Postgres>, t: &str) -> Result<Vec<(String, Value)>> {
    let rows = sqlx::query(
        "SELECT id,data FROM intelligence_experiments WHERE tenant=$1 AND data->>'control' LIKE 'page:%' ORDER BY id LIMIT 100",
    )
    .bind(t)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.get::<String, _>("id"), json!({"design": r.get::<Value, _>("data")})))
        .collect())
}

/// The design a release unit carries, checked like a new registration and limited to page arms.
pub fn design(value: &Value) -> Result<Design> {
    let design: Design = serde_json::from_value(value.get("design").cloned().unwrap_or_default())
        .map_err(|_| bad("Invalid experiment release unit"))?;
    design.validate()?;
    design
        .pages()
        .ok_or(bad("Only page experiments travel with a release"))?;
    Ok(design)
}

/// Registers or updates the live draft; a started live experiment keeps its preregistered design.
pub async fn publish(
    tx: &mut Transaction<'_, Postgres>,
    live: &str,
    id: &str,
    design: &Design,
    actor: &str,
) -> Result<()> {
    if !veyndo_marketing::store::behavior_channels::channel_exists(&mut **tx, live, &design.channel)
        .await?
    {
        return Err(bad("Channel does not belong to shop"));
    }
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM intelligence_experiments WHERE tenant=$1 AND id<>$2",
    )
    .bind(live)
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if count >= 100 {
        return Err(bad("Experiment history limit reached"));
    }
    let saved = sqlx::query(
        "INSERT INTO intelligence_experiments(tenant,id,channel,data,state,actor) VALUES($1,$2,$3,$4,'draft',$5) \
         ON CONFLICT (tenant,id) DO UPDATE SET channel=EXCLUDED.channel,data=EXCLUDED.data,revision=intelligence_experiments.revision+1 \
         WHERE intelligence_experiments.state='draft' AND intelligence_experiments.data IS DISTINCT FROM EXCLUDED.data",
    )
    .bind(live)
    .bind(id)
    .bind(&design.channel)
    .bind(json!(design))
    .bind(actor)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if saved == 0 {
        let same: Option<bool> = sqlx::query_scalar(
            "SELECT data=$3 FROM intelligence_experiments WHERE tenant=$1 AND id=$2",
        )
        .bind(live)
        .bind(id)
        .bind(json!(design))
        .fetch_optional(&mut **tx)
        .await?;
        if same != Some(true) {
            return Err(conflict(
                "The live experiment already started; its preregistered design is fixed",
            ));
        }
        return Ok(());
    }
    let changed = ExperimentChanged {
        id,
        operation: "knowledge.experiment.create",
        actor,
    };
    veyndo_core::events::emit(&mut **tx, live, &changed).await?;
    Ok(())
}
