//! Durable CommerceIR execution. Rebuild a cursor from authenticated receipts under the existing task lease.
pub(crate) mod mission;
pub(crate) mod rehearsal;
mod team;
use crate::{
    agent_host::Host,
    capabilities::{self, runner::Batch},
    foundation::App,
};
use mission::{Model, SYSTEM};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_cognition::inference::settings;
use veyndo_commerce_ir::{
    digest,
    program::{
        Plan, ReadVersions,
        outcome::{Evidence, State},
    },
};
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
    fn observe_read(&mut self, _name: &str, _row: &Value) -> Result<()> {
        Ok(())
    }
    async fn guard(&self, batch: &Batch) -> Result<()>;
    async fn load(&self, key: &str, binding: &str) -> Result<Option<Value>>;
    async fn decide(
        &mut self,
        key: &str,
        model: &Model,
        prompt: &Value,
        schema: &Value,
    ) -> Result<Value>;
    async fn dispatch(&mut self, key: &str, name: &str, args: &Value, write: bool)
    -> Result<Value>;
    async fn save(&mut self, key: &str, binding: &str, receipt: &Value) -> Result<()>;
}
/// A configuration check only. No model request, reservation, or credential is returned.
pub(crate) async fn require_routes(app: &App, models: &[&Model]) -> Result<()> {
    if models.is_empty() {
        return Ok(());
    }
    let routes = app.models.inference.readiness().await.map_err(bad)?;
    for model in models {
        if routes
            .get(&model.provider)
            .and_then(|route| route.get("ready"))
            .and_then(Value::as_bool)
            != Some(true)
        {
            return Err(conflict(
                "Mission provider unavailable on this process. Check worker configuration before retrying",
            ));
        }
    }
    Ok(())
}

struct Worker<'a> {
    reads: ReadVersions,
    batch: &'a Batch,
    app: &'a App,
    actor: &'a RequestContext,
    lease: Lease<'a>,
}
impl Journal for Worker<'_> {
    fn observe_read(&mut self, name: &str, row: &Value) -> Result<()> {
        if matches!(name, "knowledge.source.detail" | "merchant.product.content") {
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .ok_or(bad("Missing observed identity"))?;
            let revision = row
                .get("revision")
                .and_then(Value::as_i64)
                .ok_or(bad("Missing observed revision"))?;
            if self
                .reads
                .insert((name.to_owned(), id.to_owned()), revision)
                .is_some_and(|prior| prior != revision)
            {
                return Err(conflict("Conflicting read versions in one reviewed plan"));
            }
        }
        Ok(())
    }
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
    async fn decide(
        &mut self,
        key: &str,
        model: &Model,
        prompt: &Value,
        schema: &Value,
    ) -> Result<Value> {
        use veyndo_cognition::inference::Choice;
        let host = Host(self.app);
        let choice: Choice =
            serde_json::from_value(json!(model)).map_err(|_| bad("Invalid provider"))?;
        let instruction = prompt.to_string();
        let checkpoint = run_journal::model_key(Some(&choice), SYSTEM, &instruction, schema);
        if store::load(self.app, self.lease, &checkpoint)
            .await?
            .is_none()
        {
            if store::load(self.app, self.lease, key).await?.is_some() {
                return Err(conflict(
                    "Decision already reserved without a receipt. A new review is required",
                ));
            }
            // A different replica may have admitted this run. Check before creating any
            // pending model effect. Previously completed calls can still replay offline.
            require_routes(self.app, &[model]).await?;
            run_journal::save(&host, key, &json!(true)).await?;
        }
        let output = run_journal::model(
            &host,
            self.actor,
            Some(&choice),
            SYSTEM,
            &instruction,
            schema,
            false,
        )
        .await?;
        if json!(output.provider) != model.provider || output.model != model.model {
            return Err(conflict("Model route changed after review"));
        }
        Ok(output.value)
    }
    async fn dispatch(
        &mut self,
        key: &str,
        name: &str,
        args: &Value,
        write: bool,
    ) -> Result<Value> {
        if let Some(pin) = self.batch.providers.get(name) {
            if write || args != &json!({}) {
                return Err(bad("Only reviewed projections may run"));
            }
            return Box::pin(pin.invoke(self.app, self.actor)).await;
        }
        let context = crate::agent_gateway::cart_argument(self.actor, name, args)?;
        let (actor, args) = context.as_ref().map_or((self.actor, args), |(h, v)| (h, v));
        // Keep the installed version and selected record stable from the last
        // live check through the native write. The native owner keeps its own
        // lease, transaction and uncertainty policy.
        let _fence = if write {
            let fence = self
                .batch
                .lock_inputs(self.app, self.actor, &self.reads)
                .await?;
            store::pending(self.app, self.lease, key).await?;
            fence
        } else {
            None
        };
        capabilities::invoke(self.app, actor, name, args).await
    }
    async fn save(&mut self, key: &str, binding: &str, receipt: &Value) -> Result<()> {
        let sealed = settings::seal(binding, &receipt.to_string())
            .map_err(|_| bad("Unable to protect commerce receipt"))?;
        run_journal::save(&Host(self.app), key, &json!(sealed)).await
    }
}

async fn perform(
    journal: &mut impl Journal,
    id: &str,
    job: &Approved,
    plan: &Plan,
    completed: &mut usize,
) -> Result<(Value, Evidence)> {
    let batch = &job.batch;
    let mut cursor = plan.cursor();
    let mut last = Value::Null;
    let mut step = 0;
    while let Some((name, args)) = cursor.next_call(&batch.scope).map_err(bad)? {
        if *completed >= job.calls {
            return Err(conflict("Exhausted operation reservation"));
        }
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
        if batch.mission.is_none() && !plan.writes(step) {
            journal.observe_read(name, &receipt)?;
        }
        last = receipt;
        *completed += 1;
        step += 1;
    }

    Ok((last, cursor.evidence()))
}

async fn drive(
    journal: &mut impl Journal,
    id: &str,
    job: &Approved,
    plans: &[Plan],
) -> Result<Value> {
    let batch = &job.batch;
    if (batch.mission.is_none() && plans.len() != batch.journeys.len())
        || batch.review(plans) != job.digest
        || job.calls != batch.capacity(plans)
    {
        return Err(conflict(
            "Commerce program or contracts changed. Review again",
        ));
    }
    if let Some(mission) = &batch.mission {
        return team::drive(journal, id, job, plans, mission).await;
    }
    let mut evidence = Vec::new();
    let mut outcomes = Vec::new();
    let mut completed = 0;
    for (journey, plan) in batch.journeys.iter().zip(plans) {
        let (last, observed) = perform(journal, id, job, plan, &mut completed).await?;
        evidence.push(observed);
        if let Some(expected) = &journey.expected {
            outcomes.push(expected.compare(&last).map_err(bad)?);
        }
    }
    journal.guard(batch).await?;
    let evaluated = !outcomes.is_empty() || evidence.iter().any(|e| !e.checks.is_empty());
    let passed = evaluated.then(|| {
        outcomes
            .iter()
            .all(|o| o.get("passed") == Some(&Value::Bool(true)))
            && evidence
                .iter()
                .all(|e| matches!(e.state, State::Satisfied | State::Observed))
    });
    Ok(
        json!({"taskId":id,"scope":batch.scope,"digest":job.digest,"completed":completed,
        "journeys":plans.len(),"evidence":evidence,"checks":outcomes,"passed":passed,"published":false}),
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
        reads: ReadVersions::new(),
        batch: &job.batch,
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
