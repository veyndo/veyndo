//! Reviewed work lives in the studio component; these entries lend it the server's ports.
use crate::agent_host::Host;
use crate::foundation::App;
use serde_json::{Value, json};
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
pub(crate) use veyndo_studio::domain::proposal::work_schema as schema;
pub(crate) fn catalogue(a: &App, h: &RequestContext) -> Vec<Value> {
    veyndo_studio::service::work_plan::catalogue(&Host(a), h)
}
pub(crate) async fn execute(
    a: &App,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    veyndo_studio::service::work_execution::execute(&Host(a), t, id, h, request).await
}

/// Bind the durable worker to the same native contracts as discovery. Managed app writes
/// retain their separately admitted exact app revision and their existing transaction.
pub(crate) fn work_digest(
    scope: &str,
    h: &RequestContext,
    steps: &[veyndo_studio::domain::proposal::Step],
) -> Result<String> {
    use veyndo_studio::domain::proposal::NATIVE;
    if scope != veyndo_identity::merchant(h)? || steps.is_empty() || steps.len() > 12 {
        return Err(bad("Invalid reviewed work scope or size"));
    }
    let mut native = Vec::new();
    for step in steps {
        if step.binding.is_some() && step.name.starts_with("app.") {
            continue;
        }
        if step.binding.is_some() || !NATIVE.contains(&step.name.as_str()) {
            return Err(bad("Unsupported reviewed operation"));
        }
        let arguments: Value = serde_json::from_str(&step.arguments_json)
            .map_err(|_| bad("Invalid reviewed arguments"))?;
        native.push(json!({"name":step.name,"arguments":arguments}));
    }
    let program = if native.is_empty() {
        Value::Null
    } else {
        let document = json!({"version":1,"scope":scope,"maxCalls":native.len(),"steps":native});
        crate::capabilities::native_digest(scope, h, document)?
    };
    Ok(veyndo_commerce_ir::digest(
        &json!({"version":1,"tenant":scope,"program":program,"steps":steps}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn merchant(permissions: &[&str]) -> RequestContext {
        let mut h = RequestContext::new();
        for (key, value) in [
            ("x-rac-role", "member".to_owned()),
            ("x-rac-tenant", "demo".to_owned()),
            ("x-tenant", "demo".to_owned()),
            ("x-rac-user", "u1".to_owned()),
            (
                "x-rac-permissions",
                serde_json::to_string(permissions).unwrap(),
            ),
        ] {
            h.insert(key, value.parse().unwrap());
        }
        h
    }
    #[test]
    fn work_contracts_pin_arguments_scope_and_permissions() {
        use veyndo_studio::domain::proposal::Step;
        let h = merchant(&["catalog.read", "catalog.write"]);
        let mut work = vec![Step {
            name: "merchant.product.save".into(),
            label: "Edit".into(),
            arguments_json: json!({"id":"p","product":{"revision":3}}).to_string(),
            binding: None,
        }];
        let first = work_digest("demo", &h, &work).unwrap();
        assert_eq!(work_digest("demo", &h, &work).unwrap(), first);
        assert!(work_digest("other", &h, &work).is_err());
        assert!(work_digest("demo", &merchant(&["catalog.read"]), &work).is_err());
        work[0].arguments_json = json!({"id":"p","product":{"revision":4}}).to_string();
        assert_ne!(work_digest("demo", &h, &work).unwrap(), first);
        work[0].name = "merchant.payment".into();
        assert!(work_digest("demo", &h, &work).is_err());
    }
}
