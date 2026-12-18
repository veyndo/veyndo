//! Verifiable brand tokens, site planning, three differentiated design directions, review loop and static-editable publishing on top of TaskSpec (G04, G05, I01, I02, I06, I07).
use crate::Check;
use crate::profile::BusinessModelProfile;
use crate::tasks::{SurfaceChannel, SurfacePlan, compile_surface_plan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// G04: Brand design tokens with built-in accessibility and motion invariants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandTokens {
    pub brand_name: String,
    pub display_font: String,
    pub body_font: String,
    pub spacing_base_px: u8,
    pub contrast_ratio_body: f32,
    pub focus_ring_px: u8,
    pub supports_reduced_motion: bool,
    pub breakpoints_px: Vec<u16>,
    pub locales: Vec<String>,
}

impl BrandTokens {
    pub fn validate(&self) -> Check<()> {
        if self.brand_name.trim().is_empty()
            || self.display_font.trim().is_empty()
            || self.body_font.trim().is_empty()
        {
            return Err("brand tokens require brand_name, display_font and body_font".into());
        }
        if self.contrast_ratio_body < 4.5 {
            return Err(format!(
                "body contrast ratio {:.2} fails WCAG AA minimum 4.5",
                self.contrast_ratio_body
            ));
        }
        if self.focus_ring_px < 2 || !self.supports_reduced_motion || self.breakpoints_px.len() < 3
        {
            return Err("brand tokens must guarantee focus visibility, reduced motion and responsive breakpoints".into());
        }
        Ok(())
    }
}

/// I01: One planned page/route derived directly from the active profile's TaskSpecs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedPage {
    pub route: String,
    pub task_id: String,
    pub pattern: String,
    pub primary_action_operation: String,
}

/// I01: Complete site map and navigation derived before visual styling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteMapPlan {
    pub profile_id: String,
    pub pages: Vec<PlannedPage>,
    pub navigation_routes: Vec<String>,
}

pub fn plan_site_from_tasks(plan: &SurfacePlan) -> Check<SiteMapPlan> {
    if plan.tasks.is_empty() {
        return Err("cannot plan site from empty surface plan".into());
    }
    let mut pages = Vec::new();
    let mut navigation_routes = Vec::new();
    for task in &plan.tasks {
        let op = task
            .actions
            .first()
            .map(|a| a.operation.clone())
            .ok_or_else(|| format!("task {} has no bound primary operation", task.id))?;
        let route = format!("/{}", task.id.replace('.', "/"));
        navigation_routes.push(route.clone());
        pages.push(PlannedPage {
            route,
            task_id: task.id.clone(),
            pattern: task.pattern.clone(),
            primary_action_operation: op,
        });
    }
    Ok(SiteMapPlan {
        profile_id: plan.profile_id.clone(),
        pages,
        navigation_routes,
    })
}

/// I02: Visually differentiated design direction sharing the exact same TaskSpec bindings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignDirection {
    pub id: String,
    pub label: String,
    pub rhythm: String,
    pub media_logic: String,
    pub tokens: BrandTokens,
    pub region_overrides: BTreeMap<String, String>,
}

/// I02: Produces three measurably differentiated visual directions for the same brand and profile.
pub fn propose_three_directions(brand_name: &str) -> Check<Vec<DesignDirection>> {
    let directions = vec![
        DesignDirection {
            id: "editorial".into(),
            label: "Editorial Commerce".into(),
            rhythm: "generous-asymmetrical".into(),
            media_logic: "full-bleed-storytelling".into(),
            tokens: BrandTokens {
                brand_name: brand_name.into(),
                display_font: "Instrument Serif".into(),
                body_font: "Inter".into(),
                spacing_base_px: 8,
                contrast_ratio_body: 7.2,
                focus_ring_px: 2,
                supports_reduced_motion: true,
                breakpoints_px: vec![375, 768, 1280, 1536],
                locales: vec!["en".into(), "de".into(), "es".into(), "fr".into()],
            },
            region_overrides: BTreeMap::new(),
        },
        DesignDirection {
            id: "utilitarian".into(),
            label: "Precision Utilitarian".into(),
            rhythm: "compact-tabular".into(),
            media_logic: "spec-sheet-thumbnails".into(),
            tokens: BrandTokens {
                brand_name: brand_name.into(),
                display_font: "IBM Plex Sans".into(),
                body_font: "IBM Plex Sans".into(),
                spacing_base_px: 4,
                contrast_ratio_body: 9.1,
                focus_ring_px: 2,
                supports_reduced_motion: true,
                breakpoints_px: vec![375, 768, 1280, 1536],
                locales: vec!["en".into(), "de".into(), "es".into(), "fr".into()],
            },
            region_overrides: BTreeMap::new(),
        },
        DesignDirection {
            id: "expressive".into(),
            label: "Bold Expressive".into(),
            rhythm: "high-contrast-modular".into(),
            media_logic: "hero-spotlight-cards".into(),
            tokens: BrandTokens {
                brand_name: brand_name.into(),
                display_font: "Space Grotesk".into(),
                body_font: "Plus Jakarta Sans".into(),
                spacing_base_px: 8,
                contrast_ratio_body: 6.4,
                focus_ring_px: 3,
                supports_reduced_motion: true,
                breakpoints_px: vec![375, 768, 1280, 1536],
                locales: vec!["en".into(), "de".into(), "es".into(), "fr".into()],
            },
            region_overrides: BTreeMap::new(),
        },
    ];
    for d in &directions {
        d.tokens.validate()?;
    }
    Ok(directions)
}

/// G05 & I07: Automated quality audit report exposing unresolved decisions and scoped patchability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignQualityReport {
    pub direction_id: String,
    pub passed: bool,
    pub findings: Vec<String>,
    pub open_decisions: Vec<String>,
}

pub fn audit_direction(site: &SiteMapPlan, direction: &DesignDirection) -> DesignQualityReport {
    let mut findings = Vec::new();
    let mut open_decisions = Vec::new();
    if let Err(err) = direction.tokens.validate() {
        findings.push(err);
    }
    for page in &site.pages {
        if page.primary_action_operation.trim().is_empty() {
            findings.push(format!("route {} missing bound operation", page.route));
        }
    }
    if direction.region_overrides.is_empty() {
        open_decisions.push("confirm_hero_media_asset".into());
    }
    DesignQualityReport {
        direction_id: direction.id.clone(),
        passed: findings.is_empty(),
        findings,
        open_decisions,
    }
}

/// G05 & I07: Apply a single scoped visual improvement to one region without regenerating unrelated regions.
pub fn apply_scoped_region_patch(
    direction: &mut DesignDirection,
    region: &str,
    patch: &str,
) -> Check<()> {
    if region.trim().is_empty() || patch.trim().is_empty() {
        return Err("scoped region patch requires non-empty region and patch".into());
    }
    direction
        .region_overrides
        .insert(region.into(), patch.into());
    Ok(())
}

/// I06: Published site snapshot served with zero runtime model calls while staying visually editable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedSiteArtifact {
    pub profile_id: String,
    pub direction_id: String,
    pub site_map: SiteMapPlan,
    pub tokens: BrandTokens,
    pub requires_runtime_llm: bool,
    pub visually_editable: bool,
    pub publish_permission: String,
}

pub fn publish_site(
    profile: &BusinessModelProfile,
    direction: &DesignDirection,
    caller_permissions: &BTreeSet<String>,
) -> Check<PublishedSiteArtifact> {
    if !caller_permissions.contains("storefront.publish") {
        return Err("missing storefront.publish permission".into());
    }
    let surface = compile_surface_plan(profile, SurfaceChannel::Storefront, &[])?;
    let site_map = plan_site_from_tasks(&surface)?;
    let report = audit_direction(&site_map, direction);
    if !report.passed {
        return Err(format!(
            "design audit failed: {}",
            report.findings.join("; ")
        ));
    }
    Ok(PublishedSiteArtifact {
        profile_id: profile.id.clone(),
        direction_id: direction.id.clone(),
        site_map,
        tokens: direction.tokens.clone(),
        requires_runtime_llm: false,
        visually_editable: true,
        publish_permission: "storefront.publish".into(),
    })
}

/// Portable controlled preview. It selects a task in the trusted shell, which
/// owns schema rendering, confirmation and dispatch. No credentials in HTML.
pub fn render_html(surface: &SurfacePlan, selected: &DesignDirection) -> Check<String> {
    selected.tokens.validate()?;
    if !surface.missing_bindings.is_empty() || surface.tasks.is_empty() {
        return Err("unbound experience".into());
    }
    let brand = selected
        .tokens
        .brand_name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut tasks = Vec::new();
    for task in &surface.tasks {
        task.validate()?;
        tasks.push(serde_json::json!({"id":task.id, "goal":task.goal_key, "labels":task.locales}));
    }
    let encoded = serde_json::to_string(&tasks)
        .map_err(|e| e.to_string())?
        .replace('<', "\\u003c");
    Ok(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{brand}</title>
<style>body{{margin:5vw;font:1rem system-ui;overflow-wrap:anywhere}}button{{display:block;width:100%;margin-block:1rem;padding:1rem;border:1px solid currentColor;background:white;color:#162338;font:inherit;text-align:start}}button:focus-visible{{outline:3px solid #00696f}}</style></head>
<body><main><h1>{brand}</h1></main><script>
const tasks={encoded};
window.addEventListener("message",function init(e){{
  if(e.source!==parent||e.data!=="veyndo.tasks.v1"||e.ports.length!==1)return;
  window.removeEventListener("message",init);
  const port=e.ports[0];
  port.onmessage=({{data}})=>{{
    if(!data.locale)return;
    document.documentElement.lang=data.locale;
    for(const task of tasks){{
      const language=data.locale.split("-")[0];
      const button=document.createElement("button");
      button.textContent=(task.labels[data.locale]??task.labels[language]??task.labels.en)[task.goal]??task.id;
      button.onclick=()=>port.postMessage({{select:task.id}});
      document.querySelector("main").append(button);
    }}
  }}
}});
</script></body></html>"#
    ))
}

/// CLI entrypoint for `--design-plan PROFILE BRAND`.
pub fn run(args: Vec<String>) -> Check<String> {
    let [profile_id, brand_name] = args.as_slice() else {
        return Err("usage: --design-plan PROFILE_ID BRAND_NAME".into());
    };
    let profile = BusinessModelProfile::builtin(profile_id)
        .ok_or_else(|| format!("unknown builtin profile {profile_id}"))?;
    let surface = compile_surface_plan(&profile, SurfaceChannel::Storefront, &[])?;
    let site_map = plan_site_from_tasks(&surface)?;
    let directions = propose_three_directions(brand_name)?;
    let audits: Vec<DesignQualityReport> = directions
        .iter()
        .map(|d| audit_direction(&site_map, d))
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "siteMap": site_map,
        "surface": surface,
        "directions": directions,
        "audits": audits,
    }))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controlled_experience_escapes_brand_and_task_markup() {
        let profile = BusinessModelProfile::combined_messdienst();
        let mut surface = compile_surface_plan(&profile, SurfaceChannel::Storefront, &[]).unwrap();
        assert!(render_html(&surface, &propose_three_directions("Brand").unwrap()[0]).is_err());
        surface.missing_bindings.clear();
        let mut directions = propose_three_directions("</title><script>attack()</script>").unwrap();
        let direction = directions.pop().unwrap();
        surface.tasks[0]
            .locales
            .get_mut("en")
            .unwrap()
            .insert("title".into(), "</script><img src=x>".into());
        let html = render_html(&surface, &direction).unwrap();
        assert_eq!(html.matches("</script>").count(), 1);
        assert!(!html.contains("<img"));
        assert!(!html.contains("<script>attack()"));
        surface.missing_bindings.push("absent".into());
        assert!(render_html(&surface, &direction).is_err());
    }

    #[test]
    fn three_distinct_directions_share_task_bindings_pass_audit_and_publish_without_llm() {
        let profile = BusinessModelProfile::combined_messdienst();
        let surface = compile_surface_plan(&profile, SurfaceChannel::Storefront, &[]).unwrap();
        let site = plan_site_from_tasks(&surface).unwrap();
        assert!(!site.pages.is_empty());

        let mut dirs = propose_three_directions("NordMess GmbH").unwrap();
        assert_eq!(dirs.len(), 3);
        let fonts: BTreeSet<&str> = dirs
            .iter()
            .map(|d| d.tokens.display_font.as_str())
            .collect();
        assert_eq!(fonts.len(), 3, "directions must be visually differentiated");

        let report = audit_direction(&site, &dirs[0]);
        assert!(report.passed);
        assert!(!report.open_decisions.is_empty());

        apply_scoped_region_patch(&mut dirs[0], "hero", "nordmess-device-photo.webp").unwrap();
        let report2 = audit_direction(&site, &dirs[0]);
        assert!(report2.open_decisions.is_empty());

        let no_perms = BTreeSet::new();
        assert!(publish_site(&profile, &dirs[0], &no_perms).is_err());

        let publish_perms = BTreeSet::from(["storefront.publish".into()]);
        let artifact = publish_site(&profile, &dirs[0], &publish_perms).unwrap();
        assert!(!artifact.requires_runtime_llm);
        assert!(artifact.visually_editable);
    }
}
