//! Run each admitted delegate on verified predecessor signals. No proposal can
//! change a native argument, the answer key, the next grant or the budget.
use super::mission::{Mission, Task};
use super::{Approved, Journal, Plan, Result, Value, bad, conflict, digest, json, perform};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    choice: String,
}

async fn select(
    journal: &mut impl Journal,
    job: &Approved,
    mission: &Mission,
    task: &Task,
) -> Result<Option<String>> {
    let agent = mission.agent(&task.agent)?;
    if !task.decision(agent) {
        return Ok(None);
    }
    let model = agent
        .inference
        .as_ref()
        .ok_or(bad("Missing decision provider"))?;
    journal.guard(&job.batch).await?;
    let key = format!("choice-{}", task.id);
    let prompt = task.prompt(mission);
    let schema = task.schema();
    let binding = digest(&json!([
        "choice/v1",
        job.digest,
        key,
        prompt,
        schema,
        model
    ]));
    let selection = if let Some(row) = journal.load(&key, &binding).await? {
        row
    } else {
        let result = journal
            .decide(&format!("reserve-{}", task.id), model, &prompt, &schema)
            .await?;
        journal.guard(&job.batch).await?;
        validate(task, &result)?;
        journal.save(&key, &binding, &result).await?;
        result
    };
    Ok(Some(validate(task, &selection)?))
}

fn validate(task: &Task, value: &Value) -> Result<String> {
    let selected: Selection =
        serde_json::from_value(value.clone()).map_err(|_| bad("Expected one decision ID"))?;
    task.options
        .iter()
        .any(|o| o.id == selected.choice)
        .then_some(selected.choice)
        .ok_or(bad("Provider chose an unreviewed action"))
}

pub(super) async fn drive(
    journal: &mut impl Journal,
    id: &str,
    job: &Approved,
    plans: &[Plan],
    mission: &Mission,
) -> Result<Value> {
    let mut signals = BTreeMap::<String, bool>::new();
    let mut rows = Vec::new();
    let (mut completed, mut offset, mut decisions) = (0, 0, 0);
    for task in &mission.tasks {
        journal.guard(&job.batch).await?;
        let end = offset + task.options.len();
        let options = plans
            .get(offset..end)
            .ok_or(conflict("Missing compiled alternatives"))?;
        offset = end;
        if !task
            .when
            .iter()
            .all(|(name, want)| signals.get(name) == Some(want))
        {
            rows.push(json!({"task":task.id,"agent":task.agent,"state":"skipped"}));
            continue;
        }
        let selected = select(journal, job, mission, task).await?;
        decisions += usize::from(selected.is_some());
        let mut attempts = Vec::new();
        let mut passed = false;
        let order = task.options.iter().zip(options);
        // Only a verified negative result advances to the next alternative.
        // Provider errors, stale inputs and ambiguous dispatches still abort.
        let preferred = |id: &str| selected.as_deref().is_none_or(|choice| choice == id);
        let first = order.clone().filter(|(o, _)| preferred(&o.id));
        let rest = order.filter(|(o, _)| task.try_remaining && !preferred(&o.id));
        for (option, plan) in first.chain(rest) {
            let (actual, _) = perform(journal, id, job, plan, &mut completed).await?;
            let (met, evidence) = option.action.evaluate(&actual)?;
            attempts.push(json!({"option":option.id,"passed":met,"evidence":evidence}));
            if met {
                passed = true;
                break;
            }
        }
        signals.insert(task.id.clone(), passed);
        let inference = if selected.is_some() {
            mission.agent(&task.agent)?.inference.as_ref()
        } else {
            None
        };
        rows.push(
            json!({"task":task.id,"agent":task.agent,"state":"checked","passed":passed,
            "choice":selected,"inference":inference,"attempts":attempts}),
        );
    }
    if offset != plans.len() {
        return Err(conflict("Unexpected compiled alternatives"));
    }
    journal.guard(&job.batch).await?;
    let unmet = mission
        .success
        .iter()
        .filter(|group| !group.iter().any(|id| signals.get(id) == Some(&true)))
        .collect::<Vec<_>>();
    Ok(
        json!({"taskId":id,"scope":job.batch.scope,"digest":job.digest,"completed":completed,
        "maxCalls":job.calls,"decisions":decisions,"passed":unmet.is_empty(),"unmet":unmet,"tasks":rows,
        "published":false,"purchased":false}),
    )
}
