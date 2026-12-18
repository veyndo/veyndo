//! Approved work runs under the existing task lease; each native write is fenced against cancellation and recorded before advancing. Translation steps reuse native draft storage and yield the worker while drafts are prepared.
use crate::domain::proposal::{NATIVE, Step};
use crate::domain::views::{Provider, Providers};
use crate::ports::WorkHost;
use crate::store::work_runs as db;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use veyndo_catalog::domain::selection::parse as parse_selection;
use veyndo_catalog::http::translation_jobs;
use veyndo_catalog::service::translation_apply::admit_selection;
use veyndo_cognition::inference::{Choice, Inference};
use veyndo_core::document::{lenient, view};
use veyndo_core::store::history_context::context;
use veyndo_core::{RequestContext, Result, State, bad, conflict};
use veyndo_identity::permit;
use veyndo_identity::store::agent_authority::headers as authority;
use veyndo_intelligence::service::agent_runs::{CURRENT, Run};
use veyndo_intelligence::service::run_journal::{authorize, fence_commit, load, save};
use veyndo_shop::Settings;
use veyndo_shop::service::read_cache::config;

/// Both explicit settings commands and approved merchant tasks enqueue the same durable draft owner.
pub async fn enqueue_translation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    id: &str,
    s: &Settings,
    request: (&str, &Choice, bool, Option<&[String]>),
) -> Result<()> {
    let (target, choice, overwrite, products) = request;
    translation_jobs::enqueue(
        tx,
        t,
        id,
        (&s.main_locale, &s.locales),
        (target, &json!(choice), overwrite, products),
    )
    .await
}
/// A translation provider must be centrally configured before a backend is taken.
pub async fn admit_provider(inference: &Inference, choice: &Choice) -> Result<()> {
    let available = inference.public_providers().await.map_err(bad)?;
    if !view::<Providers>(&available)
        .providers
        .is_some_and(|providers| {
            providers
                .iter()
                .map(view::<Provider>)
                .any(|p| p.id == json!(choice.provider) && p.configured == true)
        })
    {
        return Err(bad("Translation provider is not configured"));
    }
    Ok(())
}
/// The JSON fields `execute` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ExecuteInput {
    execution: Value,
    approved_plan_digest: Option<String>,
}

/// Pin the approved steps and currently admitted operation schemas. On resumption
/// a removed operation or changed binding must not silently reuse old receipts.
pub(super) fn plan_digest(
    tenant: &str,
    id: &str,
    steps: &[Step],
    operations: &[(&str, Value)],
) -> Result<String> {
    if steps.is_empty() || steps.len() > 12 {
        return Err(bad("Invalid work plan size"));
    }
    let mut schemas = Vec::new();
    for step in steps {
        if let Some(binding) = &step.binding {
            if step.name != format!("app.{}.{}", binding.app, binding.action)
                || binding.arguments_json != step.arguments_json
            {
                return Err(conflict("Managed work binding changed"));
            }
        } else {
            let schema = operations
                .iter()
                .find(|(name, _)| *name == step.name && NATIVE.contains(name))
                .map(|(_, schema)| schema)
                .ok_or(conflict("Reviewed operation is unavailable"))?;
            let args = serde_json::from_str(&step.arguments_json)
                .map_err(|_| bad("Invalid approved arguments"))?;
            veyndo_core::model_contract::validate_native(schema, &args)?;
            schemas.push(schema);
        }
    }
    let mut lock = json!(["work-plan/v1", tenant, id, steps, schemas]);
    lock.sort_all_objects();
    Ok(veyndo_core::hash(&lock.to_string()))
}

/// Executes approved work step by step under the task lease; each native write is fenced and recorded before advancing.
pub async fn execute<H: WorkHost>(
    host: &H,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    let input: ExecuteInput = view(request);
    let a = host.models().core;
    let steps: Vec<Step> = serde_json::from_value(input.execution.clone())
        .map_err(|_| bad("Invalid approved work"))?;
    let run = CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("Work requires its native worker"))?;
    let digest = plan_digest(t, id, &steps, &host.work_operations(h))?;
    if input
        .approved_plan_digest
        .as_ref()
        .is_some_and(|approved| approved != &digest)
    {
        return Err(conflict("Installed operation or approved plan changed"));
    }
    let pinned = load(host, "work-plan-v1").await?;
    if let Some(lock) = &pinned {
        if lock.as_str() != Some(&digest) {
            return Err(conflict("Run no longer matches approved work"));
        }
    } else {
        save(host, "work-plan-v1", &json!(digest)).await?;
    }
    for (index, step) in steps.iter().enumerate() {
        authorize(host).await?;
        let key = format!("operation-{index}");
        if let Some(receipt) = load(host, &key).await? {
            // Previous releases wrote the same operation identity without the plan digest.
            if receipt.get("index").and_then(Value::as_u64) != Some(index as u64)
                || receipt.get("name").and_then(Value::as_str) != Some(&step.name)
                || receipt.get("completed").and_then(Value::as_bool) != Some(true)
                || receipt.get("planDigest").is_some_and(|d| d != &digest)
                || (input.approved_plan_digest.is_some() && receipt.get("planDigest").is_none())
            {
                return Err(conflict("Receipt does not match approved operation"));
            }
            continue;
        }
        if step.name == "merchant.translations.create" {
            if !advance(host, t, id, (h, &run), index, step, &digest).await? {
                return Ok(json!({"taskId":id,"applied":false,"queued":true}));
            }
            continue;
        }
        let changed = db::mark_pending(a, t, id, &run.lease, &key).await?;
        if changed != 1 {
            return Err(conflict("Work cancelled before operation"));
        }
        let mut tx = a.db.begin().await?;
        // This transaction admits one operation. Managed saves and their receipts
        // commit together; native owners keep their own transaction below.
        let locked = db::lock_leased(&mut tx, t, id, &run.lease).await?;
        if !locked {
            return Err(conflict("Work lost its operation lease"));
        }
        let args: Value = serde_json::from_str(&step.arguments_json)
            .map_err(|_| bad("Invalid approved arguments"))?;
        let admission = format!("admission-{key}");
        if let Some(change) = &step.binding {
            context(&mut tx, h, "agent-work").await?;
            host.apply_change(&mut tx, t, change, h).await?;
            // A wait for an app record can outlive either credential or lease.
            // Recheck both before the receipt can extend the worker's lease.
            fence_commit(a, &mut tx).await?;
        } else {
            // Do not hold a backend while a native owner acquires its own one.
            // Retain an admission token across cancellation so an admitted native
            // effect can truthfully finish its receipt without reviving the task.
            let admitted = db::admit_operation(
                &mut tx,
                t,
                id,
                &admission,
                &json!({"lease":run.lease}),
                &run.lease,
            )
            .await?;
            if admitted != 1 {
                return Err(conflict("Native work admission lost its lease"));
            }
            tx.commit().await?;
            Box::pin(host.read(h, &step.name, &args)).await?;
            tx = a.db.begin().await?;
        }
        // Keep only outcome metadata; domain data stays in its existing authorized owner.
        let receipt = json!({"planDigest":digest,"index":index,"name":step.name,"label":step.label,"completed":true});
        let recorded = db::record_receipt(
            &mut tx,
            t,
            id,
            db::Receipt {
                lease: &run.lease,
                key: &key,
                receipt,
                admission: &admission,
                native: step.binding.is_none(),
            },
        )
        .await?;
        if recorded != 1 {
            return Err(conflict("Work lost its completion lease"));
        }
        tx.commit().await?;
    }
    let mut tx = a.db.begin().await?;
    let conversation = db::complete(&mut tx, t, id, &run.lease)
        .await?
        .ok_or(conflict("Work completion lost its lease"))?;
    if let Some(c) = conversation {
        db::release_turn(&mut tx, t, &c, id).await?;
    }
    tx.commit().await?;
    Ok(json!({"taskId":id,"applied":true}))
}
/// The JSON fields `request` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RequestInput {
    #[serde(deserialize_with = "lenient")]
    target_locale: Option<String>,
    #[serde(deserialize_with = "lenient")]
    overwrite: Option<bool>,
}

/// The target, provider, overwrite flag and product selection of a translation step.
fn request(v: &Value) -> Result<(String, Choice, bool, Option<Vec<String>>)> {
    let input: RequestInput = view(v);
    Ok((
        input
            .target_locale
            .as_deref()
            .ok_or(bad("Target language required"))?
            .into(),
        serde_json::from_value(
            v.get("inference")
                .cloned()
                .unwrap_or(json!({"provider":"platform","model":null})),
        )
        .map_err(|_| bad("Invalid translation provider"))?,
        input.overwrite.unwrap_or(false),
        parse_selection(v.get("productIds"))?,
    ))
}

/// Checks a translation step: a configured provider, an explicit selection and an enabled target.
pub async fn validate_translation<H: WorkHost>(
    host: &H,
    t: &str,
    v: &Value,
    created: &[String],
) -> Result<()> {
    let a = host.models().core;
    let (target, choice, _, products) = request(v)?;
    admit_provider(host.models().inference, &choice).await?;
    // Collection work must never silently expand to a whole catalogue.
    if products.is_none() {
        return Err(bad(
            "Collection work requires an explicit product selection",
        ));
    }
    let (s, _) = config(a, t).await?;
    if target == s.main_locale || !s.locales.contains(&target) {
        return Err(bad("Select an enabled translation target"));
    }
    let existing = products
        .unwrap()
        .into_iter()
        .filter(|id| !created.contains(id))
        .collect::<Vec<_>>();
    if existing.is_empty() {
        return Ok(());
    }
    let mut tx = a.db.begin().await?;
    admit_selection(&mut tx, t, Some(&existing)).await
}

/// The saved authority of a work task with a running translation step.
pub async fn task_headers(a: &State, t: &str, task: &str) -> Result<RequestContext> {
    Ok(task_context(a, t, task).await?.0)
}
/// The saved authority and trace of a work task with a running translation step.
pub async fn task_context(a: &State, t: &str, task: &str) -> Result<(RequestContext, String)> {
    let row = db::work_task(a, t, task)
        .await?
        .ok_or(conflict("Parent work is stopped"))?;
    let h = authority(a, &row).await?;
    permit(&h, "catalog.write")?;
    Ok((h, row.get("run_trace")))
}

/// Advances a translation step: queues its drafts once, then yields the worker until they are ready.
async fn advance<H: WorkHost>(
    host: &H,
    t: &str,
    task: &str,
    (h, run): (&RequestContext, &Run),
    index: usize,
    step: &Step,
    digest: &str,
) -> Result<bool> {
    let a = host.models().core;
    let key = format!("operation-{index}");
    let job_id = format!("work-{task}-{index}");
    let v: Value =
        serde_json::from_str(&step.arguments_json).map_err(|_| bad("Invalid translation work"))?;
    let (target, choice, overwrite, products) = request(&v)?;
    let (settings, _) = config(a, t).await?;
    let mut tx = a.db.begin().await?;
    let locked = db::lock_leased(&mut tx, t, task, &run.lease).await?;
    if !locked {
        return Err(conflict("Translation work lost its task lease"));
    }
    let job = db::step_job(&mut tx, t, &job_id, task).await?;
    let status = if let Some(job) = job {
        let state = job.status;
        if state == "failed" && job.error_code.as_deref() == Some("call_interrupted") {
            db::set_pending(&mut tx, t, task, &format!("translation-{index}")).await?;
            tx.commit().await?;
            return Err(conflict(
                "Translation call may already have been processed or charged; review before explicitly continuing",
            ));
        }
        if ["failed", "cancelled"].contains(&state.as_str()) {
            return Err(conflict(
                "Translation drafts stopped; inspect the linked job and explicitly resume this task",
            ));
        }
        state
    } else {
        permit(h, "catalog.write")?;
        enqueue_translation(
            &mut tx,
            t,
            &job_id,
            &settings,
            (&target, &choice, overwrite, products.as_deref()),
        )
        .await?;
        db::link_job(&mut tx, t, &job_id, task).await?;
        "queued".into()
    };
    db::checkpoint(
        &mut tx,
        t,
        task,
        &format!("translation-{index}"),
        &json!(job_id),
    )
    .await?;
    fence_commit(a, &mut tx).await?;
    if status == "ready" {
        let receipt = json!({"planDigest":digest,"index":index,"name":step.name,"label":step.label,"completed":true,"translationJobId":job_id});
        db::record_step(&mut tx, t, task, &key, &receipt, &run.lease).await?;
    } else {
        // Yield the existing worker instead of holding a connection or busy-waiting.
        db::yield_run(&mut tx, t, task, &run.lease).await?;
    }
    tx.commit().await?;
    Ok(status == "ready")
}

#[cfg(test)]
mod tests {
    use super::{Step, plan_digest};
    use serde_json::json;
    #[test]
    fn unavailable_operation_is_rejected() {
        let mut step = Step {
            name: "merchant.product.create".into(),
            label: "new".into(),
            arguments_json: "{}".into(),
            binding: None,
        };
        let schemas = [("merchant.product.create", json!({"type":"object"}))];
        assert!(plan_digest("a", "run", std::slice::from_ref(&step), &[]).is_err());
        let original = plan_digest("a", "run", std::slice::from_ref(&step), &schemas).unwrap();
        assert_ne!(
            original,
            plan_digest("b", "run", std::slice::from_ref(&step), &schemas).unwrap()
        );
        step.label = "changed".into();
        assert_ne!(
            original,
            plan_digest("a", "run", &[step], &schemas).unwrap()
        );
    }
}
