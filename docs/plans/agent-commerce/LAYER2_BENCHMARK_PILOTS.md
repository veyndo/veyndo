# Layer 2B · Markt-Benchmark, 90-Agenten-Studie & Pilotprogramm (ex-P10)

Status: **Pausiert bis Gate G4 grün ist** (ausgelagert gemäß ADR-001 / Masterplan V3 Abschnitt 9)

## Start-Voraussetzung

- Grünes Abnahme-Gate **G4** (Technische Plattformreife auf `feature/modular-commerce-01`).
- Gesonderte rechtliche, sicherheitstechnische und regulatorische Freigabe je Zahlungsanbieter (PSP) und Zielregion.

## Zielumfang (nach G4)

1. **90-Agenten-Evaluationsprotokoll:** 30 bis zur Abnahme unbekannte Aufgaben-Briefings × 3 unabhängige Agentenumgebungen gegen Vergleichssysteme (Medianzeit bis bedienbarer Lösung, Erfolgsquote ≥ 90% ohne Kernel-Patch, Übergabequote ≥ 95%).
2. **UX-Blindvergleiche:** Mindestens 3 unabhängige Beurteilungen je Gestaltungsrichtung (Hierarchie, Markeneigenständigkeit, Bildführung, Lesbarkeit, mobile Komposition) sowie Core Web Vitals (LCP ≤ 2.5s, INP ≤ 200ms, CLS ≤ 0.1) und WCAG 2.2 AA.
3. **10–20 genehmigte reale Pilotanwendungen:** Betrieb mit produktiven Zahlungsanbietern erst nach expliziter PSP- und Regions-Freigabe.
4. **Öffnung des Ökosystems:** Modul- und Design-Marktplatz auf Basis signierter Wasm/WIT-Module und `ExperienceArtifact`s.
