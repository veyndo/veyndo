# Veyndo – Masterplan V3: Atomarer Ökonomie-Mikrokernel & Agentische Anwendungen

Status: Verbindlicher Architektur-Arbeitsauftrag ab 18. Dezember 2026 auf Branch `feature/modular-commerce-01`  
Ausgangsbasis: Commit `f78ede2ebb684327d9949e573c3cb7772628d2ba` (`f78ede2e`); `main` bleibt unverändert.  
Verbindlicher Beschluss: [ADR-001](../../adr/0001-atomic-economy-microkernel.md) · Historische V2-Evidenz (zurückgezogen): [architecture-v2](../../evidence/architecture-v2/README.md) · Layer-2-Programme: [2A Optimierung](LAYER2_OPTIMIZATION.md) · [2B Benchmark & Piloten](LAYER2_BENCHMARK_PILOTS.md)

## 0. Zielbild & Verbindlicher Architektur-Pivot (V2 -> V3)

Aus einer winzigen, mathematisch geschlossenen Menge ökonomischer Grundatome entstehen beliebige wirtschaftliche Anwendungen – deterministisch im Kern (`Ring 0–2`), frei gestaltbar an der Oberfläche (`Ring 3`), nahtlos bedienbar durch Storefronts, Admins, Embeds und autonome Agenten über exakt dieselben autorisierten Verträge.

- **Kern-Axiom:** Shop, Warenkorb, Checkout, Bestellung, Abo und Mietvertrag sind keine Kernel-Konzepte, sondern deklarative Userland-Projektionen über **7 irreduziblen ökonomischen Atomen**.
- **Strangler statt Wrapper:** Alle direkten Fremdtabellenzugriffe (58 in `components.json` auf `f78ede2e`) werden triagiert (`A` Kernel-Absorption, `B` rebuildbare Userland-Read-Projektion, `C` Legacy-Entfernung) und bis Gate G2 auf `0` abgebaut.
- **Scope-Trennung:** Layer 2A (CRO-Autopilot) und Layer 2B (90-Agenten-Benchmark & Piloten) starten erst nach grünem Gate G4.

## 1. Das 4-Ring-Schichtenmodell & die 7 irreduziblen Atome

### 4-Ring-Schichtenmodell

| Ring | Name | Verantwortung | Vertrauensgrenze & Zustand |
| --- | --- | --- | --- |
| Ring 0 | Empty Host & 7-Atom-Kernel (`crates/kernel`, `crates/host`) | Deterministische Laufzeit, ProjectLock/ModelLock-Resolver, 7 Atome, Autorisierung, RLS, Outbox | Einzige Schreibautorität (~16–18 Kernel-Tabellen); null Shop-/Produkt-/Branchenwissen |
| Ring 1 | Pure Evaluators, Effect Adapters & Model Packs | Seiteneffektfreie Preis-/Policy-Funktionen (Rust oder Wasm/WIT), Adapter, deklarative Model-Packs | Kein direkter DB-Schreibzugriff auf Kernel-Tabellen; Kommunikation nur über typisierte Ports |
| Ring 2 | Economic Instruction Set (EIS) & ActionSpace | 14 universelle Kernel-Verben + zustandsgetriebener ActionSpace über HTTP, SDK, CLI, MCP | Deterministische Schema-Generierung aus ProjectLock + ModelLock |
| Ring 3 | Glass & Trusted Host Shell | `@veyndo/headless`, Controlled Renderer, Free Generative Glass (isolierte Origin, signiertes `ExperienceArtifact`) | Generierter Code untrusted; keine Secrets, keine Preis-/Rechteautorität |

### Die 7 irreduziblen Atome (`crates/kernel`)

1. **Principal & Mandate** (`kernel_principals`, `kernel_mandates`)
2. **Scarcity & Allocation** (`kernel_resource_pools`, `kernel_allocations`)
3. **Valuation & Policy** (`kernel_evaluator_registry`)
4. **Binding: Offer -> Quote -> Agreement / Amendment** (`kernel_model_locks`, `kernel_offers`, `kernel_quotes`, `kernel_agreements`, `kernel_amendments`)
5. **Obligation DAG** (`kernel_obligations`, `kernel_obligation_edges`)
6. **Conserved Ledger** (`kernel_ledger_accounts`, `kernel_ledger_transactions`, `kernel_ledger_entries`)
7. **Effect & Attestation** (`kernel_outbox_effects`, `kernel_attestations`, `kernel_meter_readings`)

### Die 14 Kernel-Verben (EIS v1)

- Discovery & Inspection: `inspect_project_lock`, `discover_offers`, `inspect_action_space`, `read_ledger_statement`
- Verhandlung & Bindung: `reserve_allocation`, `request_quote`, `commit_agreement`, `propose_amendment`, `accept_amendment`
- Ausführung & Nachweis: `submit_attestation`, `record_meter_reading`, `close_billing_period`, `approve_mandate_action`, `reconcile_effect`

## 2. Fünf verpflichtende Adversarial-Prüffälle (A1–A5)

- **A1:** Zwei gleichnamige Submodelle im selben Modell mit unterschiedlichen Parametern + ein unbekanntes Dritt-Wasm-Modul ohne Host-Patch.
- **A2:** Veröffentlichung einer neuen Modellversion während offener Verpflichtungen, offenem Refund und laufendem Periodenabschluss.
- **A3:** Parallele Buchung derselben letzten Kapazitätseinheit + erzwungener Prozessabsturz unmittelbar nach externem PSP-Call (`Unknown` -> Reconciliation).
- **A4:** Bösartiger generierter UI-Code, Mandantenwechsel, Rechteentzug mitten im Ablauf und ungültiger Operationsaufruf.
- **A5:** Manuelle Design-Änderung + SDK-Upgrade + Release-Promotion (`promote(expected_active_digest)`) + Rollback ohne Verlust bestehender Belege.

## 3. Phasen & Verbindliche Abnahme-Gates (G0–G4)

### Phase0 · Ehrliche Basis, CI-Stabilität & Altlast-Triage

**Gate** G0

**Arbeitspakete** P0_PLAN_SPLIT P0_PG_LOAD_STABILITY P0_FOREIGN_TRIAGE P0_RELEASE_LEDGER_HARDENING

**Abnahme** 3 konsecutive Lastläufe gegen echtes PostgreSQL ohne Verbindungsabbrüche; alle Fremdtabellenzugriffe vollständig in `docs/evidence/architecture-v2/foreign-table-triage.json` triagiert; `/release/status` meldet ehrlich `Unverified` mit konkreten fehlenden Gates und weist manipulierte/veraltete Belege deterministisch ab.

### Phase1 · Der 7-Atom-Mikrokernel (`crates/kernel`)

**Gate** G1

**Arbeitspakete** P1_KERNEL_ATOMS P1_KERNEL_MIGRATIONS P1_PORT_REGISTRY_WASM P1_EMPTY_HOST_BUILD P1_KERNEL_INVARIANTS_SUITE

**Abnahme** Reiner Kernel-Build (`cargo build --no-default-features --bin veyndo-kernel`) ohne Fach-Crates besteht vollständigen Lebenszyklus einer externen Ressource gegen echtes PostgreSQL; 0 Fremdtabellenzugriffe in `crates/kernel` und `crates/host`; alle 5 Pflicht-Tests inkl. `proptest` und Crash-Recovery (A3) grün.

### Phase2 · Algebraischer Modell-Compiler & Demotion des Shops ins Userland

**Gate** G2

**Arbeitspakete** P2_ALGEBRA_COMPILER P2_IMMUTABLE_BINDING P2_STRANGLER_SHOP_DEMOTION P2_FOREIGN_ACCESS_ZERO P2_REFERENCE_COMPOSITIONS

**Abnahme** Alle 4 Referenzkompositionen (`profiles/dtc-retail`, Geräteflotte, B2B-RFQ, Holdout + Fremd-Wasm inkl. A1/A2) laufen vollständig gegen echtes PostgreSQL ohne Modellnamen im Kernel/Host; unautorisierte Fremdtabellenzugriffe workspace-weit = 0; DTC-Regressionen grün.

### Phase3 · Economic Instruction Set (EIS) & Dynamischer ActionSpace

**Gate** G3

**Arbeitspakete** P3_EIS_DISPATCHER P3_ACTIONSPACE_COMPILER P3_SDK_CLI_MCP_PROJECTION P3_CROSS_CHANNEL_RECEIPTS

**Abnahme** Alle 4 Referenzkompositionen laufen vollständig über die 14 EIS-Verben (HTTP, SDK, CLI, MCP) ohne Legacy-Endpunkte; unbekanntes Wasm-Modul automatisch in ActionSpace, SDK und MCP sichtbar; externer Agent im Kontext-Limit schließt fremdes Modell fehlerfrei ab.

### Phase4 · Entkoppelte Glass-Plattform, Handover & Produktionshärtung

**Gate** G4

**Arbeitspakete** P4_HEADLESS_AND_CONTROLLED_UI P4_TRUSTED_HOST_SHELL P4_GENERATIVE_GLASS_PIPELINE P4_PORTABLE_HANDOVER P4_PRODUCTION_HARDENING

**Abnahme** Alle 5 Adversarial-Szenarien (A1–A5) auf demselben Commit grün; vollständige Browser-E2E-Belege nach Reload für DTC + >= 2 Nicht-Shop-Modelle (inkl. Fremd-Wasm); echte PSP-Sandbox-Zertifizierung, Cold-Restore-Drill und Last-Benchmark im `ReleaseLedger` unter `docs/evidence/architecture-v3/` dokumentiert.
