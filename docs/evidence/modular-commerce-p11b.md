# Technischer Nachweis P1.1b – Generative Marken-, Design- und Veröffentlichungsqualität

Stand: 2026-12-17  
Branch: `feature/modular-commerce-01`

## 1. Übersicht der produktiven Umsetzung

| Arbeitspaket | Implementierung | Produktiver Aufrufer | Verifizierte Funktion |
| --- | --- | --- | --- |
| `G04` Marken-Design-Tokens & WCAG AA | `crates/host/src/design_system.rs` (`BrandTokens`), `extensions/apps/site-builder/brand_theme.rs` | `src/modular_commerce.rs` (`design_plan_http`) | Erzwingt Kontrast `>= 4.5`, Fokus-Indikatoren, Reduced Motion, 4 Responsive-Breakpoints & EN/DE/ES/FR |
| `G05` Automatisches Qualitäts-Audit | `crates/host/src/design_system.rs` (`audit_direction`) | `src/modular_commerce.rs` (`design_plan_http`, `design_publish_http`) | Prüft Tokens und gebundene Primäroperationen vor jeder Veröffentlichung |
| `I01` Sitemap & Routing vor Styling | `crates/host/src/design_system.rs` (`plan_site_from_tasks`) | `src/modular_commerce.rs` (`design_plan_http`) | Leitet alle Routen, Muster und Primäroperationen direkt aus aktiven `TaskSpec`s ab |
| `I02` Drei differenzierte Design-Richtungen | `crates/host/src/design_system.rs` (`propose_three_directions`) | `src/modular_commerce.rs`, `components/orders/ui/admin/modular/ModularCommerceManager.tsx` | Erzeugt *Editorial Commerce*, *Precision Utilitarian* und *Bold Expressive* auf denselben `TaskSpec`-Bindungen |
| `I06` Veröffentlichung ohne Laufzeit-KI | `crates/host/src/design_system.rs` (`publish_site`) | `src/modular_commerce.rs` (`design_publish_http` mit `channels.manage`-Recht) | Erzeugt statisch editierbaren Snapshot mit `requiresRuntimeLlm: false`, `visuallyEditable: true` |
| `I07` Bereichsgenaues Design-Patching | `crates/host/src/design_system.rs` (`apply_scoped_region_patch`) | `src/modular_commerce.rs` (`design_publish_http`) | Überschreibt gezielt `regionOverrides["hero"]`, ohne andere Regionen neu zu generieren |

## 2. Geprüfte Nachweise

- **Unit-Tests:** `design_system::tests::three_distinct_directions_share_task_bindings_pass_audit_and_publish_without_llm` in `veyndo-host` bestanden.
- **PostgreSQL 17.11 & HTTP Integration (`scripts/modular_commerce_surfaces_and_release.py`, `site_commands.py`, `visual_workspace.py`):**
  - `POST /api/merchant/commerce/design/plan` liefert 3 visuell unterscheidbare Richtungen (3 verschiedene Schriftarten & Layout-Rhythmen, Kontrast `6.4`–`9.1 >= 4.5`, alle WCAG-Audits bestanden).
  - `POST /api/merchant/commerce/design/publish` wendet bereichsgenaue Overrides (`regionOverrides["hero"]`) an und liefert `requiresRuntimeLlm: false` und `visuallyEditable: true`.
  - Admin-Komponente `ModularCommerceManager.tsx` lädt und rendert die drei Richtungen samt Kontrast- und Audit-Status in der Veyndo Studio UI (`modular-commerce.test.tsx`).
