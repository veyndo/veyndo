//! Turns the assets in `assets/glass/` into the source files of a standard Glass experience and derives the one document the shop serves from them.
use crate::Check;
use crate::design_system::DesignDirection;
use crate::glass::{ExperiencePage, PAGE_FILE};
use crate::glass_operations::OPERATIONS_FILE;
use crate::glass_regions::{DOCUMENT, PAGE, RegionKind, regions_of};
use crate::glass_text::GlassLanguage;
use std::collections::BTreeMap;

/// Declarative OKLCH design tokens shared across generated Glass experiences.
const TOKENS_JSON: &str = include_str!("../assets/glass/tokens.json");
/// Layered direction custom-property definitions (`@layer tokens`).
const THEMES_CSS: &str = include_str!("../assets/glass/themes.css");
/// Component styles (container queries, nesting, `:has()`, `@starting-style`).
const EXPERIENCE_CSS: &str = include_str!("../assets/glass/experience.css");
/// Typed source of the page runtime.
const EXPERIENCE_TS: &str = include_str!("../assets/glass/experience.ts");
/// The same runtime as the isolated build compiles it (`node scripts/glass/runtime.mjs`).
const EXPERIENCE_JS: &str = include_str!("../assets/glass/experience.js");
const PAGE_TEMPLATE: &str = include_str!("../assets/glass/index.html");

pub(crate) fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Closes no `<script>` early and opens no comment inside one.
fn inline_script(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let lower = code.to_ascii_lowercase();
    let mut from = 0;
    for (at, _) in lower.match_indices("</script") {
        out.push_str(&code[from..at]);
        out.push_str("<\\/");
        from = at + 2;
    }
    out.push_str(&code[from..]);
    out.replace("<!--", "<\\!--")
}

fn inline_data(json: &str) -> String {
    json.trim().replace('<', "\\u003c")
}

fn file<'a>(sources: &'a BTreeMap<String, String>, name: &str) -> Check<&'a str> {
    sources
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| format!("experience sources miss {name}"))
}

/// Everything a standard page is generated from.
pub(crate) struct StandardPage<'a> {
    pub page: &'a ExperiencePage,
    pub direction: &'a DesignDirection,
    pub surface: &'a str,
    pub model_lock_id: &'a str,
    pub sdk_version: &'a str,
    pub actions_json: String,
    pub operations_json: String,
}

/// The source files of a standard page, with every region still generated.
pub(crate) fn standard_sources(input: &StandardPage<'_>) -> Check<BTreeMap<String, String>> {
    let language = GlassLanguage::of(&input.page.locale);
    let direction = language
        .direction(&input.direction.id)
        .unwrap_or(&input.direction.label);
    let mut html = PAGE_TEMPLATE.replace("%lang%", &escape_html(&language.tag));
    for (key, text) in language.labels() {
        html = html.replace(&format!("%{key}%"), &escape_html(text));
    }
    for (slot, value) in [
        ("__DIR_ID__", input.direction.id.as_str()),
        ("__DIR_LABEL__", direction),
        (
            "__SURFACE__",
            language.surface(input.surface).unwrap_or(input.surface),
        ),
        ("__MODEL_ID__", input.model_lock_id),
        ("__SDK_VERSION__", input.sdk_version),
        ("__BRAND__", input.page.brand_name.as_str()),
    ] {
        html = html.replace(slot, &escape_html(value));
    }
    let text = serde_json::to_string(&language.runtime_text()).map_err(|e| e.to_string())?;
    let page = serde_json::to_string(input.page).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([
        (PAGE.into(), html),
        (PAGE_FILE.into(), page),
        ("src/actions.json".into(), input.actions_json.clone()),
        (OPERATIONS_FILE.into(), input.operations_json.clone()),
        ("src/text.json".into(), text),
        ("src/tokens.json".into(), TOKENS_JSON.into()),
        ("src/themes.css".into(), THEMES_CSS.into()),
        ("src/experience.css".into(), EXPERIENCE_CSS.into()),
        ("src/experience.ts".into(), EXPERIENCE_TS.into()),
    ]))
}

/// States in the page which regions are protected and how many there are.
pub(crate) fn state_regions(sources: &mut BTreeMap<String, String>) -> Check<()> {
    let html = file(sources, PAGE)?;
    let regions = regions_of(PAGE, html)?;
    let protected = regions
        .iter()
        .filter(|r| r.kind != RegionKind::Editable)
        .count();
    let mut stated = html.replace(
        "id=\"kpi-protected\">__PROTECTED__<",
        &format!("id=\"kpi-protected\">{protected}<"),
    );
    for region in &regions {
        stated = stated.replace(
            &format!("data-region-state=\"__STATE_{}__\"", region.id),
            &format!("data-region-state=\"{}\"", region.kind.as_str()),
        );
    }
    sources.insert(PAGE.into(), stated);
    Ok(())
}

/// Fills one slot. The style slot is the first of its name and the data slots the last, so page content cannot take their place.
fn fill(html: &str, name: &str, value: &str) -> Check<String> {
    let slot = format!("<!--vy:{name}-->");
    let at = if name == "styles" {
        html.find(&slot)
    } else {
        html.rfind(&slot)
    }
    .ok_or_else(|| format!("the page has no slot for {name}"))?;
    Ok([&html[..at], value, &html[at + slot.len()..]].concat())
}

/// Derives the served document. The isolated build assembles the same bytes from the same files.
pub(crate) fn derive_document(sources: &mut BTreeMap<String, String>) -> Check<()> {
    let styles = format!(
        "{}\n{}",
        file(sources, "src/themes.css")?,
        file(sources, "src/experience.css")?
    );
    let mut html = fill(
        file(sources, PAGE)?,
        "styles",
        &styles.replace("</style", "<\\/style"),
    )?;
    for (name, value) in [
        ("script", inline_script(EXPERIENCE_JS)),
        ("text", inline_data(file(sources, "src/text.json")?)),
        ("operations", inline_data(file(sources, OPERATIONS_FILE)?)),
        ("actions", inline_data(file(sources, "src/actions.json")?)),
    ] {
        html = fill(&html, name, &value)?;
    }
    sources.insert(DOCUMENT.into(), html);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{fill, inline_script};
    use crate::glass::{
        ExperienceGenerationInput, GeneratedExperienceBundle, sha256_bytes,
        synthesize_experience_bundle,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    fn bundle(direction: &str, locale: &str) -> GeneratedExperienceBundle {
        synthesize_experience_bundle(
            &ExperienceGenerationInput {
                tenant: "nordic-fleet".into(),
                model_lock_id: "fleet-marketplace".into(),
                model_lock_digest: "a".repeat(64),
                project_lock_digest: "b".repeat(64),
                brand_name: "Nordic & Fleet".into(),
                direction_id: direction.into(),
                surface: "storefront".into(),
                locale: locale.into(),
                required_operations: vec!["request_quote".into()],
                action_descriptors: vec![json!({
                    "actionId": "request_quote:crane@1",
                    "verb": "request_quote",
                    "title": "</script><b>",
                    "executable": true,
                    "defaults": { "quantity": 2, "days": 7 }
                })],
                regions: BTreeMap::new(),
                custom_files: None,
            },
            "test-secret-render",
        )
        .unwrap()
    }

    /// `scripts/glass/runtime.mjs` compiled the checked-in script from exactly these sources.
    #[test]
    fn the_compiled_runtime_belongs_to_its_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |path: &str| std::fs::read(root.join(path)).unwrap();
        let build: serde_json::Value =
            serde_json::from_slice(&read("assets/glass/build.json")).unwrap();
        let rebuild = "run node scripts/glass/runtime.mjs --write";
        for name in ["experience.ts", "experience.js"] {
            let hash = sha256_bytes(&read(&format!("assets/glass/{name}")));
            assert_eq!(build["sources"][name], hash, "{name}: {rebuild}");
        }
        let folder = root.join("../../sdks/headless/src");
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".ts"))
            .collect();
        names.sort();
        let lines: Vec<String> = names
            .iter()
            .map(|name| {
                let hash = sha256_bytes(&std::fs::read(folder.join(name)).unwrap());
                format!("{name}:{hash}")
            })
            .collect();
        let integrity = format!("sha256-{}", sha256_bytes(lines.join("\n").as_bytes()));
        let mut headless = build["libraries"].as_array().unwrap().iter();
        let recorded = headless.find(|l| l["name"] == "@veyndo/headless");
        assert_eq!(recorded.unwrap()["integrity"], integrity, "{rebuild}");
    }

    #[test]
    fn each_direction_yields_one_self_contained_page_with_its_hooks() {
        let mut outputs = Vec::new();
        for direction in ["editorial", "utilitarian", "expressive"] {
            let files = bundle(direction, "en").source_files;
            let css = &files["src/experience.css"];
            for part in [
                "@layer reset, tokens, layout, components, motion, responsive;",
                "@container shell",
                "@starting-style",
                ":has(input:checked)",
            ] {
                assert!(css.contains(part), "{part}");
            }
            let html = files["dist/index.html"].clone();
            for hook in [
                "id=\"locked-brand-hero\"",
                "id=\"actions-root\"",
                "data-testid=\"glass-receipt\"",
                "data-region=\"headline\"",
                "id=\"vy-operations\">[{\"operation\":\"request_quote\"}]<",
                "Nordic &amp; Fleet",
                "oklch(",
            ] {
                assert!(html.contains(hook), "{direction} missing hook {hook}");
            }
            for leftover in [
                "<!--vy:",
                "__STATE_",
                "__BRAND__",
                "__PROTECTED__",
                "%ready%",
                "https://",
                "</script><b>",
            ] {
                assert!(!html.contains(leftover), "{direction} contains {leftover}");
            }
            assert!(
                html.contains("role=\"group\"")
                    && html.contains("data-studio-prompt=\"true\" hidden>")
            );
            outputs.push(html);
        }
        assert_ne!(outputs[0], outputs[1]);
        assert_ne!(outputs[1], outputs[2]);
    }

    #[test]
    fn the_page_speaks_the_requested_language() {
        for (locale, tag, heading) in [
            ("de-DE", "de-DE", "<h2>Beleg</h2>"),
            ("es", "es", "<h2>Recibo</h2>"),
            ("fr-FR", "fr-FR", "<h2>Reçu</h2>"),
            ("it-IT", "en", "<h2>Receipt</h2>"),
        ] {
            let html = &bundle("editorial", locale).source_files["dist/index.html"];
            assert!(html.contains(&format!("<html lang=\"{tag}\"")), "{locale}");
            assert!(html.contains(heading), "{locale}");
        }
    }

    #[test]
    fn inlined_code_cannot_leave_its_element_and_content_cannot_take_a_slot() {
        assert_eq!(
            inline_script("a='</SCRIPT>';b='<!--'"),
            "a='<\\/SCRIPT>';b='<\\!--'"
        );
        let page = "<!--vy:text--> content <!--vy:text-->";
        assert_eq!(fill(page, "text", "T").unwrap(), "<!--vy:text--> content T");
        assert!(fill("nothing", "text", "T").is_err());
    }
}
