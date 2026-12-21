# Veyndo · Unified Masterplan V5: Ein Veyndo auf dem ökonomischen Microkernel

[Masterplan V5](MASTERPLAN.md) · [Checkliste](CHECKLIST.md) · [Fortschritt](progress.json) · [V4-Archiv](../../evidence/architecture-v4/README.md) · [V3-Archiv](../../evidence/architecture-v3/README.md) · [V2-Archiv](../../evidence/architecture-v2/README.md) · [ADR-001](../../adr/0001-atomic-economy-microkernel.md)

**Verbindliche Arbeitsgrundlage ab 21. Dezember 2026 (`main` ab `e14448e1`).**

- **Kernprinzip „Kein zweites Veyndo“:** Die vorhandene Plattform-Substanz (Visual App Studio, App-Manifest, Visual Store Builder, Shared Visual Canvas, Veyndo Admin, AI Workspace, Knowledge Graph, Flow Builder, Rule Builder, Customer Simulator, Experiments, Sandbox/Staging, Connectors, Agentensteuerung/Mandate, Designsystem) wird **nicht** durch parallele V4-Module ersetzt, sondern auf den ökonomischen Microkernel und gemeinsame Verträge konsolidiert.
- **Anti-Halbgar-Vertrag:** `scripts/commerce_plan.py` erzwingt für jedes abgeschlossene Arbeitspaket in `progress.json` alle acht Felder (`gain`, `existingOwner`, `productionCaller`, `implementation`, `proof`, `realVerification`, `negativeControl`, `honestScope`) — reine Test-Only-Aufrufer oder fehlende Eigentümer-Referenzen werden abgelehnt.
- **Ehrliche Archive:** V2 bleibt zurückgezogen (`docs/evidence/architecture-v2/`), V3 bleibt eingefroren (`docs/evidence/architecture-v3/v3-progress.json`), V4 bleibt mit expliziten Lücken archiviert (`docs/evidence/architecture-v4/v4-progress.json`). [`release-ledger.json`](../../evidence/architecture-v3/release-ledger.json) bleibt bis zur vollständigen CI- und externen Nachweis-Erneuerung auf `feedd15e` (`Blocked`).
- Steuerung: `python3 scripts/commerce_plan.py next` · Checkliste: `python3 scripts/commerce_plan.py checklist` · Abgleich: `python3 scripts/commerce_plan.py check`.
