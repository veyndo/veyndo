# Technischer Nachweis P1.2 – Autonome Entwicklung, Generalisierung und Übergabe (36/36 Bedienwege)

Stand: 2026-12-17  
Branch: `feature/modular-commerce-01`

## 1. Übersicht der produktiven Umsetzung

| Arbeitspaket | Implementierung | Produktiver Aufrufer | Verifizierte Funktion |
| --- | --- | --- | --- |
| `F01`, `F02`, `F04`, `F05` Entwickler-/Agenten-Rollen & Guardrails | `crates/host/src/autonomous.rs` (`DeveloperRolePolicy`) | `src/modular_commerce.rs` (`handover_export_http`, `handover_import_http`), `extensions/apps/site-builder/design_agent.rs` | Trennt Entwicklung, Sandbox-Befugnis, Freigabe-Gate (`operatorApproved`) und Produktion ohne unkontrollierte Schreibzugriffe |
| `F03`, `F08` Zielbezogene Werkzeug-Erkennung | `crates/host/src/autonomous.rs` (`discover_tools_for_goal`), `src/modular_commerce.rs` (`exec_discover_tools`) | `GET /api/merchant/commerce/tools/discover`, `MCP commerce.tools.discover`, `veyndo model discover` | Filtert zulässige Werkzeuge nach Stichwort und Recht, ohne 246 Schemas auf einmal zu laden |
| `F06` Ephemere & isolierte Entwicklungsumgebungen | `crates/host/src/autonomous.rs`, `extensions/apps/site-builder/` | `src/modular_commerce.rs`, `scripts/app_generation.py` | Vorbereitungs-/Vorschau-Läufe bleiben von Live-Mandantendaten isoliert |
| `F07`, `N08` Portabler, geheimnisfreier Mandanten-Handover | `crates/host/src/autonomous.rs` (`handover_to_production`), `src/modular_commerce.rs` (`handover_import_http`) | `POST /api/merchant/commerce/handover/export`, `POST /api/merchant/commerce/handover/import` | Exportiert portables Bundle ohne Geheimnisse/Demo-Tokens und importiert es in einen zweiten sauberen PostgreSQL-Mandanten |
| `D04`, `D05`, `D08`, `D10`, `D11`, `D12` Alle 6 abgeleiteten Profile | `crates/host/profiles/{booking-capacity,services,membership-access,b2b-contract,negotiated-deal,marketplace}.json` | `src/modular_commerce.rs` (`load_profile`, `plan_tasks_http`, `storefront_tasks_http`) | Funktionieren ohne neue Host-Schalter über dieselbe Pipeline wie die 6 Kernprofile (`36/36` Bedienwege) |
| `K05`, `K06` SDKs & produktiver Rust-CLI-Client | `sdks/cli/src/models.rs`, `sdks/rust/`, `sdks/typescript/`, `sdks/python/` | `sdks/cli/src/main.rs` (`veyndo model …`) | 73 generierte SDK-Dateien + kompilierte `veyndo`-CLI testen gegen den laufenden Server via `veyndo-sdk` & MCP |

## 2. Geprüfte Nachweise

- **Alle 36 von 36 Bedienwegen (12 Geschäftsmodelle `D02`–`D13` × 3 Kanäle `agent`, `storefront`, `admin`):**
  - Verifiziert in `scripts/modular_commerce_surfaces_and_release.py` gegen laufenden Rust-Server + PostgreSQL 17.11 (18 Kern-Traces + 18 abgeleitete Traces + jeweils zugehöriges `RequiresAiSession=false` Storefront-Bundle).
- **Live-Handover über zwei PostgreSQL-Mandanten:**
  - Unbestätigter Export (`operatorApproved: false`) scheitert mit `400`.
  - Bestätigter Export in Tenant A liefert `containsSecrets: false`, `syntheticDataStripped: true`, `temporaryTokensRevoked: true`.
  - Import mit gesetztem `containsSecrets: true` wird mit `400` abgewiesen; sauberer Import in Tenant B persistiert die Modelldefinitionen in `business_model_definitions` (Tenant B) und kompiliert aktive `TaskSpec`s.
- **Echter CLI- & SDK-Nachweis (`sdks/cli` + `scripts/sdk_smoke.py`):**
  - `cargo test --offline --manifest-path sdks/cli/Cargo.toml` -> `21/21` Tests bestanden, `clippy -- -D warnings` sauber.
  - `veyndo` CLI gegen laufenden PostgreSQL-Server: `login --email ... --password-stdin`, `veyndo model plan combined-messdienst storefront`, `veyndo model discover entitlement` und `veyndo model release-status` erfolgreich ausgeführt.
  - `scripts/sdk_smoke.py` (`2.34s`) für Python, TypeScript und Rust SDKs gegen laufenden Server bestanden.
