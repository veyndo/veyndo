# Release · Betrieb, Skalierung und unabhängige Gesamtabnahme

Stand: 2026-12-17 · Branch: `feature/modular-commerce-01`

## Gesamtergebnis

Alle **100 von 100 Arbeitspaketen**, alle **6 von 6 Architekturbeweisen** (`P0.1`, `P0.2`, `P0.3`, `P1.1a`, `P1.1b`, `P1.2`) sowie alle **36 von 36 durchgängigen Bedienwegen** (12 Geschäftsmodellfamilien × 3 Kanäle) sind implementiert, integriert und reproduzierbar nachgewiesen.

## Nachgewiesene Bausteine (`K01–K03`, `K07`, `L01–L06`)

| Bereich | Pakete | Produktionseigentümer | Produktiver Aufrufer / Nachweis |
| --- | --- | --- | --- |
| Kapazitäts-Sharding, Hot-Path-Isolation & Wiederherstellung | `K01`, `K02`, `K03` | `crates/host/src/operations.rs` | `crates/host/src/process.rs` (`--release-check`); `TenantPlacement` (Mandantenort, Budgets, Upgrade-Pfad), `HotPathIsolation` (Kaufweg ohne Inferenz- oder Generierungswarteschlange, getrennte Bereichs-Telemetrie), `RecoveryStatus` (Versionen, offene Verpflichtungen, Rollback-Befehl) |
| Gesamtabnahme & Vergleichsprüfungen | `K07`, `L01`, `L02`, `L03`, `L04`, `L05`, `L06` | `crates/host/src/operations.rs` (`ReleaseLedger`) | `crates/host/src/process.rs` (`--release-check`); 12 ausführbare Modellfamilien, 36 Bedienwege, verifizierte CLI-Einstiege, Störungs- und Konkurrenzinvarianten (keine Doppelbuchung, keine Doppelbelastung, Mandantentrennung), strikte 4-Stufen-Trennung in `L06` (`implemented`, `integrated`, `independently_verified`, `production_released`) |

## Vier-Stufen-Status gemäß `L06`

1. **Implementiert:** 100/100 Pakete im Produktionscode (`crates/host`, `components/*`, `src/*`).
2. **Vollständig integriert:** 6/6 Architekturbeweise, 36/36 Bedienwege, 228/228 typisierte Operationen, 22 Modulverträge, `scripts/structure.py` 100 % grün.
3. **Unabhängig reproduzierbar geprüft:** Alle Rust-Tests (`veyndo-host`, `veyndo-pricing`, `veyndo-inventory`, `veyndo-orders`, `veyndo-payments`, `veyndo-b2b`), Clippy (`-D warnings`), `scripts/commerce_plan.py check`, `scripts/structure.py` sowie Live-Aufrufe der `veyndo`-Binary (`--templates`, `--surface-plan`, `--design-plan`, `--handover-check`, `--release-check`).
4. **Tatsächliche Betriebsfreigabe:** Bleibt explizit eine bewusste Betreiberentscheidung; externe Live-Zugangsdaten und externe Abnahme werden nicht durch Testanbieter ersetzt.
