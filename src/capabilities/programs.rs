//! Native compiler and sandbox adapter. Every dispatch re-enters the owning capability with the request principal.
use super::registry;
use crate::foundation::{App, merchant};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::domain::{manifest_validation, package_contract};
use veyndo_commerce_ir::{
    capability,
    program::{Plan, compile},
};
use veyndo_core::{RequestContext, Result, bad, conflict};

pub(super) const COMPILE: &str = "merchant.operations.compile";
pub(super) const PACKAGE: &str = "merchant.operations.package";
pub(super) const SIMULATE: &str = "merchant.operations.simulate";

pub(super) fn schema(name: &str) -> Option<Value> {
    if name == super::runner::RUN {
        return Some(super::runner::schema());
    }
    if name == super::launch::LAUNCH {
        return Some(super::launch::schema());
    }
    if name == PACKAGE {
        return Some(
            json!({"type":"object","properties":{"source":{"type":"object"}},"required":["source"],"additionalProperties":false}),
        );
    }
    if name != COMPILE && name != SIMULATE {
        return None;
    }
    let program = json!({"type":"object","properties":{
        "version":{"type":"integer","enum":[1]},"scope":{"type":"string","minLength":1,"maxLength":128},
        "maxCalls":{"type":"integer","minimum":1,"maximum":50},
        "steps":{"type":"array","minItems":1,"maxItems":50,"items":{"type":"object","properties":{
            "name":{"type":"string","minLength":1,"maxLength":120},"arguments":{"type":"object"},
            "bindings":{"type":"array","maxItems":16,"items":{"type":"object","properties":{
                "from":{"type":"integer","minimum":0,"maximum":49},"source":{"type":"string","maxLength":128},"target":{"type":"string","maxLength":128}
            },"required":["from","source","target"],"additionalProperties":false}}
        },"required":["name","arguments"],"additionalProperties":false}}
    },"required":["version","scope","maxCalls","steps"],"additionalProperties":false});
    Some(if name == COMPILE {
        json!({"type":"object","properties":{"program":program},"required":["program"],"additionalProperties":false})
    } else {
        json!({"type":"object","properties":{"program":program,"digest":{"type":"string","minLength":64,"maxLength":64},"approve":{"type":"boolean","enum":[true]}},"required":["program","digest","approve"],"additionalProperties":false})
    })
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Input {
    program: Value,
    source: Value,
    digest: String,
    approve: bool,
    #[serde(rename = "permissions")]
    _permissions: Vec<String>,
}

/// Run a native gross price calculation at the minimum purchase quantity before admission.
/// Channel specific taxes, discounts and final checkout remain with the live price owner.
fn price_probe(product: &Value, scale: u8) -> Result<Value> {
    use veyndo_pricing::pricing::{PriceInput, calculate};
    let fields: veyndo_catalog::types::product_fields::ProductFields = serde_json::from_value(
        product
            .get("commerce")
            .cloned()
            .ok_or(bad("Missing commerce fields"))?,
    )
    .map_err(|_| bad("Invalid price fields"))?;
    let input = PriceInput {
        price: fields.price.ratio(),
        quantity: fields.min_purchase,
        tax_rate: fields.tax_rate,
        decimals: i32::from(scale),
        interval: veyndo_pricing::decimal::Decimal::from_wire(
            1.0 / 10_u32.pow(scale.into()) as f64,
        )
        .map_err(|_| bad("Invalid price scale"))?,
        ..Default::default()
    };
    let price = calculate(&input).map_err(|_| bad("Unable to price the minimum order"))?;
    Ok(
        json!({"quantity":price.quantity,"grossMinor":price.total_price.minor(),"taxMinor":price.tax.minor(),"scale":scale}),
    )
}

pub(crate) fn package(source: &Value) -> Result<Value> {
    let (manifest, contract, lock, business) = if source.get("format") == Some(&json!(3)) {
        let currency = source
            .get("currency")
            .and_then(Value::as_str)
            .ok_or(bad("Missing currency"))?;
        let scale =
            veyndo_pricing::types::currency::scale(currency).ok_or(bad("Unsupported currency"))?;
        let mut output = veyndo_commerce_ir::business::compile(source, scale).map_err(bad)?;
        for item in &mut output.release.offers {
            veyndo_catalog::domain::product_admission::admit_product_write(&item.product, true)?;
            item.price_probe = price_probe(&item.product, scale)?;
        }
        output.lock.as_object_mut().unwrap().insert(
            "business".into(),
            json!(veyndo_commerce_ir::digest(&json!(output.release))),
        );
        (
            output.manifest,
            output.contract,
            output.lock,
            Some(output.release),
        )
    } else {
        let (m, c, l) = capability::compile(source).map_err(bad)?;
        (m, c, l, None)
    };
    let m =
        serde_json::from_value(manifest.clone()).map_err(|_| bad("Invalid generated manifest"))?;
    let c =
        serde_json::from_value(contract.clone()).map_err(|_| bad("Invalid generated contract"))?;
    let trust = json!({});
    manifest_validation::validate(&m, &trust)?;
    package_contract::validate(&m, &c, &trust)?;
    let mut result = json!({"manifest":manifest,"contract":contract,"lock":lock,"installed":false});
    if let Some(release) = business {
        let locale = release.locale.as_str();
        veyndo_app_platform::domain::native_lifecycle::validate_locale(&m, locale)?;
        veyndo_app_platform::domain::build_admission::main_language(
            &m,
            &json!(
                m.capability
                    .as_ref()
                    .ok_or(bad("Missing capability"))?
                    .intent
            ),
            locale,
        )?;
        if !veyndo_core::localized::valid_locale_key(locale) {
            return Err(bad("Invalid business language"));
        }
        let entries = m
            .entities
            .iter()
            .find(|e| e.name == "entries")
            .ok_or(bad("Missing guide"))?;
        for item in &release.offers {
            let fields = item
                .guide
                .get("fields")
                .ok_or(bad("Missing guide fields"))?;
            veyndo_app_platform::domain::field_values::validate(entries, fields)?;
            veyndo_app_model::language::validate(entries, fields, &[locale.to_string()], locale)
                .map_err(|_| bad("Invalid product guide language"))?;
        }
        result
            .as_object_mut()
            .unwrap()
            .insert("business".into(), json!(release));
    }
    Ok(result)
}
async fn plan(a: &App, h: &RequestContext, scope: &str, document: Value) -> Result<Plan> {
    let program: veyndo_commerce_ir::program::Program =
        serde_json::from_value(document.clone()).map_err(|_| bad("Invalid program"))?;
    if program.scope != scope {
        return Err(bad("Different program scope"));
    }
    let mut installed = std::collections::BTreeMap::new();
    if program
        .steps
        .iter()
        .any(|step| step.name.starts_with("app."))
    {
        let tools = veyndo_app_platform::store::tool_catalogue::app_tools_for(a, h, false).await?;
        for mut tool in tools {
            let Some(name) = tool.get("name").and_then(Value::as_str).map(str::to_owned) else {
                continue;
            };
            let Some(input) = tool.get("inputSchema") else {
                continue;
            };
            let conditions = registry::Preconditions::of(input);
            veyndo_core::document::merge(
                &mut tool,
                json!({"ports":super::ports::Ports::default(),"preconditions":conditions}),
            )?;
            installed.insert(name, tool);
        }
    }
    compile(document, scope, |name| {
        if name.starts_with("app.") {
            return installed.get(name).cloned();
        }
        let op = registry::find(name)?;
        op.admitted_now(h).then(|| json!(op.plan()))
    })
    .map_err(bad)
}

pub(super) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    if name == super::runner::RUN {
        return super::runner::invoke(a, h, v).await;
    }
    let input: Input =
        serde_json::from_value(v.clone()).map_err(|_| bad("Invalid compiler request"))?;
    let scope = merchant(a, h)?;
    if name == PACKAGE || name == super::launch::LAUNCH {
        if input.source.get("format").and_then(Value::as_u64) == Some(4) {
            return super::extension::invoke(
                a,
                h,
                &scope,
                &input.source,
                v,
                name == super::launch::LAUNCH,
            )
            .await;
        }
        let mut result = package(&input.source)?;
        if let Some(release) = result.get("business") {
            let (settings, revision) = crate::commerce::config(a, &scope).await?;
            let main = &settings.main_locale;
            let target = json!({"scope":scope,"settingsRevision":revision,"languageKey":settings.languages().key(main),
                "locale":main,"currency":settings.currencies.base_currency,
                "compatible":release.get("locale").and_then(Value::as_str)==Some(main.as_str()) && release.get("currency").and_then(Value::as_str)==Some(settings.currencies.base_currency.as_str())});
            let digest =
                super::launch::review(result.get("lock").ok_or(bad("Missing lock"))?, &target);
            veyndo_core::document::merge(
                &mut result,
                json!({"target":target,"reviewDigest":digest}),
            )?;
            if name == super::launch::LAUNCH {
                return super::launch::execute(a, h, &scope, v, result).await;
            }
        } else if name == super::launch::LAUNCH {
            return Err(bad("Expected business source"));
        }
        return Ok(result);
    }
    let compiled = plan(a, h, &scope, input.program).await?;
    if name == COMPILE {
        let mut report = compiled.report.clone();
        report
            .as_object_mut()
            .unwrap()
            .insert("sandboxEligible".into(), json!(compiled.sandbox_eligible()));
        return Ok(report);
    }
    if name != SIMULATE
        || !input.approve
        || compiled.report.get("digest").and_then(Value::as_str) != Some(&input.digest)
        || !compiled.sandbox_eligible()
        || h.principal.agent_key.is_some()
        || h.principal.app.is_some()
    {
        return Err(bad(
            "A reviewed sandbox program with the current digest is required",
        ));
    }
    crate::auth::permit(h, "environments.manage")?;
    let mut cursor = compiled.cursor();
    let mut completed = 0;
    while let Some((operation, arguments)) = cursor.next_call(&scope).map_err(bad)? {
        if !veyndo_intelligence::store::product_reads::private_sandbox(&a.db, &scope).await? {
            return Err(conflict("A private sandbox is required"));
        }
        let context = crate::agent_gateway::cart_argument(h, operation, &arguments)?;
        let (actor, args) = context
            .as_ref()
            .map_or((h, &arguments), |(actor, args)| (actor, args));
        let result = super::invoke(a, actor, operation, args)
            .await
            .map_err(|_| veyndo_core::Error::output_contract())?;
        cursor
            .accept(result)
            .map_err(|_| veyndo_core::Error::output_contract())?;
        completed += 1;
    }
    Ok(
        json!({"digest":input.digest,"completed":completed,"scope":scope,"executed":true,"evidence":cursor.evidence()}),
    )
}

/// Recompile native steps from an already bound work proposal using the current registry.
pub(crate) fn native_digest(scope: &str, h: &RequestContext, document: Value) -> Result<Value> {
    let compiled = compile(document, scope, |name| {
        let op = registry::find(name)?;
        op.admitted_now(h).then(|| json!(op.plan()))
    })
    .map_err(bad)?;
    compiled
        .report
        .get("digest")
        .cloned()
        .ok_or(bad("Missing program digest"))
}

/// Connected requests may only derive eligible programs from the caller’s admitted operations.
pub(super) fn derive(
    document: Value,
    scope: &str,
    actor: Option<&RequestContext>,
) -> Result<veyndo_commerce_ir::program::derive::Resolution> {
    derive_with(
        document,
        scope,
        actor,
        &super::extension::projection::Pins::new(),
    )
}

pub(super) fn derive_with(
    document: Value,
    scope: &str,
    actor: Option<&RequestContext>,
    providers: &super::extension::projection::Pins,
) -> Result<veyndo_commerce_ir::program::derive::Resolution> {
    let entries = registry::OPERATIONS
        .iter()
        .filter(|o| actor.is_none_or(|h| o.admitted_now(h)))
        .map(|o| json!(o.plan()))
        .chain(providers.iter().map(|(name, p)| p.contract(name)));
    veyndo_commerce_ir::program::derive::resolve(document, scope, entries, actor.is_some())
        .map_err(bad)
}

/// Local compilation and replay use the native registry with no dispatch or identity.
pub(crate) fn offline(args: &[String]) -> Result<Value> {
    use std::io::Read;
    let read = |path: &str| -> Result<Value> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(1_048_577).read_to_end(&mut bytes))
            .map_err(|_| bad("Cannot read document"))?;
        if bytes.len() > 1_048_576 {
            return Err(bad("Document exceeds 1 MiB"));
        }
        serde_json::from_slice(&bytes).map_err(|_| bad("Expected JSON"))
    };
    let usage = "Expected --commerce compare ORIGIN PLAN MANIFEST CASES, resolve REQUEST [PUBLISHER_KEYS], sign MODULE METADATA, package SOURCE, derive INTENT, compile PROGRAM, trial SOURCE SETTINGS, preflight MISSION BUSINESS SETTINGS, mission MISSION BUSINESS SETTINGS [DECISIONS] or replay PROGRAM RESULTS";
    let [mode, file, rest @ ..] = args else {
        return Err(bad(usage));
    };
    let document = read(file)?;
    if mode == "derive" && rest.is_empty() {
        let scope = document
            .get("scope")
            .and_then(Value::as_str)
            .ok_or(bad("Missing intent scope"))?
            .to_owned();
        return derive(document, &scope, None).map(|result| json!(result));
    }
    if mode == "compare" && rest.len() == 3 {
        return super::portability::compare(
            document,
            read(&rest[0])?,
            read(&rest[1])?,
            read(&rest[2])?,
        );
    }
    if mode == "sign" && rest.len() == 1 {
        return super::extension::artifact::sign(document, read(&rest[0])?);
    }
    if mode == "resolve" && rest.len() <= 1 {
        let keys = rest
            .first()
            .map(|path| read(path))
            .transpose()?
            .unwrap_or_else(|| json!({}));
        return super::extension::offline(&document, &keys);
    }
    if mode == "preflight" && rest.len() == 2 {
        let settings =
            serde_json::from_value(read(&rest[1])?).map_err(|_| bad("Invalid shop settings"))?;
        return tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|_| bad("Cannot run preflight"))?
            .block_on(crate::agent_runs::commerce::rehearsal::explore(
                read(&rest[0])?,
                settings,
                document,
                true,
            ));
    }
    if mode == "mission" && (2..=3).contains(&rest.len()) {
        let choices = rest
            .get(2)
            .map(|p| read(p))
            .transpose()?
            .unwrap_or_else(|| json!({}));
        return tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|_| bad("Cannot run mission"))?
            .block_on(crate::agent_runs::commerce::rehearsal::rehearse(
                read(&rest[0])?,
                read(&rest[1])?,
                Some(document),
                choices,
            ));
    }
    if mode == "trial" && rest.len() == 1 {
        return tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|_| bad("Cannot run trials"))?
            .block_on(crate::agent_runs::commerce::rehearsal::run(
                document,
                read(&rest[0])?,
            ));
    }
    if mode == "package" && rest.is_empty() {
        return package(&document);
    }
    let scope = document
        .get("scope")
        .and_then(Value::as_str)
        .ok_or(bad("Expected program scope"))?
        .to_owned();
    let plan = compile(document, &scope, |name| {
        registry::find(name).map(|op| json!(op.plan()))
    })
    .map_err(bad)?;
    let mut report = plan.report.clone();
    report
        .as_object_mut()
        .unwrap()
        .insert("admissionChecked".into(), json!(false));
    report
        .as_object_mut()
        .unwrap()
        .insert("sandboxEligible".into(), json!(plan.sandbox_eligible()));
    if mode == "compile" && rest.is_empty() {
        return Ok(report);
    }
    if mode != "replay" || rest.len() != 1 {
        return Err(bad(usage));
    }
    let results = read(&rest[0])?;
    let rows = results
        .as_array()
        .filter(|a| a.len() == plan.contracts().len())
        .ok_or(bad("Expected one synthetic result per step"))?;
    let mut cursor = plan.cursor();
    for row in rows {
        cursor
            .next_call(&scope)
            .map_err(bad)?
            .ok_or(bad("Unexpected response"))?;
        cursor.accept(row.clone()).map_err(bad)?;
    }
    report
        .as_object_mut()
        .unwrap()
        .insert("syntheticResultsChecked".into(), json!(rows.len()));
    report
        .as_object_mut()
        .unwrap()
        .insert("evidence".into(), json!(cursor.evidence()));
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> Value {
        let text =
            std::fs::read_to_string(format!("sdks/cli/examples/commerce/{name}.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
    fn local(value: Value) -> std::result::Result<Plan, String> {
        compile(value, "private_demo", |name| {
            registry::find(name).map(|op| json!(op.plan()))
        })
    }
    #[test]
    fn native_programs_use_the_same_contracts_as_discovery() {
        for name in ["quote", "offer", "operations"] {
            let document = fixture(name);
            crate::apps::validate_native_input(
                &schema(COMPILE).unwrap(),
                &json!({"program":document}),
            )
            .unwrap();
            let compiled = local(document.clone()).unwrap();
            assert_eq!(compiled.sandbox_eligible(), name != "operations");
            assert_eq!(
                compiled.report["digest"],
                local(document.clone()).unwrap().report["digest"]
            );
            let mut changed = document;
            changed["maxCalls"] = json!(12);
            assert_ne!(
                compiled.report["digest"],
                local(changed).unwrap().report["digest"]
            );
        }
    }
    #[test]
    fn nonadjacent_resource_versions_and_cross_domain_guards() {
        let input = fixture("operations");
        let graph = local(input.clone()).unwrap();
        assert_eq!(graph.report["steps"][2]["dependencies"], json!([0]));
        assert_eq!(graph.report["steps"][3]["dependencies"], json!([1]));
        assert!(!graph.report.to_string().contains("article_one"));
        assert!(!graph.report.to_string().contains("order_one"));
        let mut cursor = graph.cursor();
        assert!(cursor.next_call("other").is_err());
        cursor.next_call("private_demo").unwrap();
        cursor
            .accept(json!({"id":"order_one","revision":7,"state":"open"}))
            .unwrap();
        cursor.next_call("private_demo").unwrap();
        cursor.accept(json!({"id":"article_one","revision":31,"kind":"faq","title":"Delivery","visibility":"private"})).unwrap();
        let (_, args) = cursor.next_call("private_demo").unwrap().unwrap();
        assert_eq!(args["id"], "order_one");
        assert_eq!(args["revision"], 7);
        assert!(cursor.next_call("private_demo").is_err());
        cursor.accept(json!({"saved":true})).unwrap();
        let (_, args) = cursor.next_call("private_demo").unwrap().unwrap();
        assert_eq!(args["revision"], 31);
        for (path, bad) in [
            ("/steps/2/bindings/1/from", json!(1)),
            ("/steps/2/bindings/0/from", json!(3)),
            ("/steps/2/bindings/1/source", json!("/id")),
            ("/scope", json!("other")),
            ("/maxCalls", json!(1)),
        ] {
            let mut changed = input.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(local(changed).is_err(), "{path}");
        }
    }
    #[test]
    fn reject_mixed_resource_stale_credentials_and_ambiguous_results() {
        let mut mixed = fixture("operations");
        mixed["steps"][1] = mixed["steps"][0].clone();
        mixed["steps"][2]["bindings"][1]["from"] = json!(1);
        assert!(local(mixed).is_err());
        let mut stale = fixture("quote");
        stale["steps"][2]["bindings"][0]["from"] = json!(0);
        assert!(local(stale).is_err());
        let mut overridden = fixture("quote");
        overridden["steps"][1]["arguments"]["cartToken"] = json!("other");
        assert!(local(overridden).is_err());
        let plan = local(fixture("quote")).unwrap();
        let mut cursor = plan.cursor();
        cursor.next_call("private_demo").unwrap();
        assert!(cursor.accept(json!({"error":"lost"})).is_err());
        assert!(cursor.next_call("private_demo").is_err());
    }
    #[test]
    fn generic_workspace_builds_related_entities_and_separates_agent_exposure() {
        let mut source = fixture("workspace");
        let result = package(&source).unwrap();
        assert_eq!(result["manifest"]["actions"].as_array().unwrap().len(), 4);
        assert_eq!(result["manifest"]["views"].as_array().unwrap().len(), 2);
        assert_eq!(
            result["manifest"]["intelligence"]["tools"],
            json!(["list_plans"])
        );
        source["entities"][1]["fields"][0]["references"] = json!("missing");
        assert!(package(&source).is_err());
    }
    #[test]
    fn compiler_builds_host_validated_packages_and_checks_examples() {
        for name in ["furniture", "subscription", "wholesale"] {
            let mut source = fixture(name);
            let result = package(&source).unwrap();
            assert_eq!(result["installed"], false);
            assert_eq!(result["manifest"]["actions"][1]["public"], false);
            if name != "furniture" {
                assert!(result["manifest"].get("apiRoutes").is_none());
                source["transitions"][2]["allowed"] = json!(true);
                assert!(package(&source).is_err());
            }
        }
        let mut order = fixture("subscription");
        order["storefront"] = json!(true);
        assert!(package(&order).is_err());
    }
}
