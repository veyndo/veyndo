//! Free generative frontend compilation (UI4), targeted edits of single regions (UI5), and hash-bound visual QA verification (UI6), with `glass` as the single artifact and audit owner.
use crate::Check;
use crate::glass::{
    ExperienceGenerationInput, GeneratedExperienceBundle, LockedRegionEntry,
    attach_verified_browser_audit, protected_region_names, sha256_bytes,
    synthesize_experience_bundle,
};
use crate::glass_operations::check_required_operations;
use crate::glass_regions::{RegionKind, region_id, replace_region};
use crate::ui_generator::GeneratedAppSpec;
use serde::{Deserialize, Serialize};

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

/// UI4: Validate and compile free AI-authored frontend source into a signed Glass bundle.
///
/// The model decides what is mandatory (`input.required_operations`); the application plan can only add to it.
pub fn compile_custom_frontend(
    mut input: ExperienceGenerationInput,
    app_spec: &GeneratedAppSpec,
    brief: &CreativeBrief,
    signing_secret: &str,
) -> Check<GeneratedExperienceBundle> {
    if brief.brand_name.trim().is_empty()
        || brief.information_architecture.is_empty()
        || brief.interaction_concept.trim().is_empty()
    {
        return Err(
            "creative brief requires brandName, informationArchitecture and interactionConcept"
                .into(),
        );
    }
    let files = input
        .custom_files
        .as_ref()
        .filter(|files| !files.is_empty())
        .ok_or("custom frontend requires generated source files")?;
    if !files.values().any(|body| body.contains("@veyndo/headless")) {
        return Err("custom frontend must bind operations through @veyndo/headless".into());
    }
    input.brand_name.clone_from(&brief.brand_name);
    let bundle = synthesize_experience_bundle(&input, signing_secret)?;
    let planned: Vec<String> = app_spec
        .storefront
        .pages
        .iter()
        .map(|page| page.data_source_operation.clone())
        .collect();
    check_required_operations(&bundle.source_files, &planned)?;
    Ok(bundle)
}

/// UI5: Targeted visual edit command emitted from the Glass Studio / site-builder design agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudioEditCommand {
    pub target_file: String,
    pub selected_region: String,
    pub instruction: String,
    pub replacement: String,
    /// Protects the region from now on; without it the edit stays changeable but survives rebuilds.
    #[serde(default)]
    pub lock: bool,
    #[serde(default)]
    pub allow_locked_override: bool,
}

/// UI5: Result of a targeted edit. Every other protected region is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioEditResult {
    pub bundle: GeneratedExperienceBundle,
    pub preserved_locked_regions: Vec<String>,
    /// The locked region this edit replaced with permission.
    pub overridden_region: Option<String>,
    pub audit_invalidated: bool,
}

/// UI5: Replaces one region and builds the experience again from `input`, which describes the real tenant, model, brand and actions.
pub fn apply_studio_edit(
    current: &GeneratedExperienceBundle,
    cmd: &StudioEditCommand,
    mut input: ExperienceGenerationInput,
    signing_secret: &str,
) -> Check<StudioEditResult> {
    if cmd.instruction.trim().is_empty() || cmd.selected_region.trim().is_empty() {
        return Err("studio edit requires selectedRegion and instruction".into());
    }
    let id = region_id(&cmd.selected_region).to_string();
    let locked = current
        .locked_regions
        .iter()
        .any(|(key, entry)| region_id(key) == id && entry.kind == RegionKind::Locked);
    if locked && !cmd.allow_locked_override {
        return Err(format!(
            "region '{id}' in '{}' is protected by @veyndo:locked",
            cmd.target_file
        ));
    }
    let kind = if cmd.lock {
        RegionKind::Locked
    } else {
        RegionKind::Manual
    };
    input.regions.retain(|key, _| region_id(key) != id);
    if let Some(files) = &mut input.custom_files {
        replace_region(files, &cmd.target_file, &id, &cmd.replacement, kind)?;
    } else {
        let key = format!("{}::{id}", cmd.target_file);
        input.regions.insert(
            key.clone(),
            LockedRegionEntry {
                id: key,
                sha256: sha256_bytes(cmd.replacement.as_bytes()),
                content: cmd.replacement.clone(),
                kind,
            },
        );
    }
    let bundle = synthesize_experience_bundle(&input, signing_secret)?;
    Ok(StudioEditResult {
        preserved_locked_regions: protected_region_names(&bundle)
            .into_iter()
            .filter(|name| *name != id)
            .collect(),
        overridden_region: locked.then_some(id),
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

/// Viewports every artifact is measured at, with their widths in CSS pixels.
pub const REQUIRED_VIEWPORTS: [(&str, u16); 3] =
    [("desktop", 1280), ("tablet", 768), ("mobile", 375)];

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
    for (required, width) in REQUIRED_VIEWPORTS {
        let captures = qa
            .viewports
            .iter()
            .filter(|v| v.viewport == required && v.width_px == width);
        if captures.count() != 1 {
            failures.push(format!(
                "missing required viewport capture '{required}' at {width}px"
            ));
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
    use super::{
        CreativeBrief, StudioEditCommand, ViewportQaMeasurement, VisualQaPipelineResult,
        apply_studio_edit, compile_custom_frontend, verify_and_attach_visual_qa,
    };
    use crate::capability_contract::{
        CapabilityContract, CapabilityTestSuite, CompensationContract, ContractExample, CostModel,
        RuntimeKind, StateTransition, UiRequirements,
    };
    use crate::glass::{
        ExperienceGenerationInput, GeneratedExperienceBundle, custom_files_of,
        synthesize_experience_bundle,
    };
    use crate::glass_operations::{OPERATIONS_FILE, declaration};
    use crate::glass_regions::DOCUMENT;
    use crate::tasks::SurfaceChannel;
    use crate::ui_generator::{GeneratedAppSpec, generate_full_app};
    use serde_json::json;
    use std::collections::BTreeMap;

    const SECRET: &str = "test-signing-secret-v4";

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

    fn custom_source(operations: &[&str]) -> BTreeMap<String, String> {
        let declared: Vec<String> = operations.iter().map(|o| (*o).to_string()).collect();
        BTreeMap::from([
            (
                "src/App.tsx".into(),
                "import { createFrameBridge } from \"@veyndo/headless\";\n\
                 export function App() {\n\
                   // @veyndo:locked:start:brandHero\n\
                   const hero = \"CustomBrand\";\n\
                   // @veyndo:locked:end:brandHero\n\
                   // @veyndo:editable:start:headline\n\
                   const title = \"Schedule equipment\";\n\
                   // @veyndo:editable:end:headline\n\
                   return <main>{hero} {title}</main>;\n\
                 }\n"
                .into(),
            ),
            (OPERATIONS_FILE.into(), declaration(&declared).unwrap()),
        ])
    }

    fn input(custom_files: Option<BTreeMap<String, String>>) -> ExperienceGenerationInput {
        ExperienceGenerationInput {
            tenant: "t1".into(),
            model_lock_id: "fleet@1.0.0".into(),
            model_lock_digest: "b".repeat(64),
            project_lock_digest: "c".repeat(64),
            brand_name: "Nordic Cranes".into(),
            direction_id: "editorial".into(),
            surface: "storefront".into(),
            locale: "en".into(),
            required_operations: vec!["reserve_allocation".into()],
            action_descriptors: vec![],
            regions: BTreeMap::new(),
            custom_files,
        }
    }

    fn rebuild(current: &GeneratedExperienceBundle) -> ExperienceGenerationInput {
        ExperienceGenerationInput {
            regions: current.locked_regions.clone(),
            ..input(custom_files_of(&current.source_files))
        }
    }

    fn edit(file: &str, region: &str, replacement: &str) -> StudioEditCommand {
        StudioEditCommand {
            target_file: file.into(),
            selected_region: region.into(),
            instruction: "Clarify".into(),
            replacement: replacement.into(),
            lock: false,
            allow_locked_override: false,
        }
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
    fn a_custom_frontend_needs_the_operations_of_model_and_plan() {
        let brief = CreativeBrief {
            brand_name: "Nordic Cranes".into(),
            audience: "Site managers".into(),
            positioning: "Industrial availability-first booking".into(),
            information_architecture: vec!["/schedule".into(), "/agreements".into()],
            interaction_concept: "Timeline-first booking console".into(),
            media_assets: vec![],
        };
        let compile = |operations: &[&str]| {
            let request = input(Some(custom_source(operations)));
            compile_custom_frontend(request, &sample_app(), &brief, SECRET)
        };
        let planned = sample_app().storefront.pages[0]
            .data_source_operation
            .clone();
        assert!(
            compile(&[&planned])
                .unwrap_err()
                .contains("reserve_allocation")
        );
        assert!(
            compile(&["reserve_allocation"])
                .unwrap_err()
                .contains(&planned)
        );
        let bundle = compile(&["reserve_allocation", &planned]).unwrap();
        assert_eq!(bundle.audit_report.status, "unverified_static");
        assert!(!bundle.source_files.contains_key(DOCUMENT));

        // Code regions of a custom page are edited in place; the locked neighbour stays.
        let refused = edit("src/App.tsx", "brandHero", "const hero = 1;");
        assert!(apply_studio_edit(&bundle, &refused, rebuild(&bundle), SECRET).is_err());
        let title = "const title = \"Book verified slots\";";
        let change = edit("src/App.tsx", "headline", title);
        let edited = apply_studio_edit(&bundle, &change, rebuild(&bundle), SECRET).unwrap();
        assert!(edited.audit_invalidated && edited.overridden_region.is_none());
        assert_eq!(edited.preserved_locked_regions, ["brandHero"]);
        assert!(edited.bundle.source_files["src/App.tsx"].contains(title));
        assert_eq!(
            edited.bundle.locked_regions["src/App.tsx::brandHero"],
            bundle.locked_regions["src/App.tsx::brandHero"]
        );
    }

    #[test]
    fn a_standard_page_can_be_edited_locked_and_only_overridden_on_purpose() {
        let page = synthesize_experience_bundle(&input(None), SECRET).unwrap();
        let file = "src/index.html";
        let hero = "<p class=\"vy-tagline\">Cranes by the day</p>";
        let mut change = edit(file, "brandHero", hero);
        change.lock = true;
        let locked = apply_studio_edit(&page, &change, rebuild(&page), SECRET).unwrap();
        assert!(locked.bundle.source_files[DOCUMENT].contains(hero));

        let headline = edit(file, "headline", "Lift anything");
        let both = apply_studio_edit(&locked.bundle, &headline, rebuild(&locked.bundle), SECRET);
        let both = both.unwrap();
        assert_eq!(both.preserved_locked_regions, ["brandHero"]);
        let served = &both.bundle.source_files[DOCUMENT];
        assert!(served.contains(hero) && served.contains("Lift anything"));
        assert!(served.contains("data-region=\"headline\" data-region-state=\"manual\""));

        let mut other = edit(file, "brandHero", "<p>Other</p>");
        let refused = apply_studio_edit(&both.bundle, &other, rebuild(&both.bundle), SECRET);
        assert!(refused.unwrap_err().contains("protected"));
        other.allow_locked_override = true;
        let replaced = apply_studio_edit(&both.bundle, &other, rebuild(&both.bundle), SECRET);
        assert_eq!(
            replaced.unwrap().overridden_region.as_deref(),
            Some("brandHero")
        );
        let nowhere = edit(file, "sidebar", "<p>x</p>");
        assert!(apply_studio_edit(&page, &nowhere, rebuild(&page), SECRET).is_err());
    }

    #[test]
    fn visual_qa_needs_every_viewport_and_the_same_digest() {
        let mut bundle = synthesize_experience_bundle(&input(None), SECRET).unwrap();
        assert!(verify_and_attach_visual_qa(&mut bundle, &passing_qa(&"0".repeat(64))).is_err());
        let qa = passing_qa(&bundle.digest);
        verify_and_attach_visual_qa(&mut bundle, &qa).unwrap();
        assert_eq!(bundle.audit_report.status, "browser_verified");
        assert!(bundle.audit_report.passed);
        let mut narrow = qa.clone();
        narrow.viewports[0].width_px = 375;
        let mut without = qa;
        without.viewports.pop();
        for incomplete in [narrow, without] {
            assert!(verify_and_attach_visual_qa(&mut bundle, &incomplete).is_err());
            assert!(!bundle.audit_report.passed);
        }
    }
}
