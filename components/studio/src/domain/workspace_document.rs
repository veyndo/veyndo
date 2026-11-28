//! The working view the Studio agent assembles, as a validated A2UI v1.0 document of the native workspace controls.
//!
//! The admitted list view (`entity`, `criteria`, `components`) selects reviewed native controls; this module states
//! them as one A2UI surface of the workspace catalog (`veyndo:studio-workspace-v1`) whose `Workspace` root holds
//! `Directory`, `Intake` and `ShippingPolicy`. The same component-catalog validator that checks app and MCP
//! documents checks it before it is stored with the proposal; the Studio renderer validates it again. Model output
//! never supplies the document: admission replaces whatever a candidate carried.
use crate::domain::proposal::View;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{Result, bad};
use veyndo_ui_catalog::{Admission, HostComponent, SlotRule, Surface, a2ui, validate};

/// The catalog of the native workspace controls; Studio's renderer admits it next to the component catalog.
pub const CATALOG: &str = "veyndo:studio-workspace-v1";
/// The A2UI surface id of the working view.
pub const SURFACE: &str = "studio_workspace";
/// The native controls a working view may hold.
const CONTROLS: [&str; 3] = ["Directory", "Intake", "ShippingPolicy"];

/// The native controls of the workspace catalog, as host components of the Studio surface.
fn host() -> BTreeMap<String, HostComponent> {
    let mut host = BTreeMap::from([(
        "Workspace".to_string(),
        HostComponent {
            slots: BTreeMap::from([("children".to_string(), SlotRule::of(&CONTROLS, Some(3)))]),
        },
    )]);
    for control in CONTROLS {
        host.insert(control.to_string(), HostComponent::default());
    }
    host
}

/// The controls an admitted view shows; the intake only with catalogue write rights.
fn controls(view: &View, can_write_catalog: bool) -> Vec<&'static str> {
    view.components
        .iter()
        .filter_map(|component| match component.as_str() {
            "records" => Some("Directory"),
            "intake" if can_write_catalog => Some("Intake"),
            "shippingPolicy" => Some("ShippingPolicy"),
            _ => None,
        })
        .collect()
}

/// The validated A2UI document of an admitted view.
pub fn document(view: &View, can_write_catalog: bool) -> Result<Value> {
    let controls = controls(view, can_write_catalog);
    // Panel ids follow the SDK A2UI adapter (`panel_<view>`), so client and server documents agree.
    let ids = controls
        .iter()
        .map(|control| format!("panel_{control}"))
        .collect::<Vec<_>>();
    let mut components = vec![json!({"id": "root", "component": "Workspace", "children": ids})];
    components.extend(
        controls
            .iter()
            .zip(&ids)
            .map(|(control, id)| json!({"id": id, "component": control})),
    );
    let document = a2ui(SURFACE, CATALOG, components);
    let admission = Admission {
        host: host(),
        catalogs: &[CATALOG],
        ..Admission::new(Surface::Studio)
    };
    let report = validate(&document, &admission);
    if !report.ok() {
        return Err(bad(format!("Working view refused: {}", report.summary())));
    }
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_ui_catalog::{Code, validate};

    fn view(entity: &str, components: &[&str]) -> View {
        View {
            entity: entity.into(),
            criteria: json!({}),
            components: components.iter().map(|c| c.to_string()).collect(),
        }
    }

    #[test]
    fn an_admitted_view_becomes_an_a2ui_document_of_native_controls() {
        let document = document(
            &view("orders", &["records", "details", "shippingPolicy"]),
            false,
        )
        .unwrap();
        assert_eq!(document[0]["createSurface"]["catalogId"], CATALOG);
        let components = &document[1]["updateComponents"]["components"];
        assert_eq!(
            components[0],
            json!({"id":"root","component":"Workspace",
            "children":["panel_Directory","panel_ShippingPolicy"]})
        );
        assert_eq!(components[2]["component"], "ShippingPolicy");
        // The intake needs catalogue write rights.
        let read_only = super::document(&view("products", &["records", "intake"]), false).unwrap();
        assert_eq!(
            read_only[1]["updateComponents"]["components"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let writer = super::document(&view("products", &["records", "intake"]), true).unwrap();
        assert_eq!(
            writer[1]["updateComponents"]["components"][2]["component"],
            "Intake"
        );
    }

    #[test]
    fn the_server_document_matches_the_shared_fixture() {
        let fixture: Value =
            serde_json::from_str(include_str!("working-view.fixture.json")).unwrap();
        let view: View = serde_json::from_value(fixture["view"].clone()).unwrap();
        let writes = fixture["rights"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == "catalog.write");
        assert_eq!(document(&view, writes).unwrap(), fixture["document"]);
    }

    #[test]
    fn the_validator_refuses_what_a_model_could_inject() {
        let admission = Admission {
            host: host(),
            catalogs: &[CATALOG],
            ..Admission::new(Surface::Studio)
        };
        let codes = |document: &Value| {
            validate(document, &admission)
                .problems
                .into_iter()
                .map(|p| p.code)
                .collect::<Vec<_>>()
        };
        let injected = a2ui(
            SURFACE,
            CATALOG,
            vec![
                json!({"id":"root","component":"Workspace","children":["a"]}),
                json!({"id":"a","component":"Directory","entity":"customers","criteria":{"email":"x"}}),
            ],
        );
        assert_eq!(codes(&injected), [Code::InvalidProps]);
        let foreign = a2ui(
            SURFACE,
            CATALOG,
            vec![
                json!({"id":"root","component":"Workspace","children":["a"]}),
                json!({"id":"a","component":"Frame","src":"https://evil.example"}),
            ],
        );
        assert_eq!(codes(&foreign), [Code::UnknownComponent]);
        let data = json!([{"version":"1.0","createSurface":{"surfaceId":SURFACE,"catalogId":CATALOG}},
            {"version":"1.0","updateDataModel":{"surfaceId":SURFACE,"value":{"orders":[]}}}]);
        assert_eq!(codes(&data), [Code::DataNotAdmitted]);
    }
}
