# Veyndo · Unified Masterplan V5 Checkliste

[Masterplan V5](MASTERPLAN.md) · [README](README.md) · [Prüfbelege](progress.json) · [V4-Archiv](../../evidence/architecture-v4/README.md) · [V3-Archiv](../../evidence/architecture-v3/README.md) · [V2-Archiv](../../evidence/architecture-v2/README.md)

**0 von 7 Phasen abgenommen** · **0 von 28 Arbeitspaketen** · Status: Planned

Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. Jedes abgehakte Arbeitspaket erfordert alle 8 Anti-Halbgar-Nachweisfelder (`existingOwner`, `productionCaller`, `implementation`, `proof`, `realVerification`, `negativeControl`, `honestScope`, `gain`). V2 bleibt zurückgezogen; V3 (`v3-progress.json`) und V4 (`v4-progress.json`) bleiben archiviert.

## P0 · Fundament, CI-Grün & eine wirtschaftliche Wahrheit (Gate V5_G0)

Alle `verify.yml`-Jobs (`admission`, `frontend`, `native_checks` core/pooler/signed, `verify`) laufen auf `main` grün ohne Vertragsdrift (`developer.archive`, `extensions/sdk/generated/operations.json`); `compile_subset` bewahrt alle Laufzeitparameter (`4.095/4.095` distinct Digests, `12/12` Einzelprofile, `rental` Parameter-Sensitivität, `286/286` Reversal-Partitionen); `check_swap_compatibility` lehnt Typ-/Einheiten-/Zustandsübergangs- und Approval-Brüche ab; `src/modular_commerce.rs` beweist `A1` (alle wirtschaftlich relevanten Schreibvorgänge über den Kernel mit reproduzierbarer Zustandsrekonstruktion); der Glass-Handoff-Test besteht deterministisch (alle Frontend-Tests, kein Timing-Flake); jeder Vertrag trägt seine Bedingungen selbst und wird ohne mitgeschickten Preis abgerechnet, Budgets und Freigaben halten auch bei parallelen Handlungen, und veröffentlichte Versionen sind unveränderlich. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] P0_CI_CONTRACT_SYNC
- [ ] P0_MODEL_SEMANTICS_AND_SWAP_GUARDS
- [ ] P0_KERNEL_WRITE_AUTHORITY_A1
- [ ] P0_TRUSTED_HANDOFF_STABILITY
- [ ] Gate V5_G0 Gesamtabnahme

## P1 · Vorhandene Architektur vollständig inventarisieren & abbilden (Gate V5_G1)

Jedes bestehende App-Manifest (`extensions/services/app-storage/model/src/manifest.rs`) bildet sich verlustfrei und bidirektional auf `CapabilityContract` ab; alle installierten Apps, Module, Dienste, Oberflächen, Operationen, Berechtigungen und erkannten Duplikate sind maschinenlesbar erfasst; produktive Routen nutzen `compile_surface_plan_from_contracts()` und die automatische Abhängigkeitsauflösung (`M3`) statt Prefix-/Heuristik-Regeln; der Index nennt auch verfügbare, noch nicht installierte Apps. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] INV1_APP_MANIFEST_TO_CAPABILITY_CONTRACT
- [ ] INV2_SYSTEM_OPERATIONS_AND_OWNERS_INDEX
- [ ] INV3_LIVE_CONTRACT_RESOLUTION
- [ ] Gate V5_G1 Gesamtabnahme

## P2 · Einheitliche App-Architektur & Visual App Studio (Gate V5_G2)

Deklarative App-Manifeste, lokale Wasm-Komponenten, externe App Services und native Rust-Komponenten teilen ein gemeinsames Vertrags- und Registrierungsmodell; `components/apps/ui/admin/developer/` (`AppProposalReview`, `AppProposalTest`, `AppVersions`, `AppUpgradeCheck`) dient als einzige Entwicklungs-, Test- und Freigabeumgebung; jede von der KI erzeugte Erweiterung ist im Visual App Studio vollständig inspizier-, bearbeit-, test- und veröffentlichbar, und menschliche Änderungen überstehen erneute KI-Iterationen; die Zusammenführung von Mensch- und KI-Änderungen ist eine gemeinsame Funktion für alle Dokumentarten, und die KI darf „gibt es schon“ und „nicht möglich“ antworten. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] APP1_FOUR_EXTENSION_SUBSTRATES
- [ ] APP2_APP_STUDIO_AS_AUTHORING_OWNER
- [ ] APP3_BIDIRECTIONAL_HUMAN_AI_APP_EDIT
- [ ] Gate V5_G2 Gesamtabnahme

## P3 · Experience Designer (Visual Store Builder + Glass + Shared Canvas) (Gate V5_G3)

`onStudioProposal` ist produktiv zwischen `TrustedHostShell` und `ShopDesigner`/`StudioRoutes` verdrahtet und arbeitet über strukturierte Seitendokumente statt nur über markierten Quelltext; `AppElement.tsx` und `PatternSurfaceRenderer.tsx` (alle 35 Muster ohne `default:`-Fallback) speisen Storefront, Booking, Marketplace, Kunden-/Partnerportal, Admin, Mitarbeiter-App, POS, Embed und Agentic UI ohne hartcodierte Fallback-Slots/Warenkorbzeilen in `ModularStorefrontPage.tsx`; Glass kapselt die sichere Ausführung mit `@veyndo:locked`-Schutz, Pflichtaktions-Prüfung und echter hash-gebundener Playwright-/Axe-/Tastatur-Prüfung; importierte Oberflächen werden am Ziel neu gebaut und geprüft. Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] EXP1_CONNECT_STUDIO_PROPOSAL_AND_CANVAS
- [ ] EXP2_MODEL_DRIVEN_COMPONENT_PALETTE
- [ ] EXP3_GLASS_RUNTIME_AND_HASH_BOUND_QA
- [ ] Gate V5_G3 Gesamtabnahme

## P4 · Dynamischer Veyndo Admin & Flow/Rule Integration (Gate V5_G4)

Die bestehende Admin-Navigation (`frontend/src/admin/shell/`) wird dynamisch aus aktivem Geschäftsmodell und Rolle erzeugt (Händler, Maschinenvermieter, Energieanbieter, hybride Kombination); bestehende CRM-, CMS-, Marketing-, Zahlungs-, Logistik- sowie generierte Tabellen-/Dashboard-Ansichten laufen vereint im selben Admin; Flow Builder und Rule Builder bearbeiten Ereignisse, Bedingungen und optionale Automatisierung auf Basis von Kernel-Verpflichtungen und `RelationGraph`-Beziehungen, ohne zwingende Verpflichtungen zu umgehen; das Geschäftsmodell läuft durch dieselbe Sandbox- und Release-Kette wie Seiten, Apps und Flows (`BIZ1`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] ADM1_DYNAMIC_MODEL_AND_ROLE_NAV
- [ ] BIZ1_MODEL_IN_THE_RELEASE_CHAIN
- [ ] ADM2_ADMIN_DATA_AND_WORKSPACE_VIEWS
- [ ] ADM3_FLOW_AND_RULE_LIFECYCLE_BRIDGE
- [ ] Gate V5_G4 Gesamtabnahme

## P5 · Einheitliche Intelligenz & persistenter Knowledge Graph (Gate V5_G5)

Die In-Memory-`KnowledgeLibrary` ist vollständig durch den persistenten PG+Qdrant-Knowledge-Graph abgelöst (Unternehmen, Geschäftsmodell, Softwarearchitektur, Erfahrung — getrennt von autoritativen Geschäftsdaten); `components/intelligence/src/service/` (`planner`, `agent_runs`, `agent_controls`, `autonomy`, `autonomy_revert`, `run_journal`) steuert alle Entwicklungsaufträge mit Freigaben, Pause/Resume und Revert; geprüfte, ent-personalisierte Fähigkeiten werden mandantengetrennt versioniert wiederverwendbar gemacht; ein Unternehmen lässt sich als signiertes Paket auf einem fremden Server prüfen, starten und verkaufen (`BIZ2`), und Änderungen von Mensch, KI und Ursprung werden zusammengeführt oder als ein Schritt zurückgenommen (`BIZ3`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] INT1_PERSISTENT_FOUR_DOMAIN_GRAPH
- [ ] INT2_AI_WORKSPACE_UNIFIED_PLANNER
- [ ] INT3_CROSS_TENANT_GENERALIZED_REUSE
- [ ] BIZ2_SIGNED_BUSINESS_PACKAGE
- [ ] BIZ3_MERGE_UPGRADE_AND_ROLL_BACK
- [ ] Gate V5_G5 Gesamtabnahme

## P6 · Universeller Geschäftssimulator, Echte Autonomie & Reale Nachweise (Gate V5_G6)

Der bestehende Customer Simulator (`scenarios.rs`) prüft reale Geschäftsvorgänge für Kunde, Händler, Mitarbeiter, Lieferant, Partner, Buchhaltung sowie Einkaufs-, Entwicklungs- und Prüfagenten; echte LLM-gestützte App-/UI-Entwicklung in isolierter Sandbox ersetzt synthetische Stubs inkl. unabhängiger 5-Rollen-Prüfung; `experiments.rs` verbindet Reibungssignale, Mandate und automatischen Rollback; echte A2-Holdout-Tests auf 10 unbekannten Modellen sowie externe Nachweise (echter PSP-Sandbox, externe UI-Build-Sandbox, Multi-IP-Lasttest) erneuern `release-ledger.json`; das ganze System startet mit einem Befehl ohne Herstellerkonto (`OWN1`), ein laufender Shop besteht den Auszugstest (`OWN2`), und zwei Varianten laufen zwölf Monate auf der echten Geschäftslogik (`TWIN1`). Die Einzelabnahmen in Abschnitt 5 sind Teil dieses Gates.

- [ ] OWN1_FULL_INSTALL_WITHOUT_VENDOR
- [ ] OWN2_MOVE_A_RUNNING_BUSINESS
- [ ] AUT1_GENERALIZED_MULTI_ACTOR_SIMULATOR
- [ ] TWIN1_RUN_A_VARIANT_THROUGH_TIME
- [ ] AUT2_REAL_AGENT_DEV_AND_FIVE_ROLE_QA
- [ ] AUT3_EXPERIMENTS_AND_A2_REAL_EVAL
- [ ] Gate V5_G6 Gesamtabnahme
