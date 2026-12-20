# P0.1 · Ein Host ohne installierte Geschäftsfunktion

17. Dezember 2026 · [Architektur](../plans/agent-commerce/README.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md)

**Ergebnis.** Der technische Host lässt sich unabhängig bauen und starten. Der bestehende Server verwendet dieselbe Auflösung, Versionsprüfung und HTTP Laufzeit. Der kleine Build enthält keine weitere Veyndo Crate und keinen SQL Treiber. Sein einziger Dienst ist die Bereitschaft unter `GET /health`. Er verarbeitet keine Geschäftsdaten. Die Fachkomponenten sind im bisherigen Server weiterhin einkompiliert. Die freie Installation einer beliebigen Teilmenge bleibt Arbeit von P0.2.

## Ausprobieren

Aus dem Repository mit installiertem Rust ausführen. Die folgenden Befehle arbeiten in einem neuen temporären Verzeichnis. Sie benötigen weder Datenbank noch Zugangsdaten.

```sh
cargo build --locked -p veyndo-host
cargo tree --locked -p veyndo-host --edges normal
host="$PWD/target/debug/veyndo-host"
project=$(mktemp -d)
(
  cd "$project" || exit 1
  "$host" init empty &&
  "$host" --project-lock veyndo.json > project.lock.json &&
  "$host" --project-check project.lock.json &&
  BIND_ADDR=127.0.0.1:8787 "$host" --serve-project project.lock.json
)
```

In einem zweiten Terminal liefert `curl -fsS http://127.0.0.1:8787/health` den Status `ok` und die leere Modulliste. Strg+C beendet den Prozess. Für lokale Entwicklung löst `dev` die explizite `veyndo.json` bei jedem Start neu auf. Für einen überprüften Stand löst `--serve-project` die gespeicherten Wurzeln erneut auf und vergleicht den kompletten Stand einschließlich Prüfsumme mit den verfügbaren Anbietern. Die Datei enthält keine Berechtigung.

Der vorhandene **Server** `target/debug/veyndo` versteht dieselben Befehle und zusätzlich `init commerce` als Vorlage für den Vollumfang. Das separate Clientprogramm aus `sdks/cli` spricht mit einem laufenden Server. Die neue Projekterstellung gehört hier zum Serverprogramm. `init` überschreibt keine Projektdatei. `dev` ohne Projekt bricht ab. Ein Start ohne Argumente verwendet wie bisher alle im jeweiligen Programm enthaltenen Module. Der Shop braucht weiterhin seine Datenbank und die reguläre Konfiguration. Die ausdrückliche Auswahl eines leeren Projektes gilt für den Prozess. Sie ist keine Anweisung, einen vorhandenen Mandanten zu löschen.

## Was aus dem bisherigen Server ausgezogen ist

| Arbeit | Produktionsweg | Gegenprobe |
| --- | --- | --- |
| N01 | [Verträge und Abhängigkeiten](../../crates/host/src/lib.rs) und [Projektcompiler](../../crates/host/src/plan.rs) bedienen die lokale Auflösung, [Mandantenprofile](../../src/project/runtime.rs) und die [Planung mit aktiven Erweiterungen](../../src/project/installed.rs). | Die Programme vor und nach der Extraktion erzeugten für `account`, `purchase` und `physical` bytegleiche Pläne und gespeicherte Stände. Das gilt bei unveränderten Providerquellen. Die Quelle des Moduls `host` hat sich geändert. Alte Vollprofile benötigen daher eine neue Prüfung. |
| N02 | Der [neutrale Einstieg](../../crates/host/src/main.rs) liest über die [Prozessauswahl](../../crates/host/src/process.rs) einen leeren Stand. Kein Aufbau von Datenbank, Shop, Identitätsdiensten, Warteschlangen, Agenten oder Inferenz. | [Prozesstest](../../scripts/testing/host_process.py) startet je zwei Prozesse mit beiden Programmen, prüft die HTTP Antwort, sieben nicht registrierte Geschäftspfade und das Beenden. Fehlerhafte Auswahl, unerlaubte Prozessrollen und nach Manipulation neu berechnete Prüfsummen werden abgelehnt. |
| N03 | [Anwendungsstart](../../src/bootstrap.rs) und [Projektbindung](../../src/project.rs) nutzen dieselbe Auswahl, bevor der Fachbetrieb initialisiert wird. Der vollständige Dienst behält seine Regeln für Last, Freigaben, laufende Arbeit und Herunterfahren. | [Betriebstest](../../scripts/project_runtime.py) erzeugt den Vollstand über `init commerce` und startet mit diesem Stand vier verschieden konfigurierte Mandanten. Der bisherige Start ohne Argumente wurde separat mit Kauf und CLI geprüft. Eine nicht ausführbare Teilmenge wird vor dem Datenbankzugriff abgewiesen. |

## Reproduzierbare Abnahme

```sh
cargo build --locked --workspace --bins
python3 scripts/testing/workspace_boundaries.py
python3 scripts/testing/operation_contracts.py --check
cargo test --locked --workspace
```

Die [Projekttests](../../scripts/testing/project_profiles.py) prüfen alle 22 einzelnen Auflösungen und 16 gerichtete Vergleiche der vier Beispiele. Die [Abhängigkeitsprüfung](../../scripts/testing/workspace_boundaries.py) blockiert unter anderem neue Abhängigkeiten des Hosts zum Shop, zum Hauptprogramm und zum SQL Treiber. Ein zusätzlicher isolierter Build mit eigenem, anfangs leerem `CARGO_TARGET_DIR` bestand dieselben Startprüfungen.

**Prüfumfang vor Ort.** 1.441 Rust Tests bestanden, vier ignoriert. Rust Formatierung und Clippy über den Workspace bestanden. Die Suiten `commerce`, `cli_client` und `project_runtime` liefen mit der kompilierten Anwendung und einer temporären PGlite Datenbank. Die Sandbox verweigerte PostgreSQL 17 den gemeinsamen Systemspeicher. PGlite teilt eine Sitzung, deshalb lief die Prüfung mit einem Poolplatz und ohne aktive LISTEN Verbindung. Die ersten Versuche mit parallelen Sitzungen und Benachrichtigungen scheiterten in dieser Umgebung. Der Wiederholungslauf prüft keine konkurrierenden PostgreSQL Sitzungen oder Benachrichtigungen. Die regulären Integrationsprüfungen mit PostgreSQL bleiben erforderlich.

Die 74 bestehenden formal geprüften Regeln ergaben in 229.207 Vergleichsfällen keine Abweichung. Projektauflösung, eingebettete Anbieter, Prozessstart und HTTP liegen außerhalb der formalen Beweise.

## Nächste Grenze

Der Prozess kennt bisher leeren und vollständigen Start. Die bisherige Anwendung kann innerhalb des Vollstarts weiterhin Kasse und Firmeneinkauf je Mandant beschränken. Der nächste Nachweis N04 muss einen echten Anbieter unabhängig vom Vollprofil aktivieren und entfernen. Dazu müssen die ausführbaren Beiträge einer Fähigkeit an der öffentlichen Modulgrenze liegen. Ein bloßer Filter über den vorhandenen Operationskatalog erfüllt diese Bedingung nicht.
