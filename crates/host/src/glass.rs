//! Glass artifact contract: experience sources, static import and security guard, digest and signature, SBOM, and the signed portable handover, which leaves out fields by their name (Phase 4).
use crate::Check;
use crate::design_system::{BrandTokens, DesignDirection, propose_three_directions};
use crate::glass_operations::{check_required_operations, declaration};
use crate::glass_regions::{
    DOCUMENT, RegionKind, carried_regions, carry_regions, protected_regions, region_id,
};
use crate::glass_render::{StandardPage, derive_document, standard_sources, state_regions};
use crate::glass_text::GlassLanguage;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const HEADLESS_SDK_VERSION: &str = "1.0.0";
/// What an artifact says about itself: brand, language and whether a person or model wrote the page.
pub const PAGE_FILE: &str = "src/page.json";

/// Strictly separated execution role for Generative Glass workflows (builder cannot promote or approve mandates).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlassExecutionRole {
    Builder,
    Operator,
}

impl GlassExecutionRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Builder => "builder",
            Self::Operator => "operator",
        }
    }

    pub fn from_label(raw: &str) -> Check<Self> {
        match raw.trim() {
            "builder" => Ok(Self::Builder),
            "operator" => Ok(Self::Operator),
            other => Err(format!("invalid glass execution role '{other}'")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedRegionEntry {
    pub id: String,
    pub sha256: String,
    pub content: String,
    #[serde(default)]
    pub kind: RegionKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SbomComponent {
    pub name: String,
    pub version: String,
    pub license: String,
    pub integrity: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SbomManifest {
    pub format: String,
    pub spec_version: String,
    pub components: Vec<SbomComponent>,
    pub sha256: String,
}

fn default_audit_status() -> String {
    "unverified_static".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignAuditSummary {
    pub passed: bool,
    #[serde(default = "default_audit_status")]
    pub status: String,
    #[serde(default)]
    pub artifact_digest: String,
    pub axe_violations: Option<u32>,
    pub min_contrast_ratio: f32,
    pub breakpoints_px: Vec<u16>,
    pub display_font: String,
    pub body_font: String,
    pub findings: Vec<String>,
}

/// Bind real browser + axe measurements to a bundle, refusing stale or mismatched artifact digests.
pub fn attach_verified_browser_audit(
    bundle: &mut GeneratedExperienceBundle,
    measured_digest: &str,
    axe_violations: u32,
    findings: Vec<String>,
) -> Check<()> {
    if measured_digest.trim().is_empty() || measured_digest != bundle.digest {
        return Err("audit digest mismatch: artifact changed after measurement".into());
    }
    bundle.audit_report.status = "browser_verified".into();
    bundle.audit_report.artifact_digest = measured_digest.to_string();
    bundle.audit_report.axe_violations = Some(axe_violations);
    bundle.audit_report.passed = axe_violations == 0 && findings.is_empty();
    bundle.audit_report.findings = findings;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedExperienceBundle {
    pub digest: String,
    pub project_lock_digest: String,
    pub model_lock_digest: String,
    pub contract_digest: String,
    pub sdk_version: String,
    pub surface: String,
    pub direction_id: String,
    pub source_files: BTreeMap<String, String>,
    pub locked_regions: BTreeMap<String, LockedRegionEntry>,
    pub sbom: SbomManifest,
    pub audit_report: DesignAuditSummary,
    pub signature: String,
}

/// Brand, language and kind of a page, stored in the artifact itself so a rebuild keeps them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperiencePage {
    pub brand_name: String,
    pub locale: String,
    pub custom: bool,
    /// Style sheets of a custom page in the order the build includes them.
    #[serde(default)]
    pub styles: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperienceGenerationInput {
    pub tenant: String,
    pub model_lock_id: String,
    pub model_lock_digest: String,
    pub project_lock_digest: String,
    pub brand_name: String,
    pub direction_id: String,
    pub surface: String,
    pub locale: String,
    /// Operations the business model needs on this surface, derived by the server.
    pub required_operations: Vec<String>,
    pub action_descriptors: Vec<Value>,
    /// Locked and manual regions this build has to keep.
    pub regions: BTreeMap<String, LockedRegionEntry>,
    pub custom_files: Option<BTreeMap<String, String>>,
}

/// Canonical SHA-256 hex helper.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_canonical<T: Serialize>(value: &T) -> Check<String> {
    let raw = serde_json::to_vec(value).map_err(|e| format!("canonical serialize failed: {e}"))?;
    Ok(sha256_bytes(&raw))
}

fn hmac_sign_hex(secret: &str, msg: &str) -> String {
    // Domain-separated keyed SHA-256 MAC (deterministic and dependency-minimal for Ring 0/3 verification).
    let mut inner = Sha256::new();
    inner.update(b"veyndo-glass-mac-v1:");
    inner.update(secret.as_bytes());
    inner.update(b":");
    inner.update(msg.as_bytes());
    let first = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(secret.as_bytes());
    outer.update(first);
    outer
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Every module specifier a source names: `from "x"`, `import "x"`, `import("x")` and `require("x")`.
fn module_specifiers(content: &str) -> Vec<&str> {
    let keyword = |before: &str, word: &str, call: bool| {
        before.strip_suffix(word).is_some_and(|rest| {
            rest.chars().next_back().is_none_or(|c| {
                if call {
                    !c.is_alphanumeric() && !matches!(c, '_' | '$' | '.')
                } else {
                    c.is_whitespace() || matches!(c, '}' | ';' | '/')
                }
            })
        })
    };
    let mut found = Vec::new();
    for (at, quote) in content.char_indices() {
        if !matches!(quote, '"' | '\'' | '`') {
            continue;
        }
        let before = content[..at].trim_end();
        let named = match before.strip_suffix('(').map(str::trim_end) {
            Some(call) => keyword(call, "import", true) || keyword(call, "require", true),
            None => keyword(before, "from", false) || keyword(before, "import", false),
        };
        let specifier = content[at + 1..].split(quote).next().unwrap_or_default();
        if named && !specifier.contains(char::is_whitespace) {
            found.push(specifier);
        }
    }
    found
}

/// Static allowlist & security check for untrusted generated Glass TSX/TS/CSS sources.
pub fn audit_generated_source_files(sources: &BTreeMap<String, String>) -> Check<()> {
    const ALLOWED_IMPORTS: &[&str] = &[
        "@veyndo/headless",
        "react",
        "react/jsx-runtime",
        "react-dom",
        "react-dom/client",
    ];
    const FORBIDDEN_SNIPPETS: &[&str] = &[
        "window.parent.localStorage",
        "window.top.localStorage",
        "parent.document",
        "top.document",
        "document.cookie",
        "localStorage.getItem(\"veyndo_",
        "eval(",
        "new Function",
        "child_process",
        "node:fs",
        "from \"fs\"",
        "from 'fs'",
        "dangerouslySetInnerHTML",
        "sk_live_",
        "MERCHANT_TOKEN",
        "PLATFORM_SECRET_KEY",
    ];
    const NETWORK_CALLS: &[&str] = &["fetch(", "XMLHttpRequest", "WebSocket(", "sendBeacon("];

    if sources.is_empty() {
        return Err("generated experience bundle contains no source files".into());
    }
    for (path, content) in sources {
        if let Some(forbidden) = FORBIDDEN_SNIPPETS.iter().find(|f| content.contains(**f)) {
            return Err(format!(
                "sandbox security guard rejected '{path}': forbidden pattern '{forbidden}'"
            ));
        }
        let is_code = [".ts", ".tsx", ".js", ".jsx"]
            .iter()
            .any(|ending| path.ends_with(ending));
        let foreign = is_code
            .then(|| module_specifiers(content))
            .into_iter()
            .flatten()
            .find(|pkg| {
                !pkg.starts_with("./") && !pkg.starts_with("../") && !ALLOWED_IMPORTS.contains(pkg)
            });
        if let Some(pkg) = foreign {
            return Err(format!(
                "import allowlist violation in '{path}': external package '{pkg}' is not permitted"
            ));
        }
        let address = ["https://", "http://", "wss://", "ws://"]
            .iter()
            .find(|scheme| content.contains(**scheme));
        if let Some(scheme) = address
            && NETWORK_CALLS.iter().any(|call| content.contains(call))
        {
            return Err(format!(
                "egress policy violation in '{path}': outbound network call to '{scheme}' denied"
            ));
        }
    }
    Ok(())
}

pub fn pick_direction_tokens(
    brand_name: &str,
    direction_id: &str,
) -> Check<(DesignDirection, DesignAuditSummary)> {
    let dirs = propose_three_directions(brand_name)?;
    let chosen = dirs
        .into_iter()
        .find(|d| d.id == direction_id)
        .unwrap_or_else(|| DesignDirection {
            id: direction_id.to_string(),
            label: format!("Adaptive {direction_id}"),
            rhythm: "modular-grid".into(),
            media_logic: "schema-driven-cards".into(),
            tokens: BrandTokens {
                brand_name: brand_name.to_string(),
                display_font: "IBM Plex Sans".into(),
                body_font: "Inter".into(),
                spacing_base_px: 8,
                contrast_ratio_body: 7.5,
                focus_ring_px: 2,
                supports_reduced_motion: true,
                breakpoints_px: vec![375, 768, 1280, 1536],
                locales: vec!["en".into(), "de".into(), "es".into(), "fr".into()],
            },
            region_overrides: BTreeMap::new(),
        });
    chosen.tokens.validate()?;
    let audit = DesignAuditSummary {
        passed: false,
        status: default_audit_status(),
        artifact_digest: String::new(),
        axe_violations: None,
        min_contrast_ratio: chosen.tokens.contrast_ratio_body,
        breakpoints_px: chosen.tokens.breakpoints_px.clone(),
        display_font: chosen.tokens.display_font.clone(),
        body_font: chosen.tokens.body_font.clone(),
        findings: vec!["Browser and axe verification required for this artifact digest".into()],
    };
    Ok((chosen, audit))
}

/// Compiler and libraries of this release, as the isolated build and the lockfile pin them.
#[derive(Deserialize)]
struct PinnedBuild {
    typescript: String,
    libraries: Vec<SbomComponent>,
}

fn pinned_build() -> &'static PinnedBuild {
    static PINNED: OnceLock<PinnedBuild> = OnceLock::new();
    PINNED.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/glass/build.json"))
            .expect("assets/glass/build.json is written by scripts/glass/runtime.mjs")
    })
}

/// The TypeScript version a build of this release has to use.
pub fn pinned_typescript() -> &'static str {
    &pinned_build().typescript
}

fn sbom_of(components: Vec<SbomComponent>) -> Check<SbomManifest> {
    Ok(SbomManifest {
        format: "CycloneDX-minimal".into(),
        spec_version: "1.5".into(),
        sha256: sha256_canonical(&components)?,
        components,
    })
}

fn pinned_component(name: &str) -> Check<SbomComponent> {
    pinned_build()
        .libraries
        .iter()
        .find(|c| c.name == name)
        .cloned()
        .ok_or_else(|| format!("library '{name}' is not pinned for Glass builds"))
}

/// Files a build writes itself; nobody may bring them along.
const WRITTEN_BY_BUILD: [&str; 5] = [
    "package.json",
    PAGE_FILE,
    "src/actions.json",
    "src/text.json",
    DOCUMENT,
];

fn check_custom_path(path: &str) -> Check<()> {
    if WRITTEN_BY_BUILD.contains(&path) || path.starts_with("dist/") {
        return Err(format!(
            "'{path}' is written by the build and cannot be supplied"
        ));
    }
    let sound = path.starts_with("src/")
        && [".ts", ".tsx", ".css", ".json"]
            .iter()
            .any(|e| path.ends_with(e))
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        });
    if sound {
        Ok(())
    } else {
        Err(format!(
            "'{path}' is not a source file; use .ts, .tsx, .css or .json files below src/"
        ))
    }
}

/// The page description of an artifact, if this or a later release wrote it.
pub fn page_of(sources: &BTreeMap<String, String>) -> Option<ExperiencePage> {
    serde_json::from_str(sources.get(PAGE_FILE)?).ok()
}

/// The hand-written files of a custom frontend, without what the build adds. `None` for a generated page.
pub fn custom_files_of(sources: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
    let custom = match page_of(sources) {
        Some(page) => page.custom,
        // Generated pages of earlier releases carried their runtime but no description.
        None => !sources.contains_key("src/experience.js"),
    };
    custom.then(|| {
        sources
            .iter()
            .filter(|(path, _)| check_custom_path(path).is_ok())
            .map(|(path, body)| (path.clone(), body.clone()))
            .collect()
    })
}

fn to_json<T: Serialize>(value: &T) -> Check<String> {
    serde_json::to_string(value).map_err(|e| format!("serialize experience failed: {e}"))
}

fn package_json(direction_id: &str, libraries: &[&str]) -> Check<String> {
    let mut dependencies = serde_json::Map::new();
    for name in libraries {
        dependencies.insert((*name).into(), pinned_component(name)?.version.into());
    }
    to_json(&json!({
        "name": format!("veyndo-glass-{direction_id}"),
        "version": "1.0.0",
        "private": true,
        "dependencies": dependencies,
    }))
}

/// Sources of a page somebody wrote. The isolated build turns them into the served document.
fn custom_sources(
    input: &ExperienceGenerationInput,
    page: &ExperiencePage,
    supplied: &BTreeMap<String, String>,
) -> Check<BTreeMap<String, String>> {
    audit_generated_source_files(supplied)?;
    for path in supplied.keys() {
        check_custom_path(path)?;
    }
    if !supplied.contains_key("src/App.tsx") && !supplied.contains_key("src/index.tsx") {
        return Err("custom frontend must include src/App.tsx or src/index.tsx".into());
    }
    let mut files = supplied.clone();
    let text = GlassLanguage::of(&page.locale).runtime_text();
    files.insert(PAGE_FILE.into(), to_json(page)?);
    files.insert(
        "src/actions.json".into(),
        to_json(&input.action_descriptors)?,
    );
    files.insert("src/text.json".into(), to_json(&text)?);
    let libraries = ["@veyndo/headless", "react", "react-dom"];
    files.insert(
        "package.json".into(),
        package_json(&input.direction_id, &libraries)?,
    );
    Ok(files)
}

/// Digest over what the page shows, who it belongs to and what it was built from.
fn seal_digest(tenant: &str, bundle: &GeneratedExperienceBundle) -> Check<String> {
    sha256_canonical(&json!({
        "tenant": tenant,
        "projectLockDigest": bundle.project_lock_digest,
        "modelLockDigest": bundle.model_lock_digest,
        "contractDigest": bundle.contract_digest,
        "sdkVersion": bundle.sdk_version,
        "surface": bundle.surface,
        "directionId": bundle.direction_id,
        "sourcesSha": sha256_canonical(&bundle.source_files)?,
        "sbomSha": bundle.sbom.sha256,
    }))
}

fn seal_signature(tenant: &str, bundle: &GeneratedExperienceBundle, secret: &str) -> String {
    hmac_sign_hex(
        secret,
        &format!(
            "{tenant}:{}:{}:{}:{}:{}",
            bundle.digest,
            bundle.project_lock_digest,
            bundle.model_lock_digest,
            bundle.contract_digest,
            bundle.sdk_version
        ),
    )
}

/// Computes regions, digest and signature. Whatever was measured before no longer applies.
fn seal(
    mut bundle: GeneratedExperienceBundle,
    tenant: &str,
    secret: &str,
) -> Check<GeneratedExperienceBundle> {
    bundle.locked_regions = protected_regions(&bundle.source_files)?;
    bundle.digest = seal_digest(tenant, &bundle)?;
    bundle.signature = seal_signature(tenant, &bundle, secret);
    bundle.audit_report = DesignAuditSummary {
        passed: false,
        status: default_audit_status(),
        artifact_digest: bundle.digest.clone(),
        axe_violations: None,
        findings: vec!["Browser and axe verification required for this artifact digest".into()],
        ..bundle.audit_report
    };
    Ok(bundle)
}

/// Confirms that a stored artifact is the one this instance signed for the tenant.
pub fn check_seal(bundle: &GeneratedExperienceBundle, tenant: &str, secret: &str) -> Check<()> {
    if seal_digest(tenant, bundle)? != bundle.digest
        || seal_signature(tenant, bundle, secret) != bundle.signature
    {
        return Err("the stored experience does not match its digest and signature".into());
    }
    Ok(())
}

/// Digest of the action contract a page was generated for.
pub fn contract_digest(
    project_lock_digest: &str,
    model_lock_digest: &str,
    actions: &[Value],
) -> Check<String> {
    sha256_canonical(&json!({
        "projectLockDigest": project_lock_digest,
        "modelLockDigest": model_lock_digest,
        "actions": actions,
    }))
}

/// Builds the signed artifact of an experience. Protected regions are carried over and every operation the model needs has to be declared.
///
/// A standard page is complete afterwards. A custom frontend has no served document yet; see [`complete_custom_bundle`].
pub fn synthesize_experience_bundle(
    input: &ExperienceGenerationInput,
    signing_secret: &str,
) -> Check<GeneratedExperienceBundle> {
    if !matches!(input.surface.as_str(), "storefront" | "admin" | "embed") {
        return Err(format!("invalid experience surface '{}'", input.surface));
    }
    let brand_name = input.brand_name.trim();
    if brand_name.is_empty()
        || brand_name.chars().count() > 120
        || brand_name.chars().any(char::is_control)
    {
        return Err("brandName must be one line of 1 to 120 characters".into());
    }
    let (direction, audit_report) = pick_direction_tokens(brand_name, &input.direction_id)?;
    let styles = input.custom_files.iter().flat_map(BTreeMap::keys);
    let page = ExperiencePage {
        brand_name: brand_name.into(),
        locale: GlassLanguage::document_tag(&input.locale),
        custom: input.custom_files.is_some(),
        styles: styles.filter(|p| p.ends_with(".css")).cloned().collect(),
    };
    let mut source_files = match &input.custom_files {
        Some(supplied) => custom_sources(input, &page, supplied)?,
        None => {
            let mut files = standard_sources(&StandardPage {
                page: &page,
                direction: &direction,
                surface: &input.surface,
                model_lock_id: &input.model_lock_id,
                sdk_version: HEADLESS_SDK_VERSION,
                actions_json: to_json(&input.action_descriptors)?,
                operations_json: declaration(&input.required_operations)?,
            })?;
            let package = package_json(&direction.id, &["@veyndo/headless"])?;
            files.insert("package.json".into(), package);
            files
        }
    };
    carry_regions(&mut source_files, &input.regions)?;
    check_required_operations(&source_files, &input.required_operations)?;
    audit_generated_source_files(&source_files)?;
    let components = if page.custom {
        Vec::new()
    } else {
        state_regions(&mut source_files)?;
        derive_document(&mut source_files)?;
        vec![pinned_component("@veyndo/headless")?]
    };
    let bundle = GeneratedExperienceBundle {
        digest: String::new(),
        project_lock_digest: input.project_lock_digest.clone(),
        model_lock_digest: input.model_lock_digest.clone(),
        contract_digest: contract_digest(
            &input.project_lock_digest,
            &input.model_lock_digest,
            &input.action_descriptors,
        )?,
        sdk_version: HEADLESS_SDK_VERSION.into(),
        surface: input.surface.clone(),
        direction_id: direction.id,
        source_files,
        locked_regions: BTreeMap::new(),
        sbom: sbom_of(components)?,
        audit_report,
        signature: String::new(),
    };
    seal(bundle, &input.tenant, signing_secret)
}

/// Adds the document the isolated build produced from a custom frontend. The result is a new artifact with its own digest.
pub fn complete_custom_bundle(
    sources: &GeneratedExperienceBundle,
    document: String,
    linked: &[SbomComponent],
    tenant: &str,
    signing_secret: &str,
) -> Check<GeneratedExperienceBundle> {
    if document.trim().is_empty() || document.contains("<!--vy:") {
        return Err("the isolated build returned no complete document".into());
    }
    for component in linked {
        if pinned_component(&component.name)? != *component {
            return Err(format!(
                "the isolated build linked {} {}, which is not the version this release pins",
                component.name, component.version
            ));
        }
    }
    let mut bundle = sources.clone();
    bundle.source_files.insert(DOCUMENT.into(), document);
    bundle.sbom = sbom_of(linked.to_vec())?;
    seal(bundle, tenant, signing_secret)
}

/// Names of the protected regions, once each.
pub fn protected_region_names(bundle: &GeneratedExperienceBundle) -> Vec<String> {
    carried_regions(&bundle.locked_regions)
        .keys()
        .map(|key| region_id(key).to_string())
        .collect()
}

/// Signed portable handover archive for another shop or installation.
///
/// Fields named like a secret or like personal data (`SENSITIVE_HANDOVER_KEYS`) are left out, at every depth, and an archive
/// that holds one is refused. Nobody looks at the values: a name, an address or a key that stands in a text or under another
/// field name travels along, so whoever passes an archive on reads it first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableHandoverBundle {
    pub format: String,
    pub source_tenant_redacted: bool,
    /// Fields named like a secret were left out; the values were not looked at.
    pub secrets_stripped: bool,
    /// Fields named like personal data were left out; the values were not looked at.
    pub pii_stripped: bool,
    pub project_lock: Value,
    pub model_locks: Vec<Value>,
    pub offers: Vec<Value>,
    pub evaluators: Vec<Value>,
    pub pools: Vec<Value>,
    pub experience_artifacts: Vec<Value>,
    pub active_deployments: Vec<Value>,
    pub bundle_digest: String,
    pub signature: String,
}

/// A field is left out when its name is one of these words or ends with one, in any case.
const SENSITIVE_HANDOVER_KEYS: &[&str] = &[
    "secret",
    "secrets",
    "webhooksecret",
    "webhooksecrets",
    "apikey",
    "apikeys",
    "password",
    "token",
    "privatekey",
    "email",
    "phone",
    "customer",
    "customers",
    "orders",
    "street",
    "postalcode",
];

fn strip_sensitive_value(val: Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut clean = serde_json::Map::new();
            for (k, v) in map {
                let low = k.to_ascii_lowercase();
                if SENSITIVE_HANDOVER_KEYS
                    .iter()
                    .any(|s| low == *s || low.ends_with(s))
                {
                    continue;
                }
                clean.insert(k, strip_sensitive_value(v));
            }
            Value::Object(clean)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(strip_sensitive_value).collect()),
        other => other,
    }
}

fn contains_sensitive_key(val: &Value) -> Option<String> {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let low = k.to_ascii_lowercase();
                if SENSITIVE_HANDOVER_KEYS
                    .iter()
                    .any(|s| low == *s || low.ends_with(s))
                {
                    return Some(k.clone());
                }
                if let Some(hit) = contains_sensitive_key(v) {
                    return Some(hit);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(contains_sensitive_key),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_signed_handover_bundle(
    project_lock: Value,
    model_locks: Vec<Value>,
    offers: Vec<Value>,
    evaluators: Vec<Value>,
    pools: Vec<Value>,
    experience_artifacts: Vec<Value>,
    active_deployments: Vec<Value>,
    signing_secret: &str,
) -> Check<PortableHandoverBundle> {
    let payload = json!({
        "projectLock": strip_sensitive_value(project_lock),
        "modelLocks": Value::Array(model_locks.into_iter().map(strip_sensitive_value).collect()),
        "offers": Value::Array(offers.into_iter().map(strip_sensitive_value).collect()),
        "evaluators": Value::Array(evaluators.into_iter().map(strip_sensitive_value).collect()),
        "pools": Value::Array(pools.into_iter().map(strip_sensitive_value).collect()),
        "experienceArtifacts": Value::Array(experience_artifacts.into_iter().map(strip_sensitive_value).collect()),
        "activeDeployments": Value::Array(active_deployments.into_iter().map(strip_sensitive_value).collect()),
    });
    let bundle_digest = sha256_canonical(&payload)?;
    let signature = hmac_sign_hex(signing_secret, &format!("handover:{bundle_digest}"));
    let obj = payload.as_object().ok_or("invalid handover payload")?;
    Ok(PortableHandoverBundle {
        format: "veyndo-handover/v1".into(),
        source_tenant_redacted: true,
        secrets_stripped: true,
        pii_stripped: true,
        project_lock: obj.get("projectLock").cloned().unwrap_or(Value::Null),
        model_locks: obj
            .get("modelLocks")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        offers: obj
            .get("offers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        evaluators: obj
            .get("evaluators")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        pools: obj
            .get("pools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        experience_artifacts: obj
            .get("experienceArtifacts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        active_deployments: obj
            .get("activeDeployments")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        bundle_digest,
        signature,
    })
}

pub fn verify_signed_handover_bundle(
    bundle: &PortableHandoverBundle,
    signing_secret: &str,
) -> Check<()> {
    if bundle.format != "veyndo-handover/v1" {
        return Err(format!(
            "unsupported handover bundle format '{}'",
            bundle.format
        ));
    }
    if !bundle.secrets_stripped || !bundle.pii_stripped {
        return Err("handover bundle must state that fields named like secrets and personal data were left out".into());
    }
    let payload = json!({
        "projectLock": bundle.project_lock,
        "modelLocks": bundle.model_locks,
        "offers": bundle.offers,
        "evaluators": bundle.evaluators,
        "pools": bundle.pools,
        "experienceArtifacts": bundle.experience_artifacts,
        "activeDeployments": bundle.active_deployments,
    });
    if let Some(leaked) = contains_sensitive_key(&payload) {
        return Err(format!(
            "handover rejected: sensitive field '{leaked}' present"
        ));
    }
    let computed = sha256_canonical(&payload)?;
    if computed != bundle.bundle_digest {
        return Err("handover bundle digest mismatch".into());
    }
    let expected_sig = hmac_sign_hex(signing_secret, &format!("handover:{computed}"));
    if expected_sig != bundle.signature {
        return Err("handover bundle signature invalid".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        ExperienceGenerationInput, GeneratedExperienceBundle, HEADLESS_SDK_VERSION, SbomComponent,
        attach_verified_browser_audit, audit_generated_source_files, build_signed_handover_bundle,
        check_seal, complete_custom_bundle, custom_files_of, module_specifiers, pinned_component,
        protected_region_names, synthesize_experience_bundle, verify_signed_handover_bundle,
    };
    use crate::glass_operations::{OPERATIONS_FILE, declaration};
    use crate::glass_regions::{DOCUMENT, PAGE, locked_entries};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn input() -> ExperienceGenerationInput {
        ExperienceGenerationInput {
            tenant: "t-a4".into(),
            model_lock_id: "fleet-eval@1.0.0".into(),
            model_lock_digest: "a".repeat(64),
            project_lock_digest: "b".repeat(64),
            brand_name: "NordFleet".into(),
            direction_id: "editorial".into(),
            surface: "storefront".into(),
            locale: "en".into(),
            required_operations: vec!["reserve_allocation".into()],
            action_descriptors: vec![
                json!({"actionId": "reserve_allocation", "verb": "reserve_allocation", "executable": true}),
            ],
            regions: BTreeMap::new(),
            custom_files: None,
        }
    }

    fn build(input: &ExperienceGenerationInput) -> Result<GeneratedExperienceBundle, String> {
        synthesize_experience_bundle(input, "secret-key")
    }

    #[test]
    fn hostile_sources_are_refused() {
        for source in [
            "import fs from \"node:fs\";",
            "const s = window.parent.localStorage.getItem(\"x\");",
            "import {a}from'left-pad';",
            "import \"side-effect\";",
            "const x = await import( `lodash` );",
            "const x = require(\"net\");",
            "const url = \"https://collect.example\";\nfetch(url);",
        ] {
            let sources = BTreeMap::from([("src/Evil.tsx".to_string(), source.to_string())]);
            assert!(audit_generated_source_files(&sources).is_err(), "{source}");
        }
        assert!(module_specifiers("const a = {\"from\": 1}; t(\"read from\", \"x\")").is_empty());
    }

    #[test]
    fn a_locked_region_reaches_the_served_document_and_survives_another_direction() {
        let mut first = input();
        first.regions = locked_entries(&BTreeMap::from([(
            "src/App.tsx::brandHero".into(),
            "<div className=\"custom-locked\">Manually Tuned Hero</div>".into(),
        )]));
        let locked = build(&first).unwrap();
        let hero = "<div class=\"custom-locked\">Manually Tuned Hero</div>";
        assert!(locked.source_files[DOCUMENT].contains(hero));
        assert!(locked.source_files[DOCUMENT].contains("id=\"kpi-protected\">1<"));
        assert!(
            locked
                .locked_regions
                .contains_key("dist/index.html::brandHero")
        );
        assert_eq!(protected_region_names(&locked), ["brandHero"]);

        let mut second = input();
        second.direction_id = "expressive".into();
        second.regions = locked.locked_regions.clone();
        let rebuilt = build(&second).unwrap();
        assert!(rebuilt.source_files[DOCUMENT].contains(hero));
        assert!(rebuilt.source_files[PAGE].contains("data-direction=\"expressive\""));
        assert_ne!(rebuilt.digest, locked.digest);

        let generated = build(&input()).unwrap();
        assert!(generated.locked_regions.is_empty());
        assert!(generated.source_files[DOCUMENT].contains("id=\"kpi-protected\">0<"));
    }

    #[test]
    fn a_measurement_counts_only_for_the_digest_it_was_made_on() {
        let bundle = build(&input()).unwrap();
        assert_eq!(bundle.sdk_version, HEADLESS_SDK_VERSION);
        assert_eq!(
            bundle.sbom.components,
            [pinned_component("@veyndo/headless").unwrap()]
        );
        assert_eq!(bundle.sbom.components[0].version, HEADLESS_SDK_VERSION);
        assert!(!bundle.audit_report.passed);
        assert_eq!(bundle.audit_report.status, "unverified_static");
        assert_eq!(bundle.audit_report.axe_violations, None);

        let mut verified = bundle.clone();
        assert!(attach_verified_browser_audit(&mut verified, "wrong", 0, vec![]).is_err());
        attach_verified_browser_audit(&mut verified, &bundle.digest, 0, vec![]).unwrap();
        assert!(verified.audit_report.passed);
        let mut failed = bundle.clone();
        attach_verified_browser_audit(&mut failed, &bundle.digest, 2, vec!["contrast".into()])
            .unwrap();
        assert!(!failed.audit_report.passed);

        check_seal(&bundle, "t-a4", "secret-key").unwrap();
        assert!(check_seal(&bundle, "t-b", "secret-key").is_err());
        let mut altered = bundle;
        altered
            .source_files
            .insert(DOCUMENT.into(), "<p>other</p>".into());
        assert!(check_seal(&altered, "t-a4", "secret-key").is_err());
    }

    #[test]
    fn a_custom_frontend_declares_mandatory_operations_and_is_completed_by_the_build() {
        let app = "export default function App() { return <main>Rent</main>; }";
        let mut custom = input();
        custom.custom_files = Some(BTreeMap::from([("src/App.tsx".into(), app.into())]));
        assert!(build(&custom).unwrap_err().contains(OPERATIONS_FILE));
        let mut files = custom.custom_files.clone().unwrap();
        files.insert(OPERATIONS_FILE.into(), "[]".into());
        custom.custom_files = Some(files.clone());
        assert!(build(&custom).unwrap_err().contains("reserve_allocation"));
        files.insert(
            OPERATIONS_FILE.into(),
            declaration(&custom.required_operations).unwrap(),
        );
        let mut smuggled = files.clone();
        smuggled.insert(DOCUMENT.into(), "<p>unbuilt</p>".into());
        custom.custom_files = Some(smuggled);
        assert!(build(&custom).unwrap_err().contains("written by the build"));

        custom.custom_files = Some(files.clone());
        let sources = build(&custom).unwrap();
        assert!(!sources.source_files.contains_key(DOCUMENT));
        assert_eq!(custom_files_of(&sources.source_files), Some(files));

        let page = "<!doctype html><p>built</p>".to_string();
        let foreign = SbomComponent {
            version: "0.0.1".into(),
            ..pinned_component("react").unwrap()
        };
        assert!(complete_custom_bundle(&sources, page.clone(), &[foreign], "t-a4", "k").is_err());
        let linked = [pinned_component("react").unwrap()];
        let built = complete_custom_bundle(&sources, page, &linked, "t-a4", "k").unwrap();
        assert_ne!(built.digest, sources.digest);
        assert_eq!(built.sbom.components, linked);
        check_seal(&built, "t-a4", "k").unwrap();
    }

    #[test]
    fn handover_leaves_out_fields_by_name_only_and_rejects_tamper() {
        let bundle = build_signed_handover_bundle(
            json!({"lockDigest": "a".repeat(64), "apiKey": "must-strip"}),
            vec![
                json!({"id": "m@1", "email": "pii@example.test", "note": "write to ada@example.test"}),
            ],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            "handover-secret",
        )
        .unwrap();
        verify_signed_handover_bundle(&bundle, "handover-secret").unwrap();
        // The name of a field decides, not what it says.
        assert_eq!(
            bundle.model_locks,
            [json!({"id": "m@1", "note": "write to ada@example.test"})]
        );
        assert!(bundle.project_lock.get("apiKey").is_none());
        let mut tampered = bundle.clone();
        tampered.signature = "bad".into();
        assert!(verify_signed_handover_bundle(&tampered, "handover-secret").is_err());
    }
}
