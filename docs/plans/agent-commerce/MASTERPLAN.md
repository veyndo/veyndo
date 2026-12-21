# Veyndo – Masterplan V4: Autonome Geschäftsmodell-Synthese, UI-Generierung & Kontinuierliche Optimierung

Status: Verbindlicher Architektur- und Umsetzungsplan ab 21. Dezember 2026 auf Basis von `main` (`4d5ef8ad`)  
Archivierte Vorgängerstände: [V2 (zurückgezogen)](../../evidence/architecture-v2/README.md) · [V3 (eingefrorener Stand `feedd15e` / `4d5ef8ad`)](../../evidence/architecture-v3/README.md) · [ADR-001](../../adr/0001-atomic-economy-microkernel.md) · [Layer 2A](LAYER2_OPTIMIZATION.md) · [Layer 2B](LAYER2_BENCHMARK_PILOTS.md)

## 0. Leitvision & Strategischer Richtungswechsel (V3 -> V4)

**Zielbild:** Veyndo soll aus der Beschreibung eines beliebigen Geschäftsmodells selbstständig eine vollständige, funktionsfähige, individuell gestaltete und kontinuierlich lernende Software erzeugen können.

- **Grundregel ab V4:** Es werden keine neuen konkreten Geschäftsmodelle mehr von Hand in Veyndo eingebaut. Die bestehenden zwölf Modelle bilden die Ausgangsbasis; jede neue fachliche Anforderung dient als Test für die Generierungsfähigkeit.
- **Geschlossener Kreislauf:** Geschäftsbeschreibung → Absichts-/Zielanalyse → Modell-Compiler & Fähigkeitsverzeichnis → autonome Entwicklung fehlender Fähigkeiten → funktionale & kreative UI-Generierung → Ausführung auf dem 7-Atom-Kernel → echte Nutzung & Experimente → kontinuierliche Optimierung & wiederverwendbares Wissen.
- **Ehrliche Nachweise:** Qualitätswerte (z. B. `axeViolations`, `passed`, Kontrast, Browser-E2E) dürfen erst nach einer tatsächlichen Prüfung des konkreten Artefakt-Hashs entstehen. V3-`release-ledger.json` bleibt bis zur vollständigen CI- und Nachweis-Erneuerung auf `feedd15e` (`Blocked`).

## 1. Qualitative Ausgangsbewertung (`4d5ef8ad`, keine gemessenen Testergebnisse)

| Bereich | Einschätzung | Größte Lücke |
| --- | ---: | --- |
| Fundamentale Architektur | 80 % | Alter und neuer Ausführungspfad existieren nebeneinander (`src/modular_commerce.rs`) |
| Modularität | 70 % | Verbleibende direkte Abhängigkeiten (32 dokumentierte Cat-B-Fremdlesezugriffe) |
| Kombinierbarkeit | 65 % | Zusammenspiel komplexer Modelle über ihren gesamten Lebenszyklus |
| Agentenfähigkeit | 75 % | Unbekannte Aufgaben semantisch verstehen (`autonomous.rs` nutzt Schlüsselwörter) |
| Automatische funktionale UI | 35 % | Vollständige Bedienabläufe aus dem Modell ableiten (`ModularStorefrontPage.tsx`, `action_space.rs`) |
| Automatische individuelle UI | 20 % | Echte gestalterische und funktionale Generierung (`glass.rs` erzeugt Button-Listen + JSON-Ausgabe) |
| Autonome Geschäftsmodell-Erstellung | 20 % | Von der Anforderung zur funktionsfähigen Anwendung |
| Autonome Optimierung | 25 % | Geschlossener Lern- und Experimentierprozess |
| Autonome Softwareentwicklung | 10 % | Selbstständige Entwicklung fehlender Fähigkeiten |

## 2. Ressourcen-Priorisierung

| Bereich | Anteil |
| --- | ---: |
| Automatische UI-Generierung (`P3` + `P4`) | 30 % |
| Autonome Entwicklung (`P5`) | 25 % |
| Modularität und Kombinierbarkeit (`P1` + `P2`) | 20 % |
| Autonome Optimierung (`P6`) | 10 % |
| Architektur und Konsolidierung (`P0`) | 10 % |
| Unabhängige Gesamtbewertung (`P6` Benchmark) | 5 % |

## 3. Phasen & Verbindliche Abnahme-Gates (`V4_G0`–`V4_G6`)

### P0 · Bestehende Architektur bereinigen

**Gate** V4_G0

**Arbeitspakete** P0_HONEST_GLASS_AUDIT P0_AGREEMENT_PARITY_AND_STRANGLER P0_DECLARATIVE_STOREFRONT_ROUTING P0_CI_GREEN_BASELINE

**Abnahme** `crates/host/src/glass.rs` erzeugt keine hartcodierten `passed: true` / `axe_violations: 0`-Berichte mehr und bindet geprüfte Audits kryptografisch an den exakten `artifact_digest`; `src/modular_commerce.rs` weist die Ausführungsautorität und Legacy/Kernel-Parität explizit aus (Vorstufe A1 ohne stilles Mischen); `ModularStorefrontPage.tsx` entscheidet nicht mehr über fest programmierte Profilnamen (`rental`, `combined-messdienst`), sondern über deklarative Profil-Parameter; volle `verify.yml`-CI auf `main` grün.

### P1 · Fähigkeiten vereinheitlichen

**Gate** V4_G1

**Arbeitspakete** M1_CAPABILITY_CONTRACT_SCHEMA M2_SWAPPABLE_IMPLEMENTATIONS M3_AUTOMATIC_DEPENDENCY_RESOLUTION

**Abnahme** Jede installierbare Fähigkeit besitzt einen konsistenten maschinenlesbaren Vertrag (Eingaben, Ergebnisse, Voraussetzungen, Zustände, Berechtigungen, Abhängigkeiten, UI-Anforderungen, Ereignisse, Rückabwicklung, Kosten, Tests); für wesentliche Fähigkeiten sind je mindestens zwei austauschbare Implementierungen ohne Kernel- oder UI-Änderung getestet; Abhängigkeitsauflösung erzeugt automatisch ausführbare Konfigurationen und erklärt Konflikte.

### P2 · Kombinierbarkeit über den Lebenszyklus

**Gate** V4_G2

**Arbeitspakete** K1_FORMAL_MODEL_RELATIONS K2_COMBINATORIAL_MATRIX_HARNESS K3_LIVE_MODEL_EVOLUTION

**Abnahme** Alle 8 Modellbeziehungen (Abhängigkeit, Parallelität, Alternative, Bedingung, gemeinsame Ressource, gemeinsame Abrechnung, Rückabwicklung, zeitliche Kopplung) sind deklarativ ausdrückbar; alle 4.095 nicht-leeren Teilmengen der 12 Basismodelle werden automatisiert auf Kompilierbarkeit/Konflikte geprüft und die 286 Zweier-/Dreierkombinationen durchlaufen Lebenszyklus-Tests; 3 Modellgenerationen laufen gleichzeitig konsistent im Betrieb (K3).

### P3 · Funktionale UI-Generierung

**Gate** V4_G3

**Arbeitspakete** UI1_SEMANTIC_TASK_CONTRACTS UI2_UNIVERSAL_PATTERN_LIBRARY UI3_FULL_MODEL_APP_GENERATOR UI7_INCREMENTAL_FEATURE_ADAPTATION

**Abnahme** Erweitertes `TaskSpec` beschreibt Ziel, Entscheidungshilfen, abhängige Eingaben, Defaults, Alternativen, Konsequenzen und Folgezustände; universelle Bibliothek mit 30–50 geschäftsmodellfreien Interaktionsmustern (Tabellen, Filter, Kalender, Preisaufschlüsselung, Verträge, Timeline, Diagramme, Freigaben, Abrechnung, Zusammenarbeit); unbekanntes Geschäftsmodell erhält ohne React-Quellcodeänderung vollständige Storefront, Administration, Kundenkonto und Agenten-Anbindung; Aktivierung einer neuen Fähigkeit ergänzt alle 4 Oberflächen unter Erhalt manueller Anpassungen (UI7).

### P4 · Kreative und individuelle UI-Generierung

**Gate** V4_G4

**Arbeitspakete** UI4_FREE_GENERATIVE_FRONTEND UI5_SITE_BUILDER_GLASS_STUDIO UI6_HASH_BOUND_VISUAL_QA

**Abnahme** Freie KI-generierte Frontends mit eigener Informationsarchitektur und Bedienkonzept laufen isoliert als signierte Glass-Artefakte über `@veyndo/headless`; `extensions/apps/site-builder/design_agent.rs` ist mit Glass zu einer visuellen Bearbeitungsumgebung mit `@veyndo:locked`-Schutz verbunden; jedes Artefakt durchläuft Build, TypeScript, Browserstart (Desktop/Tablet/Mobile), Aufgabenprüfung, Axe + Tastaturnavigation und unabhängige visuelle Bewertung — gebunden an den exakten Artefakt-Hash.

### P5 · Autonome Softwareentwicklung

**Gate** V4_G5

**Arbeitspakete** AU1_GOAL_TO_EXECUTABLE_SPEC AU2_SEMANTIC_CAPABILITY_REGISTRY AU3_AUTONOMOUS_MODULE_AUTHORING AU4_INDEPENDENT_MULTI_ROLE_QA AU5_REUSABLE_KNOWLEDGE_LIBRARY

**Abnahme** Aus freier Geschäftsbeschreibung entsteht eine prüfbare Spezifikation mit Abnahmetests; ein semantisch durchsuchbares Fähigkeitsverzeichnis erzwingt Wiederverwendung vor Neuentwicklung; fehlende Fähigkeiten (WASM sowie zustandsbehaftete Apps/Services) werden in einer Sandbox vollständig erzeugt, installiert und getestet; getrennte Rollen (Architekt, Entwickler, Prüfer, UX-Prüfer, Betriebsprüfung) verifizieren unabhängig; verallgemeinerbare Bausteine werden mandantengetrennt wiederverwendbar gespeichert.

### P6 · Autonome Optimierung, Lernen & Unabhängiger Benchmark

**Gate** V4_G6

**Arbeitspakete** OPT1_BUSINESS_FRICTION_TELEMETRY OPT2_HYPOTHESIS_AND_CHANGE_GEN OPT3_CONTROLLED_ECONOMY_EXPERIMENTS A2_UNSEEN_HOLDOUT_SUITE BENCH_100_MODELS_TWO_SERIES

**Abnahme** Fachliche Reibungsereignisse erzeugen kontrollierte Hypothesen, Änderungen und wirtschaftliche Experimente (Deckungsbeitrag, Abschlüsse, Kosten, Retouren, Zufriedenheit) mit automatischer Übernahme oder Rücknahme; unabhängige Holdout-Suite (A2: Energiehandel, Maschinenleasing, Versicherung, Auktion, Carsharing, Crowdfunding, digitale Lizenzierung, Rechenleistung, Dienstleistungsplattform, Kreislaufwirtschaft) sowie Benchmark über 100 unbekannte Geschäftsmodelle in zwei Serien erfüllen die Zielwerte: ≥95 % ohne Kerneländerung, ≥80 % ohne manuellen Code, ≥90 % generierte Storefront/Admin, ≥95 % Aufgaben-/Agentenerfolg, 100 % Erhalt manueller Anpassungen, 0 Invariantenverletzungen, 0 unautorisierte produktive Änderungen und messbar sinkender Aufwand in Serie 2.

## 4. Querschnitts-Nachweispflicht (A1 & A2)

- **A1 (Eine wirtschaftliche Wahrheit):** Alle wirtschaftlich relevanten Schreibvorgänge laufen über den Kernel; `orders`, `subscriptions` und `payments` werden soweit fachlich möglich als Projektionen abgeleitet; Zustand ist aus Agreements, Ledger und bestätigten Ereignissen rekonstruierbar; alte Schreibpfade werden nach Paritätsnachweis entfernt.
- **A2 (Unbekannte Geschäftsmodelle):** Zurückgehaltene Testsammlung außerhalb des Entwickler- und Generator-Kontexts; pro Modell wird dokumentiert, ob Kerneländerungen nötig waren, welche Bausteine wiederverwendet wurden und wie viel neue Logik, Datenstrukturen oder UI erforderlich war.
