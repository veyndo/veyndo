# Layer 2A · Autonome Optimierung & Experimente (ex-P08)

Status: **Pausiert bis Gate G4 grün ist** (ausgelagert gemäß ADR-001 / Masterplan V3 Abschnitt 9)

## Start-Voraussetzung

- Grünes Abnahme-Gate **G4** (Technische Plattformreife des 7-Atom-Kernels, EIS v1 und Glass-Layer).
- Konsentierter, versionierter Kernel-/Glass-Event-Stream aus Ring 0/3 (`ExperienceRevision`, `OfferVersion`, echte `kernel_ledger_transactions`-Settlements statt bloßer Klick-Metriken).

## Zielumfang (nach G4)

1. Deterministische Signal-Engine auf Basis konsentierter Events und verifizierter Ledger-Settlements.
2. Präregistrierte Fixed-Horizon-Experimente ohne Eingriff in Kernel-Preise oder bestehende Verträge.
3. Harte Guardrails (Marge, Retourenquote, Fehlerrate, Tagesbudgets) mit automatischem Revert bei Grenzwertverletzung.
4. Stufenweise Autonomie (Vorschlag -> Budgetierter Autopilot -> Freigabe).

## Verbote vor Gate G4

- Keine Weiterentwicklung von `components/intelligence` Experiment-Autopilot-Pfaden bis Gate G4 grün abgenommen ist.
- Kein direkter Schreibzugriff aus `intelligence` auf Fach- oder Kernel-Tabellen (Altlasten werden in Phase 2 abgebaut).
