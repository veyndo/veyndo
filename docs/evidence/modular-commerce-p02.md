# P0.2 · Fähigkeiten einzeln installieren und im Shop kombinieren

Stand 17. Dezember 2026 · [Gesamtplan](../plans/agent-commerce/README.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md)

## N04 · Einen Baustein unabhängig verwenden

- [x] Ein Entwickler kann ein leeres Projekt anlegen, eine reale Funktion auswählen, sie ausführen, eine zweite dazunehmen und beide wieder entfernen. Der leere Stand ist danach bytegleich.
- [x] Der reine Build verwendet die Preisberechnung und Rabattverteilung des produktiven Checkouts. Er hat weder SQL-Treiber noch Abhängigkeiten zum Shop oder der Serveranwendung.
- [x] Der gleiche Stand ist im vollständigen Build ausführbar. Ein geänderter Anbieter, ein fehlender Anbieter und eine nachträglich veränderte Auswahl werden vor dem Aufruf abgewiesen. Das gilt auch bei neu berechneter Prüfsumme.
- [x] Ein fremdes Rust-Programm kann eigene typisierte Funktionen beim [Host](../../crates/host/src/local.rs) registrieren und mit `plan::freeze` und `Registry::install` an die Auswahl binden. Der [Vertragstest](../../crates/host/src/local/tests.rs) verwendet einen unabhängigen Anbieter.
- [x] Die [Regionsprüfung](../../crates/modules/src/region.rs) ist unabhängig von der Preisberechnung installierbar. Der [Prozesstest](../../scripts/testing/host_process.py) prüft 560 Fälle jeweils mit dem eigenständigen Programm und dem Serverprogramm. Sie decken alle 250 Katalogeinträge, die 57 hinterlegten Regionen und ungültige Zuordnungen ab.

### Lokale Verwendung

Das Beispiel benötigt keine Zugangsdaten. Im Repository ausführen.

```sh
cargo build --locked -p veyndo-modules
v="$PWD/target/debug/veyndo-modules"
(
  set -e
  cd "$(mktemp -d)"
  "$v" init empty
  "$v" add pricing.quantity
  "$v" --project-lock veyndo.json > project.lock.json
  "$v" --project-tools project.lock.json
  printf '%s\n' '{"unitMinor":1190,"quantity":3,"scale":2,"taxBps":1900}' |
    "$v" --project-run project.lock.json pricing.quantity
  "$v" add pricing.allocate
  printf '%s\n' '{"totalsMinor":[100,200],"discountMinor":30}' | "$v" call pricing.allocate
  "$v" remove pricing.quantity pricing.allocate
  "$v" add geography.validate_region
  printf '%s\n' '{"country":"US","region":"US-CA"}' | "$v" call geography.validate_region
  "$v" remove geography.validate_region
  "$v" --project-plan veyndo.json project.lock.json
)
```

Der erste Aufruf liefert `totalMinor=3570`, `taxMinor=570` und `scale=2`. Der zweite gibt die neuen Positionssummen `[90,180]` aus. Die [Adapter](../../crates/modules/src/lib.rs) rufen dieselben Funktionen auf wie [Warenkorb](../../components/checkout/src/domain/cart_quote.rs) und [Rabattverteilung](../../components/checkout/src/service/app_adjustments.rs).

Die dritte Funktion prüft, ob die Region zum Land gehört. Sie verwendet denselben [Länderkatalog und dieselben Regeln](../../crates/geography/src/lib.rs) wie die Adressprüfung im Shop. Für `US-CA` in `US` ergibt sich `{"valid":true}`. Der lokale Aufruf kennt nur den mitgelieferten Katalog. Im Shop gelten zusätzlich die Definitionen des Mandanten. Versandverfügbarkeit und Postanschriften werden dadurch nicht geprüft.

`add` und `remove` ändern die expliziten Wurzeln atomar nach erfolgreicher Auflösung. `dev` und `call` lesen die Projektdatei neu. Ein bereits ausgegebener Lock beschreibt weiter den alten Stand. Er wird erst durch erneute Auflösung ersetzt. Bei einem rein lokalen Projekt verarbeitet `dev` oder `--serve-project LOCK` pro Zeile ein JSON-Objekt mit `name` und `input`, bis die Eingabe endet. Eingaben sind auf 1 MiB pro Aufruf begrenzt. Ein ungültiger Einzelaufruf weitet die Auswahl nicht aus.

Die Funktionen sind einkompilierter, vertrauenswürdiger Rust-Code. Eine Projektdatei lädt keinen fremden Code. Die lokale Registrierung isoliert keinen unzuverlässigen Anbieter. Der Standardbuild enthält alle drei lokalen Funktionen. Der projektspezifische Build enthält nur die ausgewählten Adapter. Mandantenoperationen und ihre Rechte bleiben im authentifizierten Serverregister.

### A04 · Projektspezifisches Programm bauen

Auf macOS und Linux erzeugt der folgende Aufruf ein neues Verzeichnis mit Programm und Sperrdatei. Als Eingabe dient die Projektdatei aus dem Beispiel nach dem ersten `add`.

```sh
python3 scripts/build_project.py veyndo.json dist-local
dist-local/veyndo --project-tools dist-local/project.lock.json
python3 scripts/testing/project_build.py
```

Der vorhandene Projektcompiler löst die Anforderungen auf. Die Namen der aufgelösten lokalen Anbieter wählen die gleichnamigen Cargo-Features. Vor der Ausgabe prüft das neue Programm seine Sperrdatei und der Build vergleicht den vollständigen Katalog mit der Auswahl. Ein unbekanntes Modul bricht den Build ab. Für eine Erweiterung benötigt man einen neuen Build.

Der Test baut und startet alle acht Kombinationen der drei Funktionen. Die Regionsprüfung allein benötigt weder Preisberechnung, Shop, Versand noch SQL-Treiber. Alle sieben kleineren Programme weisen den Lock mit allen drei Funktionen zurück. Der Hash der Regionsprüfung schließt die Katalogdaten ein. Nach der Änderung der Quellen müssen bisherige Sperrdateien mit den betroffenen Anbietern aus der Projektdatei neu erzeugt und geprüft werden.

Dieser Nachweis betrifft die lokalen Funktionen. Der Server benötigt weiterhin seinen eigenen Build.

### Messung reproduzieren

```sh
export CARGO_PROFILE_DEV_DEBUG=0
small=$(mktemp -d)
CARGO_TARGET_DIR="$small" cargo build --locked -p veyndo-host -p veyndo-modules
cargo tree --locked -p veyndo-modules --edges normal
cargo build --locked --workspace --bins
python3 scripts/testing/project_footprint.py --small-bin "$small/debug"
python3 scripts/testing/host_process.py
python3 scripts/testing/workspace_boundaries.py
```

Für den Vergleich mit dem vollständigen Server beim [Messprogramm](../../scripts/testing/project_footprint.py) `--with-commerce` hinzufügen. Dies setzt eine konfigurierte, migrierte Testdatenbank voraus. Ein einzelner lokaler Lauf auf macOS mit Debug-Build ohne Debugsymbole ergab folgende Werte. Der Speicherwert ist der vom Betriebssystem gemeldete Höchstwert des Kindprozesses einschließlich Beendigung. Das Startziel unterscheidet sich nach Prozessart. Diese Werte sind keine Leistungszusage.

| Auswahl | Programm in Bytes | Start bis zur ersten Antwort | Max. RSS in KiB | Migrationsdateien | Tabellen | Aktionen im Lock |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Leer | 8.841.504 | 15,97 ms HTTP | 5.008 | 0 | 0 | 0 |
| Eine Funktion | 9.357.424 | 4,50 ms lokal | 4.384 | 0 | 0 | 1 |
| Beide Funktionen | 9.357.424 | 4,85 ms lokal | 4.400 | 0 | 0 | 2 |
| Vollprofil | 320.801.152 | 130,79 ms HTTP | 52.688 | 56 | 211 | 228 Serveraktionen und 2 lokale Funktionen |

Diese historische Messung stammt aus der Zeit vor dem Umbau der Beschaffung und vor der dritten lokalen Funktion. Die Größe des vollständigen Programms kann sich mit jeder Änderung verschieben. Die Migrationsdateien und Tabellen sind die im Projektstand aufgeführten Beiträge. Der Server startete gegen eine bereits migrierte Datenbank. Die lokalen Programme haben keine Datenbankverbindung geöffnet.

## A04 · Modulauswahl im laufenden Prozess

- [x] `veyndo init commerce` und `veyndo remove procurement.approval pos.register` führen über denselben Compiler zu einem installierbaren Projekt. Die beiden Module lassen sich auch einzeln abwählen. Der bisherige Start ohne Argumente behält den vollständigen Umfang.
- [x] [Prozessauswahl](../../src/project/runtime.rs) begrenzt auch ungenannte und neu angelegte Mandanten. Ein widersprechender Mandantenstand scheitert vor dem Datenbankstart. Vor der ersten Anfrage prüft der Server für die betroffenen Shops bestehende Firmen und Kassen. Schon eine bestehende Firma oder Kasse verhindert die Deaktivierung.
- [x] Ausgeschlossene Router werden im Prozess gar nicht eingebunden. Für verschiedene Mandanten im selben Prozess bleiben die Zugriffskontrollen aktiv. HTTP, MCP, UCP, Studio-Rechte, Ereignisauswahl und Shopoptionen berücksichtigen die Auswahl.
- [x] `veyndo --project-check project.lock.json --runtime` zeigt nach der Vertragsprüfung, ob das Programm die Auswahl unterstützt. Die Ausgabe nennt fehlende Fähigkeiten in `missingCapabilities`. Der [Prozesstest](../../scripts/testing/host_process.py) installiert genau diese Auswahl nach und prüft das Ergebnis. `requiresApplicationChecks` kennzeichnet die weiterhin notwendigen Prüfungen in der Zielumgebung, etwa Datenbestand und laufende Verpflichtungen.
- [ ] Die übrigen 20 Servermodule einzeln entkoppeln. Die Migrationen und Hintergrunddienste müssen noch vollständig aus der Auswahl entstehen.

### B2B und Kasse unabhängig bauen

Der [Projektbuild](../../scripts/build_project.py) löst die Auswahl mit dem Standardprogramm auf und baut den Server mit den ausgewählten Cargo-Features. Er vergleicht den ausführbaren Katalog mit dem Projekt und prüft die Sperrdatei vor der Ausgabe. Fehlt eines der übrigen 20 Servermodule, bricht der Build ab.

| Projekt | Entfernte Fähigkeiten | Native Module | Operationen | HTTP-Routen mit Methode | Studio-Erweiterungen |
| --- | --- | ---: | ---: | ---: | ---: |
| full | keine | 22 | 228 | 502 | 23 |
| wholesale | `pos.register` | 21 | 208 | 500 | 22 |
| retail | `procurement.approval` | 21 | 196 | 497 | 22 |
| plain | beide | 20 | 176 | 495 | 21 |

Die Zahlen stammen aus dem Modulkatalog. Die zwei UCP-Routen für Verhandlungen gehören beim Installieren zur Beschaffung. Ihr bisheriger SDK-Namensraum bleibt erhalten. Der Build ohne B2B bindet das Paket `veyndo-b2b` auch indirekt nicht ein. Die [Leseprüfungen](../../components/b2b/src/store/references.rs) bleiben im Server, um vorhandene Firmen sowie Verwendungen von Währungen und Versand- oder Zahlungsarten zu erkennen. Neue Installationen ohne B2B verwenden die unter A06 beschriebene reduzierte Datenbankstruktur.

Das Buildskript erkennt optionale Komponenten an den gleichnamigen Cargo-Features, die ihre Paketabhängigkeit aktivieren. Der [Webbuild](../../frontend/scripts/project-build.mjs) liest die Studio-Erweiterungen aus derselben Sperrdatei wie der Server und prüft das Ergebnis in den tatsächlich erzeugten JavaScript-Dateien. Ohne B2B entfallen die Beschaffungsansicht im Studio, die B2B-Einstellungen, der Firmeneinkauf im Kundenkonto und die Freigabe im Checkout. Ohne Kasse entfällt die Kassenansicht. Gemeinsame Stile, Übersetzungen und API-Typen können weiterhin Einträge für diese Funktionen enthalten.

Das Paket enthält neben dem Programm und der Sperrdatei die Webdateien unter `frontend/dist` sowie `ui.json`. Der [Server](../../src/project/web.rs) ermittelt diese Dateien relativ zur ausführbaren Datei. Vor dem Datenbankzugriff vergleicht er Projektdigest, Studio-Auswahl und SHA-256-Prüfsummen aller Dateien einschließlich der komprimierten Varianten. Damit erkennt er vertauschte oder unvollständige Dateien beim Start. Das Manifest ist unsigniert. Eine gemeinsame Änderung von Manifest und Dateien kann die Prüfung umgehen.

```sh
npm ci --prefix frontend
cargo build --locked -p veyndo --bin veyndo
root="$PWD"
project="$(mktemp -d)"
(
  cd "$project"
  "$root/target/debug/veyndo" init commerce
  "$root/target/debug/veyndo" remove procurement.approval pos.register
)
python3 scripts/build_project.py --server "$project/veyndo.json" "$project/server"
"$project/server/veyndo" --project-check "$project/server/project.lock.json" --runtime
```

Der [Integrationstest](../../scripts/project_runtime.py) prüft jedes reduzierte Programm mit seiner eigenen Sperrdatei und dem Standardprogramm. Für PostgreSQL startet `python3 scripts/verify_integration.py --native-profile plain` den Build und Test in einer eigenen temporären Datenbank. Die Varianten `retail`, `wholesale` und `full` verwenden denselben Ablauf. Drei Gegenproben verändern in einer Paketkopie jeweils nur den Projektdigest, die Liste der Studio-Erweiterungen oder die Startseite. Das Original muss aus einem anderen Arbeitsverzeichnis seine eigene Startseite und die referenzierten Dateien über HTTP bytegenau ausliefern. Diese Tests akzeptieren keine vorhandene Datenbank.

- Alle vier Pakete bestanden mit PGlite die HTTP-Prüfung, die drei Gegenproben und die Bestelltests. Beim erneuten Start des Vollprofils meldete PGlite beim Lesen des Demo-Status einen fehlenden PostgreSQL-Portalnamen. Der Wiederholungslauf auf einer neuen Datenbank bestand. Die Ursache bleibt offen. Der GitHub-Workflow prüft alle vier Varianten in eigenen PostgreSQL-Datenbanken.
- Lokal mit PGlite geprüft wurden Kundenbestellungen, Stornierungen mit Bestandsausgleich, manuelle Bestellungen mit Wiederholung und Wechsel zwischen vier Mandantenprofilen. Ohne B2B werden Lesen und Änderung eines gespeicherten Firmenwarenkorbs abgewiesen. Die Revision bleibt unverändert. Eine bestehende Firma verhindert den Start ohne Beschaffung mit und ohne Sperrdatei. Dasselbe gilt für vorhandene Kassen im Build ohne Kassenmodul.
- Beim Wechsel zwischen `plain` und dem Vollprofil gab es mit PGlite zwei Datenbankfehler beim Neustart. Die Wiederholungen mit der HTTP-Rolle und anschließend mit allen Diensten bestanden. Die Ursache ist offen.
- Im Vollprofil bestanden `b2b_ucp` und `app_core_extensions` mit PGlite. Der separate Kassentest des Vollservers blieb beim vorherigen Stand bei der Kundenzuordnung mit HTTP 503 stehen. Die PostgreSQL-Abnahme steht aus.

## A05 · Optionale Entscheidungen über Schnittstellen

- [x] Apps prüfen Firmen und Einheiten über `Directory` im Mandanten der laufenden Transaktion. Bei einer Warenkorbänderung wird die vorhandene Prüfung des Checkouts benutzt. Studio führt Kopie, Vergleich und Veröffentlichung der Beschaffungskonfiguration über `ReleaseHost` aus. Weder Studio noch Apps benötigen das B2B-Paket im eigenen Build.
- [x] Checkout, Aufträge und Marketing lassen sich ohne direkte oder transitive Abhängigkeit des Checkouts zu B2B bauen. [Modulverträge](../../scripts/module_contracts.py) unterscheiden eine direkte Abhängigkeit von einem durch den Host bereitgestellten Port. [Cargo-Prüfungen](../../scripts/testing/workspace_boundaries.py) prüfen auch den aufgelösten Abhängigkeitsbaum.
- [x] Die [Anbindung](../../src/ports/procurement.rs) hält die vorhandene Reihenfolge der Sperren ein. Prüfung, Budgetbuchung und Verbrauch des Angebots verwenden die Verbindung der Bestellung. Bei einer Stornierung gibt der Eigentümer das Budget im selben Vorgang frei. Ein Firmenwarenkorb ohne Anbieter wird abgewiesen. Ein gewöhnlicher Warenkorb benötigt diese Prüfung nicht. Die Kundenanmeldung bleibt separat verfügbar.
- [x] [Checkout](../../components/checkout/src/ports/fulfilment.rs), Auftragsverwaltung und Zahlungsdienst binden den Bestand über getrennte Schnittstellen an [denselben Anbieter](../../src/ports/inventory.rs). Vorprüfung, gesperrte Prüfung und Buchung verwenden dieselbe Positionsliste. Storno, Zahlungsabbruch und Verlängerung verwenden die Verbindung des jeweiligen Geschäftsvorgangs. Die Shopkonfiguration benötigt nur die Datentypen der Bestandsverwaltung. Der aufgelöste Checkout-Build enthält ihren Dienst nicht mehr.
- [x] [Aktionen und Downloads](../../src/ports/checkout.rs) werden an die Preisermittlung und die Bestellung gebunden. Ein eingelöster Code ohne Anbieter blockiert den Vorgang. Ein Anbieterwechsel zwischen Prüfung und Schreiben ist in dieser Transaktion ausgeschlossen.
- [x] Der [Betriebstest](../../scripts/project_runtime.py) prüft in vier Prozesskonfigurationen und vier Mandanten die einmalige Bestandsbuchung bei Wiederholung und die Freigabe bei Stornierung. `scripts/checkout_review.py`, `scripts/marketing_accounts.py` und `scripts/payments.py` prüfen zusätzlich Preisbindung, Rabatte, Zahlungsabbruch und Wiederanlauf mit lokalen Testanbietern.
- [x] Der Checkout lässt sich ohne direkte und transitive Abhängigkeit zu `veyndo-payments` bauen. Der [Zahlungsadapter](../../src/ports/purchase_payments.rs) prüft Methoden, Rücksprungadresse, Finanzierung, Risiko und Agentenkäufe in der bestehenden Transaktion. Ohne Adapter sperrt der Checkout externe Methoden, Finanzierungsdaten und Agentenkäufe. Der vollständige Server stellt den Adapter weiterhin bereit.
- [x] 48 Checkout-Tests, der lokale Zahlungsablauf mit Wiederholung, Erstattung und Storno sowie vier Prozessstarts und vier Mandantenprofile bestanden. Für diese lokalen HTTP-Prüfungen lief PGlite ohne Benachrichtigungsdienst. Die Nebenläufigkeit auf getrennten Datenbankverbindungen prüft die PostgreSQL-Suite.
- [x] Über den [gemeinsamen Adapter für Kundenkonten](../../src/ports/accounts.rs) erhalten Checkout und Auftragsverwaltung jeweils nur die benötigten Kundendaten. Die bestehenden SQL-Abfragen und Sperren bleiben beim Kundenmodul. Die isolierten Builds von Checkout, Auftragsverwaltung und Zahlungsdienst enthalten auch indirekt kein Kundenmodul. Der Server benötigt es weiterhin.
- [x] Der isolierte Checkout enthält auch indirekt kein Marketingmodul. Der [Adapter für Verkaufskanäle und Regeln](../../src/ports/checkout_policy.rs) prüft die Sichtbarkeit von Produkten, den Verkaufskanal und die Bedingungen für Steuern. Die Sperren bleiben in der Transaktion des Aufrufers. Ohne Anbieter werden Vorgänge abgewiesen, die diese Prüfungen brauchen. Der vollständige Server verwendet weiterhin das Marketingmodul.
- [x] Die HTTP-Tests `channel_management`, `international_commerce` und `storefront_listing` liefen mit PGlite. Private Kanäle bleiben für Fremde gesperrt. Eine Änderung der Steuerregel wirkt auf neue Preise, der gespeicherte Auftrag behält den bestätigten Preis.
- [x] Der Checkout erhält Liefertermine über `DeliveryCalendar`, die Auftragsverwaltung teilt Pakete über `ParcelAllocation` auf und die App-Plattform bucht über `CarrierBooking`. Die [Adapter](../../src/ports/shipping.rs) verwenden die bisherige Verbindung oder das bereits gesperrte Paket. Bei einer Löschung prüft `SettingsGuards` die Verwendungen der jeweiligen Versand- oder Zahlungsart. Keiner dieser vier Aufrufer benötigt das Versandmodul in seinem eigenen Build. Der Vollserver benötigt es weiterhin.
- [x] `settings_scopes` prüft, dass der Server eine verwendete Versandart und die Zahlungsart einer bestehenden Bestellung nicht löschen lässt. Beim abgewiesenen Austausch der Zahlungsart bleibt die Revision gleich. `shipment_workflows` prüft unter anderem die Aufteilung eines Pakets bei wiederholten Anfragen und den unveränderten Preis. Beide Prüfungen liefen mit PGlite.
- [x] `shipping_contract` hat mit einem lokalen Testdienst auch den Neustart bei unklarem Buchungsergebnis geprüft. Das Paket blieb für eine zweite Buchung, Aufteilung und Auslieferung gesperrt. Der Test hat keine echte Sendung beauftragt.
- [x] Die [Build-Prüfung](../../scripts/testing/workspace_boundaries.py) liest die in `components.json` deklarierten Schnittstellen und überprüft die tatsächlich aufgelösten Cargo-Abhängigkeiten. Sie weist auch indirekt eingebundene Dienste ab. Die Bestandsverwaltung darf weiterhin ihre Konfiguration ohne Dienst bereitstellen.
- [x] Die Tests `customer_accounts`, `merchant_operations`, `admin_creation`, `checkout_review`, `marketing_accounts` und `order_projections` liefen mit isolierten PGlite-Datenbanken. Ein Konto mit derselben E-Mail-Adresse wie eine alte Gastbestellung erhält weder den Auftrag noch den Download oder die Rechnung. Das ursprüngliche Warenkorbtoken erlaubt den bezahlten Gastdownload. Auch nach einer Profiländerung bleibt der Kundenstand der Bestellung erhalten.
- [ ] Weitere optionale Entscheidungen im Kaufweg, die übrigen Querbeziehungen und die unabhängige PostgreSQL-Abnahme stehen aus.

### Betriebsprüfung

Mit der regulären isolierten Testumgebung prüft `python3 scripts/project_runtime.py` vier Mandanten in einem Prozess und die Ablehnung der Entfernung bei offenen Verpflichtungen. Auf einer frischen Testdatenbank ohne Firmen und Kassen prüft `python3 scripts/project_runtime.py --fresh` zusätzlich vier Neustarts mit demselben Mandanten und wechselnden Modulen. `scripts/commerce.py`, `scripts/b2b_ucp.py` und `scripts/cli_client.py` prüfen die bestehenden Kaufwege. Die lokalen HTTP-Läufe verwenden eine isolierte PGlite-Datenbank. Sie belegen keine Nebenläufigkeit auf getrennten PostgreSQL-Verbindungen. Die vollständige Abnahme bleibt offen.


## A06 · Bestehende Datenbanken bei Änderungen der Modulabhängigkeiten

### Beschaffung nachinstallieren

Bei einer neuen Datenbank bestimmt die Prozessauswahl, welche Tabellen entstehen. Im gemeinsamen Betrieb mehrerer Mandanten kann ein einzelner Shop das Schema des Prozesses nicht verkleinern. Die [Aufteilung](../../src/migrations/selection.rs) gilt für fünf per SHA-256 geprüfte Baselines von Beschaffung, Kunden, Aufträgen, Checkout und Apps.

| Zustand | B2B-Tabellen | Fremdschlüssel zwischen Beschaffung und anderen Modulen |
| --- | ---: | ---: |
| Neue Installation ohne Beschaffung | 0 | 0 |
| Abbruch beim letzten Eintrag im Migrationsprotokoll | 0 | 0 |
| Erfolgreiche Nachinstallation oder Vollprofil | 8 | 6 |

Ohne Beschaffung verhindert eine Datenbankregel, dass Apps Firmen oder Einheiten referenzieren. Der [Migrationslauf](../../src/migrations.rs) ergänzt alle zurückgestellten Anweisungen in der ursprünglichen Reihenfolge. Die beiden Fremdschlüssel der Apps ersetzen die Regel in derselben Transaktion. Erst nach erfolgreichem Abschluss sind die fünf vollständigen Einträge im Migrationsprotokoll sichtbar. Die ursprünglichen Prüfsummen bleiben erhalten. Vor dem Start einer älteren Vollversion auf einer reduzierten Datenbank muss die aktuelle Vollversion die Migration abschließen.

Die erste reduzierte Version behält bei einem Neustart ihre drei Tabellen. Die Prüfungen für bestehende Firmen, Währungen und Methoden bleiben dort und auf vollständigen Datenbanken aktiv. Nur eine nachweislich leere Installation der zweiten Version überspringt diese Zugriffe. Im lokalen Versionswechsel mit PGlite ergaben sich nacheinander 3 Tabellen mit der alten Version, 3 nach dem Neustart mit der neuen, 8 nach der Nachinstallation und jeweils 8 bei erneuter Migration mit dem neuen und dem alten reduzierten Programm.

Der [Integrationstest](../../scripts/project_runtime.py) blockiert den letzten Eintrag, kontrolliert den Rollback, wiederholt die Installation und vergleicht die vollständigen Bestellzeilen. Er prüft erzwungene Zeilensicherheit, die sechs Fremdschlüssel und direkte Schreibversuche auf App-Referenzen. Nach dem Wechsel erhält ein Firmenkunde desselben Shops zunächst keine Produkte und danach nur das freigegebene Produkt. Ein öffentlicher Besucher kann weiterhin ein anderes Produkt aufrufen.

Der [Katalog](../../components/catalog/src/store/catalog_reads.rs) bezieht die Produktauswahl über die autorisierte Firmeneinheit. Er filtert vor der Seiteneinteilung. Eine leere Freigabe bleibt von einem öffentlichen Katalog unterscheidbar. Die [B2B-Tests](../../scripts/b2b.py) prüfen auch Suche, direkte Zugriffe und Geschwistervarianten. Damit sinkt die Zahl der deklarierten Fremdzugriffe von 70 auf 69.

Die lokalen Paketprüfungen verwenden PGlite ohne Demodaten. Die Prüfung paralleler Bestellungen mit getrennten PostgreSQL-Verbindungen bleibt der CI vorbehalten. Alle 19 separat erzeugten Komponenten lassen sich lokal bauen und testen. Die [Strukturprüfung](../../scripts/testing/component_mirrors_check.py) erkennt jetzt auch Server-Features, die in einer virtuellen Cargo-Arbeitsumgebung unzulässig sind.

### Bisherige Daten und Reihenfolge

- [x] Die [Prüfung der Käufersitzung](../../components/customers/src/store/buyer_sessions.rs) liegt beim Kundenmodul. Die SQL-Abfrage prüft Sitzung, aktives Konto und aktiven Live-Shop weiterhin gemeinsam im Mandantenkontext. Der Checkout greift nur noch für die Archivierung und Wiederherstellung abgeschlossener Warenkörbe direkt auf eine fremde Tabelle zu (`orders`). Über alle Module sinkt die Zahl der deklarierten Fremdzugriffe von 72 auf 70.
- [x] Die Outbox-Retention in [core](../../components/core/src/store/outbox/retention.rs) ruft statt direkter Fremdtabellen-Joins den neuen `RetentionGuard`-Port innerhalb der `FOR UPDATE SKIP LOCKED`-Transaktion auf. Die Besitzer-Abfragen liegen bei [apps](../../components/apps/src/store/outbox_retention.rs), [marketing](../../components/marketing/src/store/outbox_retention.rs) und [intelligence](../../components/intelligence/src/store/outbox_retention.rs); der [Server](../../src/outbox/retention.rs) bindet nur aktive Prozessmodule. Damit sinken die Fremdtabellenzugriffe von `core` von 7 auf **0** und im Gesamtsystem von 69 auf **62**. Alle 1.691 `.sqlx`-Abfragen wurden gegen lokales PostgreSQL 17.11 neu geprüft.
- [x] Die Warenkorb-Kompaktierung in [checkout](../../components/checkout/src/store/carts.rs) prüft bestehende Bestellungen über `veyndo_orders::store::references::existing_pairs` statt direktem `orders`-Zugriff (`checkout` sinkt von 1 auf **0** Fremdtabellen). Die Flow-Vorschlag-Zählung in [marketing](../../components/marketing/src/store/flow_proposal_reads.rs) liefert nur noch eigene `flow_jobs`-IDs an [intelligence](../../components/intelligence/src/store/flow_proposals.rs), wodurch die Aufwärts-Kopplung von Ring 3 auf `intelligence.tasks` (Ring 4) entfällt. Im Gesamtsystem sinken die deklarierten Fremdtabellenzugriffe auf **60**. Alle 1.694 `.sqlx`-Abfragen wurden gegen lokales PostgreSQL 17.11 geprüft.
- [x] [crates/host](../../crates/host/src/module.rs) definiert den einheitlichen `CapabilityModule`-Vertrag und die fünf Kompositions-Ringe (`Ring 0` Kernel bis `Ring 4` Experience). [local.rs](../../crates/host/src/local.rs) registriert lokale Module über denselben `CapabilityModule`-Vertrag; [src/project.rs](../../src/project.rs) prüft beim Start über `verify_ring_boundaries`, dass keine `Required`-Abhängigkeit aufwärts in einen höheren Ring zeigt.
- [x] `B02`-Angebotsreferenzen (`SubjectRef`, `CommitmentKind`, `ChargeKind`, `TermWindow`, `OfferLineRef`) liegen in [components/pricing/src/domain/offer.rs](../../components/pricing/src/domain/offer.rs) und rückwärtskompatibel in `cart::Item`. Der produktive Bestandsport ([src/ports/inventory.rs](../../src/ports/inventory.rs)) sowie die Preis- und Commit-Prüfung im Checkout ([price.rs](../../components/checkout/src/service/purchase/price.rs), [commit.rs](../../components/checkout/src/service/purchase/commit.rs)) prüfen und reservieren Bestand nur noch für Positionen mit `requires_stock_reservation()`. Unit-Tests (mit und ohne `default-features`) belegen Warenverkauf (`D02`), Zweitverbraucher-Miete auf einem externen Fremd-App-Objekt ohne `catalog`/`customers` (`D06`) und kombinierte Leistungen (`D13`).
- [x] Die Katalog-Kategorieabfrage ([catalog_reads.rs](../../components/catalog/src/store/catalog_reads.rs), [category_listing.sql](../../components/catalog/src/store/category_listing.sql)) löst gespeicherte Fakten-Abfragen über `Shop::fact_query_products` in [intelligence](../../components/intelligence/src/store/category_facts.rs) statt über direkte SQL-Joins auf `knowledge_documents` und `knowledge_relations` auf. Damit entfällt die Ring-2→Ring-4-Kopplung in `catalog`; im Gesamtsystem sinken die deklarierten Fremdtabellenzugriffe von 60 auf **58**.
- [x] `B01` ([components/core/src/party.rs](../../components/core/src/party.rs)) und `B08` ([components/orders/src/domain/obligations.rs](../../components/orders/src/domain/obligations.rs)) sind produktiv im Checkout-Commit ([commit.rs](../../components/checkout/src/service/purchase/commit.rs)) verdrahtet: Bei typisierten `OfferLineRef`-Positionen werden `partyContext` (`B01`) und `obligations` (`B08`) atomar in `OrderTerms` (`B06`) mitgespeichert, während Legacy-Warenkörbe bytegleich bleiben.
- [x] `B04` ([components/pricing/src/domain/provenance.rs](../../components/pricing/src/domain/provenance.rs): `PriceExplanation`) wird produktiv über `explain_quote` in [cart_quote.rs](../../components/checkout/src/domain/cart_quote.rs) aus derselben Preisberechnung wie `quote` erzeugt und gegen die Summen-Invariante geprüft.
- [x] `B05` ([components/core/src/decision.rs](../../components/core/src/decision.rs): `DecisionRecord`) steuert produktiv die Schritt-Entscheidung in [src/capabilities/planner.rs](../../src/capabilities/planner.rs) (`merchant.operations.check`) und trennt technische Berechtigung, Geschäfts-/Argumentprüfung und menschliche Freigabe.
- [x] `D01`/`D02` ([crates/host/src/profile.rs](../../crates/host/src/profile.rs): `BusinessModelProfile::physical_goods`) kompiliert versionierte Geschäftsmodellprofile ohne Modellnamen-Schalter über `plan::compare` / `plan::freeze` und ist direkt über `init physical-goods`, `--profile-plan` und `--profile-lock` im gemeinsamen Host-CLI ([process.rs](../../crates/host/src/process.rs)) ausführbar.
- [x] `B07` ([components/payments/src/domain/settlements.rs](../../components/payments/src/domain/settlements.rs): `ObligationLedger`) wird produktiv in `settlements::summary` (genutzt von `details.rs`, `status.rs` und `order_ledger.rs`) für `openBalanceMinor` und `authorizedHoldMinor` ausgewertet.
- [x] `A07` ([src/capabilities/outputs.rs](../../src/capabilities/outputs.rs)): Alle **228 von 228** öffentlichen Operationen tragen typisierte Eingabe- und Ausgabeschemata; `extensions/sdk/generated/operations.json`, alle 73 SDK-Dateien (TypeScript, Python, Rust) und `src/project/catalog.json` wurden daraus neu erzeugt (`missing_output_schemas` ist leer).
- [x] `A08` ([src/capabilities.rs](../../src/capabilities.rs), [src/outbox.rs](../../src/outbox.rs)): Jeder Fachbefehl aus HTTP, MCP, UCP, Flow und UI läuft über `capabilities::invoke` mit Identitäts-, Modul-, Rechte-, Eingabeschema-, Ausgabevertragsprüfung (`outputs::validate`) und transaktionaler Outbox.
- [x] `A09` ([crates/host/src/lifecycle.rs](../../crates/host/src/lifecycle.rs), [src/project/runtime.rs](../../src/project/runtime.rs)): Explizite Lebenszyklus-Übergänge (`Installed → Active → Draining → Deactivated`) mit `DeactivationGuard` verhindern die Stilllegung aktiver Module bei offenen Verpflichtungen, Firmen oder Kassen.
- [x] `A10` ([scripts/structure.py](../../scripts/structure.py), [scripts/testing/workspace_boundaries.py](../../scripts/testing/workspace_boundaries.py), [src/project.rs](../../src/project.rs)): Statische Architekturprüfungen (22 Modulverträge, 16 Port-Bindungen, 106 Bypass-Negativkontrollen, 2.008 dokumentierte Rust-Module) und Laufzeit-Ringprüfung (`verify_ring_boundaries`) stimmen vollständig überein.


Die [Migrationshistorie](../../src/migrations/history.sha256) hält Reihenfolge und Prüfsummen der 56 bestehenden SQL-Dateien fest. Die Reihenfolge stammt aus dem bisherigen Server. Keine SQL-Datei wurde verändert. Änderungen am Rust-Abhängigkeitsgraphen dürfen die Historie nicht umsortieren. Neue Migrationen folgen ab dem nächsten freien Nummernblock. Vor einer Veröffentlichung wird die Historie um die freigegebenen Dateien in Serverreihenfolge ergänzt.

Die Strukturprüfung erkennt geänderte Dateien, doppelte Einträge, nachträglich eingefügte alte Nummern und vertauschte Migrationen. Eine Gegenprobe entfernt alle Abhängigkeiten aus der Komponentenbeschreibung und prüft, dass die bestehende Reihenfolge erhalten bleibt. Die Migration eines laufenden Clusters mit zwei Softwareversionen bleibt offen.

### Nachtrag 2026-12-18 · Eigenständiger Start aller 12 Geschäftsmodell-Profile (`--serve-project`)

- In [src/project/runtime.rs](../../src/project/runtime.rs), [src/routes.rs](../../src/routes.rs), [src/workers.rs](../../src/workers.rs) und [src/bootstrap.rs](../../src/bootstrap.rs) sind nun alle Domain- und Erweiterungsmodule außer `core` pro Projekt/Mandant abwählbar (`optional(name) => name != "core"`).
- Alle 12 Geschäftsmodell-Profile (`physical-goods`, `digital-access`, `rental`, `subscription`, `usage-billing`, `combined-messdienst`, `b2b-contract`, `booking-capacity`, `marketplace`, `membership-access`, `negotiated-deal`, `services`) frieren über `--profile-lock` ein, bestehen `--project-check` und starten einzeln als minimale Serverprozesse per `--serve-project` gegen PostgreSQL 17.11 (`/health` 200; 12–16 deaktivierte Module je Profil).
- Abgewählte Module werden an `route_gate`, `operation_available` und in den Hintergrund-Workern durchgesetzt (abgewählte HTTP-Routen liefern `404` bzw. `403` ohne Wildcard-Fallback), während minimale Profile (`rental` ohne `catalog`, `usage-billing` ohne `catalog`/`checkout`, `digital-access` ohne `catalog`) ihre aktiven PostgreSQL-Operationen direkt ausführen.
