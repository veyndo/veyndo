# P1.1b · Generative Marken- und Design-Qualität

Stand: 2026-12-17 · Branch: `feature/modular-commerce-01`

## Architekturbeweis

`P1.1b` beweist, dass Markenregeln (`BrandTokens`), Seitenplanung (`SiteMapPlan`), drei visuell differenzierte Gestaltungsrichtungen (`Editorial`, `Utilitarian`, `Expressive`), automatische Qualitätsprüfung (`DesignQualityReport`), bereichsbezogene Nachbesserung (`apply_scoped_region_patch`) und statische Veröffentlichung (`PublishedSiteArtifact`) vollständig auf denselben `TaskSpec`-Bindungen aus `P1.1a` arbeiten, ohne fachliche Entscheidungslogik in die Darstellung zu duplizieren.

## Nachgewiesene Bausteine

| Paket | Produktionseigentümer | Produktiver Aufrufer / Nachweis |
| --- | --- | --- |
| `G04` | `crates/host/src/design_system.rs` (`BrandTokens::validate`) | `crates/host/src/process.rs` (`--design-plan`); WCAG-AA-Kontrast >= 4.5, Fokusring >= 2px, `prefers-reduced-motion`, 4 Breakpoints, EN/DE/ES/FR |
| `G05` | `crates/host/src/design_system.rs` (`audit_direction`, `apply_scoped_region_patch`) | `crates/host/src/process.rs`; prüfbarer Entwurf, automatische Qualitätsprüfung, bereichsbezogene Korrektur und sichtbare offene Entscheidungen |
| `I01` | `crates/host/src/design_system.rs` (`plan_site_from_tasks`) | `crates/host/src/process.rs`; Seiten und Navigation direkt aus aktivem Profil und `TaskSpec` abgeleitet, jede Hauptaktion an reale Operation gebunden |
| `I02` | `crates/host/src/design_system.rs` (`propose_three_directions`) | `crates/host/src/process.rs`; drei messbar unterschiedliche Gestaltungsrichtungen (`Editorial`, `Utilitarian`, `Expressive`) mit einheitlicher Markenidentität |
| `I06` | `crates/host/src/design_system.rs` (`publish_site`) | `crates/host/src/lib.rs`; veröffentlichter Stand läuft ohne Laufzeit-LLM (`requires_runtime_llm = false`), bleibt visuell editierbar und prüft `storefront.publish`-Recht |
| `I07` | `crates/host/src/design_system.rs` (`audit_direction`, `apply_scoped_region_patch`) | `crates/host/src/process.rs`; Nebeneinander-Vergleich der Richtungen, Übernahme einzelner Verbesserungen und Anzeige offener gestalterischer Entscheidungen |
