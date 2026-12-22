//! Typed page commands as an operation: the designer agent turns an instruction plus selection into commands for tracked review, and external agents apply commands to the private sandbox draft with revision CAS. Model output is untrusted; every command is checked like a manual edit. Neither path publishes.
use super::{DesignRequest, Writer};
use crate::SiteHost;
use crate::commands;
use crate::protection;
use axum::http::StatusCode;
use serde_json::Value;
use serde_json::json;
use veyndo_app_model::Entity;
use veyndo_app_platform::domain::field_values;
use veyndo_app_platform::domain::planning::AppChange;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::admission::reserve_ai_attempt;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::lease::Lease;
use veyndo_core::uid;
use veyndo_identity::merchant;
use veyndo_intelligence::domain::explanation::{self, EditReason};
use veyndo_shop::service::language::language_context;
use veyndo_shop::service::read_cache::settings;
use veyndo_studio::domain::proposal::Proposal;
use veyndo_studio::domain::simulation::unreplayed;

const EDIT_PROMPT: &str = include_str!("../prompts/site-edit.v2.txt");
/// At most this many changes are proposed in one agent turn.
const MAX_CHANGES: usize = 20;
/// Creating a complete page may take more commands.
const MAX_CREATE: usize = 32;

/// The enabled content languages of the shop, which every localized command must use.
async fn languages(site: &dyn SiteHost, tenant: &str) -> Result<Vec<String>> {
    Ok(settings(site.core(), tenant, "default")
        .await?
        .0
        .locales
        .clone())
}
fn refusal(index: usize, r: &commands::Refusal) -> Error {
    bad(format!("commands[{index}]: {} {}", r.code, r.field))
}
/// The full page contract after commands: the same normalization and validation as a direct save.
fn checked(entity: &Entity, fields: Value) -> Result<Value> {
    let next = crate::normalize(&fields)?;
    crate::validate("pages", &next)?;
    field_values::validate(entity, &next)?;
    Ok(next)
}

/// Reads one model-written command: whitespace, a Markdown fence or a second JSON string layer are
/// presentation, not content, and are removed; the result is still parsed and checked like any command.
fn command_value(text: &str) -> Option<Value> {
    let text = text.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|t| t.strip_suffix("```"))
        .unwrap_or(text)
        .trim();
    match serde_json::from_str::<Value>(text).ok()? {
        Value::String(inner) => serde_json::from_str(&inner).ok(),
        value => Some(value),
    }
}

/// Applies commands to the saved sandbox draft at the expected revision and saves it through the page owner.
pub(super) async fn apply(
    site: &dyn SiteHost,
    h: &RequestContext,
    entity: &Entity,
    fields: &Value,
    v: &DesignRequest,
    writer: Writer,
) -> Result<Value> {
    let tenant = merchant(h)?;
    let list = v
        .commands
        .as_ref()
        .filter(|l| (1..=commands::MAX_COMMANDS).contains(&l.len()))
        .ok_or(bad("Send 1..40 page commands"))?;
    let enabled = languages(site, &tenant).await?;
    let mut next = fields.clone();
    // A person edits every section; an external agent works around the protected ones like the designer's model.
    let guard = match writer {
        Writer::Person => |_: &Value, _: &commands::Command, _: &Value| Ok(()),
        Writer::Agent => protection::admits,
    };
    let applied = commands::apply_all(&mut next, list, Some(&enabled), guard)
        .map_err(|(index, r)| refusal(index, &r))?;
    let next = checked(entity, next)?;
    // The page owner's save repeats tenant ownership checks and the record CAS on `revision`.
    let saved = site
        .save_page(h, &json!({"id":v.id,"revision":v.revision,"fields":next}))
        .await?;
    // Applying commands for a stored agent edit also records the merchant's decision on it.
    let decided = if v.task_id.is_some() {
        Some(decide(site.core(), h, v).await?)
    } else {
        None
    };
    Ok(json!({
        "decided": decided,
        "id": saved["id"],
        "revision": saved["revision"],
        "fields": saved["fields"],
        "applied": applied.iter().map(|a| json!({"target":a.command.target(),"inverse":a.inverse})).collect::<Vec<_>>(),
        "inverse": applied.iter().rev().map(|a| a.inverse.clone()).collect::<Vec<_>>(),
        "published": false
    }))
}

/// Asks the central model for typed commands that carry out one instruction on the selection; returns them for tracked review.
pub(super) async fn propose(
    site: &dyn SiteHost,
    h: &RequestContext,
    entity: &Entity,
    fields: &Value,
    v: &DesignRequest,
    instruction: &str,
) -> Result<Value> {
    let a = site.core();
    let tenant = merchant(h)?;
    let (selection, breakpoint) = scope(fields, v)?;
    let enabled = languages(site, &tenant).await?;
    let editing = v
        .language
        .clone()
        .filter(|l| enabled.contains(l))
        .or_else(|| enabled.first().cloned())
        .unwrap_or_default();
    let elements = app_elements(site, h).await?;
    let create = v.mode.as_deref() == Some("create");
    let variants = v.variants.unwrap_or(1);
    if !(1..=3).contains(&variants) {
        return Err(bad("Ask for one to three variants"));
    }
    let limit = if create { MAX_CREATE } else { MAX_CHANGES };
    let (products, media) = shop_material(site, h, &tenant, fields).await?;
    let main = enabled.first().cloned().unwrap_or_default();
    let prompt = format!(
        "Mode: {}. Variants: {variants}. Instruction: {instruction}\nSelected sections (in order): {selection:?}. Viewport breakpoint: {breakpoint}. Editing language: {editing}. Shop main language: {main}. Enabled content languages: {enabled:?}. Protected sections (never change, move or remove them; put nothing above a protected opening section): {:?}. Current page fields: {fields}. Shop products (use only these IDs and only these images; never invent image paths): {}. Registered app elements: {elements:?}. Page block contract: {}. Command schema (each change's command is one of these): {}. Reply in {}.",
        if create {
            "create a complete page"
        } else {
            "edit"
        },
        protection::protected(fields),
        json!(products),
        crate::planning_contract(),
        commands::model_commands(),
        language_context(a, h).await?.0
    );
    let (output, model) = ask_model(site, &tenant, &prompt, &plan_schema(limit, variants)).await?;
    let plans = if variants > 1 {
        output["alternatives"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    } else {
        vec![output.clone()]
    };
    if plans.is_empty() || plans.len() > 3 {
        return Err(bad("Design provider returned no valid changes"));
    }
    let context = Evaluation {
        media: &media,
        fields,
        entity,
        enabled: &enabled,
        editing: &editing,
        selection: &selection,
        limit,
    };
    let mut alternatives = vec![];
    for plan in &plans {
        let result = match context
            .evaluate(a, &tenant, v.id.as_str().unwrap_or_default(), plan)
            .await
        {
            Ok(result) => result,
            // One alternative that does not form a valid page is refused as a whole; others stay.
            Err(e) if variants > 1 => {
                alternatives.push(json!({"summary":"","changes":[],"refused":[{"index":0,"code":"invalidPage","field":e.1}]}));
                continue;
            }
            Err(e) => return Err(e),
        };
        alternatives.push(review(site, h, v, (instruction, &model, &context), plan, result).await?);
    }
    if alternatives
        .iter()
        .all(|a| a["changes"].as_array().is_none_or(Vec::is_empty))
        && variants > 1
    {
        return Err(bad(
            "No alternative forms a valid page; your page is unchanged",
        ));
    }
    let mut reply = if variants > 1 {
        json!({"alternatives": alternatives})
    } else {
        alternatives.remove(0)
    };
    veyndo_core::document::merge(
        &mut reply,
        json!({"revision": v.revision, "model": model, "untrusted": true, "approvalRequired": true}),
    )?;
    Ok(reply)
}

/// The selected sections (all on this page) and the viewport the edit is for.
fn scope<'v>(fields: &Value, v: &'v DesignRequest) -> Result<(Vec<String>, &'v str)> {
    let blocks = fields["content"]["blocks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let selection = v.selection.clone().unwrap_or_default();
    if selection.len() > 24
        || selection
            .iter()
            .any(|id| !blocks.iter().any(|b| b["id"] == id.as_str()))
    {
        return Err(bad("Select sections of this page"));
    }
    let breakpoint = v.breakpoint.as_deref().unwrap_or("base");
    if !["base", "tablet", "mobile"].contains(&breakpoint) {
        return Err(bad("Use the base, tablet or mobile breakpoint"));
    }
    Ok((selection, breakpoint))
}

/// Storefront elements of installed apps the agent may place.
async fn app_elements(site: &dyn SiteHost, h: &RequestContext) -> Result<Vec<Value>> {
    let registry = site.surfaces(h, true).await?;
    Ok(registry["surfaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["surface"]["location"] == "storefront.block")
        .take(64)
        .map(|s| json!({"app":s["app"],"surface":s["surface"]["id"],"label":s["surface"]["label"]}))
        .collect())
}

/// The reply format: one plan of typed commands with reasons, or `variants` alternative plans.
fn plan_schema(limit: usize, variants: usize) -> Value {
    let plan = json!({"type":"object","additionalProperties":false,"required":["summary","changes"],"properties":{
        "summary":{"type":"string","maxLength":500},
        "changes":{"type":"array","maxItems":limit,"items":{"type":"object","additionalProperties":false,"required":["command","reason"],"properties":{
            "command":commands::model_schema(),
            "reason":{"type":"string","maxLength":300}}}}}});
    if variants > 1 {
        json!({"type":"object","additionalProperties":false,"required":["alternatives"],"properties":{
            "alternatives":{"type":"array","minItems":variants,"maxItems":variants,"items":plan}}})
    } else {
        plan
    }
}

/// Real products (with their own descriptions and images) and the only images the agent may use:
/// product media, the shop's page images and images already on the page.
async fn shop_material(
    site: &dyn SiteHost,
    h: &RequestContext,
    tenant: &str,
    fields: &Value,
) -> Result<(Vec<Value>, Vec<String>)> {
    let catalogue = site
        .catalog(
            h,
            CatalogCriteria {
                limit: Some(24),
                ..Default::default()
            },
        )
        .await?;
    let products = catalogue["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .take(24)
        .map(|p| {
            // Product facts the agent may reuse (it never adds its own).
            let about = p["description"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(240)
                .collect::<String>();
            json!({"id":p["id"],"name":p["name"],"description":about,"images":product_images(p)})
        })
        .collect::<Vec<_>>();
    let mut media = products
        .iter()
        .flat_map(|p| p["images"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect::<Vec<_>>();
    media.extend(
        veyndo_catalog::store::page_media::list(site.core(), tenant, 200)
            .await?
            .into_iter()
            .map(|m| veyndo_catalog::service::page_media::url(&m.id)),
    );
    collect_images(fields, None, &mut media);
    Ok((products, media))
}

/// One bounded model call under the shop's AI budget, model slot and lease; returns the reply and the model name.
async fn ask_model(
    site: &dyn SiteHost,
    tenant: &str,
    prompt: &str,
    schema: &Value,
) -> Result<(Value, String)> {
    let a = site.core();
    reserve_ai_attempt(a, tenant).await?;
    let models = site.models();
    let _slot = models.slots.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Design model busy; retry shortly".into(),
        )
    })?;
    let _lease = Lease::acquire(a, tenant, "model", 2).await?;
    let output = models
        .inference
        .structured(None, EDIT_PROMPT, prompt, schema)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_GATEWAY,
                "Design provider unavailable; your page is unchanged".into(),
            )
        })?;
    Ok((output.value, output.model))
}

/// One checked plan for review: its explanation, and a stored review task when it changes anything.
async fn review(
    site: &dyn SiteHost,
    h: &RequestContext,
    v: &DesignRequest,
    (instruction, model, context): (&str, &str, &Evaluation<'_>),
    plan: &Value,
    mut result: Evaluated,
) -> Result<Value> {
    let reasons_ref = result
        .reasons
        .iter()
        .map(|(target, reason)| EditReason { target, reason })
        .collect::<Vec<_>>();
    let explanation = explanation::edits(
        &json!(instruction),
        v.id.as_str().unwrap_or_default(),
        v.revision.as_i64().unwrap_or_default(),
        model,
        plan,
        &reasons_ref,
    );
    let summary = plan["summary"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(500)
        .collect::<String>();
    let task = if result.changes.is_empty() {
        None
    } else {
        Some(
            persist(
                site.core(),
                h,
                v,
                Review {
                    instruction,
                    summary: &summary,
                    changes: &result.changes,
                    base: context.fields,
                    page: &result.page,
                    explanation: &explanation,
                    model,
                },
            )
            .await?,
        )
    };
    Ok(json!({
        "taskId": task,
        "summary": summary,
        "changes": std::mem::take(&mut result.changes),
        "refused": result.refused,
        "explanation": explanation,
    }))
}

/// What one model plan is checked against.
/// Public image addresses of one catalogue product.
fn product_images(p: &Value) -> Vec<Value> {
    p["media"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["url"].as_str())
        .take(4)
        .map(|u| json!(u))
        .collect()
}
/// Image addresses a value names (`image`, `poster`, `video`, sequence `frames`), wherever they sit.
fn collect_images(value: &Value, key: Option<&str>, out: &mut Vec<String>) {
    match value {
        Value::String(s) if matches!(key, Some("image" | "poster" | "video" | "frames")) => {
            out.push(s.clone())
        }
        Value::Array(items) => items.iter().for_each(|v| collect_images(v, key, out)),
        Value::Object(map) => map
            .iter()
            .for_each(|(k, v)| collect_images(v, Some(k.as_str()), out)),
        _ => {}
    }
}
struct Evaluation<'a> {
    /// Images that exist in this shop; any other image in a command is refused.
    media: &'a [String],
    fields: &'a Value,
    entity: &'a Entity,
    enabled: &'a [String],
    editing: &'a str,
    selection: &'a [String],
    limit: usize,
}
/// One checked plan: accepted changes with inverses, refusals, reasons and the resulting page.
struct Evaluated {
    changes: Vec<Value>,
    refused: Vec<Value>,
    reasons: Vec<(String, String)>,
    page: Value,
}
impl Evaluation<'_> {
    /// Parses and applies each untrusted command in order; refused ones are skipped; the result must be a valid page of this shop.
    async fn evaluate(
        &self,
        a: &veyndo_core::State,
        tenant: &str,
        id: &str,
        plan: &Value,
    ) -> Result<Evaluated> {
        let proposed = plan["changes"]
            .as_array()
            .filter(|c| c.len() <= self.limit)
            .ok_or(bad("Design provider returned no valid changes"))?;
        let mut next = self.fields.clone();
        let (mut changes, mut refused, mut reasons) = (vec![], vec![], vec![]);
        for (index, change) in proposed.iter().enumerate() {
            let reason = change["reason"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(300)
                .collect::<String>();
            // A model may return the command as an object or as JSON text.
            let raw = match &change["command"] {
                Value::String(text) => command_value(text),
                Value::Object(_) => Some(change["command"].clone()),
                _ => None,
            };
            let parsed = raw
                .map(|value| commands::for_operation(&value, self.editing))
                .ok_or_else(|| commands::Refusal {
                    code: "invalidValue",
                    field: "command".into(),
                })
                .and_then(|value| {
                    let mut used = vec![];
                    collect_images(&value, None, &mut used);
                    if used.iter().any(|u| !self.media.contains(u)) {
                        return Err(commands::Refusal {
                            code: "unknownMedia",
                            field: "image".into(),
                        });
                    }
                    let mut value = value;
                    if let Some(block) = value.get_mut("block") {
                        protection::unmark(block);
                    }
                    let command = commands::parse(&value)?;
                    let mut candidate = next.clone();
                    let inverse = commands::apply(&mut candidate, &command, Some(self.enabled))?;
                    protection::admits(&next, &command, &candidate)?;
                    Ok((value, command, inverse, candidate))
                });
            match parsed {
                Ok((value, command, inverse, candidate)) => {
                    next = candidate;
                    let target = command.target();
                    let outside = !self.selection.is_empty()
                        && !self.selection.contains(&target)
                        && !target.starts_with("theme.")
                        && !command.structural();
                    reasons.push((target.clone(), reason.clone()));
                    changes.push(json!({"id":format!("change_{}",changes.len()+1),"target":target,"command":value,"inverse":inverse,"reason":reason,"outsideSelection":outside}));
                }
                Err(r) => refused.push(json!({"index":index,"code":r.code,"field":r.field})),
            }
        }
        // The accepted commands together must still form a valid page of this shop.
        let page = checked(self.entity, next)?;
        let mut validation = a.db.begin().await?;
        crate::validate_owned(&mut validation, tenant, &page, id).await?;
        validation.rollback().await?;
        Ok(Evaluated {
            changes,
            refused,
            reasons,
            page,
        })
    }
}

/// What a stored review task records.
struct Review<'a> {
    instruction: &'a str,
    summary: &'a str,
    changes: &'a [Value],
    /// The page the changes started from and the page with all of them.
    base: &'a Value,
    page: &'a Value,
    explanation: &'a explanation::Explanation,
    model: &'a str,
}
/// Stores agent edits as a native review task: visible in the Studio proposal queue, resumable in the designer,
/// and approvable as a whole through `merchant.site.apply` (a revision-bound `save_page`).
async fn persist(
    a: &veyndo_core::State,
    h: &RequestContext,
    v: &DesignRequest,
    r: Review<'_>,
) -> Result<String> {
    let tenant = merchant(h)?;
    let package_revision: i64 = sqlx::query_scalar(
        "SELECT revision FROM app_packages WHERE tenant=$1 AND id='site_builder' AND active",
    )
    .bind(&tenant)
    .fetch_one(&a.db)
    .await?;
    let proposal = Proposal {
        navigation: None,
        operations: vec![],
        view: None,
        view_document: None,
        saved_view: None,
        summary: r.summary.to_string(),
        rationale: None,
        changes: vec![],
        experience: None,
        expected_experience_revision: None,
        translation: None,
        translation_products: None,
        app_action: Some(AppChange {
            app: "site_builder".into(),
            action: "save_page".into(),
            arguments_json: json!({"id":v.id,"revision":v.revision,"fields":r.page}).to_string(),
            expected_app_revision: package_revision,
            base: Some(r.base.clone()),
        }),
    };
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let simulation = unreplayed(&proposal, None, at);
    let id = uid();
    let evidence = json!({"source":"site.designer","kind":"commands","actor":h.principal.user,"instruction":r.instruction,
        "page":v.id,"revision":v.revision,"changes":r.changes,"proposal":proposal,"model":r.model,
        "simulation":simulation,"explanation":r.explanation,"promptId":"site-edit","applied":false});
    sqlx::query("INSERT INTO tasks(id,tenant,proposal) VALUES($1,$2,$3)")
        .bind(&id)
        .bind(&tenant)
        .bind(evidence)
        .execute(&a.db)
        .await?;
    Ok(id)
}

/// Records the merchant's per-change decision on a stored agent edit task and closes it; no page write.
pub(super) async fn decide(
    a: &veyndo_core::State,
    h: &RequestContext,
    v: &DesignRequest,
) -> Result<Value> {
    let tenant = merchant(h)?;
    let id = v
        .task_id
        .as_deref()
        .ok_or(bad("Agent edit task required"))?;
    let decision = v.decision.clone().unwrap_or(Value::Null);
    let ids = |key: &str| {
        decision[key]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(Value::as_str)
                    .take(100)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let (accepted, rejected) = (ids("accepted"), ids("rejected"));
    let updated = sqlx::query(
        "UPDATE tasks SET applied=true, proposal = proposal || jsonb_build_object('applied',true,'decision',$3::jsonb) \
         WHERE tenant=$1 AND id=$2 AND NOT applied AND proposal->>'source'='site.designer' AND proposal->>'kind'='commands' \
         AND proposal->>'actor' IS NOT DISTINCT FROM $4",
    )
    .bind(&tenant)
    .bind(id)
    .bind(json!({"accepted":accepted,"rejected":rejected,"by":h.principal.user}))
    .bind(h.principal.user.as_deref())
    .execute(&a.db)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(veyndo_core::conflict("This agent edit was already decided"));
    }
    Ok(json!({"taskId":id,"decided":true,"accepted":accepted.len(),"rejected":rejected.len()}))
}

#[cfg(test)]
mod tests {
    use super::command_value;
    use serde_json::json;

    #[test]
    fn model_formatting_is_removed_but_content_stays_untrusted() {
        let plain = json!({"op":"setText","target":"hero","language":"en-GB","value":"Hi"});
        for text in [
            plain.to_string(),
            format!("  {plain}\n"),
            format!("```json\n{plain}\n```"),
            serde_json::to_string(&plain.to_string()).unwrap(),
        ] {
            assert_eq!(command_value(&text), Some(plain.clone()), "{text}");
        }
        assert_eq!(command_value("<script>"), None);
        assert_eq!(command_value(""), None);
    }
}
