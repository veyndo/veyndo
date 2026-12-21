# Veyndo – Unified Platform Masterplan V5: Ein Veyndo auf dem ökonomischen Microkernel

Status: Verbindliche Arbeitsgrundlage ab 21. Dezember 2026 (`main` ab `e14448e1`)  
Archivierte Vorgängerstände: [V2 (zurückgezogen)](../../evidence/architecture-v2/README.md) · [V3 (eingefroren `feedd15e` / `4d5ef8ad`)](../../evidence/architecture-v3/README.md) · [V4 (archiviert inkl. Lückenanalyse)](../../evidence/architecture-v4/README.md) · [ADR-001](../../adr/0001-atomic-economy-microkernel.md) · [Layer 2A](LAYER2_OPTIMIZATION.md) · [Layer 2B](LAYER2_BENCHMARK_PILOTS.md)

## 0. Leitvision & Grundregel „Kein zweites Veyndo“

**Zielbild:** Ein Unternehmer beschreibt ein beliebiges Geschäftsmodell — Veyndo nutzt seine **bestehende** visuelle, KI-gestützte und betriebliche Plattform über dem **7-Atom-Microkernel**, um daraus eine vollständige, visuell bearbeitbare, erweiterbare und kontinuierlich lernende Software für Kunden, Mitarbeiter, Partner und KI-Agenten zu erzeugen.

**Zentrale Kurskorrektur gegenüber V4:**
Das ursprüngliche Veyndo ist bei visueller Anwendungsentwicklung, KI-gestützter Bearbeitung, Wissen, Freigabeprozessen, Simulation und Bedienbarkeit bereits erheblich weiter als die isolierten V4-Neuimplementierungen. Deshalb gilt ab V5 ausnahmslos:

- **Keine parallelen Ersatzsysteme.** Jede neue Fähigkeit wird in ihren bestehenden produktiven Veyndo-Eigentümer integriert.
- **Keine neuen hartcodierten konkreten Geschäftsmodelle.** Die zwölf Basisprofile bleiben der Kompositions-Testkorpus; jede neue Domäne prüft die tatsächliche Generierungsfähigkeit.
- **Eine wirtschaftliche Wahrheit.** Der 7-Atom-Kernel (`crates/kernel/src/`) trägt die wirtschaftlichen Schreibvorgänge; bestehende Ansichten, Apps und Editoren sind strukturierte Sichten und Erweiterungen darauf.

## 1. Anti-Halbgar-Vertrag (wiederkehrende Kritik maschinell verhindern)

Alle bisherigen Reviews haben immer dieselben sechs Schwachstellen offengelegt. Ab V5 gilt ein verbindlicher Vertrag, der über `scripts/commerce_plan.py` **maschinell** gegen `progress.json` geprüft wird:

| Wiederkehrende Kritik | Konkrete Ursache in V3/V4 | Verbindliches Pflichtfeld & Gate-Regel in V5 |
| --- | --- | --- |
| Zweites Veyndo neben dem Bestand gebaut | `ExtensionAuthoringDraft`, `KnowledgeLibrary`, `Glass` entstanden parallel zu `App Manifest`, `App Studio`, `Site Builder`, `Knowledge Graph` | **`existingOwner`** — muss auf einen realen produktiven Bestandseigentümer im Repo zeigen (nicht isoliert nur `crates/host/`). |
| Feature existiert nur im Unit-Test / unbenutzter Callback | `onStudioProposal` nur im Test übergeben; `M3`-Resolver nicht in produktiven Routen; `compile_surface_plan_from_contracts()` ungenutzt | **`productionCaller`** — muss der echte HTTP-/UI-Aufrufpfad sein; `scripts/commerce_plan.py` weist Pfade in `tests/`, `*_test*` und `*.test.*` hart ab. |
| Synthetische Stubs / hartcodierte Erfolgszahlen | `pub fn exec() -> bool { true }`, `passed: true`, `axe_violations: 0`, `invariant_violations: 0`, 10 Templates auf 100 Modelle | **`realVerification`** — beschreibt den echten automatisierten Lauf auf realem Code/Datenpfad; Stub-/Hardcode-Ersatzwerte werden im Review und im Validator abgewiesen. |
| Struktur-Tests ohne Semantikprüfung | `compile_subset` verwarf Parameter (`1.255/4.095` Digests), `check_swap_compatibility` ließ Typ- & Zustandswechsel durch | **`negativeControl`** — benennt eine konkrete Gegenprobe, die fehlschlagen muss, wenn Semantik, Typen, Zustandsübergänge oder Berechtigungen brechen. |
| Überhöhte Fertigmeldung offener Nachweise | Lokaler PSP-Server, simulierter Iframe oder In-Memory-Benchmark als fertig gemeldet | **`honestScope`** — listet ausdrücklich, was **nicht** bewiesen ist (z. B. fehlendes Live-LLM, E2B, PSP-Sandbox, Multi-IP-Last, volle PG-End-to-End-Matrix). |
| Vertragsdrift erst auf GitHub entdeckt | `catalog.json` / `developer.archive` / `operations.json` lokal nicht gegen `--module-contracts` & `project_profiles.py` geprüft | **CI-Vorprüfung:** Nach jeder Änderung an `src/capabilities/`, `src/project/` oder `crates/host/` laufen lokal `project_profiles.py`, `operation_contracts.py --check` und `cargo test -p veyndo --bin veyndo project::`. |

## 2. Verbindliche Konsolidierungsmatrix (16 bestehende Systeme → ein Veyndo)

| Bestehendes Veyndo-System | Produktiver Repo-Eigentümer | V4-Parallelansatz | Verbindliche V5-Entscheidung |
| --- | --- | --- | --- |
| Visual App Studio | `components/apps/ui/admin/developer/` (`AppCanvas`, `AppModelDiagram`, `AppLogicEditor`, `AppWorkflowEditor`, `AppCapabilityEditor`, `AppProposalReview`, `AppProposalTest`, `AppVersions`, `AppUpgradeCheck`) | `autonomous_dev.rs` | **Erweitern:** Einziges Entwicklungswerkzeug für alle Fähigkeiten (Manifest, Wasm, App Service, Native Rust) |
| App-Manifest & Runtime | `extensions/services/app-storage/model/src/manifest.rs`, `components/apps/` | `CapabilityContract`, `ExtensionAuthoringDraft` | **Vereinheitlichen:** `CapabilityContract` beschreibt *was*, App-Paket beschreibt *wie/Installation/Betrieb* |
| Visual Store Builder | `extensions/apps/site-builder/` (`design_agent.rs`, `AppElement.tsx`, `studio/ShopDesigner.tsx`) | `glass_studio.rs` | **Ausbauen:** Wird zum **Experience Designer** für alle 10 Oberflächentypen mit strukturierten Dokumenten |
| Shared Visual Canvas | `frontend/src/shared/canvas/` | Separate Glass-Quellcodebereiche | **Wiederverwenden:** Gemeinsamer Canvas für App Studio & Experience Designer |
| Veyndo Admin | `frontend/src/admin/shell/`, `components/studio/` | `ControlledWorkspaceRenderer` allein | **Zentrum erhalten:** Navigation & Arbeitsbereiche dynamisch aus Modell + Rolle im bestehenden Admin |
| AI Workspace | `components/intelligence/src/service/` (`planner.rs`, `agent_runs.rs`, `agent_controls.rs`, `autonomy.rs`, `autonomy_revert.rs`, `run_journal.rs`, `conversations.rs`) | `AU1` Goal-Compiler separat | **Verbinden:** Bestehende Runs, Genehmigungen, Resume und Revert steuern jede autonome Synthese |
| Knowledge Graph | `components/intelligence/src/service/` (`retrieval.rs`, `fact_compiler.rs`, `sources.rs`), Qdrant + PG, `extensions/apps/ontology-care` | In-Memory-`KnowledgeLibrary` | **Ausbauen:** Persistenter 4-Domänen-Graph (Unternehmen, Modell, Softwarearchitektur, Erfahrung) |
| App-generierende KI | `components/apps/ui/admin/developer/AppAgentPanel.tsx` + `components/intelligence/` | Synthetisches `author_missing_extension` | **Zusammenführen:** KI erzeugt echte Manifeste/Wasm/Apps als prüfbare Studio-Versionen |
| Flow Builder | Bestehende Flow-Builder-Infrastruktur (`automation.*`) | `RelationGraph` separat | **Verbinden:** Kernel besitzt zwingende Verpflichtungen; Flow Builder steuert optionale Automatisierung |
| Rule Builder | Bestehende Rule-Builder-Infrastruktur | `preconditions` separat | **Verbinden:** Gemeinsame deklarative Regelsprache über bestehenden Rule Builder |
| Agentic UI | `docs/agentic-workspace.md` (OpenUI 1.0.1 Directory/Intake-Bindings) | `TaskSpec` separat | **Vereinheitlichen:** Gemeinsame semantische Interaktionsbeschreibung |
| Customer Simulator | `docs/customer-scenarios.md`, `components/intelligence/src/service/scenarios.rs` | Synthetischer V4-Benchmark | **Verallgemeinern:** Multi-Akteur-Geschäftssimulator (Kunde, Händler, Mitarbeiter, Lieferant, Partner, Agenten) |
| Experiments | `components/intelligence/src/service/experiments.rs` | `autonomous_opt.rs` isoliert | **Zusammenführen:** Reale Nutzungsmessung, Mandate & automatischer Rollback |
| Sandbox & Staging | Bestehende App-/Shop-Sandboxes, private Vorschau, `ModelLock`/`ProjectLock` | `EphemeralProject` separat | **Wiederverwenden:** Private Vorschau, Diff, Freigabe & Rollback über eine Release-Kette |
| Connector-Architektur | `extensions/services/connectors/`, `extensions/services/connector-runtime/` | Separate App-Service-Annahme | **Beibehalten:** Alle externen Dienste/Webhooks laufen über das bestehende App-Gateway |
| Designsystem | `frontend/src/kit/ui/`, `frontend/src/shared/i18n/`, `crates/host/assets/glass/` | Doppelte UI-Stile | **Vereinheitlichen:** Gemeinsame Design-Tokens, 36 Patterns & EN/DE/FR/ES-Lokalisierung |

## 3. Die 4 Wissensbereiche des persistenten Knowledge Graph

Der Knowledge Graph (`components/intelligence/` + PostgreSQL + Qdrant) verbindet künftig vier Domänen, bleibt aber **strikt getrennt** von autoritativen Geschäftsdaten (Lagerbestände, Zahlungen, Buchungen und Agreements bleiben Eigentum des Kernels / PostgreSQL):

1. **Unternehmenswissen:** Produkte/Angebote, Kunden, Dokumente, Verträge, Prozesse, Händlerentscheidungen.
2. **Geschäftsmodellwissen:** Ökonomische Beziehungen, Fähigkeitskombinationen, Bedingungen, Preis-/Abrechnungslogik.
3. **Softwarearchitekturwissen:** Installierte Apps, Manifeste, Capability Contracts, API-Routen, Oberflächen, Abhängigkeiten, Auswirkungen von Änderungen.
4. **Erfahrungswissen:** Gelöste Aufgaben, fehlgeschlagene Experimente, UI-Probleme, wiederverwendbare Bausteine, erfolgreiche Reparaturen.

## 4. Verbindliche Phasen & Abnahme-Gates (`V5_G0`–`V5_G6`)

### P0 · Fundament, CI-Grün & eine wirtschaftliche Wahrheit

**Gate** V5_G0

**Arbeitspakete** P0_CI_CONTRACT_SYNC P0_MODEL_SEMANTICS_AND_SWAP_GUARDS P0_KERNEL_WRITE_AUTHORITY_A1 P0_TRUSTED_HANDOFF_STABILITY

**Abnahme** Alle `verify.yml`-Jobs (`admission`, `frontend`, `native_checks` core/pooler/signed, `verify`) laufen auf `main` grün ohne Vertragsdrift (`developer.archive`, `extensions/sdk/generated/operations.json`); `compile_subset` bewahrt alle Laufzeitparameter (`4.095/4.095` distinct Digests, `12/12` Einzelprofile, `rental` Parameter-Sensitivität, `286/286` Reversal-Partitionen); `check_swap_compatibility` lehnt Typ-/Einheiten-/Zustandsübergangs- und Approval-Brüche ab; `src/modular_commerce.rs` beweist `A1` (alle wirtschaftlich relevanten Schreibvorgänge über den Kernel mit reproduzierbarer Zustandsrekonstruktion); der Glass-Handoff-Test besteht deterministisch (428/428 Frontend-Tests ohne Timing-Flake).

### P1 · Vorhandene Architektur vollständig inventarisieren & abbilden

**Gate** V5_G1

**Arbeitspakete** INV1_APP_MANIFEST_TO_CAPABILITY_CONTRACT INV2_SYSTEM_OPERATIONS_AND_OWNERS_INDEX INV3_LIVE_CONTRACT_RESOLUTION

**Abnahme** Jedes bestehende App-Manifest (`extensions/services/app-storage/model/src/manifest.rs`) bildet sich verlustfrei und bidirektional auf `CapabilityContract` ab; alle installierten Apps, Module, Dienste, Oberflächen, Operationen, Berechtigungen und erkannten Duplikate sind maschinenlesbar erfasst; produktive Routen nutzen `compile_surface_plan_from_contracts()` und die automatische Abhängigkeitsauflösung (`M3`) statt Prefix-/Heuristik-Regeln.

### P2 · Einheitliche App-Architektur & Visual App Studio

**Gate** V5_G2

**Arbeitspakete** APP1_FOUR_EXTENSION_SUBSTRATES APP2_APP_STUDIO_AS_AUTHORING_OWNER APP3_BIDIRECTIONAL_HUMAN_AI_APP_EDIT

**Abnahme** Deklarative App-Manifeste, lokale Wasm-Komponenten, externe App Services und native Rust-Komponenten teilen ein gemeinsames Vertrags- und Registrierungsmodell; `components/apps/ui/admin/developer/` (`AppProposalReview`, `AppProposalTest`, `AppVersions`, `AppUpgradeCheck`) dient als einzige Entwicklungs-, Test- und Freigabeumgebung; jede von der KI erzeugte Erweiterung ist im Visual App Studio vollständig inspizier-, bearbeit-, test- und veröffentlichbar, und menschliche Änderungen überstehen erneute KI-Iterationen.

### P3 · Experience Designer (Visual Store Builder + Glass + Shared Canvas)

**Gate** V5_G3

**Arbeitspakete** EXP1_CONNECT_STUDIO_PROPOSAL_AND_CANVAS EXP2_MODEL_DRIVEN_COMPONENT_PALETTE EXP3_GLASS_RUNTIME_AND_HASH_BOUND_QA

**Abnahme** `onStudioProposal` ist produktiv zwischen `TrustedHostShell` und `ShopDesigner`/`StudioRoutes` verdrahtet und arbeitet über strukturierte Seitendokumente statt nur über markierten Quelltext; `AppElement.tsx` und `PatternSurfaceRenderer.tsx` (alle 36 Muster ohne `default:`-Fallback) speisen Storefront, Booking, Marketplace, Kunden-/Partnerportal, Admin, Mitarbeiter-App, POS, Embed und Agentic UI ohne hartcodierte Fallback-Slots/Warenkorbzeilen in `ModularStorefrontPage.tsx`; Glass kapselt die sichere Ausführung mit `@veyndo:locked`-Schutz, Pflichtaktions-Prüfung und echter hash-gebundener Playwright-/Axe-/Tastatur-Prüfung.

### P4 · Dynamischer Veyndo Admin & Flow/Rule Integration

**Gate** V5_G4

**Arbeitspakete** ADM1_DYNAMIC_MODEL_AND_ROLE_NAV ADM2_ADMIN_DATA_AND_WORKSPACE_VIEWS ADM3_FLOW_AND_RULE_LIFECYCLE_BRIDGE

**Abnahme** Die bestehende Admin-Navigation (`frontend/src/admin/shell/`) wird dynamisch aus aktivem Geschäftsmodell und Rolle erzeugt (Händler, Maschinenvermieter, Energieanbieter, hybride Kombination); bestehende CRM-, CMS-, Marketing-, Zahlungs-, Logistik- sowie generierte Tabellen-/Dashboard-Ansichten laufen vereint im selben Admin; Flow Builder und Rule Builder bearbeiten Ereignisse, Bedingungen und optionale Automatisierung auf Basis von Kernel-Verpflichtungen und `RelationGraph`-Beziehungen, ohne zwingende Verpflichtungen zu umgehen.

### P5 · Einheitliche Intelligenz & persistenter Knowledge Graph

**Gate** V5_G5

**Arbeitspakete** INT1_PERSISTENT_FOUR_DOMAIN_GRAPH INT2_AI_WORKSPACE_UNIFIED_PLANNER INT3_CROSS_TENANT_GENERALIZED_REUSE

**Abnahme** Die In-Memory-`KnowledgeLibrary` ist vollständig durch den persistenten PG+Qdrant-Knowledge-Graph abgelöst (Unternehmen, Geschäftsmodell, Softwarearchitektur, Erfahrung — getrennt von autoritativen Geschäftsdaten); `components/intelligence/src/service/` (`planner`, `agent_runs`, `agent_controls`, `autonomy`, `autonomy_revert`, `run_journal`) steuert alle Entwicklungsaufträge mit Freigaben, Pause/Resume und Revert; geprüfte, ent-personalisierte Fähigkeiten werden mandantengetrennt versioniert wiederverwendbar gemacht.

### P6 · Universeller Geschäftssimulator, Echte Autonomie & Reale Nachweise

**Gate** V5_G6

**Arbeitspakete** AUT1_GENERALIZED_MULTI_ACTOR_SIMULATOR AUT2_REAL_AGENT_DEV_AND_FIVE_ROLE_QA AUT3_EXPERIMENTS_AND_A2_REAL_EVAL

**Abnahme** Der bestehende Customer Simulator (`scenarios.rs`) prüft reale Geschäftsvorgänge für Kunde, Händler, Mitarbeiter, Lieferant, Partner, Buchhaltung sowie Einkaufs-, Entwicklungs- und Prüfagenten; echte LLM-gestützte App-/UI-Entwicklung in isolierter Sandbox ersetzt synthetische Stubs inkl. unabhängiger 5-Rollen-Prüfung; `experiments.rs` verbindet Reibungssignale, Mandate und automatischen Rollback; echte A2-Holdout-Tests auf 10 unbekannten Modellen sowie externe Nachweise (echter PSP-Sandbox, externe UI-Build-Sandbox, Multi-IP-Lasttest) erneuern `release-ledger.json`.
