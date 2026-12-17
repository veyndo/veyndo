# A01 · Modulverträge und erste Projektvorschau

17. Dezember 2026 · [Plan](../plans/agent-commerce/README.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md) · [Modulbericht](../module-contracts.md) · [Abhängigkeiten](../component-dependencies.md)

## Was der Host jetzt prüft

Die [Komponentenbeschreibung](../../components.json) ordnet jedem Modul seine Aufgabe, Schnittstellenversion, erlaubten Abhängigkeiten, Tests und den nächsten Umbau zu. Die Version `1.0.0` bezeichnet den ersten Stand dieser Schnittstelle. Quellstände und veröffentlichte Komponenten behalten ihre eigenen Versionen.

Der [Generator](../../scripts/module_contracts.py) verknüpft diesen Bestand mit den vorhandenen Prüfungen für Rust, TypeScript, SQL, Ereignisse und Operationen. Die [Strukturprüfung](../../scripts/structure.py) vergleicht den generierten [Katalog](../../src/project/catalog.json) und den Bericht mit dem Quellstand. Beim [Start](../../src/bootstrap.rs) gleicht der [Host](../../src/project.rs) den Katalog vor dem Öffnen der Datenbank mit den einkompilierten Operationen ab. Die Prüfung kontrolliert die eindeutige Zuständigkeit, Berechtigungsanforderungen, Voraussetzungen und Prüfsummen der vorhandenen Schemata. Sie erteilt keine Berechtigung.

| Erfasster Bereich | Ergebnis |
| --- | --- |
| Modulverträge | 22 Komponenten und 145 deklarierte Abhängigkeiten |
| Daten | 211 Tabellen, 56 Migrationsdateien und 72 begründete Beziehungen zu fremden Tabellen |
| Zugänge | 227 native Operationen und 502 statische Kombinationen aus HTTP Methode und Pfad |
| Ereignisse und Ports | 100 verschiedene veröffentlichte Ereignisverträge und 53 erfasste Porttypen |
| Oberflächen | 23 Studio Beiträge und 2.102 Importstellen an UI Grenzen, davon 23 zwischen der App Komponente und Erweiterungen derselben Zuständigkeit |

`python3 scripts/module_contracts.py --inspect all` gibt die Einzelbefunde aus. Rust Referenzen und Portnutzungen sind statische Näherungen. Die Frontendprüfung löst die Imports mit TypeScript auf. Der separate Connectordienst liegt außerhalb der Rust Analyse der Komponenten. Die Klassen `required`, `optional`, `projection` und `host` beschreiben die angestrebte Installation. Der laufende Server nutzt weiterhin die Vollkonfiguration.

## Die größten Abhängigkeiten

* Der Host verbindet 17 andere Komponenten. Studio hat 14 direkte Abhängigkeiten. Für die spätere Auswahl der Oberfläche sind die 23 registrierten Beiträge im Katalog einzeln aufgeführt.
* Intelligence greift direkt auf 18 fremde Tabellen zu. Die [Einträge im Bericht](../module-contracts.md#intelligence) nennen für jede Tabelle den Eigentümer und den bisherigen Zweck.
* Checkout hat zwölf direkte Abhängigkeiten. Der Entwurf stuft fünf als zwingend ein. Die übrigen sieben benötigen vor einem echten Teilbetrieb noch die Umstellung des Kaufwegs.
* Zwei Einträge waren sachlich falsch. [Payments](../../components/payments/src/store/commands.rs) liest den Warenkorb für den Tokenabgleich und leitet Änderungen über den [Auftragsport](../../components/payments/src/store/order_ledger.rs). [Studio](../../components/studio/src/store/app_previews.rs) schreibt die Vorschaufrist direkt. Beide Beschreibungen sind korrigiert. Die Datenzugriffe selbst blieben unverändert.

## Weg einer Bestellung

1. Nach `cart.create` führen `cart.replace` und `cart.quote` über den [Dispatcher](../../src/capabilities.rs) zu `set_items` und `cart_json`. `checkout.select` führt die Auswahl aus. `checkout.complete` verlangt einen Idempotenzschlüssel. Bei einem verknüpften persönlichen Agenten bleibt die Ausgabenprüfung vorgeschaltet. Diese Beispielreihenfolge ist keine weitere Liste globaler Voraussetzungen.
2. Die [Storefront](../../components/checkout/ui/storefront/checkout/checkout-order.ts) sendet im regulären Kaufweg Revision, Betrag, Kontext und Idempotenzschlüssel an `POST /store-api/checkout/order`. Der [Handler](../../src/cart_routes.rs) und der reguläre Abschluss per Operation rufen [denselben Einstieg](../../src/order_checkout.rs) auf. Bei einem unabhängigen Checkout prüft der Browser die Bestätigung separat.
3. [Preisprüfung](../../components/checkout/src/service/purchase/price.rs) und [Abschluss](../../components/checkout/src/service/purchase/commit.rs) benutzen heute noch die Bestandslogik. Eine spätere Aufteilung nach Leistung muss die bestehende Absicherung des Warenkaufs erhalten.

## Prüfnachweis A01

* [x] `python3 scripts/structure.py` prüft Besitz, zulässige Zugriffe und Vertragsdrift. `node frontend/tests/architecture.mjs` testet die Frontendgrenzen. Die Negativkontrollen weisen verbotene Zugriffe und fehlerhafte Deklarationen zurück.
* [x] `python3 scripts/testing/component_mirrors_check.py` prüft alle 19 separat baubaren Komponenten einschließlich der Versionsnachweise. Für 19 Ports fehlt im jeweiligen Spiegel noch ein eigener Testadapter.
* [x] `cargo test --locked --workspace` ergab 1.439 bestandene Tests und vier vom Projekt als ignoriert markierte Fälle. Darunter sind zwei Datenbanktests, der externe Stripe Test und ein Beispiel in der Dokumentation. Die 158 Tests des Hosts sind in der Gesamtzahl enthalten.
* [x] `cargo fmt --all --check` und `cargo clippy --locked --workspace --all-targets -- -D warnings -W clippy::too_many_lines` liefen erfolgreich.
* [x] `python3 scripts/testing/operation_contracts.py --check`, `python3 scripts/event_contracts.py` und `python3 scripts/testing/workspace_boundaries.py` prüfen die kompilierte Schnittstelle und die Modulgrenzen.
* [x] `python3 scripts/formal.py --check` verglich die 74 bestehenden Regeln in 229.207 Fällen ohne Abweichung. `python3 scripts/formal/mutations.py` verwarf 218 absichtlich veränderte Regeln. Der neue Katalog und die Projektvorschau sind im Prüfregister als `unproved` geführt.

Die lokale Prüfung umfasst keine laufende PostgreSQL Instanz und keine Abnahme eines veränderten Modulsatzes im produktiven Betrieb. Die Freigabe der gesamten Phase A ist offen.

## Teilstand A02 und A03 bei Abschluss von A01

Der [aktuelle Prüfnachweis A02 und A03](modular-commerce-a02-a03.md) beschreibt den inzwischen erweiterten Stand.

* [x] Die [native Vorschau](../../crates/host/src/plan.rs) wählt vorhandene Anbieter anhand von ID und Version, löst zwingende Abhängigkeiten auf und bildet eine Prüfsumme über den aufgelösten Stand. Eine ungültige Auswahl endet vor der Nutzung einer Datenbank.
* [x] Die [ausführbaren Beispiele](../plans/agent-commerce/examples) und die [Prüfung des kompilierten Hosts](../../scripts/testing/project_profiles.py) vergleichen alle neun Kombinationen in beiden Richtungen. Vier ungültige Aufrufe scheitern wie vorgesehen.
* [ ] Vollständige Ergebnisverträge und Aufgaben für jede Operation ergänzen. Ein explizites Ausgabeschema ist aktuell für eine von 227 Operationen exportiert.
* [ ] Installierte Apps, externe Anbieter, gespeicherte Projektstände, Freigaben sowie den tatsächlichen Betriebszustand je Umgebung anbinden.
* [ ] Den freigegebenen Stand bei Aufrufen, Hintergrundarbeit und Oberflächen durchsetzen. Derzeit werden weder Module aktiviert noch Rechte oder Daten verändert.

## Beispiele ausführen

```sh
cargo build --locked --bin veyndo
target/debug/veyndo --module-contracts
examples=docs/plans/agent-commerce/examples
target/debug/veyndo --project-plan "$examples/account.json"
target/debug/veyndo --project-plan "$examples/purchase.json" "$examples/account.json"
target/debug/veyndo --project-plan "$examples/physical.json" "$examples/purchase.json"
```

Das erste Argument ist der gewünschte Stand. Der optionale zweite Stand wird mit demselben kompilierten Katalog aufgelöst. Die Ausgabe enthält das vorgeschlagene `lock`, `lockSha256`, hinzugekommene und entfallene Beiträge, fehlende Voraussetzungen und fehlende Ergebnisverträge. Ein entfallener Tabellenbesitz löst keine Löschung aus. Migrationsdateien sind ein Inventar. Ob eine Datenbank sie noch benötigt, muss später die Installation prüfen.

| Gewünschter Stand | Aufgelöste Module | Operationen mit vorhandenen Voraussetzungen | Beobachtung |
| --- | ---: | ---: | --- |
| Konto | 4 | 24 | `account.orders` bleibt verfügbar. Für `account.reorder` fehlt `cart.create`. |
| Konto und Kauf | 7 | 54 | Checkout, Aufträge und Preisberechnung kommen hinzu. Die Nachbestellung hat ihre Voraussetzung. |
| Konto und Warenkauf | 11 | 90 | Katalog, Bestand, Zahlungen und Versand kommen zusätzlich hinzu. |

Die Zahlen beschreiben die strukturelle Auswahl. Eine konkrete Person kann je nach Mandant, Rolle, Freigabe und Betriebszustand weniger Operationen ausführen.
