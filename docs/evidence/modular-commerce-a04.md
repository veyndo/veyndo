# A04 · Erster Betrieb mit zwei unterschiedlichen Modulsätzen

17. Dezember 2026 · [Plan](../plans/agent-commerce/UMBAUPLAN.md) · [Checkliste](../plans/agent-commerce/CHECKLIST.md) · [Projektauflösung](modular-commerce-a02-a03.md)

**A04 ist offen.** Der [Host](../../src/project/runtime.rs) kann in derselben Instanz ein Vollprofil und ein Profil ohne Firmeneinkauf bedienen. Das ist der erste durchgängige Fall für ein optionales Modul. Der Build und das Datenbankschema enthalten weiterhin alle Fachmodule.

## Was bereits läuft

* [x] Der Betreiber hinterlegt je Mandant einen [geprüften Projektstand](../../src/project/plan.rs). Vor dem Start von HTTP und Workern prüft Veyndo Versionen, Quellen, Verträge und die aufgelöste Auswahl. Doppelte Mandanten, manipulierte Prüfsummen und bisher nicht ausführbare Modulsätze brechen den Start ab. Ohne Konfiguration bleibt der Vollumfang erhalten. Nicht aufgeführte Mandanten behalten ebenfalls den Vollumfang.
* [x] Vor der Abschaltung liest der Host über den bisherigen Eigentümer die Firmen im Mandanten. Sobald eine Firma existiert, verweigert er die Abschaltung. Damit bleiben auch bestehende Budgets, Angebote und Freigaben erreichbar. Die Regel ist absichtlich konservativ, bis der Nachlauf alter Vorgänge implementiert ist.
* [x] Das [Register](../../src/capabilities/registry.rs) berücksichtigt das Projekt bei der Auflistung und Ausführung. Die [Planung](../../src/capabilities/planner.rs), das MCP Verzeichnis, die Ressource `commerce://capabilities`, `/api/capabilities`, die Studio Übersicht und die UCP Aushandlung verwenden dieselbe Auswahl. Die bestehende Autorisierung bleibt in Kraft.
* [x] Der [Befehlsweg](../../src/b2b/gateway.rs) sperrt direkte Händleraufrufe, Kundenaufrufe und den bestehenden App Rückruf für Bestellanforderungen. Auch Belegzugriff und Wiederherstellung prüfen die Installation. Die [Veröffentlichung](../../components/studio/src/service/staging/release.rs) prüft den Zielmandanten vor der Transaktion. Eine angehängte Vorschau mit bekanntem Hauptmandanten darf dessen Auswahl nur einschränken.
* [x] Studio erhält für seine Navigation die effektiv nutzbaren Rechte. Die gespeicherten Rollenzuweisungen bleiben unverändert. [Einstellungen](../../components/shop/ui/admin/settings/SettingsWorkspace.tsx) und [Kundenkonto](../../components/customers/ui/storefront/account/CustomerAccount.tsx) lesen die deaktivierten Module aus vorhandenen Antworten. Ein direkter Verweis auf einen abgeschalteten Bereich öffnet die Standardansicht.

## Lokale Projektdatei erzeugen

Die folgenden Befehle setzen ein fertig gebautes Programm und `jq` voraus. `plain-shop` steht hier für einen isolierten Testmandanten ohne Firmen.

```sh
work=$(mktemp -d)
target/debug/veyndo --capability-contracts |
  jq '{format: 1, capabilities: [.capabilities[] | select(.provider != "b2b") | .select]}' > "$work/desired.json"
target/debug/veyndo --project-lock "$work/desired.json" > "$work/lock.json"
target/debug/veyndo --project-check "$work/lock.json"
jq '[{tenant: "plain-shop", project: .}]' "$work/lock.json" > "$work/projects.json"
export VEYNDO_PROJECTS_FILE="$work/projects.json"
```

Beim nächsten Start liest der Host die Datei einmalig. Alle Prozesse derselben Umgebung müssen denselben geprüften Stand erhalten. Änderungen erfordern einen koordinierten Neustart. Ein abweichender Quellstand erfordert erneute Auflösung und Prüfung. Die Datei enthält keine Nutzerrechte und erteilt keine Freigabe. Für Umgebungen mit parallel betriebenen Versionen fehlt noch die gemeinsame, atomare Aktivierung.

## Abnahme vor Ort

* [x] [Integrationstest](../../scripts/project_runtime.py) im [Prüfregister](../../scripts/testing/suites.json). Zwei neue Mandanten laufen auf einem Server. Ohne B2B verschwinden die zugehörigen Operationen. Direkte Leseversuche, Firmengründung und Einstellungsänderung liefern HTTP 403. Mit B2B kann der zweite Mandant eine Firma anlegen. Ein anschließender Neustart ohne B2B für diese Firma scheitert am erwarteten Schutz.
* [x] Die [Tests des Kundenkontos](../../frontend/tests/unit/customer-account.test.tsx) prüfen beide Navigationszustände. Die [Einstellungen](../../frontend/tests/unit/settings-workspace.test.tsx) prüfen einen direkten Einstieg ohne Nachladen der abgeschalteten Funktion.
* [x] 1.441 Rust Tests bestanden, vier ignoriert. 1.354 Frontend Tests bestanden. Alle 19 separat baubaren Komponenten bestehen ihre eigenen Prüfungen. Die Abhängigkeitsprüfung meldet weiterhin 145 deklarierte Beziehungen ohne gegenseitiges Abhängigkeitspaar.
* [x] Alle 43 Kontrollen von `tenant_isolation` bestanden mit synthetischen Daten in PGlite. Für die SQL Prüfungen wurde der HTTP Prozess beendet und der zuvor gemeinsam genutzte Sitzungskontext mit `DISCARD ALL` zurückgesetzt. Die einzelnen Transaktionen der Rollenprüfung blieben unverändert. Unabhängige parallele Datenbankverbindungen und der konkurrierende Rechteentzug in `workspace_roles` benötigen weiterhin reguläres PostgreSQL.
* [x] Die 74 bestehenden formalen Regeln bestehen alle 229.207 Vergleichsfälle. 218 gezielt veränderte Regeln wurden abgewiesen. Die Auswahl der installierten Module und die zugehörigen Adapter bleiben außerhalb dieses Beweises.

## Was bis zur Abnahme von A04 fehlt

* [ ] Dieselbe Prüfung auf weitere optionale Module und ihre Aufrufer ausdehnen. Die übrigen Teilprofile aus A03 sind weiter Vorschauen.
* [ ] Jobannahme, Warteschlangen, App Erweiterungen und gespeicherte Abläufe je Modul über alle Prozesse hinweg prüfen. Ein gesperrter Rückruf allein belegt noch keine vollständige Abschaltung des Auftrags.
* [ ] Physische Abhängigkeiten über die zuständigen Ports auflösen und die getrennten Buildvarianten nachweisen. Die Abhängigkeiten in Checkout und Studio bleiben teilweise fest verdrahtet.
* [ ] Wechsel und Rückkehr über alle Replikate absichern. Bei bestehenden Verpflichtungen den gezielten Nachlauf anstelle der pauschalen Startsperre einführen. Die gemeinsame Abnahme erfolgt mit A09 und A10.
