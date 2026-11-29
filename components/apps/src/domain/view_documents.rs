//! App view documents: package validation against the component catalog and the view's declared read, and delivery.
//!
//! The package contract (`contract.json` next to the manifest) may declare `views.<view id>.<language>`: one catalog
//! document (`veyndo-ui/1` or A2UI v1.0) per content language for a native assistant view of the manifest. It is
//! stored with the package version and shown in conversations on the `app` surface instead of the framed view. The host admits only the read it
//! ran, so a document may bind only:
//!
//! - `/arguments/<declared input property>…` of the surface's list action,
//! - `/result/elements/<n>/<id | revision | untranslated field>…` and `/result/{limit,hasMore,nextCursor}`,
//! - `/rows/<n>/<id | revision | field>…`, the result rows with translatable fields resolved in the reader's
//!   language chain (the conversation host derives them; translatable fields bind only here).
//!
//! The document carries no actions, no external origins and no host components. The frontend validates it again.
use crate::domain::action_inputs::InputProperties;
use crate::domain::package_contract::Contract;
use serde_json::Value;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::surfaces::{Surface, assistant_location};
use veyndo_app_model::{Action, Entity};
use veyndo_core::localized::valid_locale_key;
use veyndo_core::{Error, Result};
use veyndo_ui_catalog::{Admission, Data, Surface as UiSurface, validate as check};

/// The most content languages one view document declares.
const LANGUAGES: usize = 32;

/// The read a view document binds to: the assistant surface's list action and its entity.
struct Read<'a> {
    action: &'a Action,
    entity: &'a Entity,
}

fn read<'a>(m: &'a Manifest, view: &str) -> Option<Read<'a>> {
    if !m.views.iter().any(|v| v.id == view) {
        return None;
    }
    let surface = m
        .surfaces
        .iter()
        .find(|s| s.ui_path == format!("native/{view}") && assistant_location(&s.location))?;
    let action = m
        .actions
        .iter()
        .find(|a| Some(&a.name) == surface.actions.first() && a.handler == "list")?;
    let entity = m
        .entities
        .iter()
        .find(|e| Some(&e.name) == action.entity.as_ref())?;
    Some(Read { action, entity })
}

fn segments(path: &str) -> Vec<String> {
    path.strip_prefix('/')
        .map(|rest| {
            rest.split('/')
                .map(|p| p.replace("~1", "/").replace("~0", "~"))
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a binding path stays inside the declared read.
fn admitted(read: &Read<'_>, path: &str) -> bool {
    let parts = segments(path);
    let index = |p: &String| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit());
    let field = |name: &str, translated: bool| {
        name == "id"
            || name == "revision"
            || read
                .entity
                .fields
                .iter()
                .any(|f| f.name == name && (translated || !f.translatable))
    };
    match parts
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["arguments", name, ..] => InputProperties::of(&read.action.input_schema)
            .properties
            .contains_key(*name),
        ["result", "limit" | "hasMore" | "nextCursor"] => true,
        ["result", "elements", n, name, ..] => index(&n.to_string()) && field(name, false),
        ["rows", n, name, ..] => index(&n.to_string()) && field(name, true),
        _ => false,
    }
}

/// The most view documents one package contract declares.
const VIEWS: usize = 16;

/// Checks every view document of a package contract; refusals name the JSON pointer in the contract.
pub fn validate(m: &Manifest, c: &Contract) -> Result<()> {
    if c.views.len() > VIEWS {
        return Err(Error::validation(
            "/views",
            format!("Declare documents for at most {VIEWS} views"),
        ));
    }
    for (view, documents) in &c.views {
        let at = format!("/views/{view}");
        let Some(read) = read(m, view) else {
            return Err(Error::validation(
                &at,
                "A view document needs a native view of the manifest shown on an admin.assistant or storefront.assistant surface bound to a list action".into(),
            ));
        };
        if documents.is_empty() || documents.len() > LANGUAGES {
            return Err(Error::validation(
                &at,
                format!("Declare a document for 1 to {LANGUAGES} languages"),
            ));
        }
        for (locale, document) in documents {
            let at = format!("{at}/{locale}");
            if !valid_locale_key(locale) {
                return Err(Error::validation(
                    &at,
                    format!("{locale} is not a language key"),
                ));
            }
            let paths = |path: &str| admitted(&read, path);
            let report = check(
                document,
                &Admission {
                    data: Data::Paths(&paths),
                    ..Admission::new(UiSurface::App)
                },
            );
            if !report.ok() {
                return Err(Error::validation(
                    &at,
                    format!("View document refused: {}", report.summary()),
                ));
            }
        }
    }
    Ok(())
}

/// The document of the view surface `s` shows, in the first language of `chain` the contract declares, with the
/// entity's translatable field names.
pub fn localized(
    m: &Manifest,
    c: Option<&Contract>,
    s: &Surface,
    chain: &[&str],
) -> Option<(Value, Vec<String>)> {
    let view = s.ui_path.strip_prefix("native/")?;
    let documents = c?.views.get(view)?;
    let document = chain.iter().find_map(|locale| documents.get(*locale))?;
    let read = read(m, view)?;
    let translatable = read
        .entity
        .fields
        .iter()
        .filter(|f| f.translatable)
        .map(|f| f.name.clone())
        .collect();
    Some((document.clone(), translatable))
}

#[cfg(test)]
mod tests {
    use super::{localized, validate};
    use crate::domain::package_contract::Contract;
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;

    fn manifest() -> Manifest {
        serde_json::from_str(include_str!(
            "../../../../extensions/apps/assistant-examples/mcp-app.json"
        ))
        .unwrap()
    }
    fn bundled() -> Contract {
        serde_json::from_str(include_str!(
            "../../../../extensions/apps/assistant-examples/mcp-app.contract.json"
        ))
        .unwrap()
    }
    fn contract(view: &str, documents: Value) -> Contract {
        let m = manifest();
        serde_json::from_value(
            json!({"app": m.id, "version": m.version, "views": {view: documents}}),
        )
        .unwrap()
    }
    fn tree(root: Value) -> Value {
        json!({"format":"veyndo-ui/1","catalog":"veyndo:components/1","root":root})
    }

    #[test]
    fn the_bundled_product_guide_contract_declares_valid_documents() {
        let (m, c) = (manifest(), bundled());
        validate(&m, &c).unwrap();
        crate::domain::package_contract::validate(&m, &c, &json!({})).unwrap();
        let shopper = m.surfaces.iter().find(|s| s.id == "shopper").unwrap();
        let (document, translatable) =
            localized(&m, Some(&c), shopper, &["fr-FR", "fr", "en-GB", "en"]).unwrap();
        assert!(document.to_string().contains("/rows/0/title"));
        assert!(document.to_string().contains("Demandez"));
        assert_eq!(translatable, ["title", "body"]);
        assert!(localized(&m, Some(&c), shopper, &["xx"]).is_none());
        assert!(localized(&m, None, shopper, &["en"]).is_none());
        // The template ships the same documents for its copy of the package.
        let template: Value = serde_json::from_str(include_str!(
            "../../../../templates/shopper-guide/contract.json"
        ))
        .unwrap();
        assert_eq!(template["views"], serde_json::to_value(&c.views).unwrap());
    }

    #[test]
    fn documents_bind_only_the_declared_read_and_known_components() {
        let m = manifest();
        let card = |path: &str| {
            contract(
                "merchant_results",
                json!({"en": tree(json!({"component":"Card","props":{"title":{"path":path}}}))}),
            )
        };
        assert!(validate(&m, &card("/rows/0/title")).is_ok());
        assert!(validate(&m, &card("/result/elements/2/segment")).is_ok());
        assert!(validate(&m, &card("/arguments/filter/segment")).is_ok());
        for refused in [
            "/result/elements/0/title",
            "/rows/0/secret",
            "/arguments/session",
            "/customer/email",
            "/result/elements/x/id",
        ] {
            let error = validate(&m, &card(refused)).unwrap_err();
            assert_eq!(
                error.problem()["pointer"],
                "/views/merchant_results/en",
                "{refused}"
            );
            assert!(error.1.contains("data-not-admitted"), "{refused}");
        }
        let with = |root: Value| contract("merchant_results", json!({"en": tree(root)}));
        assert!(
            validate(&m, &with(json!({"component":"Script","props":{}})))
                .unwrap_err()
                .1
                .contains("unknown-component")
        );
        assert!(
            validate(
                &m,
                &with(json!({"component":"Text","props":{"text":"<script>x</script>"}}))
            )
            .is_err()
        );
        assert!(
            validate(
                &m,
                &with(json!({"component":"Button","props":{"label":"Save"},"action":"save"}))
            )
            .is_err()
        );
        let pattern =
            with(json!({"component":"ProductCard","props":{"product":{"path":"/rows/0/id"}}}));
        assert!(
            validate(&m, &pattern)
                .unwrap_err()
                .1
                .contains("not-admitted")
        );
        assert!(validate(&m, &contract("merchant_results", json!({}))).is_err());
        assert!(
            validate(
                &m,
                &contract(
                    "merchant_results",
                    json!({"EN!": tree(json!({"component":"Stack"}))})
                )
            )
            .is_err()
        );
        // A document needs a view an assistant surface shows.
        for view in ["workspace", "missing"] {
            let error = validate(
                &m,
                &contract(view, json!({"en": tree(json!({"component":"Stack"}))})),
            )
            .unwrap_err();
            assert_eq!(error.problem()["pointer"], format!("/views/{view}"));
        }
    }
}
