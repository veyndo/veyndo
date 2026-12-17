# P1.2 · Autonome Entwicklung, Generalisierung und Übergabe

Stand: 2026-12-17 · Branch: `feature/modular-commerce-01`

## Architekturbeweis

`P1.2` beweist, dass ein autonomer Agent über die öffentlichen Host-Werkzeuge ein befristetes Projekt (`EphemeralProject`) unter einer begrenzten Entwicklerrolle (`DeveloperRolePolicy`) anlegen, die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) rein deklarativ als externe JSON-Profile (`crates/host/profiles/*.json`) **ohne jede Änderung an Host, Kern oder Checkout** zusammensetzen, für alle drei Kanäle (`agent`, `storefront`, `admin`) prüfen und als geheimnisfreies, reproduzierbares Übergabepaket (`PortableProjectBundle`) an ein unabhängiges Betreiberteam übergeben kann.

## Nachgewiesene Bausteine

| Bereich | Pakete | Produktionseigentümer | Produktiver Aufrufer / Nachweis |
| --- | --- | --- | --- |
| Autonome Entwicklung, Sandbox, Zielsuche & Übergabe | `F01`, `F02`, `F03`, `F04`, `F05`, `F06`, `F07`, `F08`, `N08` | `crates/host/src/autonomous.rs` | `crates/host/src/process.rs` (`--handover-check PROFILE_JSON`); `EphemeralProject`, `DeveloperRolePolicy` (Freigabeschranke vor Produktion), `discover_tools_for_goal` (Rechtefilter), `handover_to_production` (geheimnisfrei, synthetische Daten entfernt, temporäre Token widerrufen, kein Laufzeit-LLM) |
| Sechs abgeleitete Modellfamilien ohne Host-Änderung | `D04`, `D05`, `D08`, `D10`, `D11`, `D12` | `crates/host/profiles/{booking-capacity,services,membership-access,b2b-contract,negotiated-deal,marketplace}.json` | `crates/host/src/autonomous.rs` + `crates/host/src/process.rs`; alle sechs abgeleiteten Profile kompilieren über denselben `BusinessModelProfile`- und `compile_surface_plan`-Pfad |
| Produkt-Ablauf & Client-Distribution | `K05`, `K06` | `crates/host/src/autonomous.rs` (`distribution_manifest`) | `crates/host/src/process.rs` (`--handover-check`); versionierte Client-Artefakte (`veyndo-cli`, TypeScript/Python/Rust-SDKs, MCP) mit klarer Trennung von technischer Einsatzfähigkeit und externen Registry-Zugängen |

## 18 abgeleitete Bedienwege (`D04`, `D05`, `D08`, `D10`, `D11`, `D12` × `agent`, `storefront`, `admin`) → 36/36 Gesamt

Alle 18 abgeleiteten Bedienwege werden durch `autonomous::tests::all_six_derived_profiles_compile_without_host_changes_and_handover_strips_secrets` und `veyndo --handover-check crates/host/profiles/<slug>.json` nachgewiesen.
