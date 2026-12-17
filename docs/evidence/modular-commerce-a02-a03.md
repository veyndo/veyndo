# A02 und A03 · Fähigkeiten auswählen und Projekte auflösen

17. Dezember 2026 · [Plan](../plans/agent-commerce/README.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md) · [Modulbericht](../module-contracts.md)

## A02 · Was der Build anbietet

Der [Host](../../src/project.rs) exportiert für jede der 22 Fähigkeiten eine ausführbare Auswahl mit ID, Anbieter und exakter Version. Der [Vertrag](../../src/project/schema.rs) beschreibt Eingabe und Ergebnis der Auflösung, die Art der Abhängigkeiten, Ports, Ereignisse, Oberflächen, Tests und Verweise auf die bestehenden Operationen. Die Version der Schnittstelle und die Prüfsummen von Schnittstelle und zugeordneten Quelldateien sind voneinander unabhängig. Der [Generator](../../scripts/module_contracts.py) verwendet dafür die vorhandenen Eigentümer.

* [x] Alle 22 Fähigkeiten lassen sich einzeln und gemeinsam über den kompilierten Host auswählen. Der Export enthält dieselben 228 Operationen und Eingabeschemata wie das zentrale Register. Der Start prüft auch erforderliche Freigaben.
* [x] Die [SDK Prüfung](../../scripts/testing/sdk_contracts_test.py) vergleicht die erzeugten Clients für Python, Rust und TypeScript mit den Verträgen. Das Frontend kompiliert verschachtelte optionale Felder und typisierte Zuordnungen.
* [x] Die [Ergebnisprüfung](../../src/capabilities/outputs.rs) validiert auch die vollständige Liste. Bei großen Antworten bis 1 MiB prüft sie jeden Eintrag einer unbeschränkten Sammlung und den restlichen Datensatz separat. Das Anfragelimit bleibt bei 64 KiB. Ein falscher Typ im letzten Eintrag führt zum Fehler.

Die Ein und Ausgabe der Fähigkeitsauswahl ist vollständig beschrieben. Die fachlichen Rückgaben einzelner Operationen sind Gegenstand von A07. Acht von 228 Operationen haben derzeit ein eigenes Ergebnisschema. Die Auflösung nennt die übrigen in `missingOutputSchemas`. Erfasste Studio Beiträge sind noch keine vollständig generierten Bedienwege.

## A03 · Einen Stand sichern und wechseln

```sh
cargo build --locked --bin veyndo
examples=docs/plans/agent-commerce/examples
target/debug/veyndo --capability-contracts
target/debug/veyndo --project-lock "$examples/purchase.json" > /tmp/veyndo-purchase.lock.json
target/debug/veyndo --project-check /tmp/veyndo-purchase.lock.json
target/debug/veyndo --project-plan "$examples/physical.json" /tmp/veyndo-purchase.lock.json
```

Der [Vergleich](../../crates/host/src/plan.rs) ergänzt in diesem Beispiel Katalog, Bestandsreservierung, Versand und Zahlungen. Er zeigt geänderte Anbieter, betroffene Tabellen und Migrationsdateien, neue und entfallene Zugänge, Rechte, Freigaben und Ereignisse. Eine fehlende Voraussetzung sperrt den betroffenen Vorgang in der Auswahl. `--project-check` löst den gespeicherten Stand erneut auf. Eine nachträglich neu berechnete Prüfsumme kann den Abgleich mit den Quellen des Builds nicht ersetzen.

Für aktive Apps im aktuellen Mandanten dient `merchant.project.resolve`. Der Aufrufer benötigt `apps.read`. Das Beispiel setzt eine installierte App `fixture_shop` in Version 1.x voraus.

```json
{
  "desired": {
    "format": 1,
    "capabilities": [
      {"id": "catalog.resources", "version": "^1"},
      {"id": "app.fixture_shop", "version": "^1"}
    ]
  }
}
```

Das [Lesen der aktiven Pakete](../../src/project/installed.rs) verwendet die vorhandenen Paketverträge und die Anbieterwahl des App Dienstes. `previous` vergleicht zwei Definitionen auf demselben aktuellen Bestand. `expectedLockSha256` lehnt eine zwischenzeitlich geänderte Auswahl ab. Die Prüfung umfasst keine Reservierung. Rechte und die noch ausstehende Prüfung externer Dienste stehen getrennt vom gespeicherten Stand in `currentAdmission` und `runtimeReadiness`. Ein Zahlungsausfall ändert dadurch die Prüfsumme nicht. `providerHealth` bleibt ausdrücklich `notProbed`.

* [x] [Profiltests](../../scripts/testing/project_profiles.py) vergleichen alle neun Übergänge der drei Beispiele, erkennen manipulierte Dateien und Änderungen am Quellstand.
* [x] [Mandantentests](../../scripts/testing/project_workspace.py) prüfen den vollständigen Katalog über MCP. Zwei Rollen erhalten denselben Stand und verschiedene erlaubte Aktionen. Ein fremder Mandant kann die App nicht auflösen. Der Entzug von `apps.read` wirkt in der laufenden Sitzung.
* [x] [App Freigabe](../../scripts/app_consent.py) lehnt nach einem genehmigten Update die frühere Prüfsumme ab. Der [Test mit signierten Paketen](../../scripts/app_agent_packages.py) vergleicht Anbieter und Version mit der tatsächlichen Portbelegung.

Die Auflösung aktiviert keine Module und führt keine Migrationen aus. Sie zeigt die zum jeweiligen Modul gehörenden Migrationen. Welche davon eine laufende Datenbank noch braucht, entscheidet der Installationsweg. Die Durchsetzung im Betrieb, die Freigabe einer konkreten Änderung und der Nachlauf alter Verpflichtungen bleiben in A04, A09 und A10.

## Prüfumfang

* `cargo test --locked --workspace` ergab 1.440 bestandene und vier ignorierte Tests. Formatierung und Clippy waren erfolgreich. Im Frontend bestanden 1.353 Tests.
* `python3 scripts/testing/operation_contracts.py --check`, `python3 scripts/event_contracts.py` und `python3 scripts/testing/workspace_boundaries.py` prüfen Verträge, Ereignisse und Grenzen.
* `scripts/app_consent.py`, `scripts/app_agent_packages.py`, `scripts/commerce.py` und `scripts/schema_contracts.py` liefen gegen den kompilierten Server mit temporärem PGlite. 22 Prüfungen des Kaufwegs und die Vertragstests für 468 Routen und 228 Werkzeuge bestanden. Externe Dienste waren abgeschaltet. Die Tests akzeptieren definierte Ablehnungen und melden fehlende Dienste gesondert. Getrennte Datenbankrollen und parallele Transaktionen erfordern die reguläre PostgreSQL Umgebung.
* `python3 scripts/formal.py --check` bestätigte die bestehenden 74 Regeln in 229.207 Vergleichsfällen. Projektauflösung und Ergebnisprüfung liegen außerhalb des formalen Beweises.
