//! Generative Glass contract compiler, static AST/import security guard, @veyndo:locked preservation, SBOM signing, and secret-free portable handover (Phase 4).
use crate::Check;
use crate::design_system::{BrandTokens, DesignDirection, propose_three_directions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const HEADLESS_SDK_VERSION: &str = "1.0.0";

/// Supported isolated build backends (E2B pilot driver + portable Firecracker/gVisor targets).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxDriverKind {
    E2bCompatible,
    FirecrackerPortable,
    GvisorPortable,
    LocalIsolated,
}

impl SandboxDriverKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::E2bCompatible => "e2b-compatible",
            Self::FirecrackerPortable => "firecracker-portable",
            Self::GvisorPortable => "gvisor-portable",
            Self::LocalIsolated => "local-isolated",
        }
    }

    pub fn from_label(raw: &str) -> Check<Self> {
        match raw.trim() {
            "" | "e2b" | "e2b-compatible" => Ok(Self::E2bCompatible),
            "firecracker" | "firecracker-portable" => Ok(Self::FirecrackerPortable),
            "gvisor" | "gvisor-portable" => Ok(Self::GvisorPortable),
            "local" | "local-isolated" => Ok(Self::LocalIsolated),
            other => Err(format!("unsupported sandbox driver '{other}'")),
        }
    }
}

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
    pub sandbox_driver: String,
    pub network_egress: String,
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
    pub sandbox_driver: SandboxDriverKind,
    pub action_descriptors: Vec<Value>,
    pub locked_overrides: BTreeMap<String, String>,
    pub custom_files: Option<BTreeMap<String, String>>,
    pub sdk_version: Option<String>,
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

/// Extract `// @veyndo:locked:start:<id> ... // @veyndo:locked:end:<id>` regions from source maps.
pub fn extract_locked_regions(
    sources: &BTreeMap<String, String>,
) -> Check<BTreeMap<String, LockedRegionEntry>> {
    let mut out = BTreeMap::new();
    for (file, body) in sources {
        let mut cursor = 0usize;
        while let Some(rel_start) = body[cursor..].find("@veyndo:locked:start:") {
            let marker_pos = cursor + rel_start;
            let after_tag = &body[marker_pos + "@veyndo:locked:start:".len()..];
            let Some(eol) = after_tag.find('\n') else {
                return Err(format!("{file}: unterminated @veyndo:locked:start marker"));
            };
            let region_id = after_tag[..eol]
                .trim()
                .trim_end_matches("*/")
                .trim()
                .to_string();
            if region_id.is_empty() {
                return Err(format!("{file}: empty @veyndo:locked region identifier"));
            }
            let content_start = marker_pos + "@veyndo:locked:start:".len() + eol + 1;
            let end_marker = format!("@veyndo:locked:end:{region_id}");
            let Some(rel_end) = body[content_start..].find(&end_marker) else {
                return Err(format!("{file}: missing matching '{end_marker}'"));
            };
            let end_line_start = body[content_start..content_start + rel_end]
                .rfind('\n')
                .map(|idx| content_start + idx + 1)
                .unwrap_or(content_start + rel_end);
            let region_body = body[content_start..end_line_start].to_string();
            let key = format!("{file}::{region_id}");
            out.insert(
                key.clone(),
                LockedRegionEntry {
                    id: key,
                    sha256: sha256_bytes(region_body.as_bytes()),
                    content: region_body,
                },
            );
            cursor = content_start + rel_end + end_marker.len();
        }
    }
    Ok(out)
}

/// Apply previously captured manual `@veyndo:locked` regions cleanly onto newly upgraded generated sources.
pub fn apply_locked_regions(
    upgraded_sources: &mut BTreeMap<String, String>,
    locked: &BTreeMap<String, LockedRegionEntry>,
) -> Check<()> {
    for (key, entry) in locked {
        let Some((file, region_id)) = key.split_once("::") else {
            continue;
        };
        let Some(body) = upgraded_sources.get_mut(file) else {
            return Err(format!(
                "locked region target file '{file}' missing during upgrade"
            ));
        };
        let start_token = format!("@veyndo:locked:start:{region_id}");
        let end_token = format!("@veyndo:locked:end:{region_id}");
        let Some(start_idx) = body.find(&start_token) else {
            return Err(format!(
                "target file '{file}' omitted locked marker '{start_token}'"
            ));
        };
        let Some(eol) = body[start_idx..].find('\n') else {
            return Err(format!("malformed locked marker line in '{file}'"));
        };
        let content_start = start_idx + eol + 1;
        let Some(rel_end) = body[content_start..].find(&end_token) else {
            return Err(format!("missing end marker '{end_token}' in '{file}'"));
        };
        let end_line_start = body[content_start..content_start + rel_end]
            .rfind('\n')
            .map(|idx| content_start + idx + 1)
            .unwrap_or(content_start + rel_end);
        let mut rebuilt = String::with_capacity(body.len() + entry.content.len());
        rebuilt.push_str(&body[..content_start]);
        rebuilt.push_str(&entry.content);
        if !entry.content.ends_with('\n') && !entry.content.is_empty() {
            rebuilt.push('\n');
        }
        rebuilt.push_str(&body[end_line_start..]);
        *body = rebuilt;
    }
    Ok(())
}

/// Static allowlist & security check for untrusted generated Glass TSX/TS/HTML sources.
pub fn audit_generated_source_files(sources: &BTreeMap<String, String>) -> Check<()> {
    const ALLOWED_IMPORTS: &[&str] = &[
        "@veyndo/headless",
        "react",
        "react-dom",
        "react/jsx-runtime",
        "next/link",
        "next/navigation",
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

    if sources.is_empty() {
        return Err("generated experience bundle contains no source files".into());
    }

    for (path, content) in sources {
        for forbidden in FORBIDDEN_SNIPPETS {
            if content.contains(forbidden) {
                return Err(format!(
                    "sandbox security guard rejected '{path}': forbidden pattern '{forbidden}'"
                ));
            }
        }
        if path.ends_with(".ts")
            || path.ends_with(".tsx")
            || path.ends_with(".js")
            || path.ends_with(".jsx")
        {
            for line in content.lines() {
                let trimmed = line.trim();
                if let Some(after_from) = trimmed.split(" from ").nth(1) {
                    let pkg = after_from
                        .trim()
                        .trim_end_matches(';')
                        .trim_matches(|c| c == '"' || c == '\'');
                    let is_relative = pkg.starts_with("./") || pkg.starts_with("../");
                    let is_allowed = ALLOWED_IMPORTS
                        .iter()
                        .any(|a| pkg == *a || pkg.starts_with(&format!("{a}/")));
                    if !is_relative && !is_allowed {
                        return Err(format!(
                            "import allowlist violation in '{path}': external package '{pkg}' is not permitted"
                        ));
                    }
                }
            }
        }
        // Reject raw external network calls (egress denied inside isolated sandbox & Glass bundle).
        for needle in ["https://", "http://"] {
            for (idx, _) in content.match_indices(needle) {
                let before = &content[..idx];
                let line_start = before.rfind('\n').map(|p| p + 1).unwrap_or(0);
                let line = &content[line_start..];
                if line.contains("fetch(")
                    || line.contains("XMLHttpRequest")
                    || line.contains("WebSocket(")
                {
                    return Err(format!(
                        "egress policy violation in '{path}': outbound network call to '{needle}' denied"
                    ));
                }
            }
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

fn direction_palette(
    direction_id: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    match direction_id {
        "editorial" => ("#faf7f2", "#1c1917", "#9a3412", "#ffffff", "#ffffff"),
        "utilitarian" => ("#f8fafc", "#0f172a", "#0369a1", "#ffffff", "#ffffff"),
        "expressive" => ("#09090b", "#f4f4f5", "#f59e0b", "#18181b", "#18181b"),
        _ => ("#f9fafb", "#111827", "#0f766e", "#ffffff", "#ffffff"),
    }
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_standalone_html(
    input: &ExperienceGenerationInput,
    direction: &DesignDirection,
    sdk_version: &str,
    css_source: &str,
    custom_hero: &str,
    actions_json: &str,
) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n\
         <title>{brand} - {dir_label}</title>\n<style>{css}</style>\n</head>\n<body>\n\
         <div class=\"vy-shell\" data-direction=\"{dir_id}\" data-model=\"{model_id}\" data-sdk=\"{sdk_version}\">\n\
           <header class=\"vy-card\">\n\
             <h1>{brand}</h1>\n\
             <div id=\"locked-brand-hero\">{hero}</div>\n\
             <p id=\"direction-meta\">{dir_label} ({rhythm})</p>\n\
           </header>\n\
           <main id=\"actions-root\" class=\"vy-card\" aria-label=\"EIS Action Surface\"></main>\n\
           <section class=\"vy-card\" aria-label=\"Verified Receipt Output\">\n\
             <h2>Server Receipt</h2>\n\
             <pre id=\"receipt-out\" data-testid=\"glass-receipt\">Awaiting action...</pre>\n\
           </section>\n\
         </div>\n\
         <script>\n\
         (function(){{\n\
           var INITIAL_ACTIONS = {actions_json};\n\
           var pendingCalls = {{}};\n\
           var lastQuoteId = null;\n\
           function callHost(verb, actionId, args) {{\n\
             var reqId = 'req-' + Math.random().toString(36).slice(2);\n\
             var outgoing = Object.assign({{}}, args || {{}});\n\
             if (verb === 'commit_agreement' && (!outgoing.quoteId || outgoing.quoteId === '') && lastQuoteId) {{\n\
               outgoing.quoteId = lastQuoteId;\n\
             }}\n\
             return new Promise(function(resolve, reject){{\n\
               pendingCalls[reqId] = {{ resolve: resolve, reject: reject }};\n\
               window.parent.postMessage({{ type: 'veyndo.headless.exec', requestId: reqId, verb: verb, actionId: actionId, args: outgoing }}, '*');\n\
             }});\n\
           }}\n\
           window.addEventListener('message', function(ev){{\n\
             var msg = ev.data || {{}};\n\
             if (msg.type === 'veyndo.headless.result' && pendingCalls[msg.requestId]) {{\n\
               var cb = pendingCalls[msg.requestId]; delete pendingCalls[msg.requestId];\n\
               if (msg.error) {{ cb.reject(new Error(msg.error)); }} else {{\n\
                 var qid = msg.receipt && msg.receipt.result && msg.receipt.result.quote && msg.receipt.result.quote.id;\n\
                 if (qid) lastQuoteId = qid;\n\
                 cb.resolve(msg.receipt);\n\
               }}\n\
             }} else if (msg.type === 'veyndo.headless.actionSpace') {{\n\
               if (msg.lastQuoteId) lastQuoteId = msg.lastQuoteId;\n\
               if (Array.isArray(msg.actions)) renderActions(msg.actions);\n\
               if (msg.reloadedFromServer && (msg.persistedAgreementId || msg.persistedLedger || msg.lastIdempotencyKey)) {{\n\
                 document.getElementById('receipt-out').textContent = JSON.stringify({{\n\
                   reloadedFromServer: true,\n\
                   lastOperation: msg.lastOperation || null,\n\
                   lastIdempotencyKey: msg.lastIdempotencyKey || null,\n\
                   agreementId: msg.persistedAgreementId || null,\n\
                   ledger: msg.persistedLedger || null\n\
                 }}, null, 2);\n\
               }}\n\
             }}\n\
           }});\n\
           function renderActions(list) {{\n\
             var root = document.getElementById('actions-root');\n\
             root.innerHTML = '';\n\
             var heading = document.createElement('h2');\n\
             heading.textContent = 'Available EIS Actions';\n\
             root.appendChild(heading);\n\
             list.filter(function(a){{ return a && a.executable; }}).forEach(function(act){{\n\
               var wrap = document.createElement('div');\n\
               wrap.style.margin = '8px 0';\n\
               var btn = document.createElement('button');\n\
               btn.className = 'vy-btn';\n\
               btn.type = 'button';\n\
               btn.setAttribute('data-action-id', act.actionId);\n\
               btn.textContent = act.title || act.verb;\n\
               btn.addEventListener('click', function(){{\n\
                 callHost(act.verb, act.actionId, act.defaults || {{}}).then(function(rcpt){{\n\
                   document.getElementById('receipt-out').textContent = JSON.stringify(rcpt, null, 2);\n\
                 }}).catch(function(err){{\n\
                   document.getElementById('receipt-out').textContent = 'ERROR: ' + err.message;\n\
                 }});\n\
               }});\n\
               wrap.appendChild(btn);\n\
               root.appendChild(wrap);\n\
             }});\n\
           }}\n\
           renderActions(INITIAL_ACTIONS);\n\
         }})();\n\
         </script>\n</body>\n</html>\n",
        brand = escape_html(&input.brand_name),
        dir_label = escape_html(&direction.label),
        dir_id = escape_html(&direction.id),
        model_id = escape_html(&input.model_lock_id),
        rhythm = escape_html(&direction.rhythm),
        css = css_source,
        hero = custom_hero,
        sdk_version = escape_html(sdk_version),
        actions_json = actions_json,
    )
}

fn build_bundle_sbom(sdk_version: &str, sandbox_driver: SandboxDriverKind) -> Check<SbomManifest> {
    let sbom_components = vec![
        SbomComponent {
            name: "@veyndo/headless".into(),
            version: sdk_version.to_string(),
            license: "Apache-2.0".into(),
            integrity: sha256_bytes(format!("@veyndo/headless@{sdk_version}").as_bytes()),
        },
        SbomComponent {
            name: "react".into(),
            version: "19.0.0".into(),
            license: "MIT".into(),
            integrity: sha256_bytes(b"react@19.0.0"),
        },
    ];
    let sbom_sha = sha256_canonical(&sbom_components)?;
    Ok(SbomManifest {
        format: "CycloneDX-minimal".into(),
        spec_version: "1.5".into(),
        sandbox_driver: sandbox_driver.as_str().into(),
        network_egress: "denied".into(),
        components: sbom_components,
        sha256: sbom_sha,
    })
}

/// Deterministic, model-agnostic generator of React TSX + Next.js adapter + standalone sandbox HTML backed strictly by `@veyndo/headless`.
pub fn synthesize_experience_bundle(
    input: &ExperienceGenerationInput,
    signing_secret: &str,
) -> Check<GeneratedExperienceBundle> {
    if !matches!(input.surface.as_str(), "storefront" | "admin" | "embed") {
        return Err(format!("invalid experience surface '{}'", input.surface));
    }
    let sdk_version = input
        .sdk_version
        .clone()
        .unwrap_or_else(|| HEADLESS_SDK_VERSION.to_string());
    let (direction, mut audit_report) =
        pick_direction_tokens(&input.brand_name, &input.direction_id)?;
    let (bg, fg, accent, accent_fg, card_bg) = direction_palette(&direction.id);

    let custom_hero = input
        .locked_overrides
        .get("src/App.tsx::brandHero")
        .or_else(|| input.locked_overrides.get("brandHero"))
        .cloned()
        .unwrap_or_else(|| {
            format!(
                "<p className=\"vy-tagline\" data-locked-region=\"brandHero\">{} · {}</p>",
                escape_html(&input.brand_name),
                escape_html(&direction.label)
            )
        });

    let tsx_source = format!(
        "import {{ createHeadlessClient, formatMinorUnits }} from \"@veyndo/headless\";\n\
         import {{ useEffect, useState }} from \"react\";\n\
         import \"./theme.css\";\n\n\
         // Generated against @veyndo/headless v{sdk_version}\n\
         // ModelLockDigest: {model_digest}\n\
         export default function GeneratedExperience({{ client }}: {{ client: ReturnType<typeof createHeadlessClient> }}) {{\n\
           const [space, setSpace] = useState<any>(null);\n\
           const [receipt, setReceipt] = useState<any>(null);\n\
           useEffect(() => {{ void client.inspectActionSpace().then(setSpace); }}, [client]);\n\
           return (\n\
             <main className=\"vy-shell\" data-direction=\"{dir}\">\n\
               <header className=\"vy-hero\">\n\
                 <h1>{brand}</h1>\n\
                 // @veyndo:locked:start:brandHero\n\
                 {custom_hero}\n\
                 // @veyndo:locked:end:brandHero\n\
               </header>\n\
               <section aria-label=\"Action controls\">\n\
                 {{(space?.actions ?? []).map((act: any) => (\n\
                   <button key={{act.actionId}} onClick={{() => client.discoverAndExecute(act.actionId, act.defaults ?? {{}}).then(setReceipt)}}>\n\
                     {{act.title}}\n\
                   </button>\n\
                 ))}}\n\
                 {{receipt && <pre data-testid=\"glass-receipt\">{{JSON.stringify(receipt, null, 2)}}</pre>}}\n\
               </section>\n\
             </main>\n\
           );\n\
         }}\n",
        sdk_version = sdk_version,
        model_digest = input.model_lock_digest,
        dir = direction.id,
        brand = escape_html(&input.brand_name),
        custom_hero = custom_hero,
    );

    let css_source = format!(
        ":root {{ --bg: {bg}; --fg: {fg}; --accent: {accent}; --accent-fg: {accent_fg}; --card: {card_bg}; }}\n\
         body {{ margin: 0; background: var(--bg); color: var(--fg); font-family: '{body_font}', system-ui, sans-serif; }}\n\
         .vy-shell {{ max-width: 1120px; margin: 0 auto; padding: 24px 16px; display: grid; gap: 16px; }}\n\
         .vy-card {{ background: var(--card); color: var(--fg); border: 1px solid rgba(128,128,128,0.3); border-radius: 10px; padding: 16px; }}\n\
         .vy-btn {{ background: var(--accent); color: var(--accent-fg); border: 0; border-radius: 8px; padding: 10px 16px; cursor: pointer; font-weight: 600; }}\n\
         @media (max-width: 640px) {{ .vy-shell {{ padding: 14px 12px; }} }}\n",
        body_font = direction.tokens.body_font,
    );

    let actions_json = serde_json::to_string(&input.action_descriptors)
        .map_err(|e| format!("serialize actions failed: {e}"))?;

    let standalone_html = render_standalone_html(
        input,
        &direction,
        &sdk_version,
        &css_source,
        &custom_hero,
        &actions_json,
    );

    let pkg_json = json!({
        "name": format!("veyndo-glass-{}", input.direction_id),
        "version": "1.0.0",
        "private": true,
        "dependencies": {
            "@veyndo/headless": sdk_version,
            "react": "^19.0.0",
            "react-dom": "^19.0.0"
        }
    })
    .to_string();

    let mut source_files = input.custom_files.clone().unwrap_or_default();
    if source_files.is_empty() {
        source_files.insert("package.json".into(), pkg_json);
        source_files.insert("src/App.tsx".into(), tsx_source);
        source_files.insert("src/theme.css".into(), css_source);
        source_files.insert("dist/index.html".into(), standalone_html);
    }

    audit_generated_source_files(&source_files)?;
    let locked_regions = extract_locked_regions(&source_files)?;

    let sbom = build_bundle_sbom(&sdk_version, input.sandbox_driver)?;

    let contract_digest = sha256_canonical(&json!({
        "projectLockDigest": input.project_lock_digest,
        "modelLockDigest": input.model_lock_digest,
        "actions": input.action_descriptors,
    }))?;
    let sources_sha = sha256_canonical(&source_files)?;
    let digest = sha256_canonical(&json!({
        "tenant": input.tenant,
        "projectLockDigest": input.project_lock_digest,
        "modelLockDigest": input.model_lock_digest,
        "contractDigest": contract_digest,
        "sdkVersion": sdk_version,
        "surface": input.surface,
        "directionId": direction.id,
        "sourcesSha": sources_sha,
        "sbomSha": sbom.sha256,
    }))?;
    audit_report.artifact_digest = digest.clone();
    let signature = hmac_sign_hex(
        signing_secret,
        &format!(
            "{}:{}:{}:{}:{}:{}",
            input.tenant,
            digest,
            input.project_lock_digest,
            input.model_lock_digest,
            contract_digest,
            sdk_version
        ),
    );

    Ok(GeneratedExperienceBundle {
        digest,
        project_lock_digest: input.project_lock_digest.clone(),
        model_lock_digest: input.model_lock_digest.clone(),
        contract_digest,
        sdk_version,
        surface: input.surface.clone(),
        direction_id: direction.id,
        source_files,
        locked_regions,
        sbom,
        audit_report,
        signature,
    })
}

/// Upgrade an artifact's `@veyndo/headless` SDK version while preserving every `@veyndo:locked` manual edit intact.
pub fn upgrade_bundle_sdk_preserving_locks(
    current: &GeneratedExperienceBundle,
    tenant: &str,
    new_sdk_version: &str,
    new_base_sources: Option<BTreeMap<String, String>>,
    signing_secret: &str,
) -> Check<GeneratedExperienceBundle> {
    if new_sdk_version.trim().is_empty() {
        return Err("newSdkVersion required".into());
    }
    let mut upgraded_sources = new_base_sources.unwrap_or_else(|| current.source_files.clone());
    if let Some(tsx) = upgraded_sources.get_mut("src/App.tsx") {
        *tsx = tsx.replace(
            &format!("@veyndo/headless v{}", current.sdk_version),
            &format!("@veyndo/headless v{new_sdk_version}"),
        );
    }
    if let Some(pkg) = upgraded_sources.get_mut("package.json")
        && let Ok(mut parsed) = serde_json::from_str::<Value>(pkg)
        && let Some(deps) = parsed
            .get_mut("dependencies")
            .and_then(Value::as_object_mut)
    {
        deps.insert("@veyndo/headless".into(), json!(new_sdk_version));
        if let Ok(pretty) = serde_json::to_string_pretty(&parsed) {
            *pkg = pretty;
        }
    }
    if let Some(html) = upgraded_sources.get_mut("dist/index.html") {
        *html = html.replace(
            &format!("data-sdk=\"{}\"", current.sdk_version),
            &format!("data-sdk=\"{new_sdk_version}\""),
        );
    }

    // Re-apply captured manual `@veyndo:locked` edits verbatim onto upgraded files.
    apply_locked_regions(&mut upgraded_sources, &current.locked_regions)?;
    audit_generated_source_files(&upgraded_sources)?;
    let verified_locks = extract_locked_regions(&upgraded_sources)?;
    for (k, orig) in &current.locked_regions {
        let now = verified_locks
            .get(k)
            .ok_or_else(|| format!("locked region '{k}' disappeared after SDK upgrade"))?;
        if now.sha256 != orig.sha256 {
            return Err(format!(
                "locked region '{k}' hash mutated during SDK upgrade"
            ));
        }
    }

    let mut sbom = current.sbom.clone();
    for comp in &mut sbom.components {
        if comp.name == "@veyndo/headless" {
            comp.version = new_sdk_version.to_string();
            comp.integrity = sha256_bytes(format!("@veyndo/headless@{new_sdk_version}").as_bytes());
        }
    }
    sbom.sha256 = sha256_canonical(&sbom.components)?;
    let sources_sha = sha256_canonical(&upgraded_sources)?;
    let digest = sha256_canonical(&json!({
        "tenant": tenant,
        "projectLockDigest": current.project_lock_digest,
        "modelLockDigest": current.model_lock_digest,
        "contractDigest": current.contract_digest,
        "sdkVersion": new_sdk_version,
        "surface": current.surface,
        "directionId": current.direction_id,
        "sourcesSha": sources_sha,
        "sbomSha": sbom.sha256,
    }))?;
    let signature = hmac_sign_hex(
        signing_secret,
        &format!(
            "{}:{}:{}:{}:{}:{}",
            tenant,
            digest,
            current.project_lock_digest,
            current.model_lock_digest,
            current.contract_digest,
            new_sdk_version
        ),
    );

    let audit_report = DesignAuditSummary {
        passed: false,
        status: default_audit_status(),
        artifact_digest: digest.clone(),
        axe_violations: None,
        min_contrast_ratio: current.audit_report.min_contrast_ratio,
        breakpoints_px: current.audit_report.breakpoints_px.clone(),
        display_font: current.audit_report.display_font.clone(),
        body_font: current.audit_report.body_font.clone(),
        findings: vec!["Browser and axe verification required for upgraded artifact digest".into()],
    };

    Ok(GeneratedExperienceBundle {
        digest,
        project_lock_digest: current.project_lock_digest.clone(),
        model_lock_digest: current.model_lock_digest.clone(),
        contract_digest: current.contract_digest.clone(),
        sdk_version: new_sdk_version.to_string(),
        surface: current.surface.clone(),
        direction_id: current.direction_id.clone(),
        source_files: upgraded_sources,
        locked_regions: verified_locks,
        sbom,
        audit_report,
        signature,
    })
}

/// Signed, secret-free & PII-free portable handover archive across independent tenants/instances.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableHandoverBundle {
    pub format: String,
    pub source_tenant_redacted: bool,
    pub secrets_stripped: bool,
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
        return Err("handover bundle must certify stripped secrets and PII".into());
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
    use super::*;

    #[test]
    fn hostile_generated_ui_is_rejected_and_locked_regions_survive_sdk_upgrade() {
        let hostile = BTreeMap::from([(
            "src/Evil.tsx".into(),
            "import fs from \"node:fs\"; const s = window.parent.localStorage.getItem(\"x\");"
                .into(),
        )]);
        assert!(audit_generated_source_files(&hostile).is_err());

        let input = ExperienceGenerationInput {
            tenant: "t-a4".into(),
            model_lock_id: "fleet-eval@1.0.0".into(),
            model_lock_digest: "a".repeat(64),
            project_lock_digest: "b".repeat(64),
            brand_name: "NordFleet".into(),
            direction_id: "editorial".into(),
            surface: "storefront".into(),
            sandbox_driver: SandboxDriverKind::E2bCompatible,
            action_descriptors: vec![
                json!({"actionId": "reserve_allocation", "verb": "reserve_allocation", "executable": true}),
            ],
            locked_overrides: BTreeMap::from([(
                "src/App.tsx::brandHero".into(),
                "<div className=\"custom-locked\">Manually Tuned Hero CTA</div>".into(),
            )]),
            custom_files: None,
            sdk_version: Some("1.0.0".into()),
        };
        let bundle = synthesize_experience_bundle(&input, "secret-key").unwrap();
        assert_eq!(bundle.sdk_version, "1.0.0");
        assert!(bundle.source_files["src/App.tsx"].contains("Manually Tuned Hero CTA"));
        assert!(!bundle.audit_report.passed);
        assert_eq!(bundle.audit_report.status, "unverified_static");
        assert_eq!(bundle.audit_report.axe_violations, None);
        assert_eq!(bundle.audit_report.artifact_digest, bundle.digest);

        let mut verified = bundle.clone();
        assert!(attach_verified_browser_audit(&mut verified, "wrong-digest", 0, vec![]).is_err());
        attach_verified_browser_audit(&mut verified, &bundle.digest, 0, vec![]).unwrap();
        assert!(verified.audit_report.passed);
        assert_eq!(verified.audit_report.status, "browser_verified");
        assert_eq!(verified.audit_report.axe_violations, Some(0));

        let mut failed = bundle.clone();
        attach_verified_browser_audit(&mut failed, &bundle.digest, 2, vec!["contrast".into()])
            .unwrap();
        assert!(!failed.audit_report.passed);
        assert_eq!(failed.audit_report.axe_violations, Some(2));

        let upgraded =
            upgrade_bundle_sdk_preserving_locks(&verified, "t-a4", "1.1.0", None, "secret-key")
                .unwrap();
        assert_eq!(upgraded.sdk_version, "1.1.0");
        assert!(upgraded.source_files["src/App.tsx"].contains("Manually Tuned Hero CTA"));
        assert!(upgraded.source_files["package.json"].contains("1.1.0"));
        assert!(!upgraded.audit_report.passed);
        assert_eq!(upgraded.audit_report.status, "unverified_static");
        assert_eq!(upgraded.audit_report.axe_violations, None);
        assert_eq!(upgraded.audit_report.artifact_digest, upgraded.digest);
        assert_ne!(upgraded.digest, verified.digest);
    }

    #[test]
    fn handover_strips_secrets_and_pii_and_rejects_tamper() {
        let bundle = build_signed_handover_bundle(
            json!({"lockDigest": "a".repeat(64), "apiKey": "must-strip"}),
            vec![json!({"id": "m@1", "email": "pii@example.test"})],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            "handover-secret",
        )
        .unwrap();
        verify_signed_handover_bundle(&bundle, "handover-secret").unwrap();
        let mut tampered = bundle.clone();
        tampered.signature = "bad".into();
        assert!(verify_signed_handover_bundle(&tampered, "handover-secret").is_err());
    }
}
