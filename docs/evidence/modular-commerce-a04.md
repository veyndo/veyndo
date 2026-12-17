# A04 · Vier Modulsätze auf demselben Server

17. Dezember 2026 · [Plan](../plans/agent-commerce/UMBAUPLAN.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md) · [Projektauflösung](modular-commerce-a02-a03.md)

**A04 ist offen.** Der [Host](../../src/project/runtime.rs) lässt Firmeneinkauf und Kasse unabhängig voneinander zu. Der Build und das Datenbankschema enthalten weiterhin alle Fachmodule. Der Integrationstest erzeugt aus denselben 22 Verträgen vier Mandanten. Die Namen identifizieren nur die Testdaten. Die Auflösung kennt keine feste Liste dieser Geschäftsmodelle.

| Profil im Test | Module | Firma anlegen | Kassenkanal anlegen | Native Operationen im Katalog |
| --- | ---: | --- | --- | ---: |
| `full` | 22 | Ja | Ja | 228 |
| `retail` | 21 | Gesperrt | Ja | 196 |
| `wholesale` | 21 | Ja | Gesperrt | 208 |
| `plain` | 20 | Gesperrt | Gesperrt | 176 |

Die letzte Spalte zählt die Operationen vor der Prüfung der persönlichen Rechte. Das Beispiel prüft zusätzlich, dass die gemeinsame Warenkorbfunktion in jeder Auswahl erhalten bleibt.

## Was bereits läuft

* [x] Der Betreiber hinterlegt je Mandant einen [geprüften Projektstand](../../crates/host/src/plan.rs). Vor dem Start von HTTP und Workern prüft Veyndo Versionen, Quellen, Verträge und die aufgelöste Auswahl. Doppelte Mandanten, manipulierte Prüfsummen und bisher nicht ausführbare Modulsätze brechen den Start ab. Ohne Konfiguration bleibt der Vollumfang erhalten. Nicht aufgeführte Mandanten behalten ebenfalls den Vollumfang.
* [x] Vor der Abschaltung liest der Host über den bisherigen Eigentümer die Firmen im Mandanten. Sobald eine Firma existiert, verweigert er die Abschaltung des Firmeneinkaufs. Auch ein vorhandener Kassenkanal verhindert das Entfernen der Kasse. Das gilt ebenfalls für inaktive Kassen. Damit bleiben auch bestehende Budgets, Angebote und Freigaben erreichbar. Die Regel ist absichtlich konservativ, bis der Nachlauf alter Vorgänge implementiert ist.
* [x] Das [Register](../../src/capabilities/registry.rs) berücksichtigt das Projekt bei der Auflistung und Ausführung. Die [Planung](../../src/capabilities/planner.rs), das MCP Verzeichnis, die Ressource `commerce://capabilities`, `/api/capabilities`, die Studio Übersicht und die UCP Aushandlung verwenden dieselbe Auswahl. Die bestehende Autorisierung bleibt in Kraft.
* [x] Der [Befehlsweg](../../src/b2b/gateway.rs) sperrt direkte Händleraufrufe, Kundenaufrufe und den bestehenden App Rückruf für Bestellanforderungen. Auch Belegzugriff und Wiederherstellung prüfen die Installation. Die [Veröffentlichung](../../components/studio/src/service/staging/release.rs) prüft den Zielmandanten vor der Transaktion. Eine angehängte Vorschau mit bekanntem Hauptmandanten darf dessen Auswahl nur einschränken.
* [x] Die [Kasse](../../src/pos/gateway.rs), die [Kanalverwaltung](../../src/marketing/configuration_host.rs) und die Veröffentlichung prüfen dasselbe Profil. Ein abgelehnter Anlageversuch rollt die gesamte Transaktion zurück. Die [Kanalauswahl](../../components/marketing/ui/admin/channels/ChannelType.tsx) blendet den Kassentyp aus.
* [x] Der [Flow Builder](../../src/marketing/catalog.rs) und die Prüfung aktiver Abläufe berücksichtigen die Ereignisse aller installierten Anbieter. Ohne Kasse entfällt `pos.discount_changed`. `payment.state_changed` bleibt erhalten, weil auch das Auftragsmodul dieses Ereignis erzeugt. Eine abgeschaltete Regel lässt sich weiterhin stilllegen. Bereits gespeicherte Aufträge werden durch die Filterung des Katalogs nicht verworfen.
* [x] Studio erhält für seine Navigation die effektiv nutzbaren Rechte. Die gespeicherten Rollenzuweisungen bleiben unverändert. [Einstellungen](../../components/shop/ui/admin/settings/SettingsWorkspace.tsx) und [Kundenkonto](../../components/customers/ui/storefront/account/CustomerAccount.tsx) lesen die deaktivierten Module aus vorhandenen Antworten. Ein direkter Verweis auf einen abgeschalteten Bereich öffnet die Standardansicht.

## Studio ohne Kassenmodul bauen

* [x] [Manuelle Bestellungen](../../components/studio/src/service/manual_orders.rs) und die Kasse benutzen denselben [Checkout für Mitarbeiter](../../components/checkout/src/ports.rs). Die [Anbindung](../../src/checkout/assisted.rs) nutzt den vorhandenen Warenkorb, die gewählte Währung, Preisprüfung und Kauftransaktion. Erst der [Kassenadapter](../../src/pos/register_host.rs) ergänzt Kartenleser, Produktabfrage und Belegzugriff.
* [x] Bei der [Freigabe einer Vorschau](../../components/studio/src/service/staging/final_config.rs) konfiguriert der Host den Verkaufskanal über dieselbe Schnittstelle wie beim direkten Speichern. Der Host prüft den Zielmandanten und richtet eine erlaubte Kasse innerhalb der laufenden Transaktion ein.
* [x] Der isolierte Bau von Studio kommt mit 27 statt 28 abhängigen Crates aus. `cargo tree --locked -p veyndo-studio --edges normal` enthält auch indirekt kein `veyndo-pos`. Zwei neue [Gegenproben](../../scripts/testing/workspace_boundary_tests.py) fügen die Abhängigkeit direkt und unter anderem Namen ein. `python3 scripts/testing/workspace_boundaries.py` weist beide zurück.
* [x] Die beiden Mandanten ohne Kasse können über Studio auf Deutsch eine Bestellung prüfen und abschließen. Ein erneuter Aufruf liefert denselben Auftrag. Ein Kunde kann den internen Warenkorb auch mit dessen Kennung nicht laden. Eine Vorschau des Mandanten ohne beide Module verweigert Firmendaten und das Anlegen einer Kasse. Der anschließende Vergleich mit dem Hauptprojekt ist leer.

## Lokale Projektdatei erzeugen

Die folgenden Befehle setzen ein fertig gebautes Programm und `jq` voraus. `retail-shop` steht hier für einen isolierten Testmandanten ohne Firmen mit weiterhin verfügbarer Kasse.

```sh
work=$(mktemp -d)
target/debug/veyndo --capability-contracts |
  jq '{format: 1, capabilities: [.capabilities[] | select(.provider != "b2b") | .select]}' > "$work/desired.json"
target/debug/veyndo --project-lock "$work/desired.json" > "$work/lock.json"
target/debug/veyndo --project-check "$work/lock.json"
jq '[{tenant: "retail-shop", project: .}]' "$work/lock.json" > "$work/projects.json"
export VEYNDO_PROJECTS_FILE="$work/projects.json"
```

Beim nächsten Start liest der Host die Datei einmalig. Alle Prozesse derselben Umgebung müssen denselben geprüften Stand erhalten. Änderungen erfordern einen koordinierten Neustart. Ein abweichender Quellstand erfordert erneute Auflösung und Prüfung. Die Datei enthält keine Nutzerrechte und erteilt keine Freigabe. Für Umgebungen mit parallel betriebenen Versionen fehlt noch die gemeinsame, atomare Aktivierung.

## Abnahme vor Ort

* [x] [Integrationstest](../../scripts/project_runtime.py) im [Prüfregister](../../scripts/testing/suites.json). Vier neue Mandanten laufen auf einem Server. Ohne B2B verschwinden die zugehörigen Operationen. Direkte Leseversuche, Firmengründung und Einstellungsänderung liefern HTTP 403. Mit B2B können beide entsprechend ausgestatteten Mandanten eine Firma anlegen. Ein Kassenwarenkorb entsteht nur in den beiden Projekten mit Kasse. Die Prüfung kontrolliert über HTTP und MCP die verfügbaren Auslöser, prüft das Speichern von Abläufen und liest nach einem abgelehnten Schreibversuch den tatsächlichen Bestand erneut. Die beiden Neustartversuche ohne die jeweils noch benötigte Funktion scheitern am erwarteten Schutz.
* [x] Die [Tests des Kundenkontos](../../frontend/tests/unit/customer-account.test.tsx) prüfen beide Navigationszustände. Die [Einstellungen](../../frontend/tests/unit/settings-workspace.test.tsx) prüfen einen direkten Einstieg ohne Nachladen der abgeschalteten Funktion.
* [x] 1.441 Rust Tests bestanden, vier ignoriert. 1.356 Frontend Tests bestanden, einschließlich der [Auswahl des Kassentyps](../../frontend/tests/unit/sales-channel-workspace.test.tsx). Alle 19 separat baubaren Komponenten bestehen ihre eigenen Prüfungen. Die [Abhängigkeitsprüfung](../component-dependencies.md) meldet 144 statt 145 deklarierte Beziehungen ohne gegenseitiges Abhängigkeitspaar.
* [x] Mit derselben lokalen PGlite Testumgebung bestanden zusätzlich `staging` einschließlich Kassenfreigabe, `app_consent`, `app_agent_packages`, `commerce`, `b2b_ucp` und `schema_contracts` mit 468 Routen und 228 Werkzeugen. Die Checkout Tests nutzen simulierte Zahlungen.
* [x] Alle 43 Kontrollen von `tenant_isolation` bestanden mit synthetischen Daten in PGlite. Für die SQL Prüfungen wurde der HTTP Prozess beendet und der zuvor gemeinsam genutzte Sitzungskontext mit `DISCARD ALL` zurückgesetzt. Die einzelnen Transaktionen der Rollenprüfung blieben unverändert. Unabhängige parallele Datenbankverbindungen und der konkurrierende Rechteentzug in `workspace_roles` benötigen weiterhin reguläres PostgreSQL.
* [x] Die 74 bestehenden formalen Regeln bestehen alle 229.207 Vergleichsfälle. 218 gezielt veränderte Regeln wurden abgewiesen. Die Auswahl der installierten Module und die zugehörigen Adapter bleiben außerhalb dieses Beweises.

## Was bis zur Abnahme von A04 fehlt

* [ ] Die vollständigen Suiten `pos`, `b2b` und `workspace_roles` mit getrennten PostgreSQL Sitzungen abnehmen. In der lokalen Testumgebung blockierten eine Preisabfrage bei gesperrtem Kassenwarenkorb und die konkurrierenden Prüfungen für Bestellfreigabe und Rechteentzug.
* [ ] Dieselbe Prüfung auf weitere optionale Module und ihre Aufrufer ausdehnen. Die übrigen Teilprofile aus A03 sind weiter Vorschauen.
* [ ] Jobannahme, Warteschlangen, App Erweiterungen und gespeicherte Abläufe je Modul über alle Prozesse hinweg prüfen. Ein gesperrter Rückruf allein belegt noch keine vollständige Abschaltung des Auftrags.
* [ ] Physische Abhängigkeiten über die zuständigen Ports auflösen und die getrennten Buildvarianten nachweisen. Die Abhängigkeiten in Checkout und Studio bleiben teilweise fest verdrahtet.
* [ ] Wechsel und Rückkehr über alle Replikate absichern. Bei bestehenden Verpflichtungen den gezielten Nachlauf anstelle der pauschalen Startsperre einführen. Die gemeinsame Abnahme erfolgt mit A09 und A10.
