# Veyndo · Masterplan V3: Atomarer Ökonomie-Mikrokernel & Agentische Anwendungen

[Masterplan V3](MASTERPLAN.md) · [Checkliste (5/5 Phasen lokal auf `feedd15e`)](CHECKLIST.md) · [Fortschritt](progress.json) · [V3-Evidenz](../../evidence/architecture-v3/README.md) · [ADR-001](../../adr/0001-atomic-economy-microkernel.md) · [Layer 2A](LAYER2_OPTIMIZATION.md) · [Layer 2B](LAYER2_BENCHMARK_PILOTS.md)

**Konsolidierter Arbeitsstand (20. Dezember 2026, `feature/modular-commerce-01`).**

- **Konsolidierung V3 + V2 abgeschlossen:** Lokaler V3-Stand (`fd460e03`) und Remote-V2-Stand (`866d32ee`) sind als echter 2-Eltern-Merge (`9954bbe0`) ohne Force-Push zusammengeführt (Backups: `backup/v3-local-fd460e03`, `backup/v2-remote-866d32ee`). V3 bleibt die einzige Architektur; orthogonale V2-Fixes (`pricing/0022-immutable-ratings`, `core/0023-conditional-scope-grants`, `components.py` Write-Escalation-Prüfung, Sweep-Line-Belegung, Deadlock-Sortierung, Panic-Schutz, `replay.rs`-Härtung, `/health`-Vorziehung, Minimal-Build-Guards) sind integriert.
- **Archivierte V2-Historie:** Die frühere V2-100%-Abnahme wurde gemäß [ADR-001](../../adr/0001-atomic-economy-microkernel.md) zurückgezogen und liegt unter [`docs/evidence/architecture-v2/`](../../evidence/architecture-v2/README.md).
- **Release-Status (bewusst fail-closed):** [`release-ledger.json`](../../evidence/architecture-v3/release-ledger.json) bleibt auf `feedd15e` gepinnt; `veyndo-host --release-check` meldet auf dem konsolidierten Baum ehrlich `Blocked` (`stale sourceTreeSha`), bis volle GitHub-Actions-CI, externe PSP-Sandbox-Zertifizierung, externe Build-Sandbox (z. B. E2B) und ein Release-Lasttest abgeschlossen sind.
- **Aktuelle Lastmessung:** 60s-Release-Binary-`normal`-Lauf (`--scale 0.5`, 154,57 req/s, 0,00 % Fehler, `order-place` p95 25,9 ms / 150 ms SLO, `product-list` p95 2,4 ms / 50 ms SLO) unter [`load-release-normal-60s.json`](../../evidence/architecture-v3/load-release-normal-60s.json); früherer 30s-Debug-Smoke unter [`load-smoke-consolidated.json`](../../evidence/architecture-v3/load-smoke-consolidated.json).
- **Layer 2A & 2B** bleiben pausiert, bis CI und externe Nachweislücken geschlossen sind.
- Steuerung: `python3 scripts/commerce_plan.py next` · Abgleich: `python3 scripts/commerce_plan.py check`.
