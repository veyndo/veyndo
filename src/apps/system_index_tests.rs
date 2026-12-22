//! Proves the index lists exactly the compiled and installed modules, reports overlaps with a reason, names services without their addresses and offers a planner only what the caller may run. It also keeps the server answers the Studio tests read in step with the code.
use super::super::action_index::{Duplicate, Reason, duplicates};
use super::super::capability_projection::{merged, projected};
use super::super::capability_tests::{bundled, every_field, package, shipped};
use super::{ModuleKind, Selection, ServiceState, build, inventory, page, services, summary};
use crate::project::{self, Availability, Package};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use veyndo_app_platform::domain::approval;
use veyndo_core::RequestContext;
use veyndo_host::capability_contract::RuntimeKind;

/// A signed-in member of the shop with exactly these rights; `None` keeps the role's defaults.
fn member(role: &str, permissions: Option<&[&str]>) -> RequestContext {
    let mut h = RequestContext::new();
    let mut headers = vec![
        ("x-rac-role", role.to_owned()),
        ("x-rac-tenant", "demo".to_owned()),
        ("x-tenant", "demo".to_owned()),
        ("x-rac-user", "u1".to_owned()),
    ];
    if let Some(permissions) = permissions {
        headers.push(("x-rac-permissions", json!(permissions).to_string()));
    }
    for (key, value) in headers {
        h.insert(key, value.parse().unwrap());
    }
    h
}
fn renamed(source: &Package, id: &str) -> Package {
    let mut manifest = json!(source.manifest);
    manifest["id"] = json!(id);
    let contract = source.contract.as_ref().map(|c| {
        let mut contract = json!(c);
        contract["app"] = json!(id);
        contract
    });
    package(manifest, contract)
}
fn found(packages: &[Package], reason: Reason) -> Vec<Duplicate> {
    let mut all = duplicates(packages);
    all.retain(|d| d.reason == reason);
    all
}

#[test]
fn the_index_lists_every_compiled_operation_once_and_installed_packages_by_state() {
    let mut paused = bundled("order-alerts");
    paused.active = false;
    let packages = [bundled("engraving"), paused];
    let index = build("demo", &packages, vec![]);
    let mut native = BTreeSet::new();
    for module in index
        .modules
        .iter()
        .filter(|m| m.kind == ModuleKind::Native)
    {
        for operation in &module.operations {
            assert!(native.insert(operation.name.clone()), "{}", operation.name);
        }
    }
    let registry: BTreeSet<_> = crate::capabilities::OPERATIONS
        .iter()
        .map(|op| op.name.to_owned())
        .collect();
    assert_eq!(native, registry);
    let of = |name: &str| index.modules.iter().find(|m| m.name == name).unwrap();
    let engraving = of("app.engraving");
    assert_eq!(
        (engraving.availability, engraving.kind),
        (Availability::Active, ModuleKind::App)
    );
    let save = engraving
        .operations
        .iter()
        .find(|o| o.name == "app.engraving.save_rules")
        .unwrap();
    assert!(save.available && !save.contract.requires_approval);
    assert_eq!(save.contract.requires, ["app.engraving.rules"]);
    let alerts = of("app.order_alerts");
    assert_eq!(alerts.availability, Availability::Inactive);
    assert!(alerts.operations.iter().all(|o| !o.available));
    assert!(index.modules.iter().any(|m| m.kind == ModuleKind::Local));
    // Same facts, same digest; another state, another digest.
    assert_eq!(index.digest, build("demo", &packages, vec![]).digest);
    let [engraving, mut alerts] = packages;
    alerts.active = true;
    assert_ne!(
        index.digest,
        build("demo", &[engraving, alerts], vec![]).digest
    );
}

#[test]
fn a_package_that_cannot_be_wired_stays_listed_with_the_reason() {
    let (full, _) = every_field();
    let index = build("demo", &[full], vec![]);
    let module = index
        .modules
        .iter()
        .find(|m| m.name == "app.fixture_every_field")
        .unwrap();
    let reason = module.unresolved.as_deref().unwrap();
    assert!(reason.contains("fixture_ledger"), "{reason}");
    // Actions a package keeps from agents are no operations of its module, as in a project.
    let tools: Vec<_> = module.operations.iter().map(|o| o.name.as_str()).collect();
    let name = |action: &str| format!("app.fixture_every_field.{action}");
    let offered = [
        "configure",
        "list_materials",
        "orders",
        "save_materials",
        "synchronize",
    ]
    .map(name);
    assert_eq!(tools, offered);
}

#[test]
fn native_modules_appear_beside_apps_with_their_own_facts() {
    let report = inventory("demo", &[bundled("snapshot-pricing"), bundled("engraving")]);
    let compiled = project::compiled_catalog();
    assert_eq!(report.substrate_counts["native"], compiled.len());
    assert_eq!(report.substrate_counts["wasm"], 2);
    let mut contracts = 0;
    for (name, module) in compiled {
        let native = report.apps.iter().find(|r| &r.app_id == name).unwrap();
        assert_eq!(
            (native.runtime.as_str(), &native.version),
            ("native", &module.version)
        );
        assert_eq!(
            native.contracts.len(),
            usize::from(module.capability.is_some()),
            "{name}: {:?}",
            native.unmapped_gaps
        );
        for contract in &native.contracts {
            contract.validate().unwrap();
            contracts += 1;
            assert_eq!(contract.runtime, RuntimeKind::NativeRust);
            assert_eq!((&contract.id, &contract.provider_id), (&module.id, name));
            let implementation = contract.implementation.as_ref().unwrap();
            assert_eq!(implementation.digest, module.source_hash);
            for language in ["en", "de", "es", "fr"] {
                let title = &contract.ui_requirements.locales[language]["title"];
                assert!(!title.trim().is_empty(), "{name} {language}");
            }
            for step in &contract.transitions {
                let operation = crate::capabilities::operation(&step.operation).unwrap();
                assert_eq!(
                    step.requires_approval,
                    operation.facts().requires_approval()
                );
                assert!(module.operations.contains_key(&step.operation));
            }
        }
        // What the declaration cannot supply is named, never invented.
        assert!(
            native
                .unmapped_gaps
                .contains(&"missing_executable_examples".into())
        );
        assert_eq!(
            native
                .unmapped_gaps
                .contains(&"no_callable_operation".into()),
            module.operations.is_empty()
        );
    }
    assert_eq!(contracts, 18);
    assert!(report.apps.iter().all(|r| r.binding.is_none()));
}

#[test]
fn overlaps_name_the_reason_and_everyone_involved() {
    // A shop with one package of each kind has nothing to review.
    assert_eq!(
        duplicates(&[bundled("engraving"), bundled("erp-handoff")]),
        []
    );
    let engraving = bundled("engraving");
    let twin = renamed(&engraving, "engraving_copy");
    let calls = found(&[engraving, twin], Reason::CallContract);
    let saves = calls
        .iter()
        .find(|d| {
            d.participants
                .iter()
                .any(|p| p.id == "app.engraving.save_rules")
        })
        .unwrap();
    let modules: Vec<_> = saves
        .participants
        .iter()
        .map(|p| p.module.as_str())
        .collect();
    assert_eq!(modules, ["app.engraving", "app.engraving_copy"]);

    let pricing = bundled("snapshot-pricing");
    let hooks = found(
        &[renamed(&pricing, "other_pricing"), pricing],
        Reason::CommerceHook,
    );
    let subjects: Vec<_> = hooks.iter().map(|d| d.subject.as_str()).collect();
    assert_eq!(subjects, ["discount", "price", "shipping", "validation"]);

    let payments = [bundled("stripe"), bundled("shopware-payments")];
    let methods = found(&payments, Reason::PaymentMethod);
    assert!(methods.iter().any(|d| d.subject == "klarna"), "{methods:?}");

    let (full, _) = every_field();
    let mut other = renamed(&full, "fixture_other_field");
    other.active = false;
    let packages = [full, other];
    let ports = found(&packages, Reason::ProvidedPort);
    assert_eq!(ports.len(), 1);
    assert_eq!(ports[0].subject, "fixture.cases");
    let states: Vec<_> = ports[0].participants.iter().map(|p| p.active).collect();
    assert_eq!(states, [true, false]);
    assert_eq!(
        found(&packages, Reason::ApiRoute)[0].subject,
        "GET storefront list_entries"
    );
    let placed = found(&packages, Reason::StorefrontPlacement);
    assert!(placed.iter().all(|d| !d.subject.starts_with("admin.")));
    assert!(
        placed
            .iter()
            .any(|d| d.subject == "product.detail:native/shopper")
    );
}

#[test]
fn an_action_that_repeats_a_native_operation_is_a_candidate() {
    let native = crate::capabilities::OPERATIONS
        .iter()
        .find(|op| {
            !op.facts().writes
                && op.input_schema()["properties"]
                    .as_object()
                    .is_some_and(|p| !p.is_empty())
                && op
                    .output_schema()
                    .is_some_and(|s| !s["properties"].is_null())
        })
        .unwrap();
    let mut manifest = json!(bundled("engraving").manifest);
    let mut action = manifest["actions"][0].clone();
    action["inputSchema"] = native.input_schema();
    // Only the wording differs, which does not make it another call.
    action["inputSchema"]["description"] = json!("Another text");
    action["outputSchema"] = json!(native.output_schema());
    action["readOnly"] = json!(true);
    manifest["actions"] = json!([action]);
    let same = package(manifest, None);
    let overlaps = found(std::slice::from_ref(&same), Reason::NativeOperation);
    assert!(overlaps.iter().any(|d| {
        d.subject == native.name && d.participants.iter().any(|p| p.module == "app.engraving")
    }));
    assert!(found(&[bundled("engraving")], Reason::NativeOperation).is_empty());
}

#[test]
fn services_show_their_binding_state_and_never_an_address() {
    let erp = bundled("erp-handoff");
    let stripe = bundled("stripe");
    let state = |apps: Value, payments: Value| {
        let listed = services(
            &[
                bundled("erp-handoff"),
                bundled("stripe"),
                bundled("engraving"),
            ],
            &apps,
            &payments,
        );
        let text = json!(listed).to_string();
        assert!(
            !text.contains("internal") && !text.contains("hidden-token"),
            "{text}"
        );
        assert!(listed.iter().all(|s| s.health == "notProbed"));
        let row = |s: &super::Service| (s.id.clone(), s.state, s.digest_pinned);
        listed.iter().map(row).collect::<Vec<_>>()
    };
    let rows = |connector, erp, erp_pinned, stripe| {
        vec![
            ("connectors.delivery".to_owned(), connector, false),
            ("erp_handoff".to_owned(), erp, erp_pinned),
            ("stripe".to_owned(), stripe, false),
        ]
    };
    use ServiceState::{Configured, Missing, Unapproved};
    assert_eq!(
        state(json!({}), json!({})),
        rows(Missing, Missing, false, Missing)
    );
    let address = json!({"url":"http://internal:9000","token":"hidden-token"});
    let mut pinned = address.clone();
    pinned["approvedDigests"] = json!([erp.digest]);
    let version = &stripe.manifest.version;
    assert_eq!(
        state(
            json!({"webhooks":address,"erp_handoff":pinned}),
            json!({"stripe":{version:address}})
        ),
        rows(Configured, Configured, true, Configured)
    );
    let mut foreign = address.clone();
    foreign["approvedDigests"] = json!(["0".repeat(64)]);
    // A changed package is not served by an address the operator pinned to another digest.
    let mut changed = json!(erp.manifest);
    changed["name"]["en"] = json!("Changed");
    let listed = services(
        &[package(changed, None)],
        &json!({"erp_handoff":foreign}),
        &json!({}),
    );
    assert_eq!(
        (listed[1].state, listed[1].digest_pinned),
        (Unapproved, false)
    );
}

#[test]
fn a_planner_sees_the_app_actions_this_member_may_run_and_no_others() {
    let mut paused = bundled("order-alerts");
    paused.active = false;
    let packages = [bundled("engraving"), paused];
    let query = "engraving save_rules rules order alerts";
    let names = |h: &RequestContext| -> BTreeSet<String> {
        let value = summary(&packages, h, query);
        assert!(value.to_string().len() < 4300);
        let matches = value["matches"].as_array().unwrap();
        matches
            .iter()
            .filter_map(|m| m["capability"].as_str().map(str::to_owned))
            .collect()
    };
    let owner = names(&member("owner", None));
    assert!(owner.contains("app.engraving.save_rules"), "{owner:?}");
    assert!(owner.iter().all(|id| id.starts_with("app.engraving.")));
    let editor = names(&member(
        "member",
        Some(&["apps.read", "catalog.read", "catalog.write"]),
    ));
    assert!(editor.contains("app.engraving.save_rules"), "{editor:?}");
    let viewer = names(&member("viewer", None));
    assert!(viewer.contains("app.engraving.rules"), "{viewer:?}");
    assert!(!viewer.contains("app.engraving.save_rules"), "{viewer:?}");
    let mut agent = member("owner", None);
    agent.principal.agent_key = Some("key".into());
    assert!(names(&agent).is_empty());
}

/// The names a need finds in a shop with these packages, best answer first.
fn answers(packages: &[Package], need: &str) -> Vec<(String, Availability)> {
    let selection = Selection {
        need: Some(need.into()),
        ..Selection::default()
    };
    let found = page(build("demo", packages, vec![]), selection, 5, |_| false);
    found
        .modules
        .iter()
        .map(|m| (m.name.clone(), m.availability))
        .collect()
}

#[test]
fn every_entry_says_how_far_it_is_from_being_used() {
    let mut paused = bundled("order-alerts");
    paused.active = false;
    let index = build("demo", &[bundled("engraving"), paused], vec![]);
    let bundled_ids: BTreeSet<_> = approval::bundled_ids()
        .map(|id| format!("app.{id}"))
        .collect();
    for m in &index.modules {
        let expected = match (m.kind, m.name.as_str()) {
            (ModuleKind::Native | ModuleKind::Local, _) => Availability::Native,
            (ModuleKind::App, "app.engraving") => Availability::Active,
            (ModuleKind::App, "app.order_alerts") => Availability::Inactive,
            (ModuleKind::App, _) => Availability::Installable,
        };
        assert_eq!(m.availability, expected, "{}", m.name);
        assert!(m.operations.iter().all(|o| o.available == expected.ready()));
        if expected == Availability::Installable {
            assert!(bundled_ids.contains(&m.name) && m.unresolved.is_none());
        }
    }
    let listed: BTreeSet<_> = index.modules.iter().map(|m| m.name.clone()).collect();
    assert!(bundled_ids.is_subset(&listed));
}

#[test]
fn a_need_finds_the_app_that_exists_whatever_language_it_is_written_in() {
    let slack = "app.slack".to_owned();
    for need in [
        "tell the team about large orders",
        "Team bei großen Bestellungen benachrichtigen",
        "Sag dem Team Bescheid, wenn eine große Bestellung eingeht: Benachrichtigung",
        "prévenir l’équipe des grosses commandes",
        "avisar al equipo de los pedidos grandes",
    ] {
        assert_eq!(
            answers(&[], need).first(),
            Some(&(slack.clone(), Availability::Installable)),
            "{need}: {:?}",
            answers(&[], need)
        );
        // Installed, it is the same answer one step closer.
        let mut installed = bundled("slack");
        let state = |package: Package| answers(&[package], need).first().map(|a| a.1);
        assert_eq!(state(bundled("slack")), Some(Availability::Active));
        installed.active = false;
        assert_eq!(state(installed), Some(Availability::Inactive));
    }
    assert!(answers(&[], "wash my car tomorrow").is_empty());
}

#[test]
fn an_entry_names_its_licence_and_origin_and_who_vouches_for_them() {
    let (full, _) = every_field();
    let mut local = json!(bundled("order-alerts").manifest);
    let digest = "ab".repeat(32);
    local["license"] = json!("MIT");
    local["origin"] =
        json!({"publisher":"own_shop","name":"Alerts","version":"0.9.0","digest":digest});
    let packages = [
        package(local, None),
        full,
        bundled("engraving"),
        bundled("gift-message"),
    ];
    let index = json!(build("demo", &packages, vec![]));
    let of = |name: &str| {
        let modules = index["modules"].as_array().unwrap();
        modules.iter().find(|m| m["name"] == name).unwrap().clone()
    };
    let alerts = of("app.order_alerts");
    assert_eq!(alerts["license"], "MIT");
    assert_eq!(
        alerts["origin"],
        json!({"publisher":"own_shop","name":"Alerts","version":"0.9.0","digest":digest,"verified":false})
    );
    assert_eq!(
        of("app.fixture_every_field")["origin"]["publisher"],
        "fixture"
    );
    assert_eq!(of("app.fixture_every_field")["origin"]["verified"], true);
    let shipped = |name: &str| {
        (
            of(name)["origin"]["publisher"].clone(),
            of(name)["origin"]["verified"].clone(),
        )
    };
    assert_eq!(shipped("app.engraving"), (json!("veyndo"), json!(true)));
    assert_eq!(shipped("app.slack"), (json!("veyndo"), json!(true)));
    // Nothing is made up for a package that states nothing.
    assert!(of("app.gift_message").get("origin").is_none());
}

#[test]
fn a_planner_is_offered_a_dormant_app_only_for_someone_who_may_switch_it_on() {
    let need = "Bitte das Team bei großen Bestellungen benachrichtigen";
    let offers = |h: &RequestContext, packages: &[Package]| -> Vec<Value> {
        let value = summary(packages, h, need);
        let matches = value["matches"].as_array().unwrap();
        matches
            .iter()
            .filter(|m| m["app"] == "slack")
            .cloned()
            .collect()
    };
    let owner = member("owner", None);
    assert_eq!(
        offers(&owner, &[]),
        [json!({"app":"slack","name":"Slack Notifications","availability":"installable"})]
    );
    let mut paused = bundled("slack");
    paused.active = false;
    assert_eq!(
        offers(&owner, &[paused]),
        [json!({"app":"slack","availability":"inactive"})]
    );
    let editor = member("member", Some(&["apps.read", "catalog.read"]));
    assert!(offers(&editor, &[]).is_empty());
}

#[test]
fn all_shipped_packages_fit_into_one_index() {
    let packages = shipped();
    let index = build("demo", &packages, vec![]);
    let apps = index.modules.iter().filter(|m| m.kind == ModuleKind::App);
    let installed = apps.filter(|m| m.availability != Availability::Installable);
    assert_eq!(installed.count(), packages.len());
    let names: BTreeSet<_> = index.modules.iter().map(|m| &m.name).collect();
    assert_eq!(names.len(), index.modules.len());
}

/// Every value the Studio has to name; a new one does not compile until it is listed here.
fn vocabulary() -> Value {
    let reasons = [
        Reason::ProvidedPort,
        Reason::StorefrontPlacement,
        Reason::CommerceHook,
        Reason::PaymentMethod,
        Reason::ApiRoute,
        Reason::CallContract,
        Reason::NativeOperation,
    ];
    for (index, reason) in reasons.iter().enumerate() {
        let position = match reason {
            Reason::ProvidedPort => 0,
            Reason::StorefrontPlacement => 1,
            Reason::CommerceHook => 2,
            Reason::PaymentMethod => 3,
            Reason::ApiRoute => 4,
            Reason::CallContract => 5,
            Reason::NativeOperation => 6,
        };
        assert_eq!(index, position);
    }
    json!({
        "reasons": reasons,
        "kinds": [ModuleKind::Native, ModuleKind::Local, ModuleKind::App],
        "availabilities": [
            Availability::Native,
            Availability::Active,
            Availability::Inactive,
            Availability::Installable,
        ],
        "states": [ServiceState::Configured, ServiceState::Unapproved, ServiceState::Missing],
    })
}
fn refused<T>(result: Result<T, veyndo_core::Error>) -> Value {
    let error = result.err().unwrap();
    json!({
        "status": error.0.as_u16(),
        "detail": error.1,
        "pointer": error.problem()["pointer"],
        "kind": error.problem()["kind"],
    })
}
/// Hashes of compiled modules change with any line of their source, which the Studio tests do not care about.
fn without_source_hashes(value: &mut Value) {
    const NONE: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    match value {
        Value::Array(items) => items.iter_mut().for_each(without_source_hashes),
        Value::Object(fields) => {
            let native = fields
                .get("binding")
                .and_then(Value::as_str)
                .is_some_and(|b| b.starts_with("native:"));
            for (key, value) in fields {
                match key.as_str() {
                    "sourceHash" | "contractHash" | "schemaHash" => *value = json!(NONE),
                    "digest" if native => *value = json!(NONE),
                    _ => without_source_hashes(value),
                }
            }
        }
        _ => {}
    }
}
/// The Studio tests read `fixtures/app-capabilities.json` instead of invented answers. After a deliberate change of the wire format, run this test once with `WRITE_FIXTURES=1`.
#[test]
fn the_studio_fixtures_are_the_answers_of_this_code() {
    let packages = [
        bundled("returns-workspace"),
        renamed(&bundled("returns-workspace"), "returns_copy"),
        bundled("erp-handoff"),
        bundled("engraving"),
    ];
    let shown = |id: &str| ["returns_workspace", "erp_handoff", "checkout"].contains(&id);
    let mut overview = json!(inventory("demo", &packages));
    let apps = overview["apps"].as_array_mut().unwrap();
    apps.retain(|app| shown(app["appId"].as_str().unwrap()));
    let contracts: Vec<_> = apps
        .iter()
        .flat_map(|app| app["contracts"].as_array().unwrap().clone())
        .collect();
    let contract = |id: &str| {
        let found = contracts.iter().find(|c| c["id"] == id).unwrap();
        serde_json::from_value(found.clone()).unwrap()
    };
    let save = contract("app.returns_workspace.save_entries");
    let mut source = json!(packages[0].manifest);
    let mut draft = json!({"id":"returns_draft","version":"1.0.0"});
    for field in ["coreApi", "runtime", "name", "permissions", "entities"] {
        draft[field] = source[field].take();
    }
    let manifest = |draft: &Value| serde_json::from_value(draft.clone()).unwrap();
    let answer = json!(projected(&save, manifest(&draft), &packages).unwrap());
    let mut edited = answer["manifest"].clone();
    let action = &mut edited["actions"][0];
    action["description"] = json!("Save a checked return");
    action["permission"] = json!("settings.write");
    action["inputSchema"]["properties"]["note"] = json!({"type":"string"});
    let update = json!(merged(&save, manifest(&edited), &packages).unwrap());
    let mut outdated = save.clone();
    outdated.implementation.as_mut().unwrap().digest = "0".repeat(64);
    let workflow = contract("app.returns_workspace.workflow.entries");
    let bound = services(
        &packages,
        &json!({"webhooks":{"url":"http://127.0.0.1:1"}}),
        &json!({}),
    );
    let index = build("demo", &packages, bound);
    let mut index = json!(page(index, Selection::default(), usize::MAX, |name| {
        name.ends_with(".save_rules")
    }));
    index["digest"] = json!("a".repeat(64));
    let modules = index["modules"].as_array_mut().unwrap();
    let kept = ["checkout", "app.engraving", "app.slack"];
    modules.retain(|m| kept.contains(&m["name"].as_str().unwrap()));
    let mut fixture = json!({
        "vocabulary": vocabulary(),
        "inventory": overview,
        "draft": draft,
        "projected": answer,
        "edited": edited,
        "merged": update,
        "refusals": {
            "withoutAction": refused(projected(&workflow, manifest(&draft), &packages)),
            "outdated": refused(projected(&outdated, manifest(&draft), &packages)),
            "notInDraft": refused(merged(&save, manifest(&draft), &packages)),
        },
        "index": index,
    });
    without_source_hashes(&mut fixture);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/app-capabilities.json");
    if std::env::var_os("WRITE_FIXTURES").is_some() {
        let text = serde_json::to_string_pretty(&fixture).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
    }
    let stored: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(
        stored == fixture,
        "fixtures/app-capabilities.json is out of date"
    );
}
