//! CLI adapter for the same program compiler and execution cursor used by native operation dispatch.
use super::{Failure, Outcome, Run, Value, hash, json, sandbox};
use crate::failure::Exit;

const CATALOG: &str = include_str!("../../../../extensions/sdk/generated/operations.json");
pub(super) fn catalog() -> Outcome<Value> {
    serde_json::from_str(CATALOG)
        .map_err(|_| Failure::invalid("Invalid embedded operation registry"))
}

pub(super) fn doctor(run: &Run) -> Outcome<Value> {
    let graph = catalog()?;
    let ops = graph["operations"]
        .as_array()
        .ok_or_else(|| Failure::invalid("Missing operations"))?;
    let typed = ops
        .iter()
        .filter(|o| {
            o["outputSchema"]["properties"]
                .as_object()
                .is_some_and(|p| !p.is_empty())
        })
        .count();
    let mut edges = 0;
    let mut covered = 0;
    for op in ops {
        for name in op["facts"]["requires"].as_array().into_iter().flatten() {
            edges += 1;
            let source = ops
                .iter()
                .find(|o| o["name"] == *name)
                .ok_or_else(|| Failure::invalid("Dangling prerequisite"))?;
            if source["outputSchema"]["properties"]
                .as_object()
                .is_some_and(|p| !p.is_empty())
            {
                covered += 1
            }
        }
    }
    Ok(
        json!({"operations":ops.len(),"declaredOutputs":typed,"edges":edges,"typedSources":covered,
        "registry":hash(&graph),"shopSelected":run.context.shop.is_some(),
        "credentialConfigured":run.context.credential.is_some(),"onlineChecked":false}),
    )
}

pub(super) async fn execute(run: &Run, document: Value, approve: Option<String>) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    let scope = document["scope"]
        .as_str()
        .filter(|s| !s.is_empty() && *s != shop)
        .ok_or_else(|| Failure::invalid("Expected private sandbox scope"))?;
    sandbox::known(run, scope).await?;
    let client = run.context.client_for(scope)?;
    let plan = client
        .mcp()
        .call_raw("merchant.operations.compile", json!({"program":document}))
        .await?;
    if plan["scope"] != scope || !plan["digest"].is_string() {
        return Err(Failure::invalid("Invalid program receipt"));
    }
    let review = hash(&json!({"server":run.context.server,"shop":shop,"digest":plan["digest"]}));
    if approve.is_none() {
        return Ok(
            json!({"shop":shop,"server":run.context.server,"program":plan,"reviewDigest":review}),
        );
    }
    if approve.as_deref() != Some(&review) || plan["sandboxEligible"] != true {
        return Err(Failure::new(
            Exit::Conflict,
            "Ineligible or changed program",
        ));
    }
    client
        .mcp()
        .call_raw(
            "merchant.operations.simulate",
            json!({"program":document,"digest":plan["digest"],"approve":true}),
        )
        .await
        .map_err(|_| {
            Failure::new(
                Exit::Failure,
                "Simulation failed or uncertain. Reconcile in the sandbox before repeating",
            )
        })
}
