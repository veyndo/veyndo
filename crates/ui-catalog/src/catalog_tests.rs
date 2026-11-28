//! Drift between the TypeScript source and this copy, every catalog example, and the validator's negative controls.
use crate::catalog::{SOURCE, catalog};
use crate::schema::pattern_compiles;
use crate::{
    Admission, CATALOG_ID, Code, Data, HostComponent, Node, SlotRule, Surface, a2ui, tree, validate,
};
use serde_json::{Value, json};

fn codes(document: &Value, admission: &Admission<'_>) -> Vec<Code> {
    validate(document, admission)
        .problems
        .into_iter()
        .map(|p| p.code)
        .collect()
}

fn walk_strings<'v>(value: &'v Value, out: &mut Vec<&'v str>) {
    match value {
        Value::String(text) => out.push(text),
        Value::Array(items) => items.iter().for_each(|v| walk_strings(v, out)),
        Value::Object(map) => map.values().for_each(|v| walk_strings(v, out)),
        _ => {}
    }
}

fn walk_patterns(schema: &Value, out: &mut Vec<String>) {
    match schema {
        Value::Object(map) => {
            if let Some(Value::String(pattern)) = map.get("pattern") {
                out.push(pattern.clone());
            }
            map.values().for_each(|v| walk_patterns(v, out));
        }
        Value::Array(items) => items.iter().for_each(|v| walk_patterns(v, out)),
        _ => {}
    }
}

#[test]
fn the_server_copy_is_the_generated_frontend_catalog() {
    // Regenerate both with `WRITE_COMPONENT_CATALOG=1 npm test -- component-catalog` in frontend/.
    assert_eq!(
        SOURCE,
        include_str!("../../../frontend/src/kit/catalog/catalog.json"),
        "crates/ui-catalog/catalog.json drifted from frontend/src/kit/catalog/catalog.json"
    );
    let catalog = catalog();
    assert_eq!(catalog.id, CATALOG_ID);
    assert!(catalog.formats.contains(&"a2ui/1.0".to_string()));
    assert_eq!(catalog.surfaces, ["studio", "storefront", "app", "mcp-app"]);
}

#[test]
fn every_schema_keyword_and_pattern_is_understood_by_the_server() {
    let mut patterns = Vec::new();
    for entry in &catalog().entries {
        walk_patterns(&entry.props, &mut patterns);
        walk_patterns(
            &Value::from(entry.events.values().cloned().collect::<Vec<_>>()),
            &mut patterns,
        );
    }
    assert!(!patterns.is_empty());
    for pattern in patterns {
        assert!(
            pattern_compiles(&pattern),
            "pattern {pattern} needs a lookaround-free form"
        );
    }
}

#[test]
fn every_catalog_example_passes_on_its_surfaces() {
    let raw: Value = serde_json::from_str(SOURCE).unwrap();
    let mut checked = 0;
    for entry in raw["entries"].as_array().unwrap() {
        for example in entry["examples"].as_array().unwrap() {
            let document =
                json!({"format":"veyndo-ui/1","catalog":CATALOG_ID,"root":example["root"]});
            let mut strings = Vec::new();
            walk_strings(&example["root"], &mut strings);
            let origins = strings
                .iter()
                .filter(|s| s.starts_with("https://"))
                .filter_map(|s| url::Url::parse(s).ok())
                .map(|u| u.origin().ascii_serialization())
                .collect::<Vec<_>>();
            let actions = strings.clone();
            for surface in entry["surfaces"].as_array().unwrap() {
                let surface = match surface.as_str().unwrap() {
                    "studio" => Surface::Studio,
                    "storefront" => Surface::Storefront,
                    "app" => Surface::App,
                    _ => Surface::McpApp,
                };
                let any = |_: &str| true;
                let admission = Admission {
                    data: Data::Paths(&any),
                    actions: &actions,
                    origins: &origins,
                    ..Admission::new(surface)
                };
                let report = validate(&document, &admission);
                assert!(
                    report.ok(),
                    "{} {}: {}",
                    entry["name"],
                    example["id"],
                    report.summary()
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 40, "{checked}");
}

fn card() -> Node {
    Node::new("Card")
        .prop("title", "Delivery")
        .child(Node::new("Text").prop("text", "Ships in two days."))
}

#[test]
fn a_built_document_with_bound_data_passes() {
    let data = json!({"order":{"number":"10042","state":"paid"}});
    let doc = tree(
        Node::new("Stack")
            .child(card())
            .child(
                Node::new("Badge")
                    .bind("text", "/order/state")
                    .prop("tone", "positive"),
            )
            .child(Node::new("Heading").bind("text", "/order/number")),
    );
    let admission = Admission {
        data: Data::Values(&data),
        ..Admission::new(Surface::McpApp)
    };
    let report = validate(&doc, &admission);
    assert!(report.ok(), "{}", report.summary());
}

#[test]
fn negative_controls_refuse_what_the_frontend_refuses() {
    let mcp = Admission::new(Surface::McpApp);
    let one = |node: Node| tree(Node::new("Stack").child(node));
    // Unknown component and code-only entries.
    assert_eq!(
        codes(&one(Node::new("Script")), &mcp),
        [Code::UnknownComponent]
    );
    assert_eq!(
        codes(&one(Node::new("Dialog").prop("title", "x")), &mcp),
        [Code::NotAdmitted]
    );
    // A storefront-only pattern is not admitted on mcp-app.
    assert_eq!(
        codes(&one(Node::new("OrderList").bind("orders", "/o")), &mcp),
        [Code::NotAdmitted]
    );
    // Markup, handlers and unknown props.
    assert_eq!(
        codes(&one(Node::new("Text").prop("text", "<b>x</b>")), &mcp),
        [Code::UnsafeHtml]
    );
    assert_eq!(
        codes(
            &one(Node::new("Text").prop("text", "x").prop("onClick", "y")),
            &mcp
        ),
        [Code::UnsafeHtml]
    );
    assert_eq!(
        codes(
            &one(Node::new("Text").prop("text", "x").prop("colour", "y")),
            &mcp
        ),
        [Code::InvalidProps]
    );
    assert_eq!(
        codes(&one(Node::new("Text").prop("text", "a\u{7}b")), &mcp),
        [Code::InvalidProps]
    );
    assert_eq!(codes(&one(Node::new("Text")), &mcp), [Code::InvalidProps]);
    assert_eq!(
        codes(
            &one(Node::new("Heading").prop("text", "x").prop("level", 1)),
            &mcp
        ),
        [Code::InvalidProps]
    );
    assert_eq!(
        codes(&one(Node::new("Text").prop("text", "x".repeat(4001))), &mcp),
        [Code::InvalidProps]
    );
    // Required accessible names are not blank.
    assert_eq!(
        codes(&one(Node::new("Spinner").prop("label", "  ")), &mcp),
        [Code::InvalidProps]
    );
}

#[test]
fn negative_controls_for_urls() {
    let mcp = Admission::new(Surface::McpApp);
    let one = |node: Node| tree(Node::new("Stack").child(node));
    // URLs: schemes, protocol-relative, credentials and unadmitted origins.
    for src in [
        "javascript:alert(1)",
        "//evil.example/x.png",
        "https://u:p@shop.example/x.png",
        "/a b.png",
    ] {
        let node = Node::new("Image").prop("src", src).prop("alt", "x");
        assert_eq!(codes(&one(node), &mcp), [Code::UnsafeUrl], "{src}");
    }
    let image = Node::new("Image")
        .prop("src", "https://cdn.example/x.png")
        .prop("alt", "x");
    assert_eq!(codes(&one(image.clone()), &mcp), [Code::UnsafeUrl]);
    let origins = ["https://cdn.example".to_string()];
    assert!(
        validate(
            &one(image),
            &Admission {
                origins: &origins,
                ..Admission::new(Surface::McpApp)
            }
        )
        .ok()
    );
    assert!(
        validate(
            &one(Node::new("Image")
                .prop("src", "/media/x.png")
                .prop("alt", "x")),
            &mcp
        )
        .ok()
    );
}

#[test]
fn negative_controls_for_data() {
    let mcp = Admission::new(Surface::McpApp);
    let one = |node: Node| tree(Node::new("Stack").child(node));
    // Data: unresolved bindings, host data stated as literals, documents that carry data.
    let data = json!({"product":{"name":"Coat"}});
    let with_data = Admission {
        data: Data::Values(&data),
        ..Admission::new(Surface::McpApp)
    };
    assert_eq!(
        codes(
            &one(Node::new("Text").bind("text", "/product/price")),
            &with_data
        ),
        [Code::DataNotAdmitted]
    );
    assert_eq!(
        codes(
            &one(Node::new("Text").bind("text", "/product/__proto__")),
            &with_data
        ),
        [Code::DataNotAdmitted]
    );
    assert_eq!(
        codes(&one(Node::new("Text").bind("text", "/product")), &with_data),
        [Code::InvalidProps]
    );
    assert_eq!(
        codes(&one(Node::new("Text").bind("text", "/product/name")), &mcp),
        [Code::DataNotAdmitted]
    );
    let literal = Node::new("ProductCard").prop("product", json!({"id":"a","name":"A","price":1}));
    assert_eq!(codes(&one(literal), &with_data), [Code::DataNotAdmitted]);
    let mut carrying = one(Node::new("Text").prop("text", "x"));
    carrying["data"] = json!({"secret":1});
    assert_eq!(codes(&carrying, &mcp), [Code::DataNotAdmitted]);
    let model = json!([{"version":"1.0","createSurface":{"surfaceId":"s","catalogId":CATALOG_ID}},
        {"version":"1.0","updateDataModel":{"surfaceId":"s","value":{}}}]);
    assert_eq!(codes(&model, &mcp), [Code::DataNotAdmitted]);
}

#[test]
fn negative_controls_for_actions_slots_and_limits() {
    let mcp = Admission::new(Surface::McpApp);
    let one = |node: Node| tree(Node::new("Stack").child(node));
    // Actions are admitted by name only.
    let button = Node::new("Button").prop("label", "Buy").action("buy");
    assert_eq!(codes(&one(button.clone()), &mcp), [Code::Action]);
    let actions = ["buy"];
    assert!(
        validate(
            &one(button),
            &Admission {
                actions: &actions,
                ..Admission::new(Surface::McpApp)
            }
        )
        .ok()
    );
    assert_eq!(
        codes(
            &one(Node::new("Text").prop("text", "x").action("buy")),
            &mcp
        ),
        [Code::Action]
    );
    // Slots and placement.
    assert_eq!(
        codes(
            &one(Node::new("TabPanel").prop("id", "a").prop("label", "A")),
            &mcp
        ),
        [Code::Placement]
    );
    let card = Node::new("Card")
        .prop("title", "x")
        .slot("footer", Node::new("Text").prop("text", "x"));
    assert_eq!(codes(&one(card), &mcp), [Code::Slot]);
    // Catalog, format and limits.
    let mut foreign = one(Node::new("Text").prop("text", "x"));
    foreign["catalog"] = json!("other:catalog/1");
    assert_eq!(codes(&foreign, &mcp), [Code::Catalog]);
    assert_eq!(codes(&json!("root = Stack([])"), &mcp), [Code::Format]);
    assert_eq!(
        codes(&json!({"format":"html","root":"<p>"}), &mcp),
        [Code::Format]
    );
    let mut deep = Node::new("Text").prop("text", "x");
    for _ in 0..16 {
        deep = Node::new("Stack").child(deep);
    }
    assert_eq!(codes(&tree(deep), &mcp), [Code::Limits]);
    let wide =
        tree(Node::new("Stack").children((0..400).map(|_| Node::new("Text").prop("text", "x"))));
    assert_eq!(codes(&wide, &mcp), [Code::Limits]);
    let cycle = a2ui(
        "s",
        CATALOG_ID,
        vec![
            json!({"id":"root","component":"Stack","children":["a"]}),
            json!({"id":"a","component":"Stack","children":["root"]}),
        ],
    );
    assert_eq!(codes(&cycle, &mcp), [Code::Format]);
}

#[test]
fn host_components_take_no_props_and_never_shadow_the_catalog() {
    let host = |names: &[&str]| {
        let mut host = std::collections::BTreeMap::new();
        host.insert(
            "Workspace".to_string(),
            HostComponent {
                slots: [("children".to_string(), SlotRule::of(names, Some(2)))].into(),
            },
        );
        host.insert("Directory".to_string(), HostComponent::default());
        host
    };
    let catalogs = ["veyndo:studio-workspace-v1"];
    let admission = Admission {
        host: host(&["Directory"]),
        catalogs: &catalogs,
        ..Admission::new(Surface::Studio)
    };
    let document = |children: Vec<Value>| {
        let mut components = vec![json!({"id":"root","component":"Workspace",
            "children": (0..children.len()).map(|i| format!("panel_{i}")).collect::<Vec<_>>()})];
        components.extend(children.into_iter().enumerate().map(|(i, mut c)| {
            c["id"] = json!(format!("panel_{i}"));
            c
        }));
        a2ui("studio_workspace", catalogs[0], components)
    };
    assert!(
        validate(
            &document(vec![json!({"component":"Directory"})]),
            &admission
        )
        .ok()
    );
    assert_eq!(
        codes(
            &document(vec![json!({"component":"Directory","entity":"orders"})]),
            &admission
        ),
        [Code::InvalidProps]
    );
    assert_eq!(
        codes(
            &document(vec![json!({"component":"Text","text":"x"})]),
            &admission
        ),
        [Code::Slot]
    );
    let three = vec![json!({"component":"Directory"}); 3];
    assert_eq!(codes(&document(three), &admission), [Code::Slot]);
    // The workspace catalog is accepted only where the host names it.
    let plain = Admission {
        host: host(&["Directory"]),
        ..Admission::new(Surface::Studio)
    };
    assert_eq!(
        codes(&document(vec![json!({"component":"Directory"})]), &plain),
        [Code::Catalog]
    );
    let mut shadow = host(&[]);
    shadow.insert("Text".into(), HostComponent::default());
    let shadowing = Admission {
        host: shadow,
        catalogs: &catalogs,
        ..Admission::new(Surface::Studio)
    };
    assert_eq!(codes(&document(vec![]), &shadowing), [Code::Catalog]);
}

#[test]
fn data_known_by_shape_admits_only_declared_paths() {
    let declared = |path: &str| path.starts_with("/rows/0/") || path == "/arguments/filter/segment";
    let admission = Admission {
        data: Data::Paths(&declared),
        ..Admission::new(Surface::App)
    };
    let doc = tree(
        Node::new("Card")
            .bind("title", "/rows/0/title")
            .child(Node::new("Text").bind("text", "/rows/0/body")),
    );
    assert!(validate(&doc, &admission).ok());
    let outside = tree(Node::new("Text").bind("text", "/result/secret"));
    assert_eq!(codes(&outside, &admission), [Code::DataNotAdmitted]);
    // Required props stay required; literal props are still checked.
    assert_eq!(
        codes(&tree(Node::new("Text")), &admission),
        [Code::InvalidProps]
    );
    let markup = tree(
        Node::new("Card")
            .bind("title", "/rows/0/title")
            .prop("level", 9),
    );
    assert_eq!(codes(&markup, &admission), [Code::InvalidProps]);
}
