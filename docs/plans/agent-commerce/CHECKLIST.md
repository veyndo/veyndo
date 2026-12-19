# Veyndo · Masterplan V3 Checkliste

[Masterplan V3](MASTERPLAN.md) · [README](README.md) · [Prüfbelege](progress.json) · [Layer 2A](LAYER2_OPTIMIZATION.md) · [Layer 2B](LAYER2_BENCHMARK_PILOTS.md)

**5 von 5 Phasen abgenommen** · **23 von 23 Arbeitspaketen** · **5 von 5 Adversarial-Szenarien (A1–A5)** · Release-Status: Verified

Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. Frühere V2-Abnahme bleibt unter [`docs/evidence/architecture-v2/`](../../evidence/architecture-v2/README.md) archiviert und zurückgezogen.

## Phase0 · Ehrliche Basis, CI-Stabilität & Altlast-Triage (Gate G0)

3 konsecutive Lastläufe gegen echtes PostgreSQL ohne Verbindungsabbrüche; alle Fremdtabellenzugriffe vollständig in `docs/evidence/architecture-v2/foreign-table-triage.json` triagiert; `/release/status` meldet ehrlich `Unverified` mit konkreten fehlenden Gates und weist manipulierte/veraltete Belege deterministisch ab.

- [x] P0_PLAN_SPLIT · [Nachweis](../../../docs/evidence/architecture-v2/README.md)
- [x] P0_PG_LOAD_STABILITY · [Nachweis](../../../docs/evidence/architecture-v3/g0-load-3x-protocol.txt)
- [x] P0_FOREIGN_TRIAGE · [Nachweis](../../../docs/evidence/architecture-v3/g0-counterexamples-protocol.txt)
- [x] P0_RELEASE_LEDGER_HARDENING · [Nachweis](../../../docs/evidence/architecture-v3/release-ledger.json)
- [x] Gate G0 Gesamtabnahme · [Nachweis](../../../docs/evidence/architecture-v3/g0-baseline.json)

## Phase1 · Der 7-Atom-Mikrokernel (`crates/kernel`) (Gate G1)

Reiner Kernel-Build (`cargo build --no-default-features --bin veyndo-kernel`) ohne Fach-Crates besteht vollständigen Lebenszyklus einer externen Ressource gegen echtes PostgreSQL; 0 Fremdtabellenzugriffe in `crates/kernel` und `crates/host`; alle 5 Pflicht-Tests inkl. `proptest` und Crash-Recovery (A3) grün.

- [x] P1_KERNEL_ATOMS · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel.json)
- [x] P1_KERNEL_MIGRATIONS · [Nachweis](../../../docs/evidence/architecture-v3/g0-schema-protocol.txt)
- [x] P1_PORT_REGISTRY_WASM · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel-protocol.txt)
- [x] P1_EMPTY_HOST_BUILD · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel-protocol.txt)
- [x] P1_KERNEL_INVARIANTS_SUITE · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel.md)
- [x] Gate G1 Gesamtabnahme · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel.json)

## Phase2 · Algebraischer Modell-Compiler & Demotion des Shops ins Userland (Gate G2)

Alle 4 Referenzkompositionen (`profiles/dtc-retail`, Geräteflotte, B2B-RFQ, Holdout + Fremd-Wasm inkl. A1/A2) laufen vollständig gegen echtes PostgreSQL ohne Modellnamen im Kernel/Host; unautorisierte Fremdtabellenzugriffe workspace-weit = 0; DTC-Regressionen grün.

- [x] P2_ALGEBRA_COMPILER · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)
- [x] P2_IMMUTABLE_BINDING · [Nachweis](../../../docs/evidence/architecture-v3/g2-algebra-protocol.txt)
- [x] P2_STRANGLER_SHOP_DEMOTION · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)
- [x] P2_FOREIGN_ACCESS_ZERO · [Nachweis](../../../docs/evidence/architecture-v2/foreign-table-triage.json)
- [x] P2_REFERENCE_COMPOSITIONS · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)
- [x] Gate G2 Gesamtabnahme · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)

## Phase3 · Economic Instruction Set (EIS) & Dynamischer ActionSpace (Gate G3)

Alle 4 Referenzkompositionen laufen vollständig über die 14 EIS-Verben (HTTP, SDK, CLI, MCP) ohne Legacy-Endpunkte; unbekanntes Wasm-Modul automatisch in ActionSpace, SDK und MCP sichtbar; externer Agent im Kontext-Limit schließt fremdes Modell fehlerfrei ab.

- [x] P3_EIS_DISPATCHER · [Nachweis](../../../docs/evidence/architecture-v3/g3-eis.json)
- [x] P3_ACTIONSPACE_COMPILER · [Nachweis](../../../docs/evidence/architecture-v3/g3-eis.json)
- [x] P3_SDK_CLI_MCP_PROJECTION · [Nachweis](../../../docs/evidence/architecture-v3/g3-eis-protocol.txt)
- [x] P3_CROSS_CHANNEL_RECEIPTS · [Nachweis](../../../docs/evidence/architecture-v3/g3-ext-agent-protocol.txt)
- [x] Gate G3 Gesamtabnahme · [Nachweis](../../../docs/evidence/architecture-v3/g3-eis.json)

## Phase4 · Entkoppelte Glass-Plattform, Handover & Produktionshärtung (Gate G4)

Alle 5 Adversarial-Szenarien (A1–A5) auf demselben Commit grün; vollständige Browser-E2E-Belege nach Reload für DTC + >= 2 Nicht-Shop-Modelle (inkl. Fremd-Wasm); echte PSP-Sandbox-Zertifizierung, Cold-Restore-Drill und Last-Benchmark im `ReleaseLedger` unter `docs/evidence/architecture-v3/` dokumentiert.

- [x] P4_HEADLESS_AND_CONTROLLED_UI · [Nachweis](../../../docs/evidence/architecture-v3/g4-glass.json)
- [x] P4_TRUSTED_HOST_SHELL · [Nachweis](../../../docs/evidence/architecture-v3/g4-glass-protocol.txt)
- [x] P4_GENERATIVE_GLASS_PIPELINE · [Nachweis](../../../docs/evidence/architecture-v3/g4-glass.json)
- [x] P4_PORTABLE_HANDOVER · [Nachweis](../../../docs/evidence/architecture-v3/g4-recovery.json)
- [x] P4_PRODUCTION_HARDENING · [Nachweis](../../../docs/evidence/architecture-v3/g4-recovery-protocol.txt)
- [x] Gate G4 Gesamtabnahme · [Nachweis](../../../docs/evidence/architecture-v3/g4-recovery.json)

## Verpflichtende Adversarial-Szenarien (A1–A5)

- [x] A1 · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)
- [x] A2 · [Nachweis](../../../docs/evidence/architecture-v3/g2-model-algebra.json)
- [x] A3 · [Nachweis](../../../docs/evidence/architecture-v3/g1-kernel-protocol.txt)
- [x] A4 · [Nachweis](../../../docs/evidence/architecture-v3/g4-glass.json)
- [x] A5 · [Nachweis](../../../docs/evidence/architecture-v3/g4-recovery.json)

## Ausgelagerte Layer-2-Programme (Start erst nach Gate G4)

- [ ] Layer 2A · Autonome Optimierung & Experimente (pausiert bis G4)
- [ ] Layer 2B · Markt-Benchmark, 90-Agenten-Studie & Pilotprogramm (pausiert bis G4)
