# Masterplan V4 · P4 Creative UI, Glass Studio & Hash-Bound QA Evidence (21 December 2026)

Baseline: `feat/v4-p3-functional-ui` (stacked on PR #571, auto-merge enabled; full `verify.yml` dispatch `50751760681` running on `bf265aab`).

## Implemented P4 Work Items (3 of 3)

### 1. `UI4_FREE_GENERATIVE_FRONTEND`
- **Implementation:** `crates/host/src/glass_studio.rs` (`CreativeBrief`, `GenerativeFrontendRequest`, `compile_custom_frontend`)
- **Reuse:** Delegates security auditing, `@veyndo:locked` extraction, CycloneDX SBOM generation, and HMAC signing straight to `crates/host/src/glass.rs::synthesize_experience_bundle` (zero parallel sandbox/signer). Enforces `@veyndo/headless` usage and checks that every operation required by `app_spec.storefront.pages` is wired in the custom source files.
- **Default honesty:** Newly compiled custom bundles stay `status: "unverified_static"`, `passed: false`, `axe_violations: null`.

### 2. `UI5_SITE_BUILDER_GLASS_STUDIO`
- **Implementation:** `crates/host/src/glass_studio.rs` (`StudioEditCommand`, `StudioEditResult`, `apply_studio_edit`)
- **Behavior:** Refuses edits targeting `@veyndo:locked` regions unless explicitly overridden; applies targeted edits inside `// @veyndo:editable:start:<id>..end:<id>` markers, verifies every locked region SHA-256 survives unchanged, re-audits source files, re-signs the bundle, and resets `audit_report` to `unverified_static`.

### 3. `UI6_HASH_BOUND_VISUAL_QA`
- **Implementation:** `crates/host/src/glass_studio.rs` (`ViewportQaMeasurement`, `VisualQaPipelineResult`, `verify_and_attach_visual_qa`)
- **Gates:** Fails closed on mismatched `artifact_digest`, failed isolated build or TypeScript check, missing `desktop`/`tablet`/`mobile` viewport captures or invalid screenshot SHA-256, overflow or overlap findings, incomplete user tasks, failed keyboard navigation, missing `independent_visual_reviewer`, or `axe_violations > 0`. Delegates verified binding to `glass::attach_verified_browser_audit`.

## Direction-Differentiated Agentic Glass Renderer (`crates/host/src/glass_render.rs`)
- Replaces the previous bare button-list + raw JSON `<pre>` output in `crates/host/src/glass.rs` while preserving every existing contract hook (`locked-brand-hero`, `direction-meta`, `actions-root`, `receipt-out`, `data-testid="glass-receipt"`, `data-action-id`, zero external HTTP/HTTPS egress).
- Three visually distinct architectural design directions (`editorial` warm alabaster/serif/terracotta, `utilitarian` Swiss-slate/cobalt tabular console, `expressive` dark obsidian/ambient glow/amber bento) with asymmetric hero + 4 live KPI cards, schema-driven action cards with auto-generated inputs (inline checkbox controls, bottom-aligned CTAs), dual-mode receipt summary + collapsible raw JSON, and a docked `veyndo.studio.propose` prompt bar protecting `@veyndo:locked` regions.
- Locally inspected via `chrome-headless-shell` at `1280×1040` (`editorial`, `utilitarian`, `expressive`) and `390×844` (`expressive`).

## Scope Honesty & Status of Gate `V4_G4`
This change supplies the upgraded Glass renderer, Rust compilation, studio edit, and fail-closed QA verification pipeline (`veyndo-host`: 38/38 default, 41/41 `--features kernel`, `clippy --all-targets -- -D warnings -W clippy::too_many_lines` clean). Live headless Chromium/Playwright + Axe + independent vision-model QA runs against generated apps, and full UI mounting of `extensions/apps/site-builder/design_agent.rs` inside Glass Studio, remain open runtime verification steps. Promotion into `docs/plans/agent-commerce/progress.json` and Gate `V4_G4` await `V4_G0`–`V4_G3` closing green on `main`.
