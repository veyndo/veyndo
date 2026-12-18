# Historische V2-Evidenz (Zurückgezogen als Gesamtfreigabe)

Stand: 2026-12-18  
Referenz-Commits: `bc5059c5` (V2-Studio/Compiler-Snapshot) und `f78ede2ebb684327d9949e573c3cb7772628d2ba` (Ausgangsbasis V3)

> [!WARNING]
> Die frühere 100%-Abnahme der V2-Pakete (`P0.1`–`P1.2` + `Release` auf `f78ede2e`) ist gemäß Masterplan V3 / ADR-001 **ausdrücklich zurückgezogen**. Dieser Ordner konserviert ausschließlich den historischen Ist-Zustand vor dem V3-Pivot sowie die verbindliche Altlast-Triage.

## Zweck

1. Strikte Trennung zwischen historischer V2-Evidenz (`docs/evidence/modular-commerce-*.md`, `v2-progress-withdrawn.json`) und neuer commit-gebundener V3-Abnahme (`docs/evidence/architecture-v3/`).
2. Vollständige Klassifizierung aller direkten Fremdtabellenzugriffe in [`foreign-table-triage.json`](foreign-table-triage.json).
3. Basis für Negativkontrollen in `scripts/testing/architecture_counterexamples.py` (abgelaufene V2-Belege dürfen unter V3 niemals ein grünes Release melden).
