# Veyndo – Unified Platform Masterplan V5: Ein Veyndo auf dem ökonomischen Microkernel

Status: Verbindliche Arbeitsgrundlage ab 21. Dezember 2026 (`main` ab `e14448e1`), erweitert am 22. Dezember 2026 um den Auszugstest, sechs Arbeitspakete und die Einzelabnahmen in Abschnitt 5  
Archivierte Vorgängerstände: [V2 (zurückgezogen)](../../evidence/architecture-v2/README.md) · [V3 (eingefroren `feedd15e` / `4d5ef8ad`)](../../evidence/architecture-v3/README.md) · [V4 (archiviert inkl. Lückenanalyse)](../../evidence/architecture-v4/README.md) · [ADR-001](../../adr/0001-atomic-economy-microkernel.md) · [Layer 2A](LAYER2_OPTIMIZATION.md) · [Layer 2B](LAYER2_BENCHMARK_PILOTS.md)

## 0. Leitvision & Grundregel „Kein zweites Veyndo“

**Zielbild:** Ein Unternehmer beschreibt ein beliebiges Geschäftsmodell — Veyndo nutzt seine **bestehende** visuelle, KI-gestützte und betriebliche Plattform über dem **7-Atom-Microkernel**, um daraus eine vollständige, visuell bearbeitbare, erweiterbare und kontinuierlich lernende Software für Kunden, Mitarbeiter, Partner und KI-Agenten zu erzeugen.

**Zentrale Kurskorrektur gegenüber V4:**
Das ursprüngliche Veyndo ist bei visueller Anwendungsentwicklung, KI-gestützter Bearbeitung, Wissen, Freigabeprozessen, Simulation und Bedienbarkeit bereits erheblich weiter als die isolierten V4-Neuimplementierungen. Deshalb gilt ab V5 ausnahmslos:

- **Keine parallelen Ersatzsysteme.** Jede neue Fähigkeit wird in ihren bestehenden produktiven Veyndo-Eigentümer integriert.
- **Keine neuen hartcodierten konkreten Geschäftsmodelle.** Die zwölf Basisprofile bleiben der Kompositions-Testkorpus; jede neue Domäne prüft die tatsächliche Generierungsfähigkeit.
- **Eine wirtschaftliche Wahrheit.** Der 7-Atom-Kernel (`crates/kernel/src/`) trägt die wirtschaftlichen Schreibvorgänge; bestehende Ansichten, Apps und Editoren sind strukturierte Sichten und Erweiterungen darauf.

### 0.1 Was Veyndo unverwechselbar macht

**Verträge überleben Software, Host und KI.** Ein Unternehmen ändert sein Geschäftsmodell mit KI-Hilfe, und jeder bereits geschlossene Vertrag behält seine Bedingungen. Danach zieht der laufende Betrieb mit allen offenen Verpflichtungen auf einen fremden Server um: ohne den bisherigen Host, ohne Server von Veyndo und ohne KI. Ein Außenstehender kann beides nachrechnen.

| Einordnung (Stand 22. Dezember 2026) | Fähigkeiten | Folge für den Plan |
| --- | --- | --- |
| **Gleichstand** mit [Shopify Shell](https://shell.app/) | Apps, Adminseiten, Websites und Agenten aus Sprache, Zeitpläne, Prüfung vor Veröffentlichung | Muss gut funktionieren, ist aber kein Grund, Veyndo zu wählen |
| **Struktureller Vorteil** | Eigener Server und eigene Datenbank, freie Wahl des KI-Modells bis zum lokalen Modell, an Verträge gebundene Modellversionen, eigener wirtschaftlicher Kernel | Zählt erst, wenn ein Fremder ihn wiederholen kann |
| **Noch nicht bewiesen** | „Digitaler Zwilling“, „selbstlernend“, „offener Standard“, „Unternehmen forken“ | Wird öffentlich erst nach der jeweiligen Abnahme behauptet |

Vorlagen kopieren und „Business as Code“ gibt es bereits bei anderen Anbietern. Neu ist die Verbindung aus änderbarem Geschäftsmodell, unveränderten Altverträgen und überprüfbarem Umzug des laufenden Betriebs.

### 0.2 Der Auszugstest (öffentlicher Gesamtnachweis in P6)

1. Auf einer gemeinsam genutzten Installation schließt ein Kunde einen Mietvertrag mit Kaution unter Version 1. Eine Nutzungsperiode und eine Zahlung mit unklarem Ausgang sind offen.
2. Die KI ergänzt in einer Sandbox ein Abonnement. Ein Mensch prüft und veröffentlicht. Neue Kunden kaufen Version 2, der alte Vertrag bleibt bei Version 1.
3. Der Shop zieht auf den Server einer fremden Person um, mit deren eigenen Schlüsseln. Der alte Host, alle Veyndo-Server und alle KI-Anbieter sind gesperrt.
4. Dort wird die Miete zurückgegeben, die Kaution genau einmal freigegeben, die Nutzung nach Version 1 abgerechnet und Version 2 verkauft.
5. Ein kurzes Skript ohne Veyndo-Code vergleicht jeden Saldo und jede offene Verpflichtung mit dem Stand beim Umzug.
6. Wer zusieht, darf ein Byte ändern oder eine Verpflichtung entfernen. Der Import muss anhalten und die Stelle nennen.

Fehlgeschlagene Läufe werden mitveröffentlicht. Ein einfacher Datenbank-Dump gilt nicht als Bestehen, weil er einen einzelnen Shop nicht aus einer gemeinsamen Installation löst.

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

## 2. Verbindliche Konsolidierungsmatrix (20 bestehende Systeme → ein Veyndo)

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
| Designsystem | `frontend/src/kit/ui/`, `frontend/src/shared/i18n/`, `crates/host/assets/glass/` | Doppelte UI-Stile | **Vereinheitlichen:** Gemeinsame Design-Tokens, 35 Patterns & EN/DE/FR/ES-Lokalisierung |
| Release-Kette | `components/studio/src/service/staging/` (`snapshot.rs`, `release.rs`) | Eigenes „Venturefile“-Format | **Ausbauen:** Das Release-Manifest wird die eine versionierte Unternehmensdefinition; Geschäftsmodell, Angebote und Kapazitäten kommen als Einheiten dazu |
| Übergabepakete | `src/glass_ops.rs`, `src/modular_commerce.rs`, `components/apps/src/domain/distribution.rs` | Zwei getrennte Exportformate | **Zusammenführen:** Ein signiertes Unternehmenspaket mit dem vorhandenen Herausgeber-Schlüssel der Apps; beide alten Formate entfallen |
| Shop-Umzug | `docs/managed-hosting.md` (Umzugsprotokoll) | Datenbank-Dump der ganzen Installation | **Umsetzen:** Das beschriebene Protokoll wird ausführbar, die Kernel-Historie dient als Prüfung |
| Installation | `scripts/try.sh`, `scripts/prepare_host.py`, `deploy/` | — | **Vervollständigen:** Ein Befehl startet das ganze System aus öffentlichen Images |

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

**Abnahme** Alle `verify.yml`-Jobs (`admission`, `frontend`, `native_checks` core/pooler/signed, `verify`) laufen auf `main` grün ohne Vertragsdrift (`developer.archive`, `extensions/sdk/generated/operations.json`); `compile_subset` bewahrt alle Laufzeitparameter (`4.095/4.095` distinct Digests, `12/12` Einzelprofile, `rental` Parameter-Sensitivität, `286/286` Reversal-Partitionen); `check_swap_compatibility` lehnt Typ-/Einheiten-/Zustandsübergangs- und Approval-Brüche ab; `src/modular_commerce.rs` beweist `A1` (alle wirtschaftlich relevanten Schreibvorgänge über den Kernel mit reproduzierbarer Zustandsrekonstruktion); der Glass-Handoff-Test besteht deterministisch (alle Frontend-Tests, kein Timing-Flake); jeder Vertrag trägt seine Bedingungen selbst und wird ohne mitgeschickten Preis abgerechnet, Budgets und Freigaben halten auch bei parallelen Handlungen, und veröffentlichte Versionen sind unveränderlich. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P1 · Vorhandene Architektur vollständig inventarisieren & abbilden

**Gate** V5_G1

**Arbeitspakete** INV1_APP_MANIFEST_TO_CAPABILITY_CONTRACT INV2_SYSTEM_OPERATIONS_AND_OWNERS_INDEX INV3_LIVE_CONTRACT_RESOLUTION

**Abnahme** Jedes bestehende App-Manifest (`extensions/services/app-storage/model/src/manifest.rs`) bildet sich verlustfrei und bidirektional auf `CapabilityContract` ab; alle installierten Apps, Module, Dienste, Oberflächen, Operationen, Berechtigungen und erkannten Duplikate sind maschinenlesbar erfasst; produktive Routen nutzen `compile_surface_plan_from_contracts()` und die automatische Abhängigkeitsauflösung (`M3`) statt Prefix-/Heuristik-Regeln; der Index nennt auch verfügbare, noch nicht installierte Apps. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P2 · Einheitliche App-Architektur & Visual App Studio

**Gate** V5_G2

**Arbeitspakete** APP1_FOUR_EXTENSION_SUBSTRATES APP2_APP_STUDIO_AS_AUTHORING_OWNER APP3_BIDIRECTIONAL_HUMAN_AI_APP_EDIT

**Abnahme** Deklarative App-Manifeste, lokale Wasm-Komponenten, externe App Services und native Rust-Komponenten teilen ein gemeinsames Vertrags- und Registrierungsmodell; `components/apps/ui/admin/developer/` (`AppProposalReview`, `AppProposalTest`, `AppVersions`, `AppUpgradeCheck`) dient als einzige Entwicklungs-, Test- und Freigabeumgebung; jede von der KI erzeugte Erweiterung ist im Visual App Studio vollständig inspizier-, bearbeit-, test- und veröffentlichbar, und menschliche Änderungen überstehen erneute KI-Iterationen; die Zusammenführung von Mensch- und KI-Änderungen ist eine gemeinsame Funktion für alle Dokumentarten, und die KI darf „gibt es schon“ und „nicht möglich“ antworten. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P3 · Experience Designer (Visual Store Builder + Glass + Shared Canvas)

**Gate** V5_G3

**Arbeitspakete** EXP1_CONNECT_STUDIO_PROPOSAL_AND_CANVAS EXP2_MODEL_DRIVEN_COMPONENT_PALETTE EXP3_GLASS_RUNTIME_AND_HASH_BOUND_QA

**Abnahme** `onStudioProposal` ist produktiv zwischen `TrustedHostShell` und `ShopDesigner`/`StudioRoutes` verdrahtet und arbeitet über strukturierte Seitendokumente statt nur über markierten Quelltext; `AppElement.tsx` und `PatternSurfaceRenderer.tsx` (alle 35 Muster ohne `default:`-Fallback) speisen Storefront, Booking, Marketplace, Kunden-/Partnerportal, Admin, Mitarbeiter-App, POS, Embed und Agentic UI ohne hartcodierte Fallback-Slots/Warenkorbzeilen in `ModularStorefrontPage.tsx`; Glass kapselt die sichere Ausführung mit `@veyndo:locked`-Schutz, Pflichtaktions-Prüfung und echter hash-gebundener Playwright-/Axe-/Tastatur-Prüfung; importierte Oberflächen werden am Ziel neu gebaut und geprüft. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P4 · Dynamischer Veyndo Admin & Flow/Rule Integration

**Gate** V5_G4

**Arbeitspakete** ADM1_DYNAMIC_MODEL_AND_ROLE_NAV BIZ1_MODEL_IN_THE_RELEASE_CHAIN ADM2_ADMIN_DATA_AND_WORKSPACE_VIEWS ADM3_FLOW_AND_RULE_LIFECYCLE_BRIDGE

**Abnahme** Die bestehende Admin-Navigation (`frontend/src/admin/shell/`) wird dynamisch aus aktivem Geschäftsmodell und Rolle erzeugt (Händler, Maschinenvermieter, Energieanbieter, hybride Kombination); bestehende CRM-, CMS-, Marketing-, Zahlungs-, Logistik- sowie generierte Tabellen-/Dashboard-Ansichten laufen vereint im selben Admin; Flow Builder und Rule Builder bearbeiten Ereignisse, Bedingungen und optionale Automatisierung auf Basis von Kernel-Verpflichtungen und `RelationGraph`-Beziehungen, ohne zwingende Verpflichtungen zu umgehen; das Geschäftsmodell läuft durch dieselbe Sandbox- und Release-Kette wie Seiten, Apps und Flows (`BIZ1`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P5 · Einheitliche Intelligenz & persistenter Knowledge Graph

**Gate** V5_G5

**Arbeitspakete** INT1_PERSISTENT_FOUR_DOMAIN_GRAPH INT2_AI_WORKSPACE_UNIFIED_PLANNER INT3_CROSS_TENANT_GENERALIZED_REUSE BIZ2_SIGNED_BUSINESS_PACKAGE BIZ3_MERGE_UPGRADE_AND_ROLL_BACK

**Abnahme** Die In-Memory-`KnowledgeLibrary` ist vollständig durch den persistenten PG+Qdrant-Knowledge-Graph abgelöst (Unternehmen, Geschäftsmodell, Softwarearchitektur, Erfahrung — getrennt von autoritativen Geschäftsdaten); `components/intelligence/src/service/` (`planner`, `agent_runs`, `agent_controls`, `autonomy`, `autonomy_revert`, `run_journal`) steuert alle Entwicklungsaufträge mit Freigaben, Pause/Resume und Revert; geprüfte, ent-personalisierte Fähigkeiten werden mandantengetrennt versioniert wiederverwendbar gemacht; ein Unternehmen lässt sich als signiertes Paket auf einem fremden Server prüfen, starten und verkaufen (`BIZ2`), und Änderungen von Mensch, KI und Ursprung werden zusammengeführt oder als ein Schritt zurückgenommen (`BIZ3`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

### P6 · Universeller Geschäftssimulator, Echte Autonomie & Reale Nachweise

**Gate** V5_G6

**Arbeitspakete** OWN1_FULL_INSTALL_WITHOUT_VENDOR OWN2_MOVE_A_RUNNING_BUSINESS AUT1_GENERALIZED_MULTI_ACTOR_SIMULATOR TWIN1_RUN_A_VARIANT_THROUGH_TIME AUT2_REAL_AGENT_DEV_AND_FIVE_ROLE_QA AUT3_EXPERIMENTS_AND_A2_REAL_EVAL

**Abnahme** Der bestehende Customer Simulator (`scenarios.rs`) prüft reale Geschäftsvorgänge für Kunde, Händler, Mitarbeiter, Lieferant, Partner, Buchhaltung sowie Einkaufs-, Entwicklungs- und Prüfagenten; echte LLM-gestützte App-/UI-Entwicklung in isolierter Sandbox ersetzt synthetische Stubs inkl. unabhängiger 5-Rollen-Prüfung; `experiments.rs` verbindet Reibungssignale, Mandate und automatischen Rollback; echte A2-Holdout-Tests auf 10 unbekannten Modellen sowie externe Nachweise (echter PSP-Sandbox, externe UI-Build-Sandbox, Multi-IP-Lasttest) erneuern `release-ledger.json`; das ganze System startet mit einem Befehl ohne Herstellerkonto (`OWN1`), ein laufender Shop besteht den Auszugstest (`OWN2`), und zwei Varianten laufen zwölf Monate auf der echten Geschäftslogik (`TWIN1`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

## 5. Einzelabnahmen

Diese Abnahmen gehören zu den Gates in Abschnitt 4. Jede läuft auf dem echten Pfad mit PostgreSQL. Die Gegenprobe muss den Lauf rot färben.

### 5.1 Geschärfte bestehende Arbeitspakete

| Arbeitspaket | Zusätzliche Abnahme | Gegenprobe |
| --- | --- | --- |
| `P0_CI_CONTRACT_SYNC` | Das veröffentlichte Image lässt sich ohne Anmeldung laden. Jede ausgelieferte Abhängigkeit hat eine erlaubte Lizenz, und beide Images enthalten alle Lizenzhinweise. | Ein privates Image, ein eingebautes GPL-3.0-Paket und ein entfernter Hinweis brechen den Lauf jeweils ab. |
| `P0_MODEL_SEMANTICS_AND_SWAP_GUARDS` | Jede veröffentlichte Modellversion ist unveränderlich. Der Server berechnet jeden Digest nach einer schriftlichen Regel selbst nach. | Der Import derselben Version mit einem geänderten Parameter ergibt 409, die gespeicherte Zeile bleibt gleich. |
| `P0_KERNEL_WRITE_AUTHORITY_A1` · Bedingungen | Der Vertrag speichert Tarif, Preisregel mit Digest und Fälligkeit. Ein Periodenabschluss nennt nur Vertrag und Periode. Der Checkout übergibt echte Zeit und Steuer. Preiscode gilt je Shop, Name, Version und Digest. | Version 2 hat einen anderen Stückpreis: Ein Vertrag aus Version 1 schließt auch nach Neustart mit dem alten Betrag. Eine Anfrage mit eigenem Tarif wird abgelehnt. Zwei Shops mit gleichnamigem Preiscode erhalten jeweils ihren eigenen Preis. |
| `P0_KERNEL_WRITE_AUTHORITY_A1` · Befugnisse | Budgets zählen über alle Handlungen und werden in derselben Transaktion reserviert. Eine Freigabe gilt einmal, für eine Handlung und einen Betrag, und kommt von einer anderen Person. Eine Vertragsänderung nimmt nur die andere Partei an. | Bei einem Limit von 50.000 gelingt von zwei parallelen Handlungen über je 40.000 genau eine. Wer die eigene Änderung annimmt oder eine Freigabe zweimal nutzt, wird abgelehnt. |
| `P0_KERNEL_WRITE_AUTHORITY_A1` · Datenschutz | Die unveränderliche Kernel-Historie enthält Verweise, keine Namen oder Kontaktdaten. | Eine Löschanfrage entfernt die Person, Salden und Verpflichtungen bleiben prüfbar. |
| `INV1_APP_MANIFEST_TO_CAPABILITY_CONTRACT` | Das Manifest kennt Lizenz und Herkunft (Herausgeber, Name, Version, Digest). | Ein Paket mit fremdem Herausgebernamen wird abgelehnt. |
| `INV2_SYSTEM_OPERATIONS_AND_OWNERS_INDEX` | Jeder Eintrag ist als nativ, aktiv, inaktiv oder installierbar gekennzeichnet. | In einem Shop ohne Slack nennt der Bedarf „Team bei großen Bestellungen benachrichtigen“ die vorhandene Slack-App. Ohne den Katalogeintrag schlägt der Test fehl. |
| `APP3_BIDIRECTIONAL_HUMAN_AI_APP_EDIT` | Die Zusammenführung nimmt jede Ausgangsfassung und je Dokumentart eine Identitätstabelle. Der Generator antwortet mit Vorschlag, „gibt es schon“ oder „nicht möglich“ samt Grund. | Die letzten beiden Antworten legen keinen Build an. |
| `EXP1_CONNECT_STUDIO_PROPOSAL_AND_CANVAS` | Ein KI-Vorschlag kennt die Seitenfassung, von der er ausging. Hat ein Mensch die Seite inzwischen geändert, läuft die gemeinsame Zusammenführung. | Wird sie umgangen, geht die Überschrift des Menschen verloren und der Test schlägt fehl. |
| `EXP3_GLASS_RUNTIME_AND_HASH_BOUND_QA` | Der Browser-Prüfer gehört zur Installation. Ein mitgelieferter fremder Prüfbericht zählt nie. Alltagsansichten im Admin bleiben typisierte Daten, generierter Code ist für Shop, Embed und besondere Flächen da. | Bei gestopptem Prüfer geht nichts live, und das Studio nennt den Grund. |
| `ADM1_DYNAMIC_MODEL_AND_ROLE_NAV` | Eine einzige Aktivierung bestimmt Shop, Checkout, MCP und Admin. Auch Startansicht und Einrichtung folgen aus Modell und Rechten. Jede Studio-Route erscheint genau einmal. | Eine veröffentlichte, nicht aktivierte Version 2 wird nirgends verkauft. Wird das Mietmodell deaktiviert, ändert sich die Startansicht. |
| `ADM2_ADMIN_DATA_AND_WORKSPACE_VIEWS` | Der Server bietet nur Aktionen an, die diese Person ausführen darf. Eine aus einem Satz gespeicherte Ansicht bleibt nach Modelländerung, entzogenem Recht und ohne KI korrekt und nennt jeden verlorenen Teil. | Ohne den Rechtefilter sieht eine Person mit Leserecht eine Schreibaktion, der Test schlägt fehl. |
| `ADM3_FLOW_AND_RULE_LIFECYCLE_BRIDGE` | Ein Worker schließt fällige Perioden und markiert überfällige Verpflichtungen. Flows nennen shop-eigene IDs, Adressen und Webhook-Ziele als benannte Eingaben. | Zwei Worker schließen eine Periode genau einmal. Ist der Schritt gestoppt, ist der Rückstand sichtbar. |
| `INT2_AI_WORKSPACE_UNIFIED_PLANNER` | Ein Eingang für jeden Bedarf. Jeder Bedarf endet begründet als verwenden, kombinieren, installieren, bauen oder ablehnen. Auch Fehlversuche und ihre Kosten werden gespeichert. | Ist der Index verborgen, wird Vorhandenes neu gebaut und der Lauf schlägt fehl. |
| `INT3_CROSS_TENANT_GENERALIZED_REUSE` | Die Suche geht in der Reihenfolge nativ, installiert, installierbar, geteilt. Ein zweiter, fremder Shop beschreibt den Bedarf in eigenen Worten und einer anderen Sprache und erhält die geprüfte Version ohne neue Codeerzeugung. | Nur freigegebene Felder verlassen den ersten Shop, jedes andere Feld stoppt die Veröffentlichung. |
| `AUT1_GENERALIZED_MULTI_ACTOR_SIMULATOR` | Akteure handeln wahlweise über ein KI-Modell oder nach festen Regeln mit Startwert, immer über dieselben echten Operationen. | Derselbe Startwert ergibt zweimal dieselbe Folge ohne KI-Aufruf. Eine Händleraktion durch einen simulierten Kunden wird abgelehnt. |
| `AUT2_REAL_AGENT_DEV_AND_FIVE_ROLE_QA` | Sechs versiegelte Bedarfe eines Außenstehenden, je einer für verwenden, installieren, kombinieren, bauen, ablehnen und wiederverwenden, laufen dreimal mit echtem Modell durch den normalen Workspace. | Ein Lauf, in dem alles mit „bauen“ endet, gilt als gescheitert. |
| `AUT3_EXPERIMENTS_AND_A2_REAL_EVAL` | Ein Ziel hat Messgröße, Grenzwerte, Budget aus dem Kernel-Mandat und Frist. Ergebnis ist verbessert, zurückgenommen oder nicht nachweisbar. Die zehn unbekannten Modelle laufen durch den normalen Einstieg, zwei verlangen etwas Unmögliches. | Der nächste Schritt über dem Budget startet nicht. Ein simulierter Gewinn zählt nie als Ergebnis. |

Änderungen an Kernel-Atomen, Verben oder Digest-Regeln brauchen nach [ADR-001](../../adr/0001-atomic-economy-microkernel.md) eine eigene Entscheidung unter `docs/adr/`.

### 5.2 Neue Arbeitspakete

**`BIZ1_MODEL_IN_THE_RELEASE_CHAIN`** · Eigentümer `components/studio/src/service/staging/`

- **Ergebnis:** Ein neues Geschäftsmodell wird mit Seiten, Apps und Flows in einer Sandbox ausprobiert und in einem Schritt veröffentlicht. Jedes Release hält den ganzen Stand des Unternehmens per Digest fest.
- **Abnahme:** In einer Sandbox erhält ein Miet- und Nutzungsmodell einen neuen Stückpreis, dazu ändern sich eine Seite und ein Flow. Der Vergleich zeigt genau diese Änderungen und die Zahl der offenen Verträge aus Version 1. Nach dem Release verkauft der Checkout Version 2. Ein Vertrag aus Version 1 schließt seine nächste Periode mit seinen eigenen Bedingungen.
- **Gegenprobe:** Ein geändertes Byte wird von einem getrennten Skript benannt. Ein Release, das Version 2 ohne ihr Modell aktiviert, ergibt 409, und Version 1 bleibt im Verkauf.
- **Voraussetzung:** `P0`, `ADM1`.

**`BIZ2_SIGNED_BUSINESS_PACKAGE`** · Eigentümer Release-Manifest aus `BIZ1`, `components/apps/src/domain/distribution.rs`, `sdks/cli/`

- **Ergebnis:** Ein Unternehmen lässt sich forken. Das Paket enthält Modell, Angebote, Apps, Oberflächen, Flows und Regeln als lesbare Dateien, auch in einem normalen Git-Repository. Kunden, Verträge, Bestände und Zugangsdaten gehören nicht dazu.
- **Abnahme:** Eine zweite Installation hat eigene Datenbank, eigenen Plattformschlüssel und kennt nur den öffentlichen Schlüssel des Herausgebers. Sie importiert in eine private Sandbox und zeigt jede Berechtigung, jeden Preis und jede fremde Adresse zur Freigabe. Quelle und KI-Anbieter sind aus. Ein Käufer kauft in Chromium das kombinierte Angebot zum Preis aus dem Paket. Ein zweiter Export ergibt einen leeren Git-Vergleich.
- **Gegenprobe:** Ein geändertes Byte, ein unbekannter oder gesperrter Schlüssel, ein nicht freigegebenes Feld und eine fehlende Eingabe stoppen den Import, ohne dass eine Zeile geschrieben wird. Ein gültig signiertes Paket mit nicht freigegebener Webhook-Adresse sendet nichts. Gleiche Plattformschlüssel auf beiden Seiten machen den Testaufbau ungültig.
- **Voraussetzung:** `BIZ1`, `INT3`, `EXP3`.

**`BIZ3_MERGE_UPGRADE_AND_ROLL_BACK`** · Eigentümer `components/studio/src/service/staging/release.rs` mit der Zusammenführung aus `APP3`

- **Ergebnis:** Mensch und KI arbeiten gleichzeitig. Ein Fork übernimmt Verbesserungen seines Ursprungs und behält eigene Änderungen. Ein schlechtes Release wird als ein Schritt zurückgenommen.
- **Abnahme:** Ein Fork hat eine eigene Seitenänderung, eine eigene Preisregel und eine offene Miete. Der Ursprung ändert fünf Einheiten, darunter dieselbe Preisregel. Vier werden übernommen, die eigene Seite bleibt unverändert, genau ein Konflikt wartet auf einen Menschen. Eine Aktion stellt das vorige Release wieder her, während Bestellungen, Zahlungen, Bestände und Verträge vorher und nachher gleich sind.
- **Gegenprobe:** Ohne Zusammenführung geht die eigene Änderung verloren. Ohne gespeicherten Ursprung ist jeder Unterschied ein Konflikt. Ein Abbruch mitten in der Rücknahme hinterlässt den alten oder den neuen Stand, nie eine Mischung. Preise, Steuern und Modellbedingungen werden nie automatisch zusammengeführt.
- **Voraussetzung:** `BIZ2`.

**`OWN1_FULL_INSTALL_WITHOUT_VENDOR`** · Eigentümer `scripts/try.sh`, `scripts/prepare_host.py`, `src/runtime_config.rs`

- **Ergebnis:** Jeder kann das ganze System selbst betreiben. Das ist Gleichstand mit anderer selbst betriebener Software und die Voraussetzung für `OWN2`.
- **Abnahme:** Auf einem frischen Linux-Rechner startet ein Befehl Commerce, Connectoren, Worker und Browser-Prüfer aus öffentlichen Images mit neuen Schlüsseln. Bei gesperrten Veyndo-Servern und ohne KI entstehen ein Shop, ein Mietangebot, eine Rechnungsbestellung, ein gespeichertes App-Geheimnis, eine Passwort-Wiederherstellung per Mail, eine generierte Seite und ein Unternehmenspaket.
- **Gegenprobe:** Ein privates Image, ein fehlender Schlüssel, ein gestoppter Prüfer oder eine fest eingebaute Veyndo-Adresse lassen den Lauf scheitern.
- **Voraussetzung:** `EXP3`, `BIZ2`.

**`OWN2_MOVE_A_RUNNING_BUSINESS`** · Eigentümer Umzugsprotokoll in `docs/managed-hosting.md`, Kernel-Historie, `sdks/cli/`

- **Ergebnis:** Ein laufender Shop verlässt seinen Host mit Kunden, Verträgen, Buchungen und offenen Verpflichtungen. Das ist der zentrale Nachweis des Plans.
- **Abnahme:** Ein Shop verlässt eine Installation, die er mit einem anderen teilt, und zieht in eine zweite, die ebenfalls schon einen Shop trägt. Er bringt eine Miete mit Kaution, eine offene Nutzungsperiode, eine teilbezahlte Bestellung, eine fällige Partnerauszahlung, eine Zahlung mit unklarem Ausgang, eine Wasm-Regel und eine generierte Seite mit. Am Ziel laufen die Schritte 4 und 5 des Auszugstests durch. Über beide Hosts hinweg gibt es genau eine Abbuchung und eine Auszahlung. Die Daten der anderen Shops bleiben unverändert.
- **Gegenprobe:** Eine fehlende Buchungszeile, ein geänderter Betrag, eine fehlende Verpflichtung oder eine nicht eingeordnete Tabelle stoppen den Import mit Namen. Die alte Datenbank lehnt nach dem Umzug jeden Schreibzugriff ab. Ein zweiter Import legt nichts doppelt an.
- **Schutz:** Nur der Inhaber darf exportieren, nach einem zweiten Anmeldefaktor. Das Archiv ist für den Zielschlüssel verschlüsselt. Die Quelle behält eine gesperrte Kopie für eine genannte Frist und weist die Löschung nach.
- **Grenze:** Konten und gespeicherte Zahlungsmittel bleiben beim Zahlungsanbieter und werden neu verbunden. Der Lauf durch eine fremde Person ist ein eigener externer Nachweis.
- **Voraussetzung:** `OWN1`, `EXP3`, Kernel-Historie aus `P0`.

**`TWIN1_RUN_A_VARIANT_THROUGH_TIME`** · Eigentümer `crates/runtime/`, `components/intelligence/src/service/scenarios.rs`, Sandbox-Kopie

- **Ergebnis:** „Was passiert, wenn“ läuft auf der echten Bestell-, Kapazitäts-, Vertrags- und Buchungslogik mit eigener Uhr statt auf einem zweiten Rechenmodell.
- **Abnahme:** 500 Kunden mit festem Startwert, 120 Maschinen und 365 virtuelle Tage laufen für zwei Varianten ohne KI-Aufruf. Derselbe Startwert ergibt zweimal dasselbe Ergebnis. Ein unabhängiges Skript berechnet aus der Ankunftsliste die erwarteten Absagen und Fälligkeiten und stimmt genau überein. Jede Zahl öffnet ihre Buchungen. Annahmen über Nachfrage und Verhalten stehen getrennt auf einem änderbaren Blatt.
- **Gegenprobe:** Mit 60 statt 120 Maschinen steigen die Absagen wie berechnet. Zwei gleiche Varianten zeigen keinen Unterschied. Eine einzelne Frist auf Systemzeit lässt den Lauf scheitern. Die Uhr eines Live-Shops lässt sich nicht stellen.
- **Voraussetzung:** Fälligkeiten aus `P0`, Worker aus `ADM3`, `AUT1`. Zuerst zeigt ein kurzer Versuch, ob sich die Uhr sicher einbauen lässt. Gelingt das nicht, wird das Paket gestrichen und nicht abgeschwächt.

Fehlt Zeit, entfällt zuerst `TWIN1`, danach das Upgrade vom Ursprung in `BIZ3`. Der Auszugstest hängt an keinem von beiden. Eine Streichung ist eine Planänderung und wird hier vermerkt.

## 6. Bewusst nicht aufgenommen

| Idee | Grund |
| --- | --- |
| Neues Venturefile-Format und eigene `venture`-Befehle | Wäre eine zweite Wahrheit. Das Release-Manifest und die vorhandene CLI übernehmen die Aufgabe. |
| Öffentliches Netzwerk mit Registry | Es gibt noch keinen fremden Herausgeber, und die heutige Lizenz verbietet das Hosting für Dritte. Erst nach einem Lauf von `BIZ2` auf einem fremden Server entscheiden. |
| Masterplan V6 und zusätzliche Phase | Noch ist keine V5-Phase abgenommen. Neue Phasen lägen hinter den externen Nachweisen von P6. |
| Bestehendes Unternehmen verbinden („Connect“) | Eigener Produktbereich, braucht einen echten Quellshop mit Lesezugang. Nach V5. |
| Nachfrageprognose mit veröffentlichtem Fehler | Braucht etwa zwölf Monate echte Händlerhistorie mit Zustimmung. Nach V5. |
| Oberflächen, die sich durch Beobachtung von Mitarbeitern ändern | Datenschutz und Mitbestimmung sind ungeklärt, zum Kern trägt es nichts bei. |

## 7. Entscheidungen des Eigentümers

Kein Arbeitspaket nimmt diese Entscheidungen vorweg.

1. **Rechte am Code:** schriftlich klären, auch gegenüber einem möglichen Arbeitgeber und für KI-geschriebenen Code. Das geht jeder Lizenzfrage voraus.
2. **Lizenz:** heutige Lizenz, freie Lizenz nur für Paketformat, SDKs und CLI, AGPL-3.0 mit kommerzieller Lizenz oder Apache-2.0. Keine Open-Source-Lizenz verbietet konkurrierendes Hosting, und veröffentlichte Versionen lassen sich nicht zurückholen.
3. **Produktname:** während V5 bleibt Veyndo. Vor jedem neuen Namen steht eine Markenrecherche.
4. **Bereiche im Studio:** Business, Build, Run, Agents, Simulate, Improve und History können Gruppen der einen Navigation werden, kein zweiter Admin.
5. **Produkte im Unternehmenspaket:** Vorschlag ist, nur Produkte mitzunehmen, auf die ein Angebot oder eine Preisregel verweist.
6. **Container-Image öffentlich schalten:** Das von der CI veröffentlichte Image verlangt heute eine Anmeldung. Die Einstellung kann nur der Eigentümer ändern, und `P0_CI_CONTRACT_SYNC` sowie `OWN1` hängen davon ab.
7. **Öffentlicher Vergleich mit Shell:** Vorschlag ist, bis zum bestandenen Auszugstest darauf zu verzichten, danach mit Datum und Quelle.
