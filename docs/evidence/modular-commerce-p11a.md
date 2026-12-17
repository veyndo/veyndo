# Technischer Nachweis P1.1a – Deterministische Oberflächen aus `TaskSpec`, Storefront, Embed & Veyndo Admin UI

Stand: 2026-12-17  
Branch: `feature/modular-commerce-01`

## 1. Übersicht der produktiven Umsetzung

| Bereich | Implementierung | Produktiver Aufrufer | Verifizierte Funktion |
| --- | --- | --- | --- |
| `N07`, `G01` `TaskSpec`-Planung | `crates/host/src/tasks.rs` | `src/modular_commerce.rs` (`plan_tasks_http`, `storefront_tasks_http`, `commerce.tasks.plan`) | Deterministische Aufgaben-, Zustands- und Aktionspläne je Profil und Kanal (`agent`, `storefront`, `admin`, `embed`) |
| `G02`, `G03`, `I03` UI-Katalog & Storefront Parts | `frontend/src/kit/storefront/{OfferBundle,CapacitySlot,EntitlementList,UsageMeter}.tsx`, `frontend/src/kit/catalog/patterns.tsx` | `frontend/src/kit/storefront/parts.ts`, `crates/ui-catalog/catalog.json` | 4 neue Bausteine bytegleich in `catalog.json` & `crates/ui-catalog/catalog.json` sowie `docs/component-gallery.md` |
| `G06` Geschützte manuelle Blöcke | `crates/host/src/tasks.rs` (`SurfaceRevision`), `components/studio/src/domain/workspace_document.rs` | `src/modular_commerce.rs` (`design_publish_http`) | Manuell geschützte Blöcke überstehen erneute Generierung |
| `G07` Mehrsprachige & barrierefreie Bausteine | `frontend/src/kit/storefront/storefront-i18n.ts`, `components/orders/ui/admin/modular/modular-i18n.ts` | `frontend/src/storefront/shell/Storefront.tsx`, `frontend/src/admin/shell/navigation.ts` | Vollständige Lokalisierung EN/DE/FR/ES ohne unübersetzte JSX-Literale (`npm run localization`) |
| `E05` Modul-UI-Erweiterungspakete | `crates/host/src/extensions.rs`, `frontend/src/admin/shell/registry/installed.ts` | `frontend/src/admin/shell/registry/first-party.ts` | Automatische Studio-Erweiterungs-Registrierung inklusive `modularCommerce` |
| `H01`–`H04` Agenten-Arbeitsansichten & Fortsetzung | `crates/host/src/agent_surface.rs`, `crates/host/src/tasks.rs` | `src/modular_commerce.rs`, `components/studio/src/domain/workspace_document.rs` | Typisierte Aktionen, Berechtigungsfilterung und fortsetzbarer Kanalwechsel (`requiresAiSession: false`) |
| `I04` Storefront ohne Laufzeit-KI | `frontend/src/kit/storefront/CommerceFlow.tsx` | `frontend/src/storefront/shell/Storefront.tsx` (`#commerce-flow`) | Klassischer Kauf- & Auftragsfluss unter Host-Chrome ohne KI-Sitzung |
| `I05` Einbettbare Web-Components | `frontend/src/kit/storefront/elements.tsx` (`<veyndo-commerce-flow>`, `<veyndo-*>`) | `frontend/src/kit/catalog/embed.ts` (`/assets/elements.js`) | Ausgeliefertes Bundle unter `frontend/dist/assets/elements.js`, per `GET /assets/elements.js` geprüft |
| `J01`–`J05` Veyndo Admin UI | `components/orders/ui/admin/modular/ModularCommerceManager.tsx`, `ModularCommerceRoute.tsx`, `studio-extension.ts` | `frontend/src/admin/shell/navigation.ts`, `frontend/src/admin/shell/StudioRoutes.tsx` | Vollständige Admin-Konsole mit TaskSpec-Vorschau, Modell-Kompilierung, Kapazitäten, Verbrauch, Abgleich, Design & Freigabe-Prüfung |

## 2. Geprüfte Nachweise

- **Frontend Test- & Qualitätsgates:**
  - `npm --prefix frontend test`: `236/236` Vitest-Suiten (`1365/1365` Tests bestanden, inklusive `modular-commerce.test.tsx`, `component-catalog.test.tsx`, `studio-workspaces.test.tsx` über alle 26 Admin-Arbeitsbereiche und `studio-registry.test.tsx`).
  - `npm --prefix frontend run localization`: alle 3 Prüfungen (`localization.mjs`, `translation-catalog.mjs`, `app-localization.mjs` für 7.274 Schlüssel) bestanden.
  - `npm --prefix frontend run architecture`: `PASS 1252 frontend modules: ownership, resolved imports, runtime DAG, responsibility comments and folder contracts`.
  - `npm --prefix frontend run build`: `tsc --noEmit` + Haupt-, MCP- & Gallery-Vite-Builds + `precompress` fehlerfrei (Exit 0).
- **PostgreSQL 17.11 & Server E2E (`scripts/modular_commerce_surfaces_and_release.py`):**
  - Alle **18 Kern-Bedienwege (`D02`, `D03`, `D06`, `D07`, `D09`, `D13` × `agent`, `storefront`, `admin`)** über `/api/merchant/commerce/tasks/{profile}/{channel}`, `/store-api/commerce/tasks/{profile}` (`requiresAiSession: false`, `preservesHostChrome: true`) und `/mcp` `commerce.tasks.plan` gegen laufendes Backend bestanden.
  - `/assets/elements.js` liefert Status `200` und enthält `offer-bundle`, `capacity-slot`, `entitlement-list`, `usage-meter` und `veyndo-commerce-flow`.
  - `crates/ui-catalog/catalog.json` und `frontend/src/kit/catalog/catalog.json` sind byte-identisch.
  - Begleitende Suiten gegen PostgreSQL 17.11 bestanden: `visual_workspace.py` (`7.87s`), `site_commands.py` (`3.89s`), `app_generation.py`, `operations_console.py` (`1.92s`).
