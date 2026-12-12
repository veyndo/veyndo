//! Durable CommerceIR execution. Rebuild a cursor from authenticated receipts under the existing task lease.
pub(crate) mod rehearsal;
use crate::{
    agent_host::Host,
    capabilities::{self, runner::Batch},
    foundation::App,
};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_cognition::inference::settings;
use veyndo_commerce_ir::{digest, program::Plan};
use veyndo_core::{RequestContext, Result, bad, conflict};
use veyndo_intelligence::{
    service::run_journal,
    store::agent_runs::{self as store, Lease},
};
#[derive(Deserialize)]
struct Approved {
    batch: Batch,
    digest: String,
    calls: usize,
}

trait Journal {
    async fn guard(&self, batch: &Batch) -> Result<()>;
    async fn load(&self, key: &str, binding: &str) -> Result<Option<Value>>;
    async fn dispatch(&mut self, key: &str, name: &str, args: &Value, write: bool)
    -> Result<Value>;
    async fn save(&mut self, key: &str, binding: &str, receipt: &Value) -> Result<()>;
}
struct Worker<'a> {
    app: &'a App,
    actor: &'a RequestContext,
    lease: Lease<'a>,
}
impl Journal for Worker<'_> {
    async fn guard(&self, batch: &Batch) -> Result<()> {
        run_journal::authorize(&Host(self.app)).await?;
        batch.check(self.app, self.actor).await
    }
    async fn load(&self, key: &str, binding: &str) -> Result<Option<Value>> {
        let Some(value) = store::load(self.app, self.lease, key).await? else {
            return Ok(None);
        };
        let sealed = value.as_str().ok_or(bad("Invalid sealed step"))?;
        let text = settings::open(binding, sealed)
            .map_err(|_| conflict("Cannot authenticate commerce receipt"))?;
        Ok(Some(
            serde_json::from_str(&text).map_err(|_| bad("Invalid receipt"))?,
        ))
    }
    async fn dispatch(
        &mut self,
        key: &str,
        name: &str,
        args: &Value,
        write: bool,
    ) -> Result<Value> {
        let context = crate::agent_gateway::cart_argument(self.actor, name, args)?;
        let (actor, args) = context.as_ref().map_or((self.actor, args), |(h, v)| (h, v));
        if write {
            store::pending(self.app, self.lease, key).await?
        }
        capabilities::invoke(self.app, actor, name, args).await
    }
    async fn save(&mut self, key: &str, binding: &str, receipt: &Value) -> Result<()> {
        let sealed = settings::seal(binding, &receipt.to_string())
            .map_err(|_| bad("Unable to protect commerce receipt"))?;
        run_journal::save(&Host(self.app), key, &json!(sealed)).await
    }
}

async fn drive(
    journal: &mut impl Journal,
    id: &str,
    job: &Approved,
    plans: &[Plan],
) -> Result<Value> {
    let batch = &job.batch;
    if plans.len() != batch.journeys.len()
        || batch.review(plans) != job.digest
        || job.calls != plans.iter().map(|p| p.contracts().len()).sum::<usize>()
    {
        return Err(conflict(
            "Commerce program or contracts changed. Review again",
        ));
    }
    let mut outcomes = Vec::new();
    let mut completed = 0;
    for (journey, plan) in batch.journeys.iter().zip(plans) {
        let mut cursor = plan.cursor();
        let mut last = Value::Null;
        let mut step = 0;
        while let Some((name, args)) = cursor.next_call(&batch.scope).map_err(bad)? {
            journal.guard(batch).await?;
            let key = format!("commerce-{completed}");
            let binding = digest(&json!([
                "commerce-receipt-v1",
                id,
                job.digest,
                key,
                name,
                args
            ]));
            let receipt = if let Some(row) = journal.load(&key, &binding).await? {
                cursor.accept(row.clone()).map_err(bad)?;
                row
            } else {
                let result = journal
                    .dispatch(&key, name, &args, plan.writes(step))
                    .await?;
                let row = cursor.checkpoint(&result).map_err(bad)?;
                cursor.accept(row.clone()).map_err(bad)?;
                journal.save(&key, &binding, &row).await?;
                row
            };
            last = receipt;
            completed += 1;
            step += 1;
        }
        if let Some(expected) = &journey.expected {
            outcomes.push(expected.compare(&last).map_err(bad)?);
        }
    }
    journal.guard(batch).await?;
    let passed = outcomes
        .iter()
        .all(|o| o.get("passed") == Some(&Value::Bool(true)));
    Ok(
        json!({"taskId":id,"scope":batch.scope,"digest":job.digest,"completed":completed,
        "journeys":plans.len(),"checks":outcomes,"passed":passed,"published":false}),
    )
}

pub(super) async fn execute(a: &App, h: &RequestContext, request: Value) -> Result<Value> {
    let run = super::CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("Private worker required"))?;
    let job: Approved =
        serde_json::from_value(request).map_err(|_| bad("Invalid approved program"))?;
    if run.tenant != job.batch.scope || !settings::encryption_ready() {
        return Err(conflict("Private commerce checkpoint storage unavailable"));
    }
    let lease = Lease {
        tenant: &run.tenant,
        id: &run.id,
        lease: &run.lease,
    };
    let mut worker = Worker {
        app: a,
        actor: h,
        lease,
    };
    let plans = job.batch.plans(Some(h))?;
    let report = drive(&mut worker, &run.id, &job, &plans).await?;
    if !store::complete_scenario(a, lease, &report).await? {
        return Err(conflict("Run cancelled or lease lost"));
    }
    Ok(report)
}
