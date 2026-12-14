//! Submit reviewed goals and synthetic customer cohorts to the existing leased task worker.
use super::{Failure, Outcome, Run, Value, flow, hash, json, sandbox};
use crate::failure::Exit;
use serde::Deserialize;
use veyndo_sdk::tools::{MerchantRunCreateInput, MerchantScenarioCreateInput};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    version: u8,
    shop: String,
    sandbox: String,
    operation: String,
    arguments: Value,
    max_runs: usize,
}
fn prepare(document: Value, shop: &str, server: &str) -> Outcome<(Request, Value)> {
    let request: Request = serde_json::from_value(document.clone())
        .map_err(|_| Failure::invalid("Invalid task document"))?;
    let scenario = match request.operation.as_str() {
        "merchant.scenario.create" => true,
        "merchant.run.create" => false,
        _ => return Err(Failure::invalid("Expected a task or scenario creation")),
    };
    if request.version != 1
        || request.shop != shop
        || request.sandbox.trim().is_empty()
        || shop == request.sandbox
    {
        return Err(Failure::invalid("Invalid task scope or version"));
    }
    let registry = flow::catalog()?;
    let op = registry["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == request.operation))
        .ok_or_else(|| Failure::invalid("Missing task contract"))?;
    let args = &request.arguments;
    if scenario {
        serde_json::from_value::<MerchantScenarioCreateInput>(args.clone()).map(|_| ())
    } else {
        serde_json::from_value::<MerchantRunCreateInput>(args.clone()).map(|_| ())
    }
    .map_err(|_| Failure::invalid("Invalid native task input"))?;
    let count = if scenario {
        args["profiles"].as_array().map_or(0, Vec::len)
    } else {
        1
    };
    let id = args["requestId"].as_str().unwrap_or("");
    if count == 0
        || count > request.max_runs
        || request.max_runs > 6
        || id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || !args["inference"]["model"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    {
        return Err(Failure::invalid(
            "Require a request ID, explicit model and budget for 1 to 6 runs",
        ));
    }
    let digest = hash(&json!({"document":document,"server":server,"operation":op,"compiler":1}));
    let preview = json!({"shop":shop,"sandbox":request.sandbox,"server":server,"operation":request.operation,
        "requestId":id,"runs":count,"inference":args["inference"],"facts":op["facts"],"digest":digest,"submitted":false});
    Ok((request, preview))
}
fn ready(scope: &str, status: &Value) -> bool {
    status["sandbox"]["id"] == scope
        && status["ready"] == true
        && status["synthetic"] == true
        && status["checkout"]["simulatedPayment"] == true
        && status["blockers"] == json!([])
}
pub(super) async fn submit(run: &Run, document: Value, approve: Option<String>) -> Outcome<Value> {
    let (request, preview) = prepare(document, &run.context.require_shop()?, &run.context.server)?;
    let Some(approval) = approve else {
        return Ok(preview);
    };
    if approval != preview["digest"] {
        return Err(Failure::new(Exit::Conflict, "Task changed. Preview again"));
    }
    let client = run.context.client_for(&request.sandbox)?;
    sandbox::known(run, &request.sandbox).await?;
    let scenario = request.operation == "merchant.scenario.create";
    if scenario {
        let status = client
            .mcp()
            .call_raw("merchant.scenario.readiness", json!({}))
            .await?;
        if !ready(&request.sandbox, &status) {
            return Err(Failure::invalid("Synthetic checkout is not ready"));
        }
    }
    let data = client
        .mcp()
        .call_raw(&request.operation, request.arguments)
        .await
        .map_err(|_| {
            Failure::new(
                Exit::Failure,
                "Submission failed or uncertain. Reconcile the original request ID",
            )
        })?;
    let key = if scenario { "id" } else { "taskId" };
    let id = data[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Failure::invalid("Submission outcome uncertain"))?;
    if scenario
        && (data["id"] != preview["requestId"]
            || data["private"] != true
            || data["synthetic"] != true)
    {
        return Err(Failure::invalid("Unexpected scenario receipt"));
    }
    Ok(
        json!({"submitted":true,"id":id,"digest":approval,"scenario":scenario,"sandbox":request.sandbox}),
    )
}
pub(super) async fn status(run: &Run, scope: &str, id: &str, scenario: bool) -> Outcome<Value> {
    sandbox::known(run, scope).await?;
    let client = run.context.client_for(scope)?;
    let name = if scenario {
        "merchant.scenario.status"
    } else {
        "merchant.run.status"
    };
    let result = client.mcp().call_raw(name, json!({"id":id})).await?;
    let rows = if scenario {
        result["runs"]
            .as_array()
            .ok_or_else(|| Failure::invalid("Missing scenario members"))?
            .as_slice()
    } else {
        std::slice::from_ref(&result)
    };
    let states = rows
        .iter()
        .map(|r| {
            json!({"taskId":r["taskId"],"revision":r["revision"],"state":r["state"],
        "commerce":r["commerce"],"trialReport":if r["commerce"].is_object(){r["preview"].clone()}else{Value::Null},
        "approvalRequired":r["approvalRequired"],"configurationReview":r["configurationReview"]})
        })
        .collect::<Vec<_>>();
    Ok(json!({"sandbox":scope,"id":id,"scenario":scenario,"runs":states}))
}

fn check_preflight(report: &Value, expected: &str, approving: bool) -> Outcome<()> {
    let paths = report["paths"].as_u64().unwrap_or_default();
    let passed = report["passed"]
        .as_u64()
        .ok_or_else(|| Failure::invalid("Missing preflight results"))?;
    if report["businessDigest"] != expected
        || report["requireAll"] != true
        || !(1..=128).contains(&paths)
        || passed > paths
        || report["failed"] != paths - passed
        || report["admissible"] != (paths == passed)
        || report["allPassed"] != (paths == passed)
    {
        return Err(Failure::invalid("Inconsistent preflight results"));
    }
    if approving && passed != paths {
        return Err(Failure::new(
            Exit::Conflict,
            "A reachable choice misses the goal",
        ));
    }
    Ok(())
}

/// Preview first. An approval is valid for one server, shop, actor, sandbox, request and document.
pub(super) async fn queue(
    run: &Run,
    scope: &str,
    file: Value,
    request_id: &str,
    approve: Option<String>,
    preflight: Option<Value>,
) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    sandbox::known(run, scope).await?;
    let client = run.context.client_for(scope)?;
    let mut args = if file["format"] == 3 {
        json!({"requestId":request_id,"source":file})
    } else {
        json!({"requestId":request_id,"program":file})
    };
    let mut business_digest = None;
    if let Some(business) = preflight {
        if args["program"]["format"] != 5 {
            return Err(Failure::invalid("Preflight requires a mission"));
        }
        business_digest = Some(hash(&business));
        args["preflight"] = json!({"business":business,"requireAll":true});
    }
    let report = client
        .mcp()
        .call_raw("merchant.operations.run", args.clone())
        .await?;
    if args["program"]["format"] == 6
        && report["scope"] == scope
        && report["requestId"] == request_id
        && report["queued"] == false
        && report["derivation"].is_object()
        && report["derivation"]["selected"].is_null()
    {
        if approve.is_some() {
            return Err(Failure::new(
                Exit::Conflict,
                "Choose or revise the derivation first",
            ));
        }
        return Ok(json!({"server":run.context.server,"shop":shop,"preview":report}));
    }
    if report["scope"] != scope
        || report["requestId"] != request_id
        || report["queued"] != false
        || report["digest"].as_str().is_none_or(|d| d.len() != 64)
    {
        return Err(Failure::invalid("Mismatched run preview"));
    }
    if let Some(expected) = business_digest {
        check_preflight(&report["preflight"], &expected, approve.is_some())?;
    }
    let review = hash(
        &json!({"server":run.context.server,"shop":shop,"sandbox":scope,"requestId":request_id,"digest":report["digest"]}),
    );
    let Some(token) = approve else {
        return Ok(
            json!({"server":run.context.server,"shop":shop,"reviewDigest":review,"preview":report}),
        );
    };
    if token != review || report["storageReady"] != true {
        return Err(Failure::new(
            Exit::Conflict,
            "Run changed or private storage unavailable",
        ));
    }
    args["digest"] = report["digest"].clone();
    args["approve"] = json!(true);
    let response = client
        .mcp()
        .call_raw("merchant.operations.run", args)
        .await?;
    if !response["taskId"].is_string() {
        return Err(Failure::invalid(
            "Check run status using the original request ID",
        ));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preflight_needs_a_complete_matching_report_before_approval() {
        let mut v = json!({"requireAll":true,"businessDigest":"business","paths":3,"passed":2,"failed":1,"admissible":false,"allPassed":false});
        assert!(check_preflight(&v, "business", false).is_ok());
        assert!(check_preflight(&v, "business", true).is_err());
        v["passed"] = json!(3);
        v["failed"] = json!(0);
        v["admissible"] = json!(true);
        v["allPassed"] = json!(true);
        assert!(check_preflight(&v, "business", true).is_ok());
        assert!(check_preflight(&v, "different", true).is_err());
        v["paths"] = json!(0);
        assert!(check_preflight(&v, "business", true).is_err());
    }
    #[test]
    fn task_budget_scope_and_model_are_bound() {
        let doc: Value =
            serde_json::from_str(include_str!("../../examples/commerce/world.json")).unwrap();
        let (_, preview) = prepare(doc.clone(), "demo", "local").unwrap();
        assert_eq!(preview["runs"], 2);
        assert!(prepare(doc.clone(), "other", "local").is_err());
        let mut changed = doc.clone();
        changed["arguments"]["inference"]["model"] = json!("another");
        assert_ne!(
            prepare(changed, "demo", "local").unwrap().1["digest"],
            preview["digest"]
        );
        for key in [
            "/maxRuns",
            "/arguments/requestId",
            "/arguments/inference/model",
        ] {
            let mut bad = doc.clone();
            *bad.pointer_mut(key).unwrap() = if key == "/maxRuns" {
                json!(1)
            } else {
                json!("")
            };
            assert!(prepare(bad, "demo", "local").is_err())
        }
    }
    #[test]
    fn require_same_synthetic_shop_with_simulated_payment() {
        let mut status = json!({"sandbox":{"id":"a"},"ready":true,"synthetic":true,"checkout":{"simulatedPayment":true},"blockers":[]});
        assert!(ready("a", &status));
        assert!(!ready("b", &status));
        status["checkout"]["simulatedPayment"] = json!(false);
        assert!(!ready("a", &status));
    }
}
