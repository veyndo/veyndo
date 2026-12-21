# Veyndo · Masterplan V4 Checkliste

[Masterplan V4](MASTERPLAN.md) · [README](README.md) · [Prüfbelege](progress.json) · [V3-Archiv](../../evidence/architecture-v3/README.md) · [V2-Archiv](../../evidence/architecture-v2/README.md)

**0 von 7 Phasen abgenommen** · **3 von 27 Arbeitspaketen** · Status: InProgress

Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. Frühere V2-Abnahme bleibt zurückgezogen (`docs/evidence/architecture-v2/`); der eingefrorene V3-Stand bleibt unter [`docs/evidence/architecture-v3/v3-progress.json`](../../evidence/architecture-v3/v3-progress.json) archiviert.

## P0 · Bestehende Architektur bereinigen (Gate V4_G0)

`crates/host/src/glass.rs` erzeugt keine hartcodierten `passed: true` / `axe_violations: 0`-Berichte mehr und bindet geprüfte Audits kryptografisch an den exakten `artifact_digest`; `src/modular_commerce.rs` weist die Ausführungsautorität und Legacy/Kernel-Parität explizit aus (Vorstufe A1 ohne stilles Mischen); `ModularStorefrontPage.tsx` entscheidet nicht mehr über fest programmierte Profilnamen (`rental`, `combined-messdienst`), sondern über deklarative Profil-Parameter; volle `verify.yml`-CI auf `main` grün.

- [x] P0_HONEST_GLASS_AUDIT · [Nachweis](../../../docs/evidence/architecture-v4/p0-foundation.md)
- [x] P0_AGREEMENT_PARITY_AND_STRANGLER · [Nachweis](../../../docs/evidence/architecture-v4/p0-foundation.md)
- [x] P0_DECLARATIVE_STOREFRONT_ROUTING · [Nachweis](../../../docs/evidence/architecture-v4/p0-foundation.md)
- [ ] P0_CI_GREEN_BASELINE
- [ ] Gate V4_G0 Gesamtabnahme

## P1 · Fähigkeiten vereinheitlichen (Gate V4_G1)

Jede installierbare Fähigkeit besitzt einen konsistenten maschinenlesbaren Vertrag (Eingaben, Ergebnisse, Voraussetzungen, Zustände, Berechtigungen, Abhängigkeiten, UI-Anforderungen, Ereignisse, Rückabwicklung, Kosten, Tests); für wesentliche Fähigkeiten sind je mindestens zwei austauschbare Implementierungen ohne Kernel- oder UI-Änderung getestet; Abhängigkeitsauflösung erzeugt automatisch ausführbare Konfigurationen und erklärt Konflikte.

- [ ] M1_CAPABILITY_CONTRACT_SCHEMA
- [ ] M2_SWAPPABLE_IMPLEMENTATIONS
- [ ] M3_AUTOMATIC_DEPENDENCY_RESOLUTION
- [ ] Gate V4_G1 Gesamtabnahme

## P2 · Kombinierbarkeit über den Lebenszyklus (Gate V4_G2)

Alle 8 Modellbeziehungen (Abhängigkeit, Parallelität, Alternative, Bedingung, gemeinsame Ressource, gemeinsame Abrechnung, Rückabwicklung, zeitliche Kopplung) sind deklarativ ausdrückbar; alle 4.095 nicht-leeren Teilmengen der 12 Basismodelle werden automatisiert auf Kompilierbarkeit/Konflikte geprüft und die 286 Zweier-/Dreierkombinationen durchlaufen Lebenszyklus-Tests; 3 Modellgenerationen laufen gleichzeitig konsistent im Betrieb (K3).

- [ ] K1_FORMAL_MODEL_RELATIONS
- [ ] K2_COMBINATORIAL_MATRIX_HARNESS
- [ ] K3_LIVE_MODEL_EVOLUTION
- [ ] Gate V4_G2 Gesamtabnahme

## P3 · Funktionale UI-Generierung (Gate V4_G3)

Erweitertes `TaskSpec` beschreibt Ziel, Entscheidungshilfen, abhängige Eingaben, Defaults, Alternativen, Konsequenzen und Folgezustände; universelle Bibliothek mit 30–50 geschäftsmodellfreien Interaktionsmustern (Tabellen, Filter, Kalender, Preisaufschlüsselung, Verträge, Timeline, Diagramme, Freigaben, Abrechnung, Zusammenarbeit); unbekanntes Geschäftsmodell erhält ohne React-Quellcodeänderung vollständige Storefront, Administration, Kundenkonto und Agenten-Anbindung; Aktivierung einer neuen Fähigkeit ergänzt alle 4 Oberflächen unter Erhalt manueller Anpassungen (UI7).

- [ ] UI1_SEMANTIC_TASK_CONTRACTS
- [ ] UI2_UNIVERSAL_PATTERN_LIBRARY
- [ ] UI3_FULL_MODEL_APP_GENERATOR
- [ ] UI7_INCREMENTAL_FEATURE_ADAPTATION
- [ ] Gate V4_G3 Gesamtabnahme

## P4 · Kreative und individuelle UI-Generierung (Gate V4_G4)

Freie KI-generierte Frontends mit eigener Informationsarchitektur und Bedienkonzept laufen isoliert als signierte Glass-Artefakte über `@veyndo/headless`; `extensions/apps/site-builder/design_agent.rs` ist mit Glass zu einer visuellen Bearbeitungsumgebung mit `@veyndo:locked`-Schutz verbunden; jedes Artefakt durchläuft Build, TypeScript, Browserstart (Desktop/Tablet/Mobile), Aufgabenprüfung, Axe + Tastaturnavigation und unabhängige visuelle Bewertung — gebunden an den exakten Artefakt-Hash.

- [ ] UI4_FREE_GENERATIVE_FRONTEND
- [ ] UI5_SITE_BUILDER_GLASS_STUDIO
- [ ] UI6_HASH_BOUND_VISUAL_QA
- [ ] Gate V4_G4 Gesamtabnahme

## P5 · Autonome Softwareentwicklung (Gate V4_G5)

Aus freier Geschäftsbeschreibung entsteht eine prüfbare Spezifikation mit Abnahmetests; ein semantisch durchsuchbares Fähigkeitsverzeichnis erzwingt Wiederverwendung vor Neuentwicklung; fehlende Fähigkeiten (WASM sowie zustandsbehaftete Apps/Services) werden in einer Sandbox vollständig erzeugt, installiert und getestet; getrennte Rollen (Architekt, Entwickler, Prüfer, UX-Prüfer, Betriebsprüfung) verifizieren unabhängig; verallgemeinerbare Bausteine werden mandantengetrennt wiederverwendbar gespeichert.

- [ ] AU1_GOAL_TO_EXECUTABLE_SPEC
- [ ] AU2_SEMANTIC_CAPABILITY_REGISTRY
- [ ] AU3_AUTONOMOUS_MODULE_AUTHORING
- [ ] AU4_INDEPENDENT_MULTI_ROLE_QA
- [ ] AU5_REUSABLE_KNOWLEDGE_LIBRARY
- [ ] Gate V4_G5 Gesamtabnahme

## P6 · Autonome Optimierung, Lernen & Unabhängiger Benchmark (Gate V4_G6)

Fachliche Reibungsereignisse erzeugen kontrollierte Hypothesen, Änderungen und wirtschaftliche Experimente (Deckungsbeitrag, Abschlüsse, Kosten, Retouren, Zufriedenheit) mit automatischer Übernahme oder Rücknahme; unabhängige Holdout-Suite (A2: Energiehandel, Maschinenleasing, Versicherung, Auktion, Carsharing, Crowdfunding, digitale Lizenzierung, Rechenleistung, Dienstleistungsplattform, Kreislaufwirtschaft) sowie Benchmark über 100 unbekannte Geschäftsmodelle in zwei Serien erfüllen die Zielwerte: ≥95 % ohne Kerneländerung, ≥80 % ohne manuellen Code, ≥90 % generierte Storefront/Admin, ≥95 % Aufgaben-/Agentenerfolg, 100 % Erhalt manueller Anpassungen, 0 Invariantenverletzungen, 0 unautorisierte produktive Änderungen und messbar sinkender Aufwand in Serie 2.

- [ ] OPT1_BUSINESS_FRICTION_TELEMETRY
- [ ] OPT2_HYPOTHESIS_AND_CHANGE_GEN
- [ ] OPT3_CONTROLLED_ECONOMY_EXPERIMENTS
- [ ] A2_UNSEEN_HOLDOUT_SUITE
- [ ] BENCH_100_MODELS_TWO_SERIES
- [ ] Gate V4_G6 Gesamtabnahme
