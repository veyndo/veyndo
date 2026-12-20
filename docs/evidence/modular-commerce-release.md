# Gesamtabnahme-Nachweis Release – Betrieb, Skalierung und verifizierte Systemintegrität

Stand: 2026-12-18  
Branch: `feature/modular-commerce-01`

## 1. Übersicht der Produktions- und Release-Reife (`K01`–`K03`, `K07`, `L01`–`L06`)

| Arbeitspaket | Implementierung | Produktiver Aufrufer | Verifizierter Befund |
| --- | --- | --- | --- |
| `K01`, `K02`, `K03`, `K07` Architektur-, Qualitäts-, Schnittstellen- und Veröffentlichungs-Tore | `crates/host/src/operations.rs`, `src/modular_commerce.rs` (`release_status_http`) | `GET /api/merchant/commerce/release/status`, `scripts/structure.py`, `scripts/schema_baseline.py` | Echtzeit-Telemetrie aus PostgreSQL (`openObligations`, `customModelsStored`, `unmappedTaskActions: []`, `externalBenchmarkStatus`), 246 Operationen, 535 HTTP-Routen, 22 Komponenten |
| `L01` Hot-Path-Isolation beim Checkout | `components/checkout/src/service/purchase/commit.rs`, `src/checkout/purchase.rs` | `src/routes.rs`, `crates/host/src/operations.rs` | Keine KI-/LLM-Aufrufe, keine ungebundenen Queries im Kaufpfad; 1 ACID-Transaktion je Bestellung (inkl. Browser-Checkout `NORDAT-2e59cadd`) |
| `L02` Nebenläufigkeit, Idempotenz & Stresstests | `components/inventory/src/store/allocations.rs`, `components/pricing/src/store/metering.rs` | `src/modular_commerce.rs`, `src/checkout/purchase.rs` | `SELECT ... FOR UPDATE` bei Parallellast (6 Threads -> exakt 2 Buchungen) und `ON CONFLICT DO NOTHING` bei parallelen Messereignissen (4 Threads -> exakt 1 Event) |
| `L03` Fehlerfall-, Rollback- & Zahlungsausgleich | `components/payments/src/store/settlement_splits.rs`, `components/orders/src/store/commerce_models.rs` | `src/modular_commerce.rs`, `scripts/payments.py` | Verifizierte Anbieter-Freigabe-Sperre, Schutz vor Doppelauszahlung (`409`), zent-genaue Teilerstattung, Abstimmung offener Salden, WCAG/Kontrast-Audits |
| `L04` Abwärtskompatible Forward-Migrationen & Live-Upgrade | `components/*/migrations/0016..0019*.sql`, `src/migrations/schema.rs` | `src/bootstrap.rs`, `scripts/schema_baseline.py` | 4 Tabellen-Migrationen mit erzwungener Tenant-RLS und atomarer `attach_order`-Bindung vorab reservierter Zeitfenster |
| `L05` Ressourcen-, Modul- & Berechtigungsgrenzen | `components/identity/src/route_policy.rs`, `src/project/runtime.rs`, `src/routes.rs` | `route_gate`, `src/auth/`, `operation_available` | 397 explizite API-Methodenrechte ohne Wildcard; `404`/`403` auf abgewählten Prozess-Modulen (`12/12` Profile via `--serve-project`), Mandantenisolation via RLS |
| `L06` Nachvollziehbare Beleg- und Release-Berichterstattung | `docs/evidence/modular-commerce-*.md`, `docs/plans/agent-commerce/{progress.json,CHECKLIST.md}` | `scripts/commerce_plan.py`, `GET /api/merchant/commerce/release/status` | **100 Code-/Architektur-Pakete**, live `ReleaseLedger` ohne hartcodierte Erfolgszahlen; externe Studien klar abgegrenzt |

## 2. Abgrenzung: Technisch verifiziert vs. offene externe Studien

- **Vollständig gegen Code, PostgreSQL 17.11, Browser und externes SDK verifiziert:**
  - `12/12` Geschäftsmodell-Profile frieren über `--profile-lock` ein, bestehen `--project-check`, starten eigenständig via `--serve-project` und blockieren abgewählte Module (`catalog`, `b2b`, `intelligence`, `shipping`, etc.).
  - Beliebige selbst definierte, rekursive Modelle (Gegenprobe `@veyndo/commerce-client` außerhalb des Monorepos mit `team-b-equipment-cloud`) erzeugen parametersensitive Digests (`month` != `year`), führen `TaskSpec`s sofort auf Storefront, Admin, Design-Plan und `/mcp` aus, binden Verträge streng an kompilierte Versionen+Digests und überstehen den Mandanten-Handover (`exportedDefs: 3 -> importedDefs: 3`).
  - `100 %` der generierten `TaskSpec.actions[].operation`-Werte existieren im Operationskatalog (`unmappedTaskActions: []`), und der Storefront-Checkout (`NORDAT-2e59cadd`) bucht Produkt, Zeitfenster (`alloc:<id>` via `attach_order`), Rental und Entitlement in einer ACID-Transaktion.
- **Ausdrücklich noch offen (nicht als abgeschlossen beansprucht):**
  - Unabhängiger Produktivitätsbenchmark über 30 unbekannte Aufgaben mit 3 externen Agentenumgebungen (`externalBenchmarkStatus` im `ReleaseLedger`).
  - Externe visuelle Qualitätsbewertung und unbegleitete Usability-Tests durch unabhängige Testpersonen und Fremdteams.
  - Vollständiger Linux-Container-CI-Lauf inklusive externer Provider-Adapter.

## 3. Abschließend geprüfte Gesamtläufe

1. `python3 scripts/structure.py`: alle Struktur-, Modulvertrags-, DAG-, Eingabe-Typisierungs-, Mehrsprachigkeits-, OpenAPI/SDK- (`535` Routen, `246` Tools, `73` SDK-Dateien) und Template-Prüfungen bestanden (Exit 0).
2. `cargo test --offline -p veyndo-host -p veyndo-inventory -p veyndo-shop`: Runtime-, Host-, Inventory- und Cart-Line-Tests bestanden.
3. `npm --prefix frontend test && npm --prefix frontend run localization && npm --prefix frontend run architecture && npm --prefix frontend run build`: alle Vitest-Suiten, Lokalisierungs- & Architekturprüfungen sowie der Produktions-Build (`tsc` + Vite + `precompress`) bestanden.
4. `scripts/verify_integration.py --existing-database --only project_runtime sdk_smoke modular_commerce_p03 modular_commerce_surfaces_and_release` gegen echtes PostgreSQL 17.11 sowie die unabhängigen Gegenproben (12-Profil-Standalone-Boot, externes `@veyndo/commerce-client`-Paket, Browser-End-to-End-Checkout `NORDAT-2e59cadd` & Studio-MCP) vollständig bestanden.
