# ADR-001: Atomarer Ökonomie-Mikrokernel & Agentische Anwendungen (V2 -> V3)

Status: Accepted (2026-12-18)  
Branch: `feature/modular-commerce-01`  
Ausgangsbasis: Commit `f78ede2ebb684327d9949e573c3cb7772628d2ba`

## Kontext

Die V2-Arbeit (P00–P10) auf `feature/modular-commerce-01` bewies Wasmtime/WIT-Isolation, deterministische Locks, RLS-Mandantentrennung und signierte Vorschauen, offenbarte jedoch drei strukturelle Engpässe:

1. Top-Down-Zerlegung konserviert den Shop-Monolithen (220 mandantenbezogene Tabellen, 246 Operationen, 58 direkte Fremdtabellenzugriffe).
2. Manuelle Profil-Matrizen ersetzen keine formale Algebra ohne Sonderpfade.
3. Layer-2-Programme (autonome CRO-Experimente ex-P08 und Markt-Benchmark/Piloten ex-P10) waren linear mit dem Kernbau verknüpft.

## Verbindliche Entscheidung

1. **Kern-Axiom:** Shop, Warenkorb, Checkout, Bestellung, Abo und Mietvertrag sind keine Kernel-Konzepte, sondern deklarative Userland-Projektionen über genau **7 irreduziblen ökonomischen Atomen**:
   1. Principal & Mandate
   2. Scarcity & Allocation
   3. Valuation & Policy
   4. Binding (`OfferVersion` -> `Quote` -> `Agreement` / `Amendment`)
   5. Obligation DAG
   6. Conserved Ledger (Multi-Asset doppelte Buchführung, $\sum \text{Debit} - \sum \text{Credit} = 0$)
   7. Effect & Attestation (Outbox mit `Unknown`/Reconciliation-Pfad außerhalb der DB-Transaktion)
2. **4-Ring-Schichtenmodell:**
   - **Ring 0:** Empty Host & 7-Atom-Kernel (`crates/kernel`, `crates/host`), einzige Schreibautorität für ökonomische Wahrheit (~16–18 Kernel-Tabellen). Null Kenntnis von Shop, Produkt, Warenkorb oder Branche.
   - **Ring 1:** Pure Evaluators (Rust nativ oder Wasm/WIT), Effect Adapters & Model Packs (`profiles/dtc-retail`, etc.).
   - **Ring 2:** Economic Instruction Set (**EIS v1**, genau **14** universelle Kernel-Verben) & deterministischer **ActionSpace** mit einheitlichem `OperationReceipt` über HTTP, SDK, CLI und MCP.
   - **Ring 3:** Glass Layer (`@veyndo/headless`, Controlled Workspace Renderer, isoliertes Free Generative Glass mit signiertem `ExperienceArtifact`) & unveränderliche Trusted Host Shell.
3. **Strangler statt Wrapper:** Alle Fremdtabellenzugriffe werden in Phase 0 triagiert (A = Kernel-Absorption, B = rebuildbare Read-Projektion, C = Entfernung) und bis Gate G2 auf 0 unautorisierte Zugriffe abgebaut.
4. **Scope-Trennung:** Autonome CRO-Optimierung (Layer 2A) und 90-Agenten-Benchmark/Pilotprogramm (Layer 2B) starten erst nach grünem Gate G4.

## Konsequenzen

- Die frühere 100%-Abnahme auf V2 wird zurückgezogen (`0 von 5 Phasen abgenommen`).
- Änderungen an den 7 Kernel-Atomen, den 14 EIS-Verben oder den Lock-Digest-Regeln erfordern eine ADR unter `docs/adr/`.
- Jedes Gate (G0–G4) benötigt einen commit-gebundenen `ReleaseLedger`-Nachweis gegen echtes PostgreSQL unter `docs/evidence/architecture-v3/` und eine unabhängige Gegenprüfung.
