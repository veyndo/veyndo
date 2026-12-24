# Technischer Nachweis P0.3 – Freie und rekursive Komposition gegen echtes PostgreSQL 17.11

Stand: 2026-12-17  
Branch: `feature/modular-commerce-01`  
Basis-Voraussetzungen: `P0.1` (`6/100`), `P0.2` (`23/100`)

## 1. Übersicht der produktiven Umsetzung

Die Domain-Bausteine für freie, rekursiv kombinierbare Geschäftsmodelle sind vollständig mit PostgreSQL-17.11-Persistenz, erzwungener Tenant-RLS, Checkout-Transaktionsbindung, nativen MCP-/SDK-Operationen (`246` Operationen gesamt) sowie HTTP-Routen verdrahtet:

| Arbeitspaket | Implementierung | Produktiver Aufrufer | PostgreSQL-Tabellen / Vertrag |
| --- | --- | --- | --- |
| `N05` Rekursive Modellkomposition | `crates/host/src/composition.rs`, `src/modular_commerce.rs` (`exec_compile_models`) | `/api/merchant/commerce/models/compile`, `commerce.models.compile` | `business_model_definitions` (`orders/0018`) |
| `N06` Versionierte Abschlüsse & Ablösung | `components/orders/src/store/commerce_models.rs` (`bind_agreement`, `open_agreements_for_provider`) | `src/modular_commerce.rs` (`bind_agreement`, `retire_check`, `bind_checkout_obligations`) | `business_model_agreements` (`orders/0018`) |
| `B03` Atomare Kapazitätsreservierung | `components/inventory/src/store/allocations.rs` (`upsert_pool`, `reserve_window`, `release_window`) | `src/modular_commerce.rs`, `src/checkout/purchase.rs` | `capacity_pools`, `capacity_allocations` (`inventory/0017`) |
| `B09` Headless / gemischter Checkout & MCP | `src/modular_commerce.rs`, `src/cart_routes.rs`, `src/capabilities/` | `src/checkout/purchase.rs::HostPort::settle`, `POST /mcp`, `/store-api/checkout/order` | Gemischter Warenkorb (`Deliver`, `GrantAccess`, `ReserveWindow`, `LoanAndReturn`) in 1 ACID-TX |
| `C01` Nutzungsrechte (Entitlements) | `components/orders/src/store/commerce_models.rs` (`grant_entitlement`, `transition_entitlement`) | `/api/merchant/commerce/entitlements*`, `/store-api/commerce/entitlements/{holder}`, `commerce.entitlements.*` | `order_entitlements` (`orders/0018`) |
| `C02` Miete / Überlassung & Kaution | `components/orders/src/store/commerce_models.rs` (`create_rental`, `transition_rental`) | `/api/merchant/commerce/rentals*`, `commerce.rentals.*` | `order_rentals` (`orders/0018`) + Freigabe in `capacity_allocations` |
| `C03` Periodische Abo-Regeln | `components/payments/src/service/subscriptions.rs`, `src/modular_commerce.rs` | `/api/merchant/commerce/entitlements/cycle` (`entitlement_directive`) | `order_entitlements` CAS + Suspend/Renew/Revoke |
| `C04` Idempotente Verbrauchsmessung | `components/pricing/src/store/metering.rs` (`record_measurement`) | `/api/merchant/commerce/metering/record`, `commerce.metering.record` | `usage_measurements` (`pricing/0016`) `ON CONFLICT (tenant, subscription_id, external_event_id) DO NOTHING` |
| `C05` Tarif-Bewertung | `crates/kernel/src/store/metering.rs` (`close_agreed_period`), `components/pricing/src/store/metering.rs` (`keep_billed_period`) | `/api/merchant/commerce/metering/rate`, `commerce.metering.rate` | `usage_period_ratings` (`pricing/0016`) |
| `C06`, `C07` Organisationen & Angebote | `components/b2b/`, `components/orders/` | `scripts/b2b.py`, `scripts/native_lifecycles.py`, `/api/b2b/*`, `/mcp` | B2B-Einheiten, Budgets, Genehmigungen, Angebote |
| `C08`, `C09` Multi-Party Splits & Payouts | `components/payments/src/store/settlement_splits.rs` | `/api/merchant/commerce/splits*`, `commerce.splits.*` | `order_settlement_splits` (`payments/0019`) + Verified-Gate + Cents-genauer Refund |
| `C10` Auftrags-Abgleich (Reconciliation) | `components/orders/src/domain/reconciliation.rs`, `src/modular_commerce.rs` | `/api/merchant/commerce/reconcile`, `commerce.reconcile` | Echtzeit-Auswertung aus `order_rentals`, `order_entitlements` & offenem Saldo |
| `D03`, `D06`, `D07`, `D09`, `D13`, `D14` | `crates/host/src/profile.rs`, `src/modular_commerce.rs` | `/api/merchant/commerce/tasks/{profile}/{channel}`, `commerce.tasks.plan` | Sechs orthogonale Kernfamilien ohne Modellnamen-Schalter |
| `E01`–`E04` Erweiterbarkeit | `components/apps/`, WIT-Laufzeit, `crates/host/src/extensions.rs` | `scripts/app_core_extensions.py`, `scripts/app_components.py`, `scripts/native_lifecycles.py` | Ressourcen, Entscheidungs-Hooks, Egress-Gates, Workflows |
| `K04` Maschinenlesbarer Vorlagenkatalog | `crates/host/src/templates.rs`, `templates/projects.json`, `templates/index.json` | `/api/merchant/commerce/release/status`, `TemplateCatalog::load_embedded` | 8 Vorlagen (`empty`, `full`, 6 Kernprofile) + 4 App-Scaffolds |

## 2. Reproduzierbar geprüfte Nachweise (ohne Mock-Abkürzungen)

- **Vorwärts-Migrationen & Schema-Basislinie (`TZ=UTC PGTZ=UTC`):**
  - Neue Migrationen `pricing/0016-usage-metering.sql`, `inventory/0017-capacity-allocations.sql`, `orders/0018-agreements-entitlements-rentals.sql`, `payments/0019-settlement-splits.sql` mit `FORCE ROW LEVEL SECURITY` und `authenticated_scope`/`core_tenant_scope`.
  - `python3 scripts/schema_baseline.py` -> Schema-Referenz `fixtures/schema/reference.sql` abgeglichen (`2884` Anweisungen).
- **Offline SQLx-Prüfung:**
  - `python3 scripts/sqlx_cache.py --write` -> `PASS wrote 1726 query descriptions to .sqlx` gegen PostgreSQL 17.11.
- **Verträge, SDKs & Struktur:**
  - `python3 scripts/testing/operation_contracts.py` + `python3 scripts/sdks/generate.py` -> `246 native tools`, `529 route/method pairs`, `73 generated files for python, rust, typescript`.
  - `python3 scripts/structure.py` -> Exit 0 (22 Modulverträge, API v1 Stilprüfung, Typisierte Eingaben, Mehrsprachigkeit EN/DE/FR/ES, 2028 dokumentierte Rust-Module).
- **Crate-Unit-Tests:**
  - `cargo test --offline -p veyndo-host -p veyndo-pricing -p veyndo-inventory -p veyndo-orders -p veyndo-payments` -> Alle Suites ohne Fehler (`18` Tests in `veyndo-host`, `6+4+1+5` in `veyndo-inventory`, `50+...` in `veyndo-orders`, `62+2+19+22` in `veyndo-pricing`, `veyndo-payments`).
- **Echte PostgreSQL 17.11 Integrationsläufe (`scripts/verify_integration.py`):**
  - `scripts/modular_commerce_p03.py` (11/11 Checks PASS in `1.56s`):
    - Unautorisierter Zugriff abgelehnt (`401`).
    - Rekursive Komposition & Zyklus-Ablehnung, PostgreSQL-Versionsbindung und Schutz vor vorzeitiger Anbieter-Ablösung (`409`).
    - 6 parallele Threads auf `totalCapacity=2`: exakt 2 Reservations (`200`) und 4 Konflikte (`409`) via `SELECT ... FOR UPDATE`; disjunkte Fenster erfolgreich.

### Nachtrag 2026-12-18 · Parameter-sensitive Digests, Live-Ausführung beliebiger Custom-Modelle & Browser-Checkout

- **Parameter-sensitive Kompilierung:** `crates/host/src/composition.rs` überführt `ParameterSpec.default`, `ModelDefinition.values` und instanzbezogene `bindings` in kanonische `parameterBindings` im `CompiledModel` und berechnet diese in den deterministischen SHA-256-`digest` ein (Verifikation: `month` -> `9cdafbbb9e64...` != `year` -> `67ea782bf185...`).
- **Ausführung beliebiger kompilierter Modelle:** `resolve_profile_for_tenant` in [src/modular_commerce.rs](../../src/modular_commerce.rs) lädt gespeicherte Custom-Modelle (`team-b-equipment-cloud`, `nordmess-pro-bundle`) dynamisch aus PostgreSQL (`business_model_definitions`) in `/store-api/commerce/tasks/{id}`, `/api/merchant/commerce/tasks/{id}/{channel}`, `/api/merchant/commerce/design/plan` sowie MCP `commerce.tasks.plan` — ohne fest hinterlegte Profilnamen-Liste.
- **Strikte Vertragsprüfung & vollständiger Browser-Checkout:** Unkompilierte Modellversionen werden bei `agreements` mit `400`/`409` abgewiesen; `components/shop/src/domain/cart_lines.rs` prüft Eindeutigkeit über `(id, offer.line_id)` und `components/inventory/src/store/allocations.rs` (`attach_order`) bindet vorab reservierte `alloc:<id>`-Slots atomar an Bestellungen (`NORDAT-2e59cadd` Ende-zu-Ende im Browser inklusive `order_rentals` und `order_entitlements` bestätigt).
- **100 % abgebildete TaskSpec-Aktionen:** Alle generierten `TaskSpec.actions[].operation`-Werte sind in `capabilities::OPERATIONS` registriert (`unmappedTaskActions: []` laut Live-`release/status`).
    - 4 parallele Threads mit identischer `externalEventId`: genau einmal akzeptiert, 3 Dubletten ignoriert, exakte `Messdienst`-Tarifberechnung (`tariff_version`, `period_key`).
    - Entitlements mit Quotenbegrenzung, Mandantentrennung auf `/store-api/commerce/entitlements/{holder}`, Subscription-Perioden (`renew`/`suspend`/`revoke`) und Verleih-Lebenszyklus (`handover` -> `return_clean` mit atomarer Kapazitätsfreigabe).
    - Multi-Party Splits mit `verified`-Gate vor Payout-Freigabe (`409` vor Verifizierung, `200` nach Verifizierung, Doppel-Payout `409`), zent-genaue Teilerstattung.
    - Gemischter Checkout (`/store-api/checkout/cart/line-item` -> `/store-api/checkout/order`) mit 4 Offer-Positionen (`Deliver` + `GrantAccess` + `ReserveWindow` + `LoanAndReturn`) erzeugt in **einer** ACID-Transaktion Bestandskürzung, Entitlement, Kapazitätsbuchung, Verleih und gebundenen Vertrag (`agr_<orderId>`); eine überlappende zweite Bestellung wird atomar mit `409` blockiert.
    - Native `/mcp` `tools/list` & `tools/call` (`commerce.tools.discover`, `commerce.capacity.pool.save`, `commerce.reconcile`) laufen direkt über dieselben PostgreSQL-Stores.
  - Begleitende Vollsuites gegen PostgreSQL 17.11 bestanden:
    - `sdk_smoke.py` (`2.64s`, Python/TypeScript/Rust SDKs), `payments.py` (`26.28s`), `app_core_extensions.py` (`2.53s`), `native_lifecycles.py` (`26.50s`), `app_components.py` (`1.65s`), `b2b.py` (`3.50s`).
