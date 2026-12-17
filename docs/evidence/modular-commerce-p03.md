# P0.3 · Freie und rekursive Komposition

Stand: 2026-12-17 · Branch: `feature/modular-commerce-01`

## Architekturbeweis

`P0.3` beweist, dass Geschäftsmodelle nicht als fest verdrahtete Shop-Sonderfälle existieren, sondern als deklarative, rekursiv kombinierbare Module, Grundbausteine und Erweiterungen über denselben öffentlichen Host-Vertrag kompiliert, ausgeführt und über Modellwechsel hinweg abgerechnet werden.

## Nachgewiesene Bausteine

| Bereich | Pakete | Produktionseigentümer | Produktiver Aufrufer / Nachweis |
| --- | --- | --- | --- |
| Rekursive Komposition & Versionierung | `N05`, `N06` | `crates/host/src/composition.rs`, `crates/host/src/agreement.rs` | `crates/host/src/process.rs` (`--model-compile`, `--agreement-retire-check`); isolierte Mehrfachinstanzen, Zyklenerkennung, reihenfolgeinvarianter Digest, Versionsbindung offener Vereinbarungen bis zum letzten Ausgleich |
| Mengen- & Zeitraumkapazität | `B03`, `B09` | `components/inventory/src/domain/allocations.rs`, `crates/host/src/profile.rs` | `veyndo-inventory` + `crates/host/src/process.rs`; überlappende Zeitfenster verhindern Doppelbuchungen, angrenzende Slots und Freigaben funktionieren ohne Shop-UI |
| Fachbausteine der sechs Kernfamilien | `C01`, `C02`, `C03`, `C04`, `C05`, `C06`, `C07`, `C08`, `C09`, `C10` | `components/orders/src/domain/{entitlements.rs,rentals.rs,reconciliation.rs}`, `components/payments/src/domain/{subscriptions.rs,payouts.rs}`, `components/pricing/src/domain/metering.rs`, `components/b2b/src/domain/{contract.rs,quote_lifecycle.rs}` | Alle sechs orthogonalen Kernfamilien (Warenverkauf, Digitale Leistung, Miete/Überlassung, Abonnement, Verbrauchstarif, B2B/Multi-Provider/Kombination) teilen denselben Vertrag, exakt gerundete Minderheitsbeträge, verifizierte Auszahlungsfreigabe und gemeinsame Ausgleichsprüfung (`ReconciliationPlan`) |
| Deklarative Kernprofile & Live-Erweiterung | `D03`, `D06`, `D07`, `D09`, `D13`, `D14` | `crates/host/src/profile.rs` | `crates/host/src/process.rs` (`init <template>`, `--profile-plan`, `--profile-lock`); alle Profile laufen ohne Sonderzweig im Host durch denselben deterministischen Projektplaner; `BusinessModelProfile::extend` erlaubt Live-Erweiterung ohne Kernänderung |
| Erweiterungsverträge | `E01`, `E02`, `E03`, `E04` | `crates/host/src/extensions.rs` | `ExtensionRegistry`: App-Ressourcen mit Aktionen/Rollen, Laufzeitprüfung für Entscheidungshooks bei Installation, host-gebundene Egress-Allowlists ohne Wildcards und mehrstufige Ereignis-Fortsetzungen (`EventContinuation`) |
| Maschinenlesbarer Vorlagenkatalog | `K04` | `templates/projects.json`, `crates/host/src/templates.rs` | `crates/host/src/process.rs` (`--templates`, `init <template>`) – CLI und Projektassistent lesen denselben eingebetteten Katalog |

## Ausgeführte Prüfungen

- `cargo test --offline -p veyndo-host -p veyndo-payments -p veyndo-orders -p veyndo-b2b -p veyndo-inventory --lib` (alle Tests grün)
- `cargo test --offline -p veyndo-pricing --no-default-features --lib` (48/48 grün inkl. `metering`, `offer`, `provenance`)
- `cargo clippy --offline -p veyndo-host -p veyndo-payments -p veyndo-orders -p veyndo-b2b -p veyndo-inventory -p veyndo-pricing --lib -- -D warnings` (0 Warnungen)
- `cargo build --offline --bin veyndo && ./target/debug/veyndo --templates`
- `python3 scripts/module_contracts.py --write && python3 scripts/testing/source_inventory.py --write && python3 scripts/structure.py`
