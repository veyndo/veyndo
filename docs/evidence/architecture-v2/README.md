# Architekturprüfung vom 18. Dezember 2026

[Masterplan](../../plans/agent-commerce/MASTERPLAN.md) · [Offene Abnahmen](../../plans/agent-commerce/CHECKLIST.md)

Der geprüfte Anwendungscode liegt auf `feature/modular-commerce-01` bei `15db8527`. Ausgangspunkt war `f78ede2e`. Die folgenden Ergebnisse stammen aus lokalen Tests mit synthetischen Mandanten und zwei isolierten PostgreSQL-17.12-Instanzen. Zahlungen wurden simuliert. Die Freigabe bleibt offen.

## Was die Tests zeigen

| Bereich | Ergebnis | Grenze |
|---|---|---|
| Host | Ein bisher unbekannter Rust-Anbieter läuft mit zwei Instanzen. Ein separater WIT-Adapter verarbeitet Preise. Manipulierte Projekte und falsche Artefakte werden abgewiesen. | Native Adapter sind vertrauenswürdige Build-Eingaben. Der Server bindet weiterhin Code nicht ausgewählter Komponenten ein. |
| Datenbank | 16 Auswahlen mit demselben Build gestartet. Tabellen entsprechen dem Projekt. Core um Identity, Checkout um Apps und Marketing erweitert. | Die Rollenprüfung arbeitet in eigenen Transaktionen. Sie ersetzt keinen vollständigen Betrieb aller Dienste auf getrennten Logins. Der [SQL-Scan](../../component-dependencies.md) zählt 49 lesende und acht schreibende Zugriffe auf fremde Tabellen. Die Strukturprüfung lehnt einen Wechsel der Zugriffsart ohne geänderte Deklaration ab. |
| Minimalprojekte | Zwölf eigene Datenbanken. Elf Warenkörbe und abgeschlossene Vereinbarungen ohne Marketing. Das Verbrauchsprofil sperrt den Warenkorb und speichert ein unveränderliches Abrechnungsergebnis. Im Warenverkauf zusätzlich ein Produkt über die native Bestell-API bestellt und dieselbe Bestellung erneut abgerufen. | Die elf Projekte verwenden für den gemeinsamen Vertragstest einen Zugang oder eine Zeitbuchung. Im Profil b2b-contract fehlt insbesondere die explizite Beschaffungskomponente für die Freigabe. Die vollständigen Branchenprozesse sind einzeln offen. |
| Modelle | 16 HTTP- und Datenbankprüfungen. Nachträglicher Import einer älteren Version ersetzt keine höhere Version. Abweichende Perioden, fremde Käufer, veraltete Bestätigungen und falsche Reservierungen scheitern. | Der gemischte Kauf prüft eine physische Position und zusätzliche Leistungen ohne sofort fällige Zusatzbeträge. Den späteren Zahlungseingang eines externen Providers belegt er nicht. |
| Wechsel des Modells | Sieben frische Minimalprojekte ohne Katalog, Marketing oder Kundenmodul. Version 1 angenommen, Version 2 mit verändertem Umfang installiert, Server neu gestartet. Alte Belege blieben gleich. Getestet wurden Rückgabe externer Mietgeräte, Freigabe von Zeitfenstern, Widerruf von Rechten und Abo-Wechsel zwischen ausstehend, aktiv und gesperrt. Auch eine Kombination aus allen drei Leistungstypen blieb bedienbar. | Der Test definiert eigene Angebote auf der jeweiligen Modulauswahl und simuliert das Zahlungsergebnis. Er prüft einen Versionswechsel. Keine Langzeitmessung. |
| Reservierung | Ein letzter Platz ging bei vier konkurrierenden Annahmen an einen Käufer. Öffentliche Reservierungen gelten 15 Minuten und sind an Käufer und Ressource gebunden. Angrenzende Buchungen belegen denselben Platz zu verschiedenen Zeiten. | Bei jeweils einem Durchlauf mit Build 9 und 10 brach die Verbindung zur Datenbank ab. Bei sechs Anfragen für zwei Plätze enthielt das Ergebnis mit Build 10 zwei Zusagen, drei Konflikte und einen HTTP 500. Unverändert wiederholt kamen zwei Zusagen und vier Konflikte zurück. Der erste Start des Intelligence-Workers in der Modulmatrix hatte ebenfalls einen Verbindungsabbruch. Die Ursache bleibt offen. |
| Bedienung | 29 verschiedene Aktionen erfolgreich ausgeführt und ungültige Argumente abgelehnt. Derselbe Beleg war über mehrere Kanäle abrufbar. SDK-Tests für Rust, TypeScript und Python liefen mit konfiguriertem Schlüssel. | 12 × 4 kompilierbare Aufgabenpläne beweisen keine 36 individuellen Geschäftsabschlüsse. Die neue API-v1-Prüfung verlangt für wiederholbare Schreibvorgänge `PLATFORM_SECRET_KEY`. |
| Oberfläche | In einer früheren Iteration dieses Branches ließen sich drei React-Varianten veröffentlichen. In Chrome haben Webkomponente und isolierte React-Ansicht im gleichen lokalen Mandanten je eine Vereinbarung erzeugt. Nach dem Neuladen stimmten beide mit der Datenbank überein. | Keine freie unabhängige Agentengenerierung nachgewiesen. DOM-Prüfung ohne Farbkontrast. Lokale Sandbox verweigerte den Playwright-Start. |
| Übergabe | Sechs Integrationsprüfungen mit Build 7. Gleiche Bytes nach signiertem Transfer, private Vorschau, erneute Freigabe, konkurrierende Veröffentlichung und Rollback. | Zwei Mandanten mit demselben Signaturschlüssel. Fremde Vertrauensanker, manipulationssichere Herkunft des Builds und Abbruch in jeder Worker-Phase fehlen. |
| Experimente | Einwilligungsentzug, Rückzahlung, Zuordnung und eine manipulierte positive Auswertung wurden geprüft. Der Worker übernahm das Layout ohne Belege nicht. | Synthetische Messwerte. Keine gemessene Umsatzsteigerung. |
| Wiederherstellung | Dump des Mietprojekts in eine frische Datenbank eingespielt. Nach Neustart und erneuter Annahme blieben Beleg und Zahl der Verträge identisch. | Zwei lokale Durchläufe einschließlich Dump und Prüfung dauerten 17,111 und 17,698 Sekunden. Kein Nachweis für Failover oder Produktionsdatenmengen. |

Die Workspace-Tests für Rust meldeten 1.520 erfolgreiche und vier ignorierte Tests. Zwei der vier liefen anschließend separat gegen PostgreSQL erfolgreich. Der Test gegen Stripe und ein ignoriertes Dokumentationsbeispiel liefen nicht. Formatierung und Clippy bestanden. Im frischen Clone liefen Frontend-Build und 1.368 Tests in 237 Dateien erfolgreich. Die Strukturprüfung gelang auch vor dem Bauen des TypeScript-SDKs.

## Vergleich unter gleichem Bestellablauf

Für jeden Stand lief derselbe [physische Kauf](../../../scripts/testing/physical_baseline.py) mit je 20 neuen Mandanten auf einer eigenen frischen Datenbank. Beide Durchläufe nutzten nacheinander dieselbe PostgreSQL-Instanz ohne weitere Tests auf dieser Instanz, den HTTP-Prozess mit vier Datenbankverbindungen, ohne Demodaten und mit simulierten Zahlungen. Die Zeit umfasst nur den ersten Bestellaufruf. Der Test wiederholt jede Bestellung zusätzlich mit demselben Schlüssel und vergleicht die Bestellnummern.

| Debug-Build | Median Start leer | Median Bestellung | P95 Bestellung | Fehler |
|---|---:|---:|---:|---:|
| [Ausgangsstand f78ede2e](f78ede2e-physical.json) | 43,396 ms | 276,786 ms | 618,575 ms | 0/20 |
| [Umbau 15db8527](15db8527-physical.json) | 50,944 ms | 292,874 ms | 588,391 ms | 0/20 |

Die Startzeit und die mittlere Bestellung nach Median wurden langsamer. Das 95. Perzentil fiel kleiner aus. Die Stichprobe ist klein, die Maschine führte nebenher andere Prüfungen aus und die Datenbank lief in einer VM. Für Aussagen zu Produktionsleistung oder einer gesicherten Verbesserung reicht der Test nicht.

Den jeweiligen Server mit `PROCESS_ROLE=http DB_POOL_MAX=4 DB_POOL_MIN=0 ALLOW_PUBLIC_SIGNUP=true SEED_DEMO=false` auf einer leeren lokalen Datenbank mit Endung `_runs` starten. `BASE_URL`, `PGDATABASE` und die PostgreSQL-Verbindung passend setzen. Der folgende Aufruf verwendet immer die Prüfroutine des neuen Branches.

```sh
python3 scripts/testing/architecture_baseline.py --samples 20 --binary "$SERVER_BINARY" --fixture scripts/testing/physical_baseline.py --output "$RAW_OUTPUT"
```

## Frühere Messung und Reproduktion

[Messwerte](f78ede2e.json) enthält alle Stichproben und die SHA-256-Werte von Binary und Testszenario. Für 20 Starts des leeren Projekts lag der Median bei 43,411 ms. Gemessen wurde der Debug-Server mit leerem Projekt. Der separat reduzierte Host hatte 14.872.096 Bytes. Die 20 Bestellaufrufe der alten Suite lieferten 20 Belege. Das 95. Perzentil lag bei 5.190,941 ms. Parallele Migrationen belasteten den emulierten Datenbankserver im letzten Abschnitt. Diese Messung erlaubt keinen Leistungsvergleich. Der gesonderte Vergleich oben verwendet deshalb für beide Versionen einen gemeinsamen Ablauf.

Für die alte Messung Binary und `scripts/modular_commerce_p03.py` aus `f78ede2e` verwenden. `BASE_URL` bezeichnet den dazugehörigen lokalen Testserver, `PGDATABASE` dessen Wegwerfdatenbank mit Endung `_runs`.

```sh
python3 scripts/testing/architecture_baseline.py --samples 20 --binary "$BASE_BINARY" --fixture "$BASE_FIXTURE" --output "$RAW_OUTPUT"
```

Prüfungen im Repository ausführen. Für Datenbanktests ausschließlich eine lokale, entbehrliche Umgebung verwenden. Die Skripte für Modulwahl, Minimalprofile und Restore benötigen `DATABASE_URL` auf Loopback, psql, pg_dump sowie die Rechte zum Anlegen von Datenbanken. Der Rollentest braucht CREATEROLE. Die HTTP-Prüfungen brauchen eine eigene Testinstallation mit freigeschalteter Registrierung, Testschlüsseln und `BASE_URL`. Der Experimenttest verwendet zusätzlich die Demodaten, Worker und den direkten Zugriff des Integrationstests.

```sh
cargo build --locked --bin veyndo
cargo test --locked --workspace --no-fail-fast
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings -W clippy::too_many_lines
python3 scripts/structure.py
python3 scripts/roadmap.py --check
python3 scripts/testing/documentation_hygiene.py
python3 scripts/testing/operation_contracts.py --check
python3 scripts/formal.py --check
python3 scripts/formal/mutations.py
python3 scripts/testing/module_isolation.py --signed-roles
python3 scripts/testing/architecture_counterexamples.py
python3 scripts/testing/profile_lifecycles.py
python3 scripts/testing/recovery_and_release.py
python3 scripts/modular_commerce_p03.py
python3 scripts/testing/task_bindings.py
python3 scripts/modular_commerce_surfaces_and_release.py --releases-only --generated
python3 scripts/cognitive_experiments.py
```

Die lokale Schema-Prüfung nutzte PostgreSQL 17.12 und einen 17.11-Client. Der lokale Dump-Adapter entfernte nur die pro Datenbank unterschiedlichen numerischen Spaltenoptionen `pg_attver`. Der zweite Neuaufbau entsprach der Referenz mit 2.942 Anweisungen. Alle 1.767 per SQLx aus der migrierten Datenbank erzeugten Beschreibungen stimmen bytegenau mit dem aktuellen Bestand überein.

Die [formale Nachprüfung](formal.json) betrifft 74 extrahierte Regeln beim Stand `3af77a32`. Der Arbeitsbaum enthielt zu diesem Zeitpunkt noch Änderungen an Dokumentation und Testwerkzeugen. 229.207 Fälle zeigten keine Abweichungen zwischen Rust und Lean. Die neu klassifizierten Fachfunktionen sind ausdrücklich als unbewiesen markiert. Zu den geprüften Änderungen gehören der zusätzliche Angebotsvergleich beim Wiederholen einer Bestellung, die Auswahl der mandantenspezifischen Ports, der Abgleich der Shop-Domain, die erneute Auswertung vor Übernahme einer Variante und der Schutz der Migrationen. Datenbank, Übersetzung und externe Anbieter bleiben eigene Vertrauensgrenzen.

## Freigaben und externer Vergleich

Die [Testauszüge](checks.txt) dienen der Nachvollziehbarkeit. Sie können keine Freigabe auslösen. In einem sauberen CI-Checkout zeichnet `scripts/testing/release_evidence.py --directory "$DIR" --environment "$ENV" --project "$DIGEST" SUITE COMMAND ...` die Ausgabe des Prüfauftrags außerhalb des Repositorys auf. Der Digest kommt aus dem aktiven Projekt. Nur eine geschützte Pipeline darf Prüfbefehle auswählen und Belege zusammenstellen. Jede Suite braucht echte Prüfungen mit PASS-Zeilen. Mit `collect` anstelle von Suite und Befehl prüft das Werkzeug alle elf getrennten Protokolle und erzeugt `manifest.json`. Die Deployment-Verantwortlichen setzen den geprüften SHA-256-Wert getrennt als `VEYNDO_RELEASE_SHA256`, den unveränderten Inhalt als `VEYNDO_RELEASE_EVIDENCE` und die Umgebung als `VEYNDO_ENVIRONMENT`. `VEYNDO_BUILD_COMMIT` muss beim Build feststehen. Eine vertrauenswürdige Pipeline und die externen Nachweise stehen noch aus.

Für den Agentenvergleich legt ein unabhängiges Team vor dem ersten Lauf die SHA-256-Werte der unbekannten Briefings, drei Umgebungen, Varianten und Budgets fest. [Auswertung](../../../scripts/testing/agent_holdout.py) und [Negativtests](../../../scripts/testing/test_agent_holdout.py) verwerfen unvollständige Matrizen und wiederverwendete oder veränderte Dateien. Fehlversuche bleiben im Nenner. Pro Versuch müssen Ablauf, Funktionsprüfung, Übernahme durch einen zweiten Agenten und Blindbewertung jeweils separat vorliegen. Die Auswertung prüft Vollständigkeit und Dateiintegrität. Die Unabhängigkeit der Beteiligten und die Qualität der Belege muss das externe Team sicherstellen. Es wurden keine Pilotkunden oder externen Agenten beauftragt.

## P00 · CI-Bericht mit dem aktiven Projekt vergleichen

Die Abnahme läuft in einem separaten, sauberen Checkout des geprüften Commits. Die prüfende Stelle bezieht die Prüfsumme des Manifests aus der geschützten Freigabekonfiguration und den erwarteten Projektdigest aus der geprüften Lockdatei des Mandanten. Die CLI verwendet einen Zugang mit `settings.read`. Der folgende Aufruf liest den bestehenden Bericht und den Status des Shops. Er führt keine der eingereichten Befehlszeilen aus.

```sh
python3 scripts/testing/release_evidence.py \
  --directory "$DIR" --environment "$ENV" --project "$DIGEST" \
  --manifest-sha256 "$EXPECTED_SHA256" --cli "$CLI" \
  --server "$SERVER" --shop "$SHOP" verify
```

- [x] Die Prüfung vergleicht alle elf Rohprotokolle mit dem festgelegten Manifest, vor und nach dem Statusabruf. Doppelte JSON-Felder, geänderte Dateien, eingerückte oder farbig markierte Fehler und übersprungene Tests sperren die Prüfung.
- [x] Die CLI prüft Commit, aktives Projekt und Serverurteil. `cargo test --locked --manifest-path sdks/cli/Cargo.toml`, `python3 scripts/testing/test_release_evidence.py` und `python3 scripts/testing/commerce_plan_test.py` decken die Gegenproben ab. Kopien eines Arbeitsbelegs und wiederverwendete Prüfberichte zählen nicht als unabhängige Abnahme.
- [x] Die vorherige [CI-Prüfung](https://github.com/veyndo/veyndo/actions/runs/50262100707) brach bei sechs Formatfehlern und der Funktionslänge des CLI-Dispatchers ab. Mit Prettier 3.9.9 und Clippy 1.100.1 lokal reproduziert und behoben. Die CLI bestand 22 Tests. Ein zusätzlicher lokaler HTTP-Test mit synthetischen Antworten prüfte die Rückgabecodes 0, 2, 6, 7 und 10.
- [ ] Unabhängige Ausführung mit echten Berichten und dem aktiven Zielsystem. Der Server meldet Commit und Projektdigest. Für die Zuordnung von Umgebung und Manifest zum Ziel bleibt der vertrauenswürdige Betreiber erforderlich. Die hier geprüften Testprotokolle ersetzen keine unabhängige Freigabe.

Die vollständige Strukturprüfung für diese Änderung steht aus. Die verfügbare Arbeitskopie enthält über die GitHub-Schnittstelle geladene Dateien desselben Commits, aber keinen vollständigen Spiegel der externen Komponenten. `scripts/structure.py` lief bis zur Prüfung des unvollständigen Marketplace-Verzeichnisses. Die Prüfung von Plan, CLI, Protokollen und den formatierten Dateien lief separat. Der erfolgreiche Strukturtest des Vorgänger-Commits gilt nur für dessen Stand.

### Erneute Prüfung nach dem Statusabruf

- [x] Einen Austausch von `manifest.json` während der Statusabfrage im Test erzwungen. Der Prüfer liest auch das Manifest nach der Abfrage erneut. Der zweite Vergleich der Einzelberichte allein hätte diesen Austausch nicht erkannt.
- [x] Der strikte CLI-Abruf prüft das Urteil gegen Datenbankprüfung, Aufgaben, Betriebsdaten und Zahl offener Verpflichtungen. Die separate Auskunft `canSwitchVersionSafely` bleibt bei offenen Verpflichtungen falsch. Über sieben lokale HTTP-Abrufe mit dem echten Rust-Auswerter, elf synthetischen Testprotokollen und vorgegebenen Zählern für 31 und null offene Verpflichtungen geprüft. Eine falsche Manifestprüfsumme führte zu `Unverified`. 25 CLI-Tests, drei Protokolltests, Formatierung und Clippy bestanden.
- [ ] Die Zähler aus der echten Mandantendatenbank und die unabhängig erhobenen Protokolle müssen in der Zielumgebung geprüft werden.

### P00 · Start des tatsächlich gebauten Programms

- [x] `python3 scripts/testing/project_footprint.py --standalone --samples 20` baut jede Auswahl separat. Der bisherige Aufruf bleibt für einen Vergleich der Installationen im gemeinsamen Programm verfügbar. In beiden Modi lief der Start bis zur ersten Antwort. Ein absichtlich falscher Anbieterbestand brach die neue Messung ab.
- [x] 60 Starts auf Linux x86_64, Debian 13, Rust 1.100.1, Cargo-Entwicklungsprofil mit `CARGO_PROFILE_DEV_DEBUG=0`, isolierter Workspace wie bei P01. Vor und nach jeder Serie Paket, Lockdatei und Anbieterkatalog geprüft. Die Stichproben enthalten die Zeit vom Prozessstart bis zur ersten Antwort einschließlich Einlesen des Locks. RSS stammt bei laufendem Prozess aus `/proc/PID/status`. Die Maximalwerte von `wait4` können den aufrufenden Prozess vor dem Programmwechsel mitmessen.
- [ ] Keine Übertragung auf den vollständigen Shop. Der leere Host antwortet per HTTP, die lokalen Funktionen über die Standardein- und -ausgabe. Unterschiedliche Startpfade, kein kontrollierter Kaltstart des Betriebssystems, keine PostgreSQL- oder Checkout-Messung.

| Funktionen | Programm in Bytes | Start, Median | Start, P95 | RSS bei erster Antwort, Median |
|---|---:|---:|---:|---:|
| Keine | 11.869.152 | 3,54 ms | 5,36 ms | 6.176 KiB |
| `pricing.quantity` | 12.256.984 | 3,19 ms | 4,84 ms | 6.104 KiB |
| Zusätzlich `pricing.allocate` | 12.340.656 | 3,78 ms | 5,42 ms | 6.208 KiB |

<details>
<summary>Messwerte und Paketprüfsummen</summary>

```json
[
  {"project": "empty", "binaryBytes": 11869152, "probe": "first HTTP health", "modules": 0, "migrationFiles": 0, "tables": 0, "operations": 0, "artifactSha256": "8f1bf215dbb1f5db1f3ce4af703f3b4272870b6bf8ad0c3fb39b1d3f1bd3588f", "providers": [], "samples": 20, "startupMsMedian": 3.54, "startupMsP95": 5.36, "startupMsSamples": [13.83, 3.37, 3.49, 3.58, 5.36, 4.18, 4.47, 4.61, 3.45, 4.1, 3.48, 3.03, 3.73, 3.65, 3.45, 3.5, 3.36, 3.25, 3.15, 4.4], "readyRssKiBSamples": [6096, 6184, 6108, 6040, 6264, 6268, 6176, 6084, 6176, 6260, 6084, 6260, 6172, 6176, 6080, 6080, 6208, 6264, 6156, 6264]},
  {"project": "single", "binaryBytes": 12256984, "probe": "first local result", "modules": 1, "migrationFiles": 0, "tables": 0, "operations": 1, "artifactSha256": "de814ccf37c3834e8049c2ac786fd5eeb325f06da77bff65681e3d0e6d8c7fe8", "providers": ["pricing.quantity"], "samples": 20, "startupMsMedian": 3.19, "startupMsP95": 4.84, "startupMsSamples": [3.16, 5.32, 2.79, 3.5, 2.78, 3.08, 3.22, 2.91, 4.84, 3.37, 3.85, 3.16, 4.68, 3.51, 2.87, 2.85, 3.01, 4.06, 2.85, 3.22], "readyRssKiBSamples": [6104, 5956, 6048, 6260, 6204, 6104, 6032, 6048, 6060, 5992, 6028, 6256, 6204, 6200, 5988, 6200, 6196, 6200, 6028, 6108]},
  {"project": "pair", "binaryBytes": 12340656, "probe": "first local result", "modules": 2, "migrationFiles": 0, "tables": 0, "operations": 2, "artifactSha256": "41f81ed92925a4385680f3e24390c48258301670c6c7257bd14365cb850e5850", "providers": ["pricing.allocate", "pricing.quantity"], "samples": 20, "startupMsMedian": 3.78, "startupMsP95": 5.42, "startupMsSamples": [3.42, 3.68, 4.26, 3.2, 4.3, 3.78, 3.68, 3.58, 4.34, 4.84, 4.42, 3.34, 3.71, 3.39, 3.41, 5.42, 5.13, 3.78, 4.93, 6.07], "readyRssKiBSamples": [6376, 6160, 6164, 6364, 6208, 6208, 6208, 6204, 6208, 6372, 6364, 6296, 6164, 6364, 6204, 6372, 6256, 6156, 6316, 6148]}
]
```

</details>

## P04 · Vom Aufgabenplan zur Ausführung in der CLI

- [x] [Plan und Suche](../../../sdks/cli/src/models.rs) zeigen die im Serververtrag enthaltenen Felder an. Der Aufrufer wählt Profil, Kanal, Aufgabe, Zustand und Aktion ausdrücklich. Die CLI sendet die Eingaben über das generierte Rust-SDK an den [Dispatcher](../../../src/modular_commerce/task_dispatch.rs). Die Argumentdatei kann weder die adressierte Aktion ersetzen noch die Bestätigung erteilen.
- [x] 24 CLI-Tests mit `cargo test --locked --manifest-path sdks/cli/Cargo.toml`, Formatierung und Clippy. Zusätzlich 13 HTTP-Aufrufe gegen lokale Testantworten über die gebaute CLI. Plan, Suche, Aktionsadresse, Ablehnung eines falschen Zustands, Bestätigung, Idempotenzschlüssel und sechs weitere Ergebnisfälle geprüft. Keine automatische Wiederholung.
- [ ] Die [CLI-Integration](../../../scripts/cli_client.py) mit `python3 scripts/verify_integration.py --only cli_client` auf der vollständigen Installation gegen PostgreSQL erneut ausführen. Die lokale Prüfung verwendete für diesen Ablauf die HTTP-Testantworten. Die 36 fachlichen Abläufe und die Versionswechsel bleiben separat offen.

## P01 · Ein installiertes Projekt vor der Übernahme prüfen

- [x] Der [Projektbau](../../../scripts/build_project.py) prüft das Paket vor dem Veröffentlichen des Ausgabeverzeichnisses. Format 2 bindet neben dem logischen Lock auch die tatsächlichen Bytes von Lockdatei und Programm sowie die Migrationsliste und das UI-Manifest mit allen ausgelieferten Dateien. Zuvor konnte eine Änderung der Modulauswahl bei unverändertem Feld `lockSha256` das Paketmanifest unverändert lassen. Die eigene Lockprüfung des Hosts bleibt bestehen.
- [x] Die letzte Ausgabezeile von `python3 scripts/build_project.py veyndo.json output` enthält `artifactSha256`. Der Empfänger prüft eine unveränderliche Kopie mit `python3 scripts/build_project.py --verify-sha256 "$EXPECTED_SHA256" output`. Der erwartete Wert muss vom vertrauenswürdigen Ersteller auf getrenntem Weg kommen. Die Prüfung startet das gelieferte Programm nicht und liest keine im Lock angegebenen Quellpfade. Sie bestätigt die Übereinstimmung der Dateien. Die Identität des Erstellers ist gesondert zu prüfen.
- [x] `python3 scripts/testing/project_build.py` mit allen acht Kombinationen der drei lokalen Funktionen und einem separat kompilierten Rust-Anbieter mit zwei Instanzen ausgeführt. Änderungen an Programm, Lock, Manifest und Webdateien sowie fehlende und zusätzliche Dateien, Links und falsche Prüfsummen abgewiesen. 36 Host-Tests mit `cargo test --locked -p veyndo-host` bestanden.
- [ ] Den vollständigen Server mit Weboberfläche und Migrationen erneut bauen. Der lokale Test nutzte die unveränderten Rust-Quellen in einem isolierten Cargo-Workspace mit Host, Kernel, Modulen, Pricing und Geography. Nicht benötigte Server- und Testabhängigkeiten waren dort entfernt. Die Prüfung der Webdateien nutzte eine statische Testdatei. Die vollständige Strukturprüfung bleibt aus dem bei P00 genannten Grund offen.

## P03 · Modelle aus wiederverwendbaren Dateien zusammensetzen

- [x] [`veyndo model compose`](../../cli.md#combine-reusable-models-locally) erzeugt ohne Anmeldung einen gewöhnlichen Compile-Request. Mehrere Instanzen teilen eine Definition und behalten ihre eigenen Bindungen. Mit `--part` lässt sich ein vollständiges Ergebnis erneut einsetzen. Erst `model compile` ruft über das SDK den [bestehenden Serverpfad](../../../src/modular_commerce/agreements.rs) zum Prüfen und Speichern auf.
- [x] 25 CLI-Tests, Clippy und Formatierung bestanden. Lokaler Lauf des CLI-Tests mit dem echten Rust-Host über `--model-compile` und einer lokalen HTTP-Testantwort des SDK-Endpunkts. Vier Definitionen, zwei Ebenen verschachtelter Instanzen und zwei voneinander unabhängige Parameterbindungen. Vertauschte Reihenfolge ergab denselben Graphen. Eine geänderte Bindung änderte den Digest. Der Compiler wies den Export einer privaten Aktion ab. Die CLI lehnte widersprüchliche Kopien, doppelte Instanzen, unerreichbare oder fehlende Definitionen und unbekannte Bindungsziele ab.
- [ ] Die in [cli_client](../../../scripts/cli_client.py) eingebundene Prüfung des zweimaligen Speicherns im vollständigen Server gegen PostgreSQL steht aus. Der lokale Lauf belegt die Zusammensetzung und den Graphen. Er belegt weder die betriebene Installation noch die Abrechnung einer Vereinbarung.
