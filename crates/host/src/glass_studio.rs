//! Free generative frontend compilation (UI4), locked-region Glass Studio edit loop (UI5), and hash-bound visual QA verification (UI6) reusing `glass` as the single artifact and audit owner.
use crate::Check;
use crate::glass::{
    ExperienceGenerationInput, GeneratedExperienceBundle, SandboxDriverKind,
    attach_verified_browser_audit, audit_generated_source_files, extract_locked_regions,
    synthesize_experience_bundle,
};
use crate::ui_generator::GeneratedAppSpec;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Creative brief supplied alongside a `GeneratedAppSpec` for free generative frontends (UI4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreativeBrief {
    pub brand_name: String,
    pub audience: String,
    pub positioning: String,
    pub information_architecture: Vec<String>,
    pub interaction_concept: String,
    #[serde(default)]
    pub media_assets: Vec<String>,
}

/// Request compiling custom AI-authored React/TSX files into a signed, isolated Glass bundle.
#[derive(Clone, Debug)]
pub struct GenerativeFrontendRequest {
    pub tenant: String,
    pub model_lock_id: String,
    pub model_lock_digest: String,
    pub project_lock_digest: String,
    pub direction_id: String,
    pub app_spec: GeneratedAppSpec,
    pub brief: CreativeBrief,
    pub custom_files: BTreeMap<String, String>,
    pub signing_secret: String,
}

/// UI4: Validate and compile free AI-authored frontend source into a signed Glass bundle bound to `@veyndo/headless`.
pub fn compile_custom_frontend(
    req: &GenerativeFrontendRequest,
) -> Check<GeneratedExperienceBundle> {
    if req.brief.brand_name.trim().is_empty()
        || req.brief.information_architecture.is_empty()
        || req.brief.interaction_concept.trim().is_empty()
    {
        return Err(
            "creative brief requires brandName, informationArchitecture and interactionConcept"
                .into(),
        );
    }
    if req.custom_files.is_empty() {
        return Err("custom frontend requires generated source files".into());
    }
    let has_entry = req.custom_files.contains_key("src/App.tsx")
        || req.custom_files.contains_key("src/index.tsx");
    if !has_entry {
        return Err("custom frontend must include src/App.tsx or src/index.tsx".into());
    }
    let combined: String = req
        .custom_files
        .values()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    if !combined.contains("@veyndo/headless") {
        return Err("custom frontend must bind operations through @veyndo/headless".into());
    }
    for page in &req.app_spec.storefront.pages {
        if !combined.contains(&page.data_source_operation) {
            return Err(format!(
                "custom frontend omits required storefront operation '{}'",
                page.data_source_operation
            ));
        }
    }
    let input = ExperienceGenerationInput {
        tenant: req.tenant.clone(),
        model_lock_id: req.model_lock_id.clone(),
        model_lock_digest: req.model_lock_digest.clone(),
        project_lock_digest: req.project_lock_digest.clone(),
        brand_name: req.brief.brand_name.clone(),
        direction_id: req.direction_id.clone(),
        surface: "storefront".into(),
        sandbox_driver: SandboxDriverKind::LocalIsolated,
        sdk_version: None,
        action_descriptors: Vec::new(),
        locked_overrides: BTreeMap::new(),
        custom_files: Some(req.custom_files.clone()),
    };
    synthesize_experience_bundle(&input, &req.signing_secret)
}

/// UI5: Targeted visual edit command emitted from the Glass Studio / site-builder design agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudioEditCommand {
    pub target_file: String,
    pub selected_region: String,
    pub instruction: String,
    pub replacement: String,
    #[serde(default)]
    pub allow_locked_override: bool,
}

/// UI5: Result of applying a targeted visual edit while preserving `@veyndo:locked` manual regions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioEditResult {
    pub bundle: GeneratedExperienceBundle,
    pub preserved_locked_regions: Vec<String>,
    pub audit_invalidated: bool,
}

/// UI5: Apply a targeted visual edit command to a Glass bundle, protecting `@veyndo:locked` regions and invalidating stale QA.
pub fn apply_studio_edit(
    current: &GeneratedExperienceBundle,
    cmd: &StudioEditCommand,
    signing_secret: &str,
) -> Check<StudioEditResult> {
    if cmd.instruction.trim().is_empty() || cmd.selected_region.trim().is_empty() {
        return Err("studio edit requires selectedRegion and instruction".into());
    }
    let locked_key = format!("{}::{}", cmd.target_file, cmd.selected_region);
    let region_locked = current.locked_regions.contains_key(&locked_key)
        || current.locked_regions.contains_key(&cmd.selected_region);
    if region_locked && !cmd.allow_locked_override {
        return Err(format!(
            "region '{}' in '{}' is protected by @veyndo:locked",
            cmd.selected_region, cmd.target_file
        ));
    }
    let Some(content) = current.source_files.get(&cmd.target_file) else {
        return Err(format!("unknown target file '{}'", cmd.target_file));
    };
    let start_marker = format!("// @veyndo:editable:start:{}", cmd.selected_region);
    let end_marker = format!("// @veyndo:editable:end:{}", cmd.selected_region);
    let Some(start_idx) = content.find(&start_marker) else {
        return Err(format!(
            "editable marker missing for region '{}' in '{}'",
            cmd.selected_region, cmd.target_file
        ));
    };
    let body_start = start_idx + start_marker.len();
    let Some(rel_end) = content[body_start..].find(&end_marker) else {
        return Err(format!(
            "closing editable marker missing for region '{}' in '{}'",
            cmd.selected_region, cmd.target_file
        ));
    };
    let body_end = body_start + rel_end;
    let updated_content = format!(
        "{}\n{}\n{}",
        &content[..body_start],
        cmd.replacement,
        &content[body_end..]
    );
    let mut next_files = current.source_files.clone();
    next_files.insert(cmd.target_file.clone(), updated_content);
    audit_generated_source_files(&next_files)?;
    let next_locked = extract_locked_regions(&next_files)?;
    for (id, entry) in &current.locked_regions {
        if !cmd.allow_locked_override
            && next_locked.get(id).map(|e| &e.sha256) != Some(&entry.sha256)
        {
            return Err(format!("edit altered @veyndo:locked region '{id}'"));
        }
    }
    let input = ExperienceGenerationInput {
        tenant: "studio".into(),
        model_lock_id: "studio-edit".into(),
        model_lock_digest: current.model_lock_digest.clone(),
        project_lock_digest: current.project_lock_digest.clone(),
        brand_name: current.audit_report.display_font.clone(),
        direction_id: current.direction_id.clone(),
        surface: current.surface.clone(),
        sandbox_driver: SandboxDriverKind::LocalIsolated,
        sdk_version: Some(current.sdk_version.clone()),
        action_descriptors: Vec::new(),
        locked_overrides: BTreeMap::new(),
        custom_files: Some(next_files),
    };
    let bundle = synthesize_experience_bundle(&input, signing_secret)?;
    Ok(StudioEditResult {
        preserved_locked_regions: next_locked.keys().cloned().collect(),
        audit_invalidated: bundle.audit_report.status == "unverified_static",
        bundle,
    })
}

/// Measured browser checks for one required viewport breakpoint (UI6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewportQaMeasurement {
    pub viewport: String,
    pub width_px: u16,
    pub screenshot_sha256: String,
    pub overflow_detected: bool,
    pub overlap_detected: bool,
}

/// UI6: Full hash-bound visual, functional, accessibility, and independent-review QA report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualQaPipelineResult {
    pub artifact_digest: String,
    pub build_passed: bool,
    pub typescript_passed: bool,
    pub viewports: Vec<ViewportQaMeasurement>,
    pub tasks_passed: u32,
    pub tasks_total: u32,
    pub axe_violations: u32,
    pub keyboard_nav_passed: bool,
    pub independent_visual_reviewer: String,
    pub visual_score_bps: u32,
    pub findings: Vec<String>,
}

/// UI6: Enforce every visual QA gate and delegate verified binding to `glass::attach_verified_browser_audit`.
pub fn verify_and_attach_visual_qa(
    bundle: &mut GeneratedExperienceBundle,
    qa: &VisualQaPipelineResult,
) -> Check<()> {
    let mut failures = qa.findings.clone();
    if !qa.build_passed {
        failures.push("isolated build failed".into());
    }
    if !qa.typescript_passed {
        failures.push("TypeScript check failed".into());
    }
    let seen_viewports: BTreeSet<&str> = qa.viewports.iter().map(|v| v.viewport.as_str()).collect();
    for required in ["desktop", "tablet", "mobile"] {
        if !seen_viewports.contains(required) {
            failures.push(format!("missing required viewport capture '{required}'"));
        }
    }
    for vp in &qa.viewports {
        if vp.screenshot_sha256.len() != 64
            || !vp.screenshot_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            failures.push(format!(
                "viewport '{}' lacks valid screenshot SHA-256",
                vp.viewport
            ));
        }
        if vp.overflow_detected {
            failures.push(format!(
                "text/layout overflow detected on '{}'",
                vp.viewport
            ));
        }
        if vp.overlap_detected {
            failures.push(format!("element overlap detected on '{}'", vp.viewport));
        }
    }
    if qa.tasks_total == 0 || qa.tasks_passed < qa.tasks_total {
        failures.push(format!(
            "user tasks incomplete: {}/{}",
            qa.tasks_passed, qa.tasks_total
        ));
    }
    if !qa.keyboard_nav_passed {
        failures.push("keyboard navigation check failed".into());
    }
    if qa.independent_visual_reviewer.trim().is_empty() {
        failures.push("independent visual reviewer required".into());
    }
    if qa.visual_score_bps > 10_000 {
        failures.push("visual score bps out of range 0..=10000".into());
    }
    attach_verified_browser_audit(
        bundle,
        &qa.artifact_digest,
        qa.axe_violations,
        failures.clone(),
    )?;
    if !failures.is_empty() || qa.axe_violations > 0 {
        return Err(format!("visual QA failed: {}", failures.join("; ")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability_contract::{
        CapabilityContract, CapabilityTestSuite, CompensationContract, ContractExample, CostModel,
        RuntimeKind, StateTransition, UiRequirements,
    };
    use crate::tasks::SurfaceChannel;
    use crate::ui_generator::generate_full_app;
    use serde_json::json;

    fn sample_app() -> GeneratedAppSpec {
        let locales = BTreeMap::from([
            (
                "en".into(),
                BTreeMap::from([("title".into(), "Reserve".into())]),
            ),
            (
                "de".into(),
                BTreeMap::from([("title".into(), "Reservieren".into())]),
            ),
            (
                "es".into(),
                BTreeMap::from([("title".into(), "Reservar".into())]),
            ),
        ]);
        let cap = CapabilityContract {
            id: "allocation.window".into(),
            version: "1.0.0".into(),
            provider_id: "native".into(),
            runtime: RuntimeKind::NativeRust,
            ring: "ring2-transactional".into(),
            function: "Reserve slot".into(),
            eis_verb: Some("reserve_allocation".into()),
            inputs: json!({"type": "object", "properties": {"period": {"type": "string"}}}),
            outputs: json!({"type": "object", "properties": {"totalPrice": {"type": "integer"}}}),
            preconditions: vec![],
            states: vec!["open".into(), "held".into()],
            initial_state: "open".into(),
            transitions: vec![StateTransition {
                action: "hold".into(),
                operation: "allocation.window.hold".into(),
                label_key: "title".into(),
                from_states: vec!["open".into()],
                to_state: "held".into(),
                requires_approval: false,
            }],
            permissions: vec!["orders.write".into()],
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: vec![SurfaceChannel::Storefront, SurfaceChannel::Admin],
                pattern: "allocation".into(),
                required_controls: vec![],
                locales,
            },
            events: vec![],
            compensation: CompensationContract {
                supported: true,
                action: Some("release".into()),
                from_states: vec!["held".into()],
                to_state: Some("open".into()),
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: "low".into(),
                estimated_latency_ms: 5,
                external_fee_mode: "none".into(),
            },
            tests: CapabilityTestSuite {
                invariants: vec!["no overbooking".into()],
                examples: vec![ContractExample {
                    name: "hold".into(),
                    input: json!({}),
                    expected_output: json!({}),
                }],
            },
            implementation: None,
        };
        generate_full_app("fleet-booking", "1.0.0", &[cap]).unwrap()
    }

    fn custom_source(op: &str, title: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(
            "src/App.tsx".into(),
            format!(
                "import {{ createHeadlessClient }} from \"@veyndo/headless\";\n\
                 export function App() {{\n\
                   const op = \"{op}\";\n\
                   // @veyndo:locked:start:brandHero\n\
                   const hero = \"CustomBrand\";\n\
                   // @veyndo:locked:end:brandHero\n\
                   // @veyndo:editable:start:headline\n\
                   const title = \"{title}\";\n\
                   // @veyndo:editable:end:headline\n\
                   return <main data-op={{op}}>{{hero}} {{title}}</main>;\n\
                 }}\n"
            ),
        )])
    }

    fn passing_qa(digest: &str) -> VisualQaPipelineResult {
        let shot = "a".repeat(64);
        VisualQaPipelineResult {
            artifact_digest: digest.into(),
            build_passed: true,
            typescript_passed: true,
            viewports: vec![
                ViewportQaMeasurement {
                    viewport: "desktop".into(),
                    width_px: 1280,
                    screenshot_sha256: shot.clone(),
                    overflow_detected: false,
                    overlap_detected: false,
                },
                ViewportQaMeasurement {
                    viewport: "tablet".into(),
                    width_px: 768,
                    screenshot_sha256: shot.clone(),
                    overflow_detected: false,
                    overlap_detected: false,
                },
                ViewportQaMeasurement {
                    viewport: "mobile".into(),
                    width_px: 375,
                    screenshot_sha256: shot,
                    overflow_detected: false,
                    overlap_detected: false,
                },
            ],
            tasks_passed: 3,
            tasks_total: 3,
            axe_violations: 0,
            keyboard_nav_passed: true,
            independent_visual_reviewer: "playwright-axe-v1+judge".into(),
            visual_score_bps: 9200,
            findings: vec![],
        }
    }

    #[test]
    fn ui4_ui5_ui6_compile_edit_protect_locked_and_bind_visual_qa() {
        let app = sample_app();
        let req = GenerativeFrontendRequest {
            tenant: "t1".into(),
            model_lock_id: "fleet".into(),
            model_lock_digest: "b".repeat(64),
            project_lock_digest: "c".repeat(64),
            direction_id: "editorial".into(),
            app_spec: app,
            brief: CreativeBrief {
                brand_name: "Nordic Cranes".into(),
                audience: "Site managers".into(),
                positioning: "Industrial availability-first booking".into(),
                information_architecture: vec!["/schedule".into(), "/agreements".into()],
                interaction_concept: "Timeline-first booking console".into(),
                media_assets: vec![],
            },
            custom_files: custom_source("allocation.window.hold", "Schedule equipment"),
            signing_secret: "test-signing-secret-v4".into(),
        };
        let mut bundle = compile_custom_frontend(&req).unwrap();
        assert_eq!(bundle.audit_report.status, "unverified_static");
        assert!(!bundle.audit_report.passed);

        // UI6: stale digest rejected, matching complete QA passes and binds hash.
        assert!(verify_and_attach_visual_qa(&mut bundle, &passing_qa(&"0".repeat(64))).is_err());
        let qa = passing_qa(&bundle.digest);
        verify_and_attach_visual_qa(&mut bundle, &qa).unwrap();
        assert_eq!(bundle.audit_report.status, "browser_verified");
        assert!(bundle.audit_report.passed);

        // UI5: editing a locked region is refused; editing an editable region preserves lock and resets QA.
        let locked_err = apply_studio_edit(
            &bundle,
            &StudioEditCommand {
                target_file: "src/App.tsx".into(),
                selected_region: "brandHero".into(),
                instruction: "Overwrite hero".into(),
                replacement: "evil".into(),
                allow_locked_override: false,
            },
            "test-signing-secret-v4",
        );
        assert!(locked_err.is_err());
        let edited = apply_studio_edit(
            &bundle,
            &StudioEditCommand {
                target_file: "src/App.tsx".into(),
                selected_region: "headline".into(),
                instruction: "Clarify booking headline".into(),
                replacement: "const title = \"Book verified slots\";".into(),
                allow_locked_override: false,
            },
            "test-signing-secret-v4",
        )
        .unwrap();
        assert!(edited.audit_invalidated);
        assert_eq!(
            edited.bundle.locked_regions["src/App.tsx::brandHero"],
            bundle.locked_regions["src/App.tsx::brandHero"]
        );

        // UI6 negative control: missing mobile viewport fails QA even with matching digest.
        let mut bad_bundle = edited.bundle;
        let mut incomplete = passing_qa(&bad_bundle.digest);
        incomplete.viewports.pop();
        assert!(verify_and_attach_visual_qa(&mut bad_bundle, &incomplete).is_err());
        assert!(!bad_bundle.audit_report.passed);
    }
}
