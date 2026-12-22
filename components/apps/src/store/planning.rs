//! Registered managed app actions join the same preview/approve transaction as core changes; planners see current authorized models only.
use crate::domain::action_admission::authorized;
use crate::domain::discovery::relevant;
use crate::domain::planning::{AppChange, authorize_planned_action, bounded_context};
use crate::domain::{core_extensions, field_values};
use crate::ports::{Platform, RecordRules};
use crate::store::record_merge::{self, Proposed};
use crate::store::{managed_data, records};
use serde_json::{Value, json};
use veyndo_app_model::Entity;
use veyndo_app_model::declarations::identifier;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document_merge::{Decided, Met};
use veyndo_core::shop_scope::channel;
use veyndo_core::{Error, RequestContext, Result, State, bad, conflict};
use veyndo_identity::permit;

/// The bounded record sample a planner sees in place of the full page.
#[derive(serde::Serialize)]
struct PlannedRecords {
    elements: Vec<Value>,
}

/// The record revision a proposed save is bound to and the fields it may write over it.
#[derive(serde::Serialize)]
struct ExpectedRecord {
    revision: i64,
    fields: Value,
}

/// The installed apps a planner may use for a request: their selected tools and a bounded sample of records.
pub async fn planning_context(
    a: &State,
    t: &str,
    h: &RequestContext,
    query: &str,
) -> Result<Value> {
    let rows = crate::store::packages::active_manifest_values(a, t).await?;
    let mut manifests = rows
        .into_iter()
        .map(|r| serde_json::from_value::<Manifest>(r).map_err(|_| bad("Invalid app package")))
        .collect::<Result<Vec<_>>>()?;
    manifests.retain(|m| {
        m.actions.iter().any(|act| {
            authorized(h, act)
                && act.mcp != Some(false)
                && m.intelligence
                    .as_ref()
                    .is_none_or(|ai| ai.tools.contains(&act.name))
        })
    });
    // Equally relevant apps: those declaring a model contract (ontology, tools) come before action-only
    // apps, so a few payment or fixture apps cannot crowd the planner's bounded context.
    manifests.sort_by_key(|m| {
        (
            std::cmp::Reverse(relevant(m, query)),
            m.intelligence.is_none(),
            m.id.clone(),
        )
    });
    let mut context = vec![];
    for m in manifests.into_iter().take(8) {
        let mut records = vec![];
        let mut entities: Vec<String> = vec![];
        if m.permissions.contains(&"data.read".into()) {
            for e in m
                .entities
                .iter()
                .filter(|e| {
                    m.actions.iter().any(|act| {
                        act.handler == "list"
                            && act.mcp != Some(false)
                            && act.entity.as_deref() == Some(e.name.as_str())
                            && authorized(h, act)
                            && m.intelligence
                                .as_ref()
                                .is_none_or(|ai| ai.tools.contains(&act.name))
                    }) && m
                        .intelligence
                        .as_ref()
                        .is_none_or(|ai| ai.entities.contains(&e.name))
                })
                .take(4)
            {
                let reader = m
                    .actions
                    .iter()
                    .find(|act| {
                        act.handler == "list"
                            && act.mcp != Some(false)
                            && act.entity.as_deref() == Some(e.name.as_str())
                            && authorized(h, act)
                            && m.intelligence
                                .as_ref()
                                .is_none_or(|ai| ai.tools.contains(&act.name))
                    })
                    .ok_or(bad("No authorized app reader"))?;
                let mut data = managed_data::list_scoped(
                    a,
                    t,
                    &m,
                    e,
                    &json!({"limit":12}),
                    reader.public.then(|| channel(h)),
                )
                .await?;
                let page: crate::store::records::RecordPage = veyndo_core::document::view(&data);
                let elements = page
                    .elements
                    .as_array()
                    .unwrap()
                    .iter()
                    .take(12)
                    .map(|row| bounded_context(row, 0))
                    .collect::<Vec<_>>();
                veyndo_core::document::merge(&mut data, PlannedRecords { elements })?;
                entities.push(e.name.clone());
                records.push(json!({"entity":e.name,"records":data}));
            }
        }
        let actions = m
            .actions
            .iter()
            .filter(|act| {
                authorized(h, act)
                    && act.mcp != Some(false)
                    && m.intelligence
                        .as_ref()
                        .is_none_or(|ai| ai.tools.contains(&act.name))
            })
            .collect::<Vec<_>>();
        let mut intelligence = m.intelligence.clone();
        if let Some(ai) = &mut intelligence {
            ai.tools
                .retain(|name| actions.iter().any(|act| act.name == *name));
            ai.entities.retain(|name| entities.contains(name));
            ai.ontology
                .retain(|node| ai.entities.contains(&node.entity));
        }
        let item =
            json!({"app":m.id,"actions":actions,"records":records,"intelligence":intelligence});
        if context
            .iter()
            .map(|v: &Value| v.to_string().len())
            .sum::<usize>()
            + item.to_string().len()
            > 32768
        {
            break;
        }
        context.push(item);
    }
    Ok(json!(context))
}
/// The entity a proposed save writes, if the package still offers that save to planning and the actor may run it.
fn target<'m>(m: &'m Manifest, c: &AppChange, h: &RequestContext) -> Result<&'m Entity> {
    let action = m
        .actions
        .iter()
        .find(|a| a.name == c.action && a.handler == "save")
        .ok_or(bad("Planner supports managed save actions only"))?;
    authorize_planned_action(m, action, h)?;
    m.entities
        .iter()
        .find(|e| Some(&e.name) == action.entity.as_ref())
        .ok_or(bad("Unknown app entity"))
}
/// The record a proposed save names and the fields it wants.
fn proposed(c: &AppChange) -> Result<(Value, records::RecordMeta, String)> {
    let args: Value =
        serde_json::from_str(&c.arguments_json).map_err(|_| bad("Invalid app arguments JSON"))?;
    let meta = records::RecordMeta::of(&args);
    let id = meta
        .id
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 100)
        .ok_or(bad("App record ID required"))?
        .to_owned();
    Ok((args, meta, id))
}
/// Binds a proposed save to the installed package and to the record version it started from, after checking its
/// shape and rights. An older version named in the arguments is kept: the change since then is merged on apply.
/// A record that exists is only saved from a version the proposal names; the current one is never assumed.
pub async fn bind_change(
    a: &Platform,
    t: &str,
    c: &mut AppChange,
    h: &RequestContext,
) -> Result<()> {
    // The starting version is the server's statement; a model cannot supply it.
    c.base = None;
    if c.arguments_json.len() > 32768 {
        return Err(bad("App change too large"));
    }
    let row = sqlx::query!(
        "SELECT manifest,revision FROM app_packages WHERE tenant=$1 AND id=$2 AND active",
        t,
        c.app
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(bad("Unknown active app in proposal"))?;
    let m: Manifest =
        serde_json::from_value(row.manifest.clone()).map_err(|_| bad("Invalid app package"))?;
    let e = target(&m, c, h)?;
    let (mut args, meta, id) = proposed(c)?;
    field_values::validate(e, &meta.fields)?;
    let (current, saved) = managed_data::readable(a, t, &m, e, &id).await?;
    let started = match meta.revision {
        _ if current == 0 => 0,
        Some(revision) if (1..=current).contains(&revision) => revision,
        _ => {
            return Err(bad(format!(
                "The {} record {id} is at revision {current}; read it before proposing a change",
                e.name
            )));
        }
    };
    let base = if started == current {
        saved
    } else {
        record_merge::version(a, t, &m, e, &id, started)
            .await?
            .ok_or(Error::revision(
                current,
                "App record changed while the proposal was prepared; ask again",
            ))?
    };
    let mut fields = meta.fields;
    // The reviewed proposal already shows protected parts as the person saved them.
    a.rules.keep_protected(&m, &base, &mut fields);
    a.rules.check(&m, e, &fields)?;
    let revision = started;
    veyndo_core::document::merge(&mut args, ExpectedRecord { revision, fields })?;
    c.arguments_json = args.to_string();
    c.expected_app_revision = row.revision;
    c.base = (started > 0).then_some(base);
    Ok(())
}
/// The package a proposal was planned against, share-locked; a replaced package needs a new proposal.
async fn planned_package(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    c: &AppChange,
) -> Result<Manifest> {
    let row = sqlx::query!(
        "SELECT manifest,revision FROM app_packages WHERE tenant=$1 AND id=$2 AND active FOR SHARE",
        t,
        c.app
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(conflict("App is not active"))?;
    if row.revision != c.expected_app_revision {
        return Err(conflict("App changed since proposal"));
    }
    serde_json::from_value(row.manifest).map_err(|_| bad("Invalid app package"))
}
/// Applies an approved proposal through the ordinary managed save, if the package is unchanged. A record a person
/// changed since is merged; places both sides changed need the person's decision before anything is written.
pub async fn apply_change(
    rules: &dyn RecordRules,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    c: &AppChange,
    h: &RequestContext,
    decided: Option<&Decided>,
) -> Result<Met> {
    let m = planned_package(tx, t, c).await?;
    let e = target(&m, c, h)?;
    let (met, args, _) = merged(rules, tx, t, (&m, e), c, decided).await?;
    if met.open {
        return Err(Error::merge(vec![met]));
    }
    managed_data::save_tx(rules, tx, t, &m, e, &args).await?;
    Ok(met)
}
/// Shows how a proposal meets the record now without writing, and the change to run once nothing is open: bound
/// to the version it was merged into.
pub async fn review_change(
    a: &Platform,
    t: &str,
    c: &AppChange,
    h: &RequestContext,
    decided: Option<&Decided>,
) -> Result<(AppChange, Met)> {
    let mut tx = a.db.begin().await?;
    let m = planned_package(&mut tx, t, c).await?;
    let e = target(&m, c, h)?;
    let (met, args, now) = merged(a.rules, &mut tx, t, (&m, e), c, decided).await?;
    tx.rollback().await?;
    let mut change = c.clone();
    if met.revision != met.started {
        change.arguments_json = args.to_string();
        change.base = Some(now);
    }
    Ok((change, met))
}
async fn merged(
    rules: &dyn RecordRules,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    (m, e): (&Manifest, &Entity),
    c: &AppChange,
    decided: Option<&Decided>,
) -> Result<(Met, Value, Value)> {
    let (mut args, meta, id) = proposed(c)?;
    let change = Proposed {
        id: &id,
        revision: meta.revision.unwrap_or(0),
        fields: &meta.fields,
        base: c.base.as_ref(),
    };
    let (met, now) = record_merge::merge(rules, tx, t, (m, e), &change, decided).await?;
    if met.revision != met.started {
        let (revision, fields) = (met.revision, met.document.clone());
        veyndo_core::document::merge(&mut args, ExpectedRecord { revision, fields })?;
    }
    Ok((met, args, now))
}

/// The managed-save models of the selected apps that the actor may write, for a planner.
pub async fn contracts(a: &Platform, t: &str, h: &RequestContext, ids: &[String]) -> Result<Value> {
    if ids.is_empty() {
        return Ok(json!([]));
    }
    permit(h, "apps.read")?;
    if ids.len() > 12 || ids.iter().any(|id| !identifier(id)) {
        return Err(bad("App contract selection exceeds the planning limit"));
    }
    let rows = sqlx::query!(
        "SELECT manifest,revision FROM app_packages WHERE tenant=$1 AND id=ANY($2) AND active ORDER BY id",
        t,
        ids
    )
    .fetch_all(&a.db)
    .await?;
    let mut result = Vec::new();
    for row in rows {
        let m: Manifest =
            serde_json::from_value(row.manifest.clone()).map_err(|_| bad("Invalid app package"))?;
        for action in m.actions.iter().filter(|action| action.handler == "save") {
            if authorize_planned_action(&m, action, h).is_err() {
                continue;
            }
            let e = m
                .entities
                .iter()
                .find(|e| Some(&e.name) == action.entity.as_ref())
                .ok_or(bad("Unknown app entity"))?;
            if core_extensions::access(e, h, true).is_err() {
                continue;
            }
            let entry = json!({"app":m.id,"version":m.version,"revision":row.revision,"action":action.name,"inputSchema":action.input_schema,"entity":e.name,"fields":e.fields,"nestedFormat":a.rules.planning_format(&m)});
            if json!(result).to_string().len() + entry.to_string().len() > 32768 {
                return Err(bad(
                    "App contracts exceed the planning context; select fewer apps",
                ));
            }
            result.push(entry);
        }
    }
    Ok(json!(result))
}
