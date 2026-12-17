# P1.1a · Deterministische Bedienbarkeit aus TaskSpec

Stand: 2026-12-17 · Branch: `feature/modular-commerce-01`

## Architekturbeweis

`P1.1a` beweist, dass jedes Modul seine Aufgaben, Zustände, erlaubten Befehle, Berechtigungen und Lokalisierungen einmalig als typisierte `TaskSpec` veröffentlicht und dass daraus deterministisch — ohne laufenden LLM-Aufruf — bedienbare Oberflächen für Agent, Storefront, eingebettete Web-Komponente (`<veyndo-commerce-flow>`) und Admin abgeleitet werden. Manuell geschützte Bereiche überleben erneute Generierung (`SurfaceRevision::regenerate`), und Rollenrechte werden kanalübergreifend bis zur Operation durchgesetzt.

## Nachgewiesene Bausteine

| Bereich | Pakete | Produktionseigentümer | Produktiver Aufrufer / Nachweis |
| --- | --- | --- | --- |
| TaskSpec, Kanalplaner, geschützte Bereiche, Lokalisierung, UI-Pakete | `N07`, `G01`, `G02`, `G03`, `G06`, `G07`, `E05` | `crates/host/src/tasks.rs` | `crates/host/src/process.rs` (`--surface-plan PROFILE CHANNEL`); validierte Zustandsmaschinen, Pflichtsprachen EN/DE/ES/FR, `SurfaceRevision::regenerate`, `UiPackageContribution` |
| Agentenoberfläche, fortsetzbare Läufe, Arbeitsbereiche & Host-Anpassung | `H01`, `H02`, `H03`, `H04` | `crates/host/src/agent_surface.rs` | `crates/host/src/lib.rs`; `AgentView`, `ResumableRun` (Kanalwechsel unter aktuellen Rechten), `SavedWorkspace` (Layout/Daten/Rollen getrennt), `adapt_for_host` (`InteractiveCanvas`, `EmbeddedCard`, `StructuredTextOnly`) |
| Storefront, Editor-Bausteine, Embed-Web-Komponente & Admin | `I03`, `I04`, `I05`, `J01`, `J02`, `J03`, `J04`, `J05` | `crates/host/src/surface_channels.rs` | `crates/host/src/lib.rs`; `build_storefront_bundle` (`requires_ai_session = false`, `<veyndo-commerce-flow>`, `preserves_host_chrome = true`), `build_admin_bundle` (Navigation, 4-stufige `ActionFormSpec`, `MetricProvenance`, `ModuleReadiness`, Standalone & Embedded Mount) |

## 18 geprüfte Kern-Bedienwege (`D02`, `D03`, `D06`, `D07`, `D09`, `D13` × `agent`, `storefront`, `admin`)

Alle 18 Kern-Bedienwege werden reproduzierbar durch `task_spec::tests::all_six_core_profiles_compile_deterministically_across_agent_storefront_and_admin`, `surface_channels::tests::storefront_embed_and_admin_bundles_derive_deterministically_for_every_core_profile` und `veyndo --surface-plan <profile> <channel>` nachgewiesen:

- `D02` (`physical-goods`): `D02.agent`, `D02.storefront`, `D02.admin`
- `D03` (`digital-access`): `D03.agent`, `D03.storefront`, `D03.admin`
- `D06` (`rental`): `D06.agent`, `D06.storefront`, `D06.admin`
- `D07` (`subscription`): `D07.agent`, `D07.storefront`, `D07.admin`
- `D09` (`usage-billing`): `D09.agent`, `D09.storefront`, `D09.admin`
- `D13` (`combined-messdienst`): `D13.agent`, `D13.storefront`, `D13.admin`
