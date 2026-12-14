//! An authenticated proposer hands a sealed review to a different merchant.
//! Rebuild inside the current sandbox and install the complete dependency graph
//! with the native installer in one transaction. This endpoint never upgrades.
use super::{
    BTreeMap, Catalogue, Context, Plan, RequestContext, Result, Value, bad, compile, digest, json,
    request,
};
use crate::{apps, auth, foundation::App};
use serde::Deserialize;
use veyndo_app_platform::{
    domain::consent,
    store::{locks, package_contracts, package_install, staging, tool_catalogue},
};
use veyndo_cognition::inference::settings;
use veyndo_core::{
    conflict,
    document::merge,
    store::{environments, history_context},
};

#[derive(Deserialize)]
struct Ticket {
    proposer: String,
    issued: i64,
}

fn independent(ticket: &Ticket, reviewer: &str, now: i64) -> bool {
    veyndo_kernel::verified_kernel::app_review_admissible(
        !ticket.proposer.is_empty() && !reviewer.is_empty() && ticket.proposer != reviewer,
        now >= ticket.issued,
        now.saturating_sub(ticket.issued).unsigned_abs(),
    )
}

fn handoff(plan: &mut Plan, actor: &str, ticket: Option<&str>) -> Result<bool> {
    let binding = format!("veyndo.extension.review/1:{}", plan.review);
    let now = chrono::Utc::now().timestamp();
    let mut reviewer = false;
    if plan.ready {
        if let Some(token) = ticket {
            let raw = settings::open(&binding, token)
                .map_err(|_| conflict("Extension review changed or is invalid"))?;
            let proof: Ticket =
                serde_json::from_str(&raw).map_err(|_| bad("Invalid review ticket"))?;
            reviewer = independent(&proof, actor, now);
            merge(&mut plan.report, json!({"issuedAt":proof.issued}))?;
        } else {
            let proof = json!({"proposer":actor,"issued":now});
            let token = settings::seal(&binding, &proof.to_string())
                .map_err(|_| bad("Configure platform secret storage for review handoff"))?;
            merge(&mut plan.report, json!({"ticket":token,"issuedAt":now}))?;
        }
    }
    merge(&mut plan.report, json!({"independentReviewer":reviewer}))?;
    Ok(reviewer)
}

pub(in crate::capabilities) async fn invoke(
    a: &App,
    h: &RequestContext,
    t: &str,
    source: &Value,
    input: &Value,
    install: bool,
) -> Result<Value> {
    auth::permit(h, "apps.read")?;
    auth::permit(h, "environments.read")?;
    let actor = h
        .principal
        .user
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or(bad("An identified proposer is required"))?;
    if h.principal.app.is_some() || install && !super::super::launch::allowed(h) {
        return Err(bad("A personal installation session is required"));
    }
    let req = request(source)?;
    let parent = environments::parent(a, t)
        .await?
        .filter(|p| p != t)
        .ok_or(bad("A private sandbox is required"))?;
    let mut tools = BTreeMap::new();
    if req.operations.iter().any(|op| op.starts_with("app.")) {
        for tool in tool_catalogue::app_tools_for(a, h, false).await? {
            if let Some(name) = tool.get("name").and_then(Value::as_str) {
                tools.insert(name.to_owned(), tool);
            }
        }
    }
    let mut tx = a.db.begin().await?;
    environments::owned_stage(&mut *tx, &parent, t).await?;
    let (shop, revision) =
        veyndo_shop::store::settings::scoped_locked(&mut tx, t, "default", &|_| Ok(())).await?;
    // The tenant fence is the same one acquired by the shared installation sequence.
    if install {
        locks::advisory(&mut tx, t, 543).await?;
    }
    let packages = staging::packages(&mut tx, t).await?;
    let registered = packages
        .iter()
        .map(|p| (p.id.clone(), p.manifest.clone()))
        .collect();
    let installed = packages
        .iter()
        .map(|p| json!([p.id, p.active, digest(&p.manifest)]))
        .collect::<Vec<_>>();
    let active: Catalogue = package_contracts::active(&mut *tx, t)
        .await?
        .into_iter()
        .collect();
    let ctx = Context {
        keys: &crate::runtime_config::get().publishers,
        active: &active,
        registered: &registered,
        target: json!({"scope":t,"parent":parent,"locale":shop.main_locale,"settingsRevision":revision,"catalogue":digest(&json!(installed))}),
        actor: Some(h),
        tools,
    };
    let mut plan = compile(source, &req, &ctx)?;
    let independent = handoff(&mut plan, actor, req.ticket.as_deref())?;
    if !install {
        return Ok(plan.report);
    }
    if !independent
        || !plan.ready
        || input.get("approve") != Some(&Value::Bool(true))
        || input.get("digest").and_then(Value::as_str) != Some(plan.review.as_str())
        || input.get("permissions") != plan.report.get("permissions")
    {
        return Err(conflict(
            "Request a fresh review by another merchant and approve the entire permission set",
        ));
    }
    history_context::context(&mut tx, h, "extension.review").await?;
    let platform = apps::service_limits::platform(a);
    let mut receipts = vec![];
    for id in &plan.order {
        let artifact = plan
            .artifacts
            .get(id)
            .ok_or(bad("Missing reviewed package"))?;
        let m = &artifact.manifest;
        consent::approved(
            h,
            m,
            &json!({"approve":true,"digest":veyndo_app_model::manifest::canonical_digest(m),"permissions":m.permissions}),
        )?;
        let receipt =
            package_install::install_new_tx(&platform, &mut tx, t, m, &artifact.contract).await?;
        receipts.push(json!({"app":id,"installation":receipt}));
    }
    let mut result =
        json!({"scope":t,"digest":plan.review,"installations":receipts,"published":false});
    if !req.targets.is_empty() {
        // Read back persisted contracts in this transaction. Never trust the candidate graph as evidence of installation.
        let current = package_contracts::active(&mut *tx, t)
            .await?
            .into_iter()
            .collect();
        let manifests = staging::packages(&mut tx, t)
            .await?
            .into_iter()
            .map(|p| (p.id, p.manifest))
            .collect();
        let fresh = Context {
            active: &current,
            registered: &manifests,
            ..ctx
        };
        let verified = compile(source, &req, &fresh)?;
        if !verified.satisfied || !verified.order.is_empty() {
            return Err(conflict(
                "Installed providers do not satisfy the original target",
            ));
        }
        merge(
            &mut result,
            json!({"satisfied":true,"providers":verified.report.pointer("/lock/providers")}),
        )?;
    }
    tx.commit().await?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{Ticket, independent};
    #[test]
    fn reviewer_identity_and_expiry_are_both_required() {
        let t = Ticket {
            proposer: "one".into(),
            issued: 100,
        };
        assert!(independent(&t, "two", 101));
        assert!(independent(&t, "two", 86500));
        assert!(!independent(&t, "", 101));
        assert!(!independent(&t, "one", 101));
        assert!(!independent(&t, "two", 99));
        assert!(!independent(&t, "two", 86501));
    }
}
