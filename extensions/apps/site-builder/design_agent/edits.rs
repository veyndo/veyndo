//! Typed page commands as an operation: the designer agent turns an instruction plus selection into commands for tracked review, and external agents apply commands to the private sandbox draft with revision CAS. Model output is untrusted; every command is checked like a manual edit. Neither path publishes.
use super::DesignRequest;
use crate::SiteHost;
use crate::commands;
use axum::http::StatusCode;
use serde_json::Value;
use serde_json::json;
use veyndo_app_model::Entity;
use veyndo_app_platform::domain::field_values;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::admission::reserve_ai_attempt;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::lease::Lease;
use veyndo_identity::merchant;
use veyndo_intelligence::domain::explanation::{self, EditReason};
use veyndo_shop::service::language::language_context;
use veyndo_shop::service::read_cache::settings;

const EDIT_PROMPT: &str = include_str!("../prompts/site-edit.v1.txt");
/// At most this many changes are proposed in one agent turn.
const MAX_CHANGES: usize = 20;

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
) -> Result<Value> {
    let tenant = merchant(h)?;
    let list = v
        .commands
        .as_ref()
        .filter(|l| (1..=commands::MAX_COMMANDS).contains(&l.len()))
        .ok_or(bad("Send 1..40 page commands"))?;
    let enabled = languages(site, &tenant).await?;
    let mut next = fields.clone();
    let applied = commands::apply_all(&mut next, list, Some(&enabled))
        .map_err(|(index, r)| refusal(index, &r))?;
    let next = checked(entity, next)?;
    // The page owner's save repeats tenant ownership checks and the record CAS on `revision`.
    let saved = site
        .save_page(h, &json!({"id":v.id,"revision":v.revision,"fields":next}))
        .await?;
    Ok(json!({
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
    let enabled = languages(site, &tenant).await?;
    let editing = v
        .language
        .clone()
        .filter(|l| enabled.contains(l))
        .or_else(|| enabled.first().cloned())
        .unwrap_or_default();
    let registry = site.surfaces(h, true).await?;
    let elements = registry["surfaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["surface"]["location"] == "storefront.block")
        .take(64)
        .map(|s| json!({"app":s["app"],"surface":s["surface"]["id"],"label":s["surface"]["label"]}))
        .collect::<Vec<_>>();
    let schema = json!({"type":"object","additionalProperties":false,"required":["summary","changes"],"properties":{
        "summary":{"type":"string","maxLength":500},
        "changes":{"type":"array","maxItems":MAX_CHANGES,"items":{"type":"object","additionalProperties":false,"required":["command","reason"],"properties":{
            "command":commands::model_schema(),
            "reason":{"type":"string","maxLength":300}}}}}});
    let prompt = format!(
        "Instruction: {instruction}\nSelected sections (in order): {selection:?}. Viewport breakpoint: {breakpoint}. Editing language: {editing}. Enabled content languages: {enabled:?}. Current page fields: {fields}. Registered app elements: {elements:?}. Page block contract: {}. Command schema (each change's command is one of these): {}. Reply in {}.",
        crate::planning_contract(),
        commands::schema(),
        language_context(a, h).await?.0
    );
    reserve_ai_attempt(a, &tenant).await?;
    let models = site.models();
    let _slot = models.slots.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Design model busy; retry shortly".into(),
        )
    })?;
    let _lease = Lease::acquire(a, &tenant, "model", 2).await?;
    let output = models
        .inference
        .structured(None, EDIT_PROMPT, &prompt, &schema)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_GATEWAY,
                "Design provider unavailable; your page is unchanged".into(),
            )
        })?;
    let proposed = output.value["changes"]
        .as_array()
        .filter(|c| c.len() <= MAX_CHANGES)
        .ok_or(bad("Design provider returned no valid changes"))?;
    let mut next = fields.clone();
    let (mut changes, mut refused, mut reasons) = (vec![], vec![], vec![]);
    for (index, change) in proposed.iter().enumerate() {
        let reason = change["reason"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(300)
            .collect::<String>();
        // Untrusted text: parse, then check against the page as it stands after the accepted ones.
        // A model may return the command as an object or as JSON text.
        let raw = match &change["command"] {
            Value::String(text) => command_value(text),
            Value::Object(_) => Some(change["command"].clone()),
            _ => None,
        };
        let parsed = raw
            .map(|value| commands::for_operation(&value, &editing))
            .ok_or_else(|| commands::Refusal {
                code: "invalidValue",
                field: "command".into(),
            })
            .and_then(|value| {
                let command = commands::parse(&value)?;
                let mut candidate = next.clone();
                let inverse = commands::apply(&mut candidate, &command, Some(&enabled))?;
                Ok((value, command, inverse, candidate))
            });
        match parsed {
            Ok((value, command, inverse, candidate)) => {
                next = candidate;
                let target = command.target();
                let outside = !selection.is_empty()
                    && !selection.contains(&target)
                    && !target.starts_with("theme.")
                    && !command.structural();
                reasons.push((target.clone(), reason.clone()));
                changes.push(json!({"id":format!("change_{}",changes.len()+1),"target":target,"command":value,"inverse":inverse,"reason":reason,"outsideSelection":outside}));
            }
            Err(r) => refused.push(json!({"index":index,"code":r.code,"field":r.field})),
        }
    }
    // The accepted commands together must still form a valid page of this shop.
    let checked = checked(entity, next)?;
    let mut validation = a.db.begin().await?;
    crate::validate_owned(
        &mut validation,
        &tenant,
        &checked,
        v.id.as_str().unwrap_or_default(),
    )
    .await?;
    validation.rollback().await?;
    let reasons_ref = reasons
        .iter()
        .map(|(target, reason)| EditReason { target, reason })
        .collect::<Vec<_>>();
    let explanation = explanation::edits(
        &json!(instruction),
        v.id.as_str().unwrap_or_default(),
        v.revision.as_i64().unwrap_or_default(),
        &output.model,
        &output.value,
        &reasons_ref,
    );
    Ok(json!({
        "summary": output.value["summary"].as_str().unwrap_or("").chars().take(500).collect::<String>(),
        "revision": v.revision,
        "changes": changes,
        "refused": refused,
        "explanation": explanation,
        "model": output.model,
        "untrusted": true,
        "approvalRequired": true
    }))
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
