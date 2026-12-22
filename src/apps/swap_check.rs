//! Compares two app packages with the host's swap check. The capability bridge maps both manifests; their declared schemas, permissions and approvals replace what it summarises, so names, categories and missing translations neither hide nor invent a break.
use super::Manifest;
use super::capability_contract_bridge::manifest_to_capability_report_with_state;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_platform::domain::package_contract::{Contract, facts, permissions, tool_name};
use veyndo_app_platform::domain::package_swap::{Change, Offer};
use veyndo_host::capability_contract::{
    CapabilityContract, SwapBreak, SwapBreakKind, check_swap_compatibility,
};
use veyndo_host::tasks::SurfaceChannel;

/// What callers of `old` lose when `new` answers instead.
pub(super) fn changes(old: &Offer<'_>, new: &Offer<'_>) -> Vec<Change> {
    // A package without a contract declares nothing about its tools. Losing that description, as a
    // release from a stage does, makes agents ask for approval but changes no behaviour.
    let described = new.contract.is_some();
    let before = offered(old, old.contract.filter(|_| described));
    let after = offered(new, new.contract);
    let mut all: Vec<Change> = Vec::new();
    for (id, existing) in &before {
        let Some(candidate) = after.get(id) else {
            let removed = SwapBreak::of(SwapBreakKind::CapabilityRemoved, id);
            all.push(change(id, &removed));
            continue;
        };
        for found in check_swap_compatibility(existing, candidate).breaks {
            // The host calls a port; where else the operation can be reached is no part of that promise.
            if found.kind != SwapBreakKind::ChannelRemoved || old.port.is_none() {
                all.push(change(id, &found));
            }
        }
    }
    if old.port.is_none() {
        let app = format!("app.{}", old.manifest.id);
        let kept = places(new.manifest);
        for place in places(old.manifest).difference(&kept) {
            let lost = SwapBreak::of(SwapBreakKind::ChannelRemoved, *place);
            all.push(change(&app, &lost));
        }
    }
    all
}

/// Where a package appears in the interface. This belongs to the package, not to each of its operations.
fn places(m: &Manifest) -> BTreeSet<&'static str> {
    let surfaces = m.surfaces.iter().map(|s| s.location.as_str());
    let slots = m.slots.iter().map(|s| s.location.as_str());
    surfaces
        .chain(slots)
        .map(|location| match location {
            "admin.assistant" | "storefront.assistant" => "agent",
            l if l.starts_with("admin.") => "admin",
            _ => "storefront",
        })
        .collect()
}

fn change(capability: &str, found: &SwapBreak) -> Change {
    let kind = json!(found.kind);
    Change {
        capability: capability.into(),
        kind: kind.as_str().unwrap_or_default().into(),
        subject: found.subject.clone(),
        from: found.from.clone(),
        to: found.to.clone(),
        reason: found.to_string(),
    }
}

/// The contracts of an offer by capability; the one behind a port goes by the port's name.
fn offered(offer: &Offer<'_>, contract: Option<&Contract>) -> BTreeMap<String, CapabilityContract> {
    let m = offer.manifest;
    let mut found: BTreeMap<String, CapabilityContract> =
        manifest_to_capability_report_with_state(&skeleton(m), true)
            .contracts
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect();
    for action in &m.actions {
        let Some(c) = found.get_mut(&tool_name(m, action)) else {
            continue;
        };
        c.inputs = action.input_schema.clone();
        // An undeclared output promises nothing.
        c.outputs = action.output_schema.clone().unwrap_or_else(|| json!({}));
        c.permissions = permissions(action);
        if !action.public {
            // Visitors may call public actions; every other one needs a member of the shop.
            c.permissions.push("merchant".into());
        }
        c.preconditions.clear();
        // Agents lose an operation the package closes to them; people reach it through its places.
        c.ui_requirements
            .channels
            .retain(|channel| *channel == SurfaceChannel::Agent);
        let approval = facts(m, action, contract).0.requires_approval();
        for transition in &mut c.transitions {
            transition.requires_approval = approval;
        }
    }
    let Some(port) = offer.port else {
        return found;
    };
    let provided = m.actions.iter().find(|a| a.name == port.action);
    provided
        .and_then(|action| found.remove(&tool_name(m, action)))
        .map(|mut c| {
            c.id.clone_from(&port.name);
            for transition in &mut c.transitions {
                transition.action.clone_from(&port.name);
            }
            (port.name.clone(), c)
        })
        .into_iter()
        .collect()
}

/// The manifest with fixed descriptive parts, which the bridge validates but callers do not rely on.
/// The requested rights stay out as well: the merchant consents to each added one in the review.
fn skeleton(m: &Manifest) -> Manifest {
    let mut m = m.clone();
    m.version = "1.0.0".into();
    m.name = ["en", "de", "es"].map(|l| (l.into(), m.id.clone())).into();
    m.capability = None;
    m.category = None;
    m.permissions = vec!["package".into()];
    // The host runs whichever hooks and payment methods are active; no caller names this app for them.
    m.commerce_hooks = None;
    m.price_rules.clear();
    m.payment_provider = None;
    for action in &mut m.actions {
        action.input_schema = json!({"type": "object"});
        action.output_schema = None::<Value>;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn manifests() -> Vec<Manifest> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions/apps");
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path().join("manifest.json"))
            .filter(|path| path.is_file())
            .map(|path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap())
            .collect()
    }
    fn whole(manifest: &Manifest) -> Offer<'_> {
        Offer {
            manifest,
            contract: None,
            port: None,
        }
    }
    /// A quote service with a storefront place, a workflow and one public read.
    fn quotes() -> Manifest {
        serde_json::from_value(json!({
            "id": "acme_quotes", "version": "1.2.0", "coreApi": "1", "runtime": "declarative",
            "name": {"en": "Quotes"}, "permissions": ["data.read", "data.write"], "events": [],
            "slots": [{"location": "product.detail", "component": "quote", "label": {"en": "Quote"}}],
            "entities": [{
                "name": "quote", "publicRead": false,
                "fields": [{"name": "state", "kind": "string", "required": true, "indexed": false}],
                "workflow": {"field": "state", "initial": "draft", "transitions": [
                    {"from": "draft", "to": "sent"}, {"from": "sent", "to": "won"}]}
            }],
            "actions": [
                {"name": "quotes", "description": "Read quotes", "handler": "list", "entity": "quote", "public": true,
                 "inputSchema": {"type": "object", "properties": {"limit": {"type": "integer", "maximum": 50}}},
                 "outputSchema": {"type": "object", "required": ["total"], "properties": {"total": {"type": "integer"}}}},
                {"name": "save_quote", "description": "Write a quote", "handler": "save", "entity": "quote", "public": false,
                 "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}}
            ]
        }))
        .unwrap()
    }
    fn found(old: &Offer<'_>, new: &Offer<'_>) -> Vec<(String, String, String)> {
        changes(old, new)
            .into_iter()
            .map(|c| (c.capability, c.kind, c.subject))
            .collect()
    }

    #[test]
    fn every_operation_and_workflow_of_a_bundled_app_is_compared() {
        let apps = manifests();
        assert!(apps.len() >= 35, "got {}", apps.len());
        for m in &apps {
            let offered = offered(&whole(m), None);
            let flows = m.lifecycles.iter().filter(|l| !l.transitions.is_empty());
            let workflows = m.entities.iter().filter_map(|e| e.workflow.as_ref());
            let expected = m.actions.len()
                + flows.count()
                + workflows.filter(|w| !w.transitions.is_empty()).count();
            assert_eq!(offered.len(), expected, "{}", m.id);
            assert_eq!(changes(&whole(m), &whole(m)), [], "{}", m.id);
            // Whatever an app offers is missed when it disappears.
            let mut empty = m.clone();
            empty.actions.clear();
            empty.lifecycles.clear();
            for entity in &mut empty.entities {
                entity.workflow = None;
            }
            let lost = changes(&whole(m), &whole(&empty));
            assert_eq!(lost.len(), expected, "{}", m.id);
            assert!(lost.iter().all(|c| c.kind == "capability_removed"));
        }
    }

    #[test]
    fn descriptive_changes_are_free_and_missing_translations_hide_nothing() {
        let old = quotes();
        let mut next = old.clone();
        next.version = "1.3.0".into();
        next.name = [("fr".to_string(), "Devis".to_string())].into();
        next.category = Some("sales".into());
        next.permissions.push("customers.read".into());
        next.actions[0].description = "Read every quote".into();
        next.actions[0].input_schema["properties"]["limit"]["maximum"] = json!(100);
        next.actions[0].output_schema.as_mut().unwrap()["properties"]["open"] =
            json!({"type": "integer"});
        let mut extra = next.actions[1].clone();
        extra.name = "import_quote".into();
        next.actions.push(extra);
        assert_eq!(changes(&whole(&old), &whole(&next)), []);
    }

    #[test]
    fn each_real_break_names_the_operation_and_the_rule() {
        let old = quotes();
        type Edit = fn(&mut Manifest);
        let cases: [(Edit, &str, &str, &str); 10] = [
            (
                |m| {
                    m.actions[0].output_schema.as_mut().unwrap()["properties"]["total"] =
                        json!({"type": "string"});
                },
                "app.acme_quotes.quotes",
                "type_changed",
                "output.total",
            ),
            (
                |m| m.actions[0].input_schema["properties"]["limit"]["maximum"] = json!(10),
                "app.acme_quotes.quotes",
                "limit_tightened",
                "input.limit",
            ),
            (
                |m| m.actions[0].output_schema = None,
                "app.acme_quotes.quotes",
                "type_changed",
                "output",
            ),
            (
                |m| m.actions[0].public = false,
                "app.acme_quotes.quotes",
                "permission_added",
                "merchant",
            ),
            (
                |m| {
                    m.actions[1]
                        .required_permissions
                        .push("orders.refund".into())
                },
                "app.acme_quotes.save_quote",
                "permission_added",
                "orders.refund",
            ),
            (
                |m| m.actions[1].name = "write_quote".into(),
                "app.acme_quotes.save_quote",
                "capability_removed",
                "app.acme_quotes.save_quote",
            ),
            (
                |m| {
                    m.entities[0].workflow.as_mut().unwrap().transitions.pop();
                },
                "app.acme_quotes.workflow.quote",
                "state_removed",
                "won",
            ),
            (
                |m| m.entities[0].workflow.as_mut().unwrap().initial = "sent".into(),
                "app.acme_quotes.workflow.quote",
                "initial_state_changed",
                "initialState",
            ),
            (
                |m| m.actions[1].mcp = Some(false),
                "app.acme_quotes.save_quote",
                "channel_removed",
                "agent",
            ),
            (
                |m| m.slots.clear(),
                "app.acme_quotes",
                "channel_removed",
                "storefront",
            ),
        ];
        for (edit, capability, kind, subject) in cases {
            let mut next = old.clone();
            edit(&mut next);
            let all = found(&whole(&old), &whole(&next));
            assert_eq!(
                all[0],
                (capability.into(), kind.into(), subject.into()),
                "{all:?}"
            );
            // A dropped workflow step also loses its transition, and what the saving action asks for or
            // closes reaches the workflow it runs; everything else is one break.
            let two = kind == "state_removed" || ["orders.refund", "agent"].contains(&subject);
            assert_eq!(all.len(), if two { 2 } else { 1 }, "{all:?}");
        }
    }

    #[test]
    fn a_declaration_that_drops_the_approval_is_a_break_and_a_lost_declaration_is_not() {
        let m = quotes();
        let declared: Contract = serde_json::from_value(json!({
            "app": m.id, "version": m.version,
            "tools": {"save_quote": {"reversibility": {"kind": "reversible"}, "risk": "low"}}
        }))
        .unwrap();
        let bare = Contract::default();
        let with = |contract| Offer {
            contract: Some(contract),
            ..whole(&m)
        };
        let save = "app.acme_quotes.save_quote".to_string();
        assert_eq!(
            found(&whole(&m), &with(&declared)),
            [(save.clone(), "approval_removed".into(), "save_quote".into())]
        );
        assert_eq!(
            found(&with(&declared), &with(&bare)),
            [(save, "approval_added".into(), "save_quote".into())]
        );
        assert_eq!(found(&with(&declared), &whole(&m)), []);
    }

    #[test]
    fn a_port_is_compared_by_its_interface_whatever_app_and_action_answer() {
        let old = quotes();
        let mut other = quotes();
        other.id = "other_quotes".into();
        other.slots.clear();
        other.entities.clear();
        other.actions.remove(1);
        other.actions[0].name = "offers".into();
        other.actions[0].entity = None;
        let port = |m: &Manifest| veyndo_app_platform::domain::package_contract::ProvidedPort {
            name: "acme.quotes".into(),
            version: "1.0.0".into(),
            action: m.actions[0].name.clone(),
            input_schema: m.actions[0].input_schema.clone(),
            output_schema: m.actions[0].output_schema.clone().unwrap(),
        };
        let compare = |new: &Manifest| {
            let (was, is) = (port(&old), port(new));
            let offer = |manifest, port| Offer {
                manifest,
                contract: None,
                port: Some(port),
            };
            found(&offer(&old, &was), &offer(new, &is))
        };
        assert_eq!(compare(&other), []);
        other.actions[0].output_schema.as_mut().unwrap()["properties"]["total"] =
            json!({"type": "string"});
        other.actions[0].public = false;
        let port = "acme.quotes".to_string();
        assert_eq!(
            compare(&other),
            [
                (port.clone(), "type_changed".into(), "output.total".into()),
                (port, "permission_added".into(), "merchant".into()),
            ]
        );
    }
}
