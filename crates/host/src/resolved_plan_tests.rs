//! Contracts of a small shop for every test that needs a resolved plan, and the rules of resolving one: active providers, version ranges, bound apps, callable operations and one digest.
use super::{Caller, InstalledApp, ResolvedPlan, Shop, resolve_model};
use crate::capability_contract::{
    CapabilityContract, CapabilityDependency, CapabilityRegistry, CapabilityTestSuite,
    CompensationContract, CostModel, Release, ResolutionConflict, RuntimeKind, StateTransition,
    UiRequirements,
};
use crate::profile::BusinessModelProfile;
use crate::tasks::SurfaceChannel::{self, Admin, Agent, Embed, Storefront};
use serde_json::json;
use std::collections::BTreeMap;

fn declared(
    id: &str,
    version: &str,
    provider: &str,
    ring: &str,
    channels: &[SurfaceChannel],
    permissions: &[&str],
    steps: &[(&str, &str, &str, &str)],
) -> CapabilityContract {
    let mut states: Vec<String> = Vec::new();
    for state in steps.iter().flat_map(|(_, _, from, to)| [from, to]) {
        if !states.iter().any(|s| s == state) {
            states.push((*state).into());
        }
    }
    CapabilityContract {
        id: id.into(),
        version: version.into(),
        provider_id: provider.into(),
        runtime: RuntimeKind::NativeRust,
        ring: ring.into(),
        function: id.into(),
        eis_verb: None,
        inputs: json!({"type": "object"}),
        outputs: json!({"type": "object"}),
        preconditions: vec![],
        initial_state: states[0].clone(),
        states,
        transitions: steps
            .iter()
            .map(|(action, operation, from, to)| StateTransition {
                action: (*action).into(),
                operation: (*operation).into(),
                label_key: "title".into(),
                from_states: vec![(*from).into()],
                to_state: (*to).into(),
                requires_approval: false,
            })
            .collect(),
        permissions: permissions.iter().map(|p| (*p).into()).collect(),
        dependencies: vec![],
        ui_requirements: UiRequirements {
            channels: channels.to_vec(),
            pattern: "process".into(),
            required_controls: vec![],
            locales: ["en", "de", "es", "fr"]
                .into_iter()
                .map(|l| (l.into(), BTreeMap::from([("title".into(), id.into())])))
                .collect(),
        },
        events: vec![],
        compensation: CompensationContract {
            supported: false,
            action: None,
            from_states: vec![],
            to_state: None,
            side_effects: vec![],
        },
        cost_model: CostModel {
            compute_class: "local".into(),
            estimated_latency_ms: 0,
            external_fee_mode: "none".into(),
        },
        tests: CapabilityTestSuite {
            invariants: vec!["changes no record".into()],
            examples: vec![],
        },
        implementation: None,
    }
}

fn needs(mut contract: CapabilityContract, id: &str, version_req: &str) -> CapabilityContract {
    contract.dependencies.push(CapabilityDependency {
        capability_id: id.into(),
        version_req: version_req.into(),
        optional: false,
    });
    contract
}

/// The capabilities every built-in profile draws on, shaped like the declarations of the native modules.
fn contracts() -> Vec<CapabilityContract> {
    let (shop, office, all) = (
        &[Storefront, Embed, Agent][..],
        &[Admin, Agent][..],
        &SurfaceChannel::ALL[..],
    );
    let kernel = "ring0-kernel";
    let (primitives, transactional) = ("ring1-primitives", "ring2-transactional");
    vec![
        declared(
            "host.composition",
            "1.2.0",
            "host",
            kernel,
            all,
            &["orders.write"],
            &[
                ("quote", "commerce.eis.request_quote", "open", "quoted"),
                ("agree", "commerce.eis.commit_agreement", "quoted", "agreed"),
            ],
        ),
        declared(
            "catalog.resources",
            "1.0.0",
            "catalog",
            transactional,
            shop,
            &[],
            &[("search", "catalog.search", "open", "listed")],
        ),
        declared(
            "pricing.quote",
            "1.0.0",
            "pricing",
            primitives,
            office,
            &["orders.write"],
            &[("rate", "commerce.metering.rate", "open", "rated")],
        ),
        declared(
            "inventory.reservations",
            "1.0.0",
            "inventory",
            primitives,
            office,
            &["orders.write"],
            &[("reserve", "commerce.capacity.reserve", "free", "held")],
        ),
        needs(
            declared(
                "checkout.purchase",
                "1.2.0",
                "checkout",
                transactional,
                shop,
                &[],
                &[("complete", "checkout.complete", "open", "completed")],
            ),
            "orders.fulfilment",
            "^1.0.0",
        ),
        needs(
            declared(
                "orders.fulfilment",
                "1.0.0",
                "orders",
                transactional,
                office,
                &["orders.write"],
                &[(
                    "deliver",
                    "merchant.order.transition",
                    "placed",
                    "completed",
                )],
            ),
            "pricing.quote",
            "^1.0.0",
        ),
        needs(
            declared(
                "payments.settlement",
                "1.0.0",
                "payments",
                transactional,
                office,
                &["payments.manage"],
                &[
                    ("authorize", "merchant.payment", "approved", "authorized"),
                    ("capture", "merchant.payment", "authorized", "captured"),
                ],
            ),
            "orders.fulfilment",
            "^1.0.0",
        ),
        declared(
            "shipping.delivery",
            "1.0.0",
            "shipping",
            transactional,
            office,
            &["orders.write"],
            &[("split", "merchant.delivery.split", "open", "split")],
        ),
    ]
}

/// One of the fixture's contracts.
pub(crate) fn contract(id: &str) -> CapabilityContract {
    contracts().into_iter().find(|c| c.id == id).unwrap()
}

fn registry(contracts: Vec<CapabilityContract>) -> CapabilityRegistry {
    let mut registry = CapabilityRegistry::new();
    for contract in contracts {
        registry.register(contract).unwrap();
    }
    registry
}

fn caller(operation: &str) -> Option<Caller> {
    let shopper = ["catalog.", "checkout."]
        .iter()
        .any(|prefix| operation.starts_with(prefix))
        || [
            "commerce.eis.discover_offers",
            "commerce.eis.reserve_allocation",
            "commerce.eis.request_quote",
            "commerce.eis.commit_agreement",
        ]
        .contains(&operation);
    (operation != "app.erp.offline").then_some(if shopper {
        Caller::Shopper
    } else {
        Caller::Merchant
    })
}

fn resolved(
    profile: &BusinessModelProfile,
    registry: &CapabilityRegistry,
    apps: &BTreeMap<String, InstalledApp>,
) -> Result<ResolvedPlan, Vec<ResolutionConflict>> {
    let shop = Shop {
        registry,
        apps,
        caller: &caller,
    };
    resolve_model(profile, &crate::plan::digest(profile), &shop)
}

/// The plan of a profile in the fixture shop without apps.
pub(crate) fn resolve(profile: &BusinessModelProfile) -> ResolvedPlan {
    resolved(profile, &registry(contracts()), &BTreeMap::new()).unwrap()
}

fn profile(capabilities: serde_json::Value, bound: serde_json::Value) -> BusinessModelProfile {
    serde_json::from_value(json!({
        "id": "workshop", "version": "1.0.0", "title": "Workshop",
        "capabilities": capabilities, "parameters": {"boundApps": bound}
    }))
    .unwrap()
}

fn codes(conflicts: &[ResolutionConflict]) -> Vec<(&str, &str)> {
    conflicts
        .iter()
        .map(|c| (c.code.as_str(), c.capability_id.as_str()))
        .collect()
}

#[test]
fn every_built_in_profile_offers_only_callable_tasks_on_every_channel_under_one_digest() {
    for profile in BusinessModelProfile::embedded_profiles().unwrap() {
        let plan = resolve(&profile);
        assert_eq!(plan, resolve(&profile));
        for channel in SurfaceChannel::ALL {
            let surface = plan.surface(channel);
            assert_eq!(surface.plan_digest, plan.digest);
            assert!(!surface.tasks.is_empty(), "{} {channel:?}", profile.id);
            assert!(surface.missing_bindings.is_empty());
            for action in surface.tasks.iter().flat_map(|t| &t.actions) {
                let shopping = matches!(channel, Storefront | Embed);
                let reached = caller(&action.operation).unwrap();
                assert!(!shopping || reached == Caller::Shopper, "{action:?}");
                assert!(!shopping || action.required_permissions.is_empty());
            }
        }
        // Capabilities a selected one needs are part of the plan, but only what the model names is offered.
        assert!(plan.order.contains(&"orders.fulfilment".to_string()));
    }
}

#[test]
fn a_shopper_is_offered_only_what_a_shopper_may_call_whatever_a_contract_claims() {
    let desk = declared(
        "desk.returns",
        "1.0.0",
        "desk",
        "ring2-transactional",
        &SurfaceChannel::ALL,
        &["orders.write"],
        &[
            ("find", "catalog.search", "open", "found"),
            ("refund", "merchant.payment", "found", "refunded"),
        ],
    );
    let registry = registry([contracts(), vec![desk]].concat());
    let model = profile(json!([{"id": "desk.returns", "version": "^1"}]), json!([]));
    let plan = resolved(&model, &registry, &BTreeMap::new()).unwrap();
    for channel in SurfaceChannel::ALL {
        let tasks = plan.surface(channel).tasks;
        let offers = |operation: &str| {
            let mut actions = tasks.iter().flat_map(|t| &t.actions);
            actions.any(|action| action.operation == operation)
        };
        assert!(offers("catalog.search"), "{channel:?}");
        assert_eq!(
            offers("merchant.payment"),
            matches!(channel, Admin | Agent),
            "{channel:?}"
        );
    }
}

#[test]
fn a_requirement_without_provider_or_in_another_version_stops_the_plan() {
    let registry = registry(contracts());
    let none = BTreeMap::new();
    let mut declared = json!([
        {"id": "vendor.milestone", "version": "^1.0"},
        {"id": "checkout.purchase", "version": "^2"}
    ]);
    let conflicts = resolved(&profile(declared.clone(), json!([])), &registry, &none).unwrap_err();
    assert_eq!(
        codes(&conflicts),
        [
            ("missing_capability", "vendor.milestone"),
            ("version_conflict", "checkout.purchase")
        ]
    );
    declared[0] = json!({"id": "pricing.metering", "version": "^1"});
    declared[1]["version"] = json!("^1.1");
    let plan = resolved(&profile(declared, json!([])), &registry, &none).unwrap();
    assert_eq!(plan.requirements[0].id, "pricing.quote");
    assert_eq!(plan.selected["checkout.purchase"].version, "1.2.0");
}

#[test]
fn a_module_that_needs_an_undeclared_one_names_who_needs_it() {
    let mut without = contracts();
    without.retain(|c| c.id != "pricing.quote");
    let declared = json!([{"id": "orders.fulfilment", "version": "^1"}]);
    let conflicts = resolved(
        &profile(declared, json!([])),
        &registry(without),
        &BTreeMap::new(),
    )
    .unwrap_err();
    assert_eq!(codes(&conflicts), [("missing_capability", "pricing.quote")]);
    assert_eq!(
        conflicts[0].required_by.as_deref(),
        Some("orders.fulfilment")
    );
}

/// An installed app with one callable action, one whose service is missing and a port it consumes.
fn erp(version: &str) -> (Vec<CapabilityContract>, InstalledApp) {
    let action = |name: &str| {
        let id = format!("app.erp.{name}");
        declared(
            &id,
            version,
            "erp",
            "ring3-verticals",
            &[Admin, Agent],
            &["orders.write"],
            &[(name, &id, "ready", "executed")],
        )
    };
    let app = InstalledApp {
        version: version.into(),
        active: true,
        capabilities: vec!["app.erp.push".into(), "app.erp.offline".into()],
        withheld: vec![],
    };
    (vec![action("push"), action("offline")], app)
}

#[test]
fn only_a_bound_app_joins_the_plan_and_what_it_cannot_run_is_reported() {
    let (actions, app) = erp("1.2.0");
    let registry = registry([contracts(), actions].concat());
    let apps = BTreeMap::from([("erp".to_string(), app.clone())]);
    let orders = json!([{"id": "orders.fulfilment", "version": "^1"}]);
    let unbound = resolved(&profile(orders.clone(), json!([])), &registry, &apps).unwrap();
    let named = |plan: &ResolvedPlan| plan.order.iter().any(|id| id.starts_with("app."));
    assert!(!named(&unbound));

    let binding = json!([{"app": "erp", "version": "^1.1"}]);
    let bound = resolved(&profile(orders.clone(), binding.clone()), &registry, &apps).unwrap();
    assert!(named(&bound) && bound.digest != unbound.digest);
    let admin = bound.surface(Admin);
    let offered: Vec<&str> = admin
        .tasks
        .iter()
        .flat_map(|t| t.actions.iter().map(|a| a.operation.as_str()))
        .collect();
    assert!(offered.contains(&"app.erp.push") && !offered.contains(&"app.erp.offline"));
    assert_eq!(admin.missing_bindings, ["app.erp.offline"]);
    assert!(bound.surface(Storefront).missing_bindings.is_empty());

    let refused = |apps: &BTreeMap<String, InstalledApp>, binding: serde_json::Value| {
        let found = resolved(&profile(orders.clone(), binding), &registry, apps).unwrap_err();
        found[0].code.clone()
    };
    let paused = InstalledApp {
        active: false,
        ..app
    };
    let paused = BTreeMap::from([("erp".to_string(), paused)]);
    assert_eq!(refused(&paused, binding.clone()), "missing_capability");
    assert_eq!(refused(&BTreeMap::new(), binding), "missing_capability");
    let next = json!([{"app": "erp", "version": "^2"}]);
    assert_eq!(refused(&apps, next), "version_conflict");
    assert_eq!(refused(&apps, json!([{"app": ""}])), "invalid_model");
}

#[test]
fn dependencies_of_packages_and_ports_follow_the_same_rules() {
    let (actions, app) = erp("1.2.0");
    let apps = BTreeMap::from([("erp".to_string(), app)]);
    let model = profile(
        json!([{"id": "orders.fulfilment", "version": "^1"}]),
        json!(["erp"]),
    );
    let with = |id: &str, version_req: &str, releases: &[(&str, &str, bool)]| {
        let mut own = actions.clone();
        own[0] = needs(own[0].clone(), id, version_req);
        let mut registry = registry([contracts(), own].concat());
        for (id, version, package) in releases {
            registry.register_release(
                *id,
                Release {
                    provider_id: "ledger".into(),
                    version: (*version).into(),
                    digest: package.then(|| "d".repeat(64)),
                    dependencies: vec![],
                },
            );
        }
        resolved(&model, &registry, &apps)
    };
    let package = "package.fixture.ledger";
    let plan = with(package, "^1", &[(package, "1.4.0", true)]).unwrap();
    assert_eq!(plan.packages[package], "1.4.0");
    let refused = |result: Result<ResolvedPlan, Vec<ResolutionConflict>>| {
        let found = result.unwrap_err();
        (found[0].code.clone(), found[0].required_by.clone().unwrap())
    };
    let push = || "app.erp.push".to_string();
    assert_eq!(
        refused(with(package, "^2", &[(package, "1.4.0", true)])),
        ("version_conflict".into(), push())
    );
    assert_eq!(
        refused(with(package, "^1", &[])),
        ("missing_capability".into(), push())
    );
    // A port that fits is wired to its action, so one that is still named as a port has no fitting provider.
    let port = "port.fixture.ledger";
    assert_eq!(
        refused(with(port, "^1", &[(port, "2.0.0", false)])),
        ("version_conflict".into(), push())
    );
}

#[test]
fn an_optional_dependency_adds_nothing_but_has_to_fit_what_is_selected() {
    let mut own = contracts();
    let checkout = own
        .iter_mut()
        .find(|c| c.id == "checkout.purchase")
        .unwrap();
    checkout.dependencies.push(CapabilityDependency {
        capability_id: "inventory.reservations".into(),
        version_req: "^2".into(),
        optional: true,
    });
    let registry = registry(own);
    let none = BTreeMap::new();
    let mut declared = json!([{"id": "checkout.purchase", "version": "^1"}]);
    let plan = resolved(&profile(declared.clone(), json!([])), &registry, &none).unwrap();
    assert!(!plan.selected.contains_key("inventory.reservations"));
    declared
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "inventory.reservations", "version": "^1"}));
    let conflicts = resolved(&profile(declared, json!([])), &registry, &none).unwrap_err();
    assert_eq!(
        codes(&conflicts),
        [("version_conflict", "inventory.reservations")]
    );
    assert_eq!(
        conflicts[0].required_by.as_deref(),
        Some("checkout.purchase")
    );
}
