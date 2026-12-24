//! MCP discovery applies current merchant permissions through the same capability owners as invocation.
use crate::{
    agent, agent_runs, assets, auth, business_packages, commerce, currencies, history, legal,
    marketing, operations, studio,
};
use veyndo_core::request_context::RequestContext;
use veyndo_intelligence::service::development::DEVELOP;
/// Principal admission is checked independently of project installation.
fn merchant(h: &RequestContext) -> veyndo_core::Result<String> {
    veyndo_identity::merchant(h)
}
pub(super) fn visible(h: &RequestContext, name: &str) -> bool {
    if let Some(admitted) = crate::agent_gateway::visible(h, name) {
        return admitted;
    }
    let n = &name;
    if name == "merchant.reports.read" {
        return merchant(h).is_ok() && studio::reports::visible(h);
    }
    if name.starts_with("merchant.scenario.") {
        return merchant(h).is_ok() && agent_runs::scenarios::visible(h);
    }
    if name == crate::project::RESOLVE
        || name == super::planner::INDEX
        || name.starts_with("merchant.apps.")
    {
        return merchant(h).is_ok() && auth::allowed(h, "apps.read");
    }
    if name.starts_with("merchant.agents.") {
        return agent_runs::controls::visible(h);
    }
    if name.starts_with("merchant.catalog.") {
        return merchant(h).is_ok() && commerce::catalog_intake::visible(h, name);
    }
    if n.starts_with("merchant.run.") {
        return merchant(h).is_ok()
            && agent::assistant_access(h).is_ok()
            && h.principal.app.is_none()
            && (*n != DEVELOP || auth::allowed(h, "developer.manage"));
    }
    if n.starts_with("merchant.app.") {
        return merchant(h).is_ok()
            && auth::allowed(h, "apps.read")
            && auth::allowed(h, "catalog.read")
            && (*n != "merchant.app.restore" || auth::allowed(h, "apps.manage"));
    }
    if n.starts_with("merchant.site.") {
        return merchant(h).is_ok()
            && auth::allowed(h, "channels.read")
            && auth::allowed(h, "channels.manage")
            && auth::allowed(h, "assistant.use");
    }
    if n.starts_with("studio.workspace.") {
        return merchant(h).is_ok() && h.principal.personal_session;
    }

    if auth::roles::schema(n).is_some() {
        return merchant(h).is_ok() && auth::allowed(h, "team.manage");
    }
    #[cfg(feature = "b2b")]
    if let Some(scope) = crate::b2b::permission(n) {
        return merchant(h).is_ok() && auth::allowed(h, scope);
    }
    if n.starts_with("pos.") {
        return merchant(h).is_ok() && auth::allowed(h, "pos.use");
    }
    if let Some(permission) = crate::modular_commerce::permission(n) {
        return merchant(h).is_ok() && auth::allowed(h, permission);
    }
    if let Some(permission) = business_packages::permission(n) {
        return merchant(h).is_ok() && auth::allowed(h, permission);
    }
    if let Some(permission) = crate::staging::tools::permission(n) {
        return merchant(h).is_ok() && auth::allowed(h, permission);
    }
    if let Some(permission) = currencies::permission(n) {
        return merchant(h).is_ok() && auth::permit(h, permission).is_ok();
    }
    if let Some(permission) = legal::permission(n) {
        return merchant(h).is_ok() && auth::permit(h, permission).is_ok();
    }
    if history::schema(n).is_some() {
        return merchant(h).is_ok() && history::visible(h, n);
    }
    if let Some(permission) = assets::media_permission(n) {
        return merchant(h).is_ok() && auth::permit(h, permission).is_ok();
    }
    if let Some(permission) = commerce::international_permission(n) {
        return merchant(h).is_ok() && auth::permit(h, permission).is_ok();
    }
    if n.starts_with("automation.") {
        return merchant(h).is_ok() && marketing::capability_visible(h, n);
    }
    if *n == "knowledge.autonomy.apply" || *n == "knowledge.autonomy.revert" {
        return auth::allowed(h, "knowledge.read")
            && auth::allowed(h, "catalog.write")
            && auth::allowed(h, "settings.write");
    }
    if *n == "knowledge.behavior.journey" {
        return merchant(h).is_ok() && auth::allowed(h, "customers.pii");
    }
    if n.starts_with("knowledge.") {
        return merchant(h).is_ok()
            && auth::permit(h, "knowledge.read").is_ok()
            && (!matches!(
                *n,
                "knowledge.claim.propose"
                    | "knowledge.claim.review"
                    | "knowledge.extract"
                    | "knowledge.source.create"
                    | "knowledge.source.edit"
                    | "knowledge.source.visibility"
                    | "knowledge.source.archive"
            ) || auth::permit(h, "knowledge.write").is_ok());
    }
    if *n == "merchant.grid.plan" {
        return merchant(h).is_ok() && operations::grid_visible(h);
    }
    if let Some(permission) = operations::permission(n) {
        return merchant(h).is_ok()
            && auth::permit(h, permission).is_ok()
            && operations::creation_visible(h, n)
            && (!operations::requires_pii(n) || auth::allowed(h, "customers.pii"));
    }
    if n.starts_with("merchant.custom.") {
        // Per-resource rights are checked by the operation; defining types is developer work.
        return merchant(h).is_ok()
            && (*n != "merchant.custom.type.save" || auth::permit(h, "developer.manage").is_ok());
    }
    if n.starts_with("developer.") {
        return merchant(h).is_ok()
            && auth::permit(
                h,
                if *n == "developer.builds" {
                    "developer.read"
                } else {
                    "developer.manage"
                },
            )
            .is_ok();
    }
    if ["merchant.plan", "merchant.apply"].contains(n) {
        return merchant(h).is_ok()
            && agent::assistant_access(h).is_ok()
            && (*n != "merchant.apply" || auth::allowed(h, "catalog.write"));
    }
    !(n.starts_with("merchant.") || n.starts_with("knowledge."))
        || merchant(h).is_ok() && (*n != "merchant.apply" || auth::permit(h, "catalog").is_ok())
}
