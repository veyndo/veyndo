//! Asset-backed renderer for Generative Glass bundles: loads declarative design tokens, layered modern CSS, standalone JS runtime, and React TSX templates from `assets/glass/` instead of inline Rust strings.
use crate::design_system::DesignDirection;
use crate::glass::ExperienceGenerationInput;
use std::collections::BTreeMap;

/// Declarative OKLCH design tokens shared across generated Glass experiences.
pub const TOKENS_JSON: &str = include_str!("../assets/glass/tokens.json");
/// Layered direction custom-property definitions (`@layer tokens`).
pub const THEMES_CSS: &str = include_str!("../assets/glass/themes.css");
/// Modern layered component stylesheet (Container Queries, nesting, `:has()`, `@starting-style`).
pub const EXPERIENCE_CSS: &str = include_str!("../assets/glass/experience.css");
/// Standalone `@veyndo/headless` iframe runtime (no parent DOM or storage access).
pub const EXPERIENCE_JS: &str = include_str!("../assets/glass/experience.js");
const EXPERIENCE_HTML_TPL: &str = include_str!("../assets/glass/experience.html");
const GENERATED_TSX_TPL: &str = include_str!("../assets/glass/GeneratedExperience.tsx.tpl");

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn escape_json_script(raw_json: &str) -> String {
    raw_json.replace("</", "<\\/")
}

fn render_direction_css() -> String {
    format!("{THEMES_CSS}\n{EXPERIENCE_CSS}")
}

/// Assembled modular Glass experience assets (`src/` sources plus single-file CSP-safe `dist/index.html`).
pub struct RenderedGlassAssets {
    pub files: BTreeMap<String, String>,
}

/// Assemble clean, separate source files alongside the single-file sandboxed `dist/index.html` document.
pub fn assemble_experience_assets(
    input: &ExperienceGenerationInput,
    direction: &DesignDirection,
    sdk_version: &str,
    custom_hero: &str,
    actions_json: &str,
    pkg_json: String,
) -> RenderedGlassAssets {
    let brand = escape_html(&input.brand_name);
    let dir_id = escape_html(&direction.id);
    let dir_label = escape_html(&direction.label);
    let rhythm = escape_html(&direction.rhythm);
    let surface = escape_html(&input.surface);
    let model_id = escape_html(&input.model_lock_id);

    let tsx_source = GENERATED_TSX_TPL
        .replace("__SDK_VERSION__", sdk_version)
        .replace("__MODEL_DIGEST__", &input.model_lock_digest)
        .replace("__DIR_ID__", &dir_id)
        .replace("__DIR_LABEL__", &dir_label)
        .replace("__BRAND__", &brand)
        .replace("__CUSTOM_HERO__", custom_hero);

    let bundled_styles = render_direction_css();
    let standalone_html = EXPERIENCE_HTML_TPL
        .replace("__STYLES__", &bundled_styles)
        .replace("__SCRIPT__", EXPERIENCE_JS)
        .replace("__ACTIONS_JSON__", &escape_json_script(actions_json))
        .replace("__DIR_ID__", &dir_id)
        .replace("__DIR_LABEL__", &dir_label)
        .replace("__RHYTHM__", &rhythm)
        .replace("__BRAND__", &brand)
        .replace("__SURFACE__", &surface)
        .replace("__MODEL_ID__", &model_id)
        .replace("__SDK_VERSION__", sdk_version)
        .replace("__CUSTOM_HERO__", custom_hero);

    let mut files = BTreeMap::new();
    files.insert("package.json".into(), pkg_json);
    files.insert("src/tokens.json".into(), TOKENS_JSON.to_string());
    files.insert("src/themes.css".into(), THEMES_CSS.to_string());
    files.insert("src/experience.css".into(), EXPERIENCE_CSS.to_string());
    files.insert("src/experience.js".into(), EXPERIENCE_JS.to_string());
    files.insert("src/App.tsx".into(), tsx_source);
    files.insert("dist/index.html".into(), standalone_html);
    RenderedGlassAssets { files }
}

#[cfg(test)]
mod tests {
    use crate::glass::{
        ExperienceGenerationInput, SandboxDriverKind, synthesize_experience_bundle,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn emits_modular_modern_css_assets_and_preserves_zero_egress_hooks() {
        let mut outputs = Vec::new();
        let actions = vec![
            json!({
                "actionId": "discover_fleet",
                "verb": "discover_offers",
                "title": "Browse available fleet units",
                "executable": true,
                "defaults": { "category": "cranes", "region": "EU-DE" }
            }),
            json!({
                "actionId": "quote_window",
                "verb": "request_quote",
                "title": "Request authoritative quote",
                "executable": true,
                "defaults": { "quantity": 2, "days": 7 }
            }),
            json!({
                "actionId": "commit_deal",
                "verb": "commit_agreement",
                "title": "Commit agreement & reserve",
                "executable": true,
                "defaults": { "quoteId": "", "acceptTerms": true }
            }),
            json!({
                "actionId": "close_period",
                "verb": "close_billing_period",
                "title": "Close metered billing period",
                "executable": true,
                "defaults": { "period": "2026-12" }
            }),
        ];
        for dir in ["editorial", "utilitarian", "expressive"] {
            let bundle = synthesize_experience_bundle(
                &ExperienceGenerationInput {
                    tenant: "nordic-fleet".into(),
                    model_lock_id: "fleet-marketplace".into(),
                    model_lock_digest: "a".repeat(64),
                    project_lock_digest: "b".repeat(64),
                    brand_name: "Nordic Fleet Studio".into(),
                    direction_id: dir.into(),
                    surface: "storefront".into(),
                    sandbox_driver: SandboxDriverKind::LocalIsolated,
                    sdk_version: None,
                    action_descriptors: actions.clone(),
                    locked_overrides: BTreeMap::new(),
                    custom_files: None,
                },
                "test-secret-render",
            )
            .unwrap();
            for asset in [
                "src/tokens.json",
                "src/themes.css",
                "src/experience.css",
                "src/experience.js",
                "src/App.tsx",
                "dist/index.html",
            ] {
                assert!(
                    bundle.source_files.contains_key(asset),
                    "{dir} missing {asset}"
                );
            }
            let css = &bundle.source_files["src/experience.css"];
            assert!(css.contains("@layer reset, tokens, layout, components, motion, responsive;"));
            assert!(css.contains("@container shell"));
            assert!(css.contains("@starting-style"));
            assert!(css.contains(":has(input:checked)"));
            let html = bundle.source_files["dist/index.html"].clone();
            for hook in [
                "id=\"locked-brand-hero\"",
                "id=\"direction-meta\"",
                "id=\"actions-root\"",
                "id=\"receipt-out\"",
                "data-testid=\"glass-receipt\"",
                "data-studio-prompt=\"true\"",
                "id=\"vy-actions\"",
                "oklch(",
            ] {
                assert!(html.contains(hook), "{dir} missing hook {hook}");
            }
            assert!(!html.contains("https://") && !html.contains("http://"));
            if let Ok(out_dir) = std::env::var("GLASS_PREVIEW_DIR") {
                std::fs::create_dir_all(&out_dir).unwrap();
                std::fs::write(format!("{out_dir}/{dir}.html"), &html).unwrap();
            }
            outputs.push(html);
        }
        assert_ne!(outputs[0], outputs[1]);
        assert_ne!(outputs[1], outputs[2]);
    }
}
