//! The native planner compiles unrelated histories and checks independent records.
use super::{Value, json, offline};

pub(super) fn source() -> Value {
    let input = std::fs::read_to_string("sdks/cli/examples/commerce/extension.json").unwrap();
    serde_json::from_str(&input).unwrap()
}
#[test]
fn shared_dependency_order_and_admission() {
    let result = offline(&source(), &json!({})).unwrap();
    assert_eq!(result["gaps"], json!([]));
    assert_eq!(result["ready"], true);
    assert_eq!(
        result["lock"]["order"],
        json!(["collective_quality", "collective_dispatch"])
    );
    assert_eq!(
        result["lock"]["bindings"][0]["provider"],
        "collective_quality"
    );
    assert_eq!(result["operations"][0]["origin"], "native");
    assert_eq!(result["installed"], false);
}

#[test]
fn active_provider_passes_the_same_held_out_cases() {
    use super::*;
    let mut s = source();
    let m = Artifact::build(&request(&s).unwrap().modules[1]).unwrap();
    let active = Catalogue::from([(m.manifest.id.clone(), m.contract)]);
    let registered = BTreeMap::from([(m.manifest.id.clone(), json!(m.manifest))]);
    let ctx = Context {
        active: &active,
        registered: &registered,
        keys: &json!({}),
        target: json!({"locale":"en-GB"}),
        actor: None,
        tools: BTreeMap::new(),
    };
    let run = |s: &Value| compile(s, &request(s).unwrap(), &ctx).unwrap().report;
    let result = run(&s);
    assert_eq!(result["lock"]["order"], json!(["collective_dispatch"]));
    assert_eq!(result["modules"][1]["origin"]["kind"], "installed");
    assert_eq!(result["ready"], true);
    s["checks"][1]["allowed"] = json!(true);
    assert_eq!(run(&s)["ready"], false);
}

#[test]
fn gaps_and_conflicts_do_not_pass_review() {
    let run = |s: &Value| offline(s, &json!({})).unwrap();
    let first = run(&source());
    for (p, value) in [
        ("/modules/0/consumes/0/version", json!("^2.0")),
        ("/operations/0", json!("merchant.nonexistent")),
        ("/checks/2/allowed", json!(false)),
        (
            "/checks/0/after",
            source()["modules"][1]["traces"][0][0].clone(),
        ),
        ("/checks/1/after", json!({"lot":false})),
        ("/checks", json!([])),
    ] {
        let mut s = source();
        *s.pointer_mut(p).unwrap() = value;
        let result = run(&s);
        assert_ne!(result["reviewDigest"], first["reviewDigest"]);
        assert_eq!(result["ready"], false);
    }
    let mut s = source();
    s["modules"][1]["consumes"] = json!([{"name":"logistics.dispatch","version":"^1"}]);
    assert_eq!(run(&s)["ready"], false);
    s["modules"][1]["id"] = s["modules"][0]["id"].clone();
    assert!(offline(&s, &json!({})).is_err());
}

#[test]
fn the_managed_page_satisfies_the_declared_interface() {
    let result = offline(&source(), &json!({})).unwrap();
    let port = &result["modules"][1]["contract"]["provides"][0];
    veyndo_core::model_contract::validate_native(&port["inputSchema"], &json!({})).unwrap();
    veyndo_core::model_contract::validate_value(&port["outputSchema"],&json!({
        "elements":[{"id":"one","lot":"test","status":"received","revision":1}],"limit":20,"nextCursor":null,"hasMore":false
    })).unwrap();
    assert!(
        veyndo_core::model_contract::validate_value(&port["outputSchema"], &json!({"elements":42}))
            .is_err()
    );
}

#[test]
fn existing_newer_compatible_port_cannot_replace_the_tested_one() {
    use super::*;
    let s = source();
    let mut newer = request(&s).unwrap().modules[1].clone();
    newer.id = "another_quality".into();
    newer.version = "1.1.0".into();
    let provider = Artifact::build(&newer).unwrap();
    let active = Catalogue::from([(newer.id.clone(), provider.contract)]);
    let registered = BTreeMap::from([(newer.id, json!(provider.manifest))]);
    let ctx = Context {
        active: &active,
        registered: &registered,
        keys: &json!({}),
        target: json!({"locale":"en-GB"}),
        actor: None,
        tools: BTreeMap::new(),
    };
    let result = compile(&s, &request(&s).unwrap(), &ctx).unwrap().report;
    assert_eq!(result["ready"], false);
    assert_eq!(result["gaps"][0]["kind"], "untestedBinding");
}

#[test]
fn targets_limit_authority_and_recheck_the_installed_contracts() {
    use super::*;
    let mut s = source();
    s["targets"] = json!([{"name":"supply.quality","version":"^1"}]);
    let first = offline(&s, &json!({})).unwrap();
    assert_eq!(first["ready"], true);
    assert_eq!(first["satisfied"], false);
    assert_eq!(first["lock"]["order"], json!(["collective_quality"]));
    assert_eq!(first["modules"].as_array().unwrap().len(), 1);
    s["targets"][0]["version"] = json!("^2");
    let wrong = offline(&s, &json!({})).unwrap();
    assert_eq!(wrong["ready"], false);
    assert_eq!(wrong["gaps"][0]["kind"], "missingPort");
    s["targets"] = json!([{"name":"logistics.dispatch","version":"^1"}]);
    let req = request(&s).unwrap();
    let mut active = Catalogue::new();
    let mut registered = BTreeMap::new();
    for m in &req.modules {
        let a = Artifact::build(m).unwrap();
        active.insert(m.id.clone(), a.contract);
        registered.insert(m.id.clone(), json!(a.manifest));
    }
    let ctx = Context {
        active: &active,
        registered: &registered,
        keys: &json!({}),
        target: json!({"scope":"private"}),
        actor: None,
        tools: BTreeMap::new(),
    };
    let run = |doc: &Value| compile(doc, &request(doc).unwrap(), &ctx).unwrap();
    let result = run(&s);
    assert!(result.satisfied && !result.ready && result.order.is_empty());
    assert_eq!(
        result.report["lock"]["providers"].as_array().unwrap().len(),
        2
    );
    s["checks"][1]["allowed"] = json!(true);
    assert!(!run(&s).satisfied);
}
