//! Proves that a shop's plan rests on real declarations: every built-in model resolves against the native modules, a module or app that is missing, inactive or in another version stops the plan, and an app takes part only when a model binds it.
use super::{ShopCapabilities, unmapped_task_actions};
use crate::apps::capability_tests::{bundled, every_field};
use crate::apps::system_index::services;
use crate::capabilities::OPERATIONS;
use crate::modular_commerce::{BusinessModelProfile, builtin_catalog, load_builtin_profile};
use crate::project::{self, Package};
use serde_json::{Value, json};
use veyndo_host::profile::owning_capability;
use veyndo_host::resolved_plan::ResolvedPlan;
use veyndo_host::tasks::SurfaceChannel::{self, Admin, Agent, Embed, Storefront};

/// The operator's service map for the installed ERP app, or none.
fn shop(packages: &[Package], bound: bool) -> ShopCapabilities {
    let digests: Vec<_> = packages.iter().map(|p| p.digest.as_str()).collect();
    let address = json!({"url": "http://erp.test", "approvedDigests": digests});
    let map = if bound {
        json!({"erp_handoff": address, "fixture_every_field": address})
    } else {
        json!({})
    };
    ShopCapabilities::new(|_| true, packages, &services(packages, &map, &json!({})))
}

fn model(id: &str, bound_apps: Value) -> BusinessModelProfile {
    let mut profile = load_builtin_profile(id).unwrap();
    profile.parameters.insert("boundApps".into(), bound_apps);
    profile
}

fn operations(plan: &ResolvedPlan, channel: SurfaceChannel) -> Vec<String> {
    plan.surface(channel)
        .tasks
        .into_iter()
        .flat_map(|task| task.actions)
        .map(|action| action.operation)
        .collect()
}

/// Codes and capabilities of the 409 a caller gets.
fn refusal(shop: &ShopCapabilities, profile: &BusinessModelProfile) -> Vec<(String, String)> {
    let error = shop.plan(profile).expect_err("a refused plan");
    assert_eq!(error.0.as_u16(), 409);
    error.problem()["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reason| {
            let field = |name: &str| reason[name].as_str().unwrap().to_owned();
            (field("code"), field("capabilityId"))
        })
        .collect()
}

#[test]
fn every_built_in_model_rests_on_declared_native_capabilities_and_known_operations() {
    let shop = shop(&[], false);
    for profile in builtin_catalog().unwrap() {
        let plan = shop.plan(profile).unwrap();
        for requirement in &profile.capabilities {
            let id = owning_capability(&requirement.id);
            assert!(
                project::declared_contracts()
                    .iter()
                    .any(|(_, contract)| contract.id == id),
                "{id} of {} is declared by no native module",
                profile.id
            );
            assert!(plan.selected.contains_key(id));
        }
        for channel in SurfaceChannel::ALL {
            let surface = plan.surface(channel);
            assert!(surface.missing_bindings.is_empty(), "{surface:?}");
            assert_eq!(surface.plan_digest, plan.digest);
            let offered = operations(&plan, channel);
            assert!(!offered.is_empty(), "{} {channel:?}", profile.id);
            for operation in offered {
                assert!(OPERATIONS.iter().any(|op| op.name == operation));
                assert!(
                    !matches!(channel, Storefront | Embed)
                        || project::shopper_operation(&operation),
                    "{operation} needs a merchant right"
                );
            }
        }
    }
    assert!(unmapped_task_actions().unwrap().is_empty());
}

#[test]
fn a_module_the_shop_does_not_run_or_that_declares_nothing_is_a_missing_capability() {
    let goods = load_builtin_profile("physical-goods").unwrap();
    let without = ShopCapabilities::new(|module| module != "payments", &[], &[]);
    let missing = |id: &str| ("missing_capability".to_string(), id.to_string());
    assert_eq!(refusal(&without, &goods), [missing("payments.settlement")]);
    // Business models are sold through agreements, whatever else they need.
    let without = ShopCapabilities::new(|module| module != "host", &[], &[]);
    assert_eq!(
        refusal(&without, &goods),
        [missing("commerce.eis.commit_agreement")]
    );
    // The automation module serves no operation, so it declares no capability a model could use.
    let automation = &project::compiled_catalog()["automation"];
    assert!(automation.operations.is_empty() && automation.capability.is_none());
    let mut undeclared = goods.clone();
    undeclared.capabilities[0].id = automation.id.clone();
    let all = shop(&[], false);
    assert_eq!(refusal(&all, &undeclared), [missing(&automation.id)]);
    let mut other_version = goods;
    let id = owning_capability(&other_version.capabilities[0].id).to_owned();
    other_version.capabilities[0].version = "^9".into();
    assert_eq!(
        refusal(&all, &other_version),
        [("version_conflict".into(), id)]
    );
}

#[test]
fn an_app_takes_part_only_where_a_model_binds_it_and_only_with_actions_the_shop_can_call() {
    let packages = [bundled("erp-handoff")];
    let served = shop(&packages, true);
    // An app whose name matches the model stays out until somebody binds it.
    let unbound = served.plan(&model("rental", json!([]))).unwrap();
    assert!(
        !operations(&unbound, Agent)
            .iter()
            .any(|name| name.starts_with("app."))
    );
    let rental = model("rental", json!([{"app": "erp_handoff", "version": "^0.2"}]));
    let bound = served.plan(&rental).unwrap();
    assert_ne!(bound.digest, unbound.digest);
    let admin = operations(&bound, Admin);
    assert!(admin.contains(&"app.erp_handoff.synchronize".to_string()));
    assert!(bound.missing_bindings().is_empty());

    // Without its service the app still keeps records; what the service would do is reported.
    let unserved = shop(&packages, false).plan(&rental).unwrap();
    let admin = operations(&unserved, Admin);
    assert!(admin.contains(&"app.erp_handoff.save_entries".to_string()));
    assert!(!admin.contains(&"app.erp_handoff.synchronize".to_string()));
    let missing: Vec<_> = unserved.missing_bindings().into_iter().collect();
    assert_eq!(
        missing,
        [
            "app.erp_handoff.receipts",
            "app.erp_handoff.reconcile",
            "app.erp_handoff.synchronize"
        ]
    );
}

#[test]
fn an_inactive_or_differently_versioned_app_stops_the_plan() {
    let app = |code: &str| vec![(code.to_string(), "app.erp_handoff".to_string())];
    let rental = model("rental", json!([{"app": "erp_handoff", "version": "^0.2"}]));
    let mut paused = bundled("erp-handoff");
    paused.active = false;
    assert_eq!(
        refusal(&shop(&[paused], true), &rental),
        app("missing_capability")
    );
    assert_eq!(
        refusal(&shop(&[], true), &rental),
        app("missing_capability")
    );
    let next = model("rental", json!([{"app": "erp_handoff", "version": "^3"}]));
    assert_eq!(
        refusal(&shop(&[bundled("erp-handoff")], true), &next),
        app("version_conflict")
    );
}

#[test]
fn a_bound_app_brings_the_packages_and_ports_it_depends_on() {
    let (full, _) = every_field();
    let needs = &full.manifest.distribution.as_ref().unwrap().dependencies[0];
    let key = format!("package.{}.{}", needs.publisher, needs.app);
    let profile = model("physical-goods", json!([full.manifest.id]));
    let refused = refusal(&shop(std::slice::from_ref(&full), true), &profile);
    assert!(
        refused.contains(&("missing_capability".into(), key.clone())),
        "{refused:?}"
    );
    assert!(
        refused.iter().any(|(_, id)| id.starts_with("port.")),
        "{refused:?}"
    );
}

#[test]
fn a_visitor_learns_what_is_unavailable_but_no_installed_version() {
    let next = model("rental", json!([{"app": "erp_handoff", "version": "^3"}]));
    let shop = shop(&[bundled("erp-handoff")], true);
    let error = shop.plan_for_visitor(&next).unwrap_err();
    assert_eq!(error.0.as_u16(), 409);
    assert_eq!(
        error.problem()["reasons"],
        json!([{"code": "version_conflict", "capabilityId": "app.erp_handoff"}])
    );
    assert!(!error.1.contains("0.2"));
}
