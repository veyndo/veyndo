//! Rule comparison on bounded, tenant-owned frozen Flow order inputs; it never reads current commerce data.
use crate::domain::inputs::without_value;
use crate::domain::rule_comparison::{digest, evaluate};
use crate::domain::rules;
use crate::store::inputs;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_model::declarations::identifier;
use veyndo_core::document::{merge, view};
use veyndo_core::{Error, Result, State, StatusCode, bad, conflict};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    rule_id: String,
    revision: i64,
    flow_id: String,
    condition: rules::Condition,
    limit: u32,
}

/// Compares a saved rule with a draft on the most recent frozen `order.placed` inputs of one Flow.
pub async fn compare(a: &State, t: &str, v: Value) -> Result<Value> {
    if v.to_string().len() > 32_768 {
        return Err(bad("Rule comparison exceeds 32 KiB"));
    }
    let input: Input = serde_json::from_value(v).map_err(|_| bad("Invalid rule comparison"))?;
    if !identifier(&input.rule_id)
        || !identifier(&input.flow_id)
        || input.revision < 1
        || !(1..=50).contains(&input.limit)
    {
        return Err(bad("Saved rule, Flow, revision and limit (1–50) required"));
    }
    input.condition.validate(0)?;
    let row = sqlx::query!(
        "SELECT condition,revision,active FROM commerce_rules WHERE tenant=$1 AND id=$2",
        t,
        &input.rule_id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Rule unavailable".into()))?;
    if row.revision != input.revision {
        return Err(conflict("Configuration revision changed"));
    }
    let baseline: rules::Condition =
        serde_json::from_value(row.condition.clone()).map_err(|_| bad("Invalid saved rule"))?;
    baseline.validate(0)?;
    // Both are asked with the values the shop gives their inputs now.
    let baseline_here = with_values(a, t, &baseline).await?;
    let candidate_here = with_values(a, t, &input.condition).await?;
    // Existing (tenant,flow,event_id) index bounds the sample. Never fetch current carts,
    // products/customers/references or dispatch any Flow action during comparison.
    let rows = sqlx::query!("SELECT id,event_id,CASE WHEN octet_length(definition::text)<=262144 THEN definition ELSE NULL END AS snapshot FROM flow_jobs WHERE tenant=$1 AND flow=$2 ORDER BY event_id DESC LIMIT $3", t, &input.flow_id, i64::from(input.limit)).fetch_all(&a.db).await?;
    let results: Vec<Value> = rows
        .iter()
        .map(|r| {
            let snapshot: Option<Value> = r.snapshot.clone();
            let mut result = match snapshot {
                Some(d) => evaluate(t, &d, &baseline_here, &candidate_here),
                None => json!({"status":"unavailable","reason":"snapshot_too_large"}),
            };
            merge(
                &mut result,
                json!({"jobId":r.id.clone(),"eventId":r.event_id.clone()}),
            )?;
            Ok(result)
        })
        .collect::<Result<_>>()?;
    let outcomes = results.iter().map(view::<Outcome>).collect::<Vec<_>>();
    let evaluated = outcomes.iter().filter(|r| r.status == "evaluated").count();
    let changed = outcomes
        .iter()
        .filter(|r| r.status == "evaluated" && r.before != r.after)
        .count();
    Ok(
        json!({"sideEffects":false,"comparisonVersion":1,"ruleId":input.rule_id,
        "revision":input.revision,"baselineActive":row.active.clone(),"flowId":input.flow_id,
        "baselineDigest":digest(&json!(baseline)),"candidateDigest":digest(&json!(input.condition)),
        "sampled":results.len(),"evaluated":evaluated,"changed":changed,
        "unavailable":results.len()-evaluated,"results":results}),
    )
}

/// The condition with the values of the shop in place of its named inputs.
async fn with_values(a: &State, t: &str, condition: &rules::Condition) -> Result<rules::Condition> {
    let mut written = json!(condition);
    let missing = inputs::resolve(&mut *a.db.begin().await?, t, &mut written).await?;
    if !missing.is_empty() {
        return Err(bad(without_value(&missing)));
    }
    serde_json::from_value(written).map_err(|_| bad("Invalid rule comparison"))
}

/// Whether one sampled event was evaluated and how its match changed.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Outcome {
    status: Value,
    before: Value,
    after: Value,
}
