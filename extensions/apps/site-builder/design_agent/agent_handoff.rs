//! Coding agents edit the same page schema through credential-free tasks and explicit native review.
use super::DesignRequest;
use crate::SiteHost;
use serde_json::Value;
use serde_json::json;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_identity::merchant;
use veyndo_shop::service::read_cache::settings;
pub(super) async fn export(
    site: &dyn SiteHost,
    h: &RequestContext,
    fields: &Value,
    v: &DesignRequest,
) -> Result<Value> {
    let a = site.core();
    let tenant = merchant(h)?;
    let registry = site.surfaces(h, true).await?;
    let elements: Vec<_> = registry["surfaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["surface"]["location"] == "storefront.block")
        .take(64)
        .map(|s| json!({"app":s["app"],"surface":s["surface"]["id"],"label":s["surface"]["label"],"version":s["version"]}))
        .collect();
    let (settings, _) = settings(a, &tenant, "default").await?;
    Ok(
        json!({"agent":v.agent,"task":format!("Edit this native Veyndo page in its private sandbox. Request: {}. Return the resultTemplate with content/theme edits only. Preserve all IDs, localized maps and product facts. Return sections with protected=true unchanged and in place; the server restores them otherwise. If selected is nonempty, return only that block in content.blocks and preserve the theme. Use only the supplied registered app elements. No HTML/CSS/JS, copied code, secrets, direct writes or publication. Submit the returned JSON for merchant review through merchant.site.propose; only explicit merchant.site.apply may save the approved proposal. Publishing remains a separate selected release.",v.instruction),"resultTemplate":{"id":v.id,"revision":v.revision,"instruction":v.instruction,"selected":v.selected,"summary":"","fields":fields},"schema":crate::planning_contract(),"elements":elements,"locales":settings.locales,"mainLocale":settings.main_locale,"mcpEndpoint":"/mcp","mcpConfig":site.agent_connection(&tenant)?,"credentials":"No credentials are exported. Configure your personal session locally; the Python bridge is optional client tooling only."}),
    )
}
pub(super) async fn propose(
    site: &dyn SiteHost,
    h: &RequestContext,
    (m, entity): (&Manifest, &Entity),
    fields: &Value,
    v: &DesignRequest,
    instruction: &str,
) -> Result<Value> {
    let next = v.fields.as_ref().ok_or(bad("Return page fields"))?;
    for (key, value) in next {
        if !["content", "theme"].contains(&key.as_str()) && fields.get(key) != Some(value) {
            return Err(bad("Coding agent may change only content and theme"));
        }
    }
    let summary = v
        .summary
        .as_deref()
        .filter(|s| !s.trim().is_empty() && s.len() <= 500)
        .ok_or(bad("Describe the proposed changes in 1..500 bytes"))?;
    let output = json!({"interpretation":summary,"variants":[{"summary":summary,"content_json":next.get("content").unwrap_or(&Value::Null).to_string(),"theme_json":next.get("theme").unwrap_or(&Value::Null).to_string()}]});
    let mut input = v.clone();
    input.style = Some(true);
    input.structure = Some(true);
    input.content = Some(true);
    super::proposals::prepare(
        site.core(),
        h,
        m,
        entity,
        fields,
        &input,
        super::proposals::ResultContext {
            instruction,
            output: &output,
            sources: &json!([]),
            model: "external-coding-agent",
            usage: &json!({}),
        },
    )
    .await
}
