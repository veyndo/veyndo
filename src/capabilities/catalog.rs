//! Shared catalogue composes native capabilities and cognitive contracts without duplicating authorization.
mod core_catalog;
pub(super) fn definitions() -> Vec<(&'static str, &'static str)> {
    let mut all = core_catalog::CORE.to_vec();
    all.push((
        "merchant.media.caption",
        "Prepare a localized image caption and alt text for explicit editor review",
    ));
    all.extend(crate::agent_runs::CAPABILITIES.iter().copied());
    all.extend(crate::agent_runs::scenarios::capabilities());
    all.extend(crate::apps::discovery::CAPABILITIES.iter().copied());
    all.extend(crate::agent_runs::controls::CAPABILITIES.iter().copied());
    all.extend(COGNITIVE.iter().copied());
    all.extend(crate::payments::CAPABILITIES.iter().copied());
    all.extend(crate::agent_gateway::CAPABILITIES.iter().copied());
    all.extend([
        (
            "merchant.app.history",
            "Read current-permission projected app record versions",
        ),
        (
            "merchant.app.restore",
            "Approve a revision-bound app record restoration",
        ),
    ]);
    all.extend([
        (
            "merchant.site.task",
            "Export a credential-free native shop design task",
        ),
        (
            "merchant.site.propose",
            "Validate a coding-agent page result for explicit review",
        ),
        (
            "merchant.site.plan",
            "Prepare revision-bound visual shop alternatives",
        ),
        (
            "merchant.site.apply",
            "Approve a scoped shop-design proposal in staging",
        ),
        (
            "merchant.site.edit",
            "Prepare typed page edit commands (sections, cinematic elements, scroll scenes) for tracked review in the designer",
        ),
        (
            "merchant.site.commands",
            "Apply typed page edit commands (including cinematic elements and scroll scenes) to a private sandbox draft",
        ),
    ]);
    all.extend([
        (
            "merchant.reports.read",
            "Read bounded sales, channel and consent-aware traffic reports",
        ),
        (
            "studio.workspace.work.read",
            "Read bounded actionable work from current authorized shop data",
        ),
        (
            "studio.workspace.read",
            "Read the current personal Studio workspace",
        ),
        (
            "studio.workspace.save",
            "Revise the current personal Studio workspace",
        ),
    ]);
    all.extend(veyndo_studio::http::saved_views::OPERATIONS);
    all.extend(crate::business_packages::OPERATIONS);
    all.extend(crate::staging::tools::OPERATIONS);
    all.extend(crate::operations::CREATION_CAPABILITIES.iter().copied());
    all.extend(
        crate::commerce::catalog_intake::CAPABILITIES
            .iter()
            .copied(),
    );
    #[cfg(feature = "pos")]
    all.extend(crate::pos::CAPABILITIES.iter().copied());
    #[cfg(feature = "b2b")]
    all.extend(crate::b2b::CAPABILITIES.iter().copied());
    all.extend(crate::marketing::HISTORY_CAPABILITIES.iter().copied());
    all.push(crate::marketing::DRAFT_CAPABILITY);
    all.extend(crate::modular_commerce::CAPABILITIES.iter().copied());
    all.extend(super::planner::CAPABILITIES.iter().copied());
    all
}
const COGNITIVE: &[(&str, &str)] = &[
    (
        "merchant.grid.plan",
        "Plan read-only native list filters; review criteria before applying",
    ),
    (
        "merchant.customer.lookup",
        "Search existing customers by name, email or number",
    ),
    ("team.roles", "Read current tenant role definitions"),
    ("team.role.save", "Revise tenant role grants"),
    ("team.role.dependencies", "Inspect role dependencies"),
    ("team.role.delete", "Remove an unused custom role"),
    (
        "knowledge.behavior",
        "Read consent-bound traffic, browser, destination and product knowledge projections",
    ),
    (
        "knowledge.behavior.journey",
        "Read a private bounded customer or guest journey with PII permission",
    ),
    (
        "knowledge.goals",
        "List the shop's goals with their limits, deadline and what their kernel budget has left",
    ),
    (
        "knowledge.goal.create",
        "State a goal with limits, a budget and a deadline; experiments of the goal run within them",
    ),
    (
        "knowledge.goal.close",
        "Close a goal: its running experiments stop and its budget ends",
    ),
    (
        "knowledge.experiments",
        "List immutable preregistered controlled experiments",
    ),
    (
        "knowledge.experiment.create",
        "Register a bounded consent-required fixed-horizon experiment",
    ),
    (
        "knowledge.experiment.start",
        "Approve starting a registered channel experiment",
    ),
    (
        "knowledge.experiment.stop",
        "Stop early; invalidate causal final readout",
    ),
    (
        "knowledge.experiment.finish",
        "Close enrollment after the preregistered horizon",
    ),
    (
        "knowledge.experiment.suggest",
        "Name the counted signal another layout could change, with earlier results, and prefill an experiment for it, or say that nothing fits; saves nothing",
    ),
    (
        "knowledge.experiment.publish",
        "Publish the proved layout of a goal's experiment within its budget; the state before is kept and restored if a limit breaks",
    ),
    (
        "knowledge.experiment.report",
        "Read an experiment's result: improved, taken back or not provable, with sample size, interval, limits and assumptions",
    ),
    (
        "catalog.facts",
        "Verify short-lived channel-scoped native product facts",
    ),
    (
        "knowledge.autonomy.apply",
        "Apply a price-only proposal within explicit current merchant policy and daily budget",
    ),
    (
        "knowledge.autonomy.revert",
        "Take back what agents changed: today's automatic price changes to the day's baseline, or with taskId the released extension a run built",
    ),
    (
        "knowledge.autonomy.status",
        "Read the price autopilot level, daily limits and today's use",
    ),
    ("knowledge.claims", "Read source-bound product evidence"),
    (
        "knowledge.claim.propose",
        "Persist an unconfirmed source-quoted claim",
    ),
    (
        "knowledge.claim.review",
        "Revision-bound review of a source claim",
    ),
    (
        "knowledge.extract",
        "Extract reviewable candidates from an existing source",
    ),
    (
        "knowledge.compile",
        "Compile exact confirmed public claims; reject invented statements",
    ),
];
