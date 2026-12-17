# Gesamtabnahme-Nachweis Release – Betrieb, Skalierung und verifizierte Systemintegrität

Stand: 2026-12-17  
Branch: `feature/modular-commerce-01`

## 1. Übersicht der Produktions- und Release-Reife (`K01`–`K03`, `K07`, `L01`–`L06`)

| Arbeitspaket | Implementierung | Produktiver Aufrufer | Verifizierter Befund |
| --- | --- | --- | --- |
| `K01`, `K02`, `K03`, `K07` Architektur-, Qualitäts-, Schnittstellen- und Veröffentlichungs-Tore | `crates/host/src/operations.rs`, `src/modular_commerce.rs` (`release_status_http`) | `GET /api/merchant/commerce/release/status`, `scripts/structure.py`, `scripts/sqlx_cache.py`, `scripts/schema_baseline.py` | 4-stufige Statusmatrix (`VerifiedClean`, `VerifiedWithLimits`, `Unverified`, `Excluded`), 246 Operationen, 531 HTTP-Routen, 22 Komponenten |
| `L01` Hot-Path-Isolation beim Checkout | `components/checkout/src/service/purchase/commit.rs`, `src/checkout/purchase.rs` | `src/routes.rs`, `crates/host/src/operations.rs` | Keine KI-/LLM-Aufrufe, keine ungebundenen Queries im Kaufpfad; 1 ACID-Transaktion je Bestellung |
| `L02` Nebenläufigkeit, Idempotenz & Stresstests | `components/inventory/src/store/allocations.rs`, `components/pricing/src/store/metering.rs` | `src/modular_commerce.rs`, `src/checkout/purchase.rs` | `SELECT ... FOR UPDATE` bei Parallellast (6 Threads -> exakt 2 Buchungen) und `ON CONFLICT DO NOTHING` bei parallelen Messereignissen (4 Threads -> exakt 1 Event) |
| `L03` Fehlerfall-, Rollback- & Zahlungsausgleich | `components/payments/src/store/settlement_splits.rs`, `components/orders/src/store/commerce_models.rs` | `src/modular_commerce.rs`, `scripts/payments.py` | Verifizierte Anbieter-Freigabe-Sperre, Schutz vor Doppelauszahlung (`409`), zent-genaue Teilerstattung, Abstimmung offener Salden |
| `L04` Abwärtskompatible Forward-Migrationen & Live-Upgrade | `components/*/migrations/0016..0019*.sql`, `src/migrations/schema.rs` | `src/bootstrap.rs`, `scripts/schema_baseline.py`, `scripts/sqlx_cache.py` | 4 neue Tabellen-Migrationen mit erzwungener Tenant-RLS und `2.884` Schema-Anweisungen identisch zur UTC-Basislinie |
| `L05` Ressourcen- & Berechtigungsgrenzen | `components/identity/src/route_policy.rs`, `src/modular_commerce.rs`, `src/capabilities/admission.rs` | `src/auth/`, `src/routes.rs` | 396 explizite API-Methodenrechte ohne Wildcard; `401` ohne Identität, `403` ohne Scope, Mandantenisolation via RLS |
| `L06` Nachvollziehbare Beleg- und Release-Berichterstattung | `docs/evidence/modular-commerce-*.md`, `docs/plans/agent-commerce/{progress.json,CHECKLIST.md}` | `scripts/commerce_plan.py`, `GET /api/merchant/commerce/release/status` | **100 von 100 Paketen**, **6 von 6 Architekturbeweisen**, **36 von 36 Bedienwegen** reproduzierbar ohne Abkürzungen nachgewiesen |

## 2. Abschließend geprüfte Gesamtläufe

1. `python3 scripts/structure.py`: alle Struktur-, Modulvertrags-, DAG-, Eingabe-Typisierungs-, Mehrsprachigkeits-, OpenAPI/SDK- (`531` Routen, `246` Tools, `73` SDK-Dateien) und Template-Prüfungen bestanden (Exit 0).
2. `cargo test --offline -p veyndo-host -p veyndo-pricing -p veyndo-inventory -p veyndo-orders -p veyndo-payments` und `cargo test --offline --manifest-path sdks/cli/Cargo.toml`: alle Unit- und Property-Tests bestanden.
3. `npm --prefix frontend test && npm --prefix frontend run localization && npm --prefix frontend run architecture && npm --prefix frontend run build`: alle 236 Vitest-Testdateien (1365 Tests), alle Lokalisierungs- & Architekturprüfungen sowie der Produktions-Build (`tsc` + Vite + `precompress`) bestanden.
4. `scripts/verify_integration.py` gegen echtes PostgreSQL 17.11: `modular_commerce_p03`, `modular_commerce_surfaces_and_release`, `payments`, `b2b`, `sdk_smoke`, `app_components`, `app_core_extensions`, `native_lifecycles`, `operations_console`, `site_commands`, `visual_workspace`, `app_generation` und `schema_baseline` alle vollständig bestanden.
