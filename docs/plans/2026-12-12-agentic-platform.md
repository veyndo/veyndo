# Veyndo · Das Unternehmen als ausführbares Modell

**Strategischer Plan · 14. Dezember 2026 · Entwicklungsstand auf `feature/semantic-kernel-01`**

Ein Unternehmen soll seine Arbeitsweise verändern können, ohne für jede Änderung auf die nächste Version seiner Software zu warten. Der Unternehmer beschreibt das gewünschte Ergebnis, die Grenzen und die Entscheidungen, die bei Menschen bleiben. Veyndo soll aus dem aktuellen Modell einen Weg ableiten, fehlende Fähigkeiten entwickeln, die Wirkung in einer isolierten Kopie prüfen und nach Freigabe am tatsächlichen Ergebnis lernen.

**Der strategische Vorteil entsteht über mehrere Durchläufe.** Jede geprüfte Fähigkeit soll auch für ein späteres, anders formuliertes Ziel verwendbar sein. Jede beobachtete Abweichung soll das nächste Vorhaben besser begründen. Der Maßstab dafür ist eine neue, zuvor unbekannte Anforderung, die ohne Änderung am Plattformkern erfüllt wird.

**Wo wir stehen.** M0 bis M4 sind für die unten beschriebenen Grenzen abgenommen. Veyndo kann ein Ziel planen, fehlende Fähigkeiten als private Erweiterung ergänzen und Wissen mit ausführbaren Schritten verbinden. Jetzt kann es auch mehrere Änderungen am selben Stand vergleichen. Es zeigt vorab, welche Zielwerte sich ändern würden. Nach Freigabe prüft es am tatsächlichen System, ob diese Werte erreicht wurden.

**Nächstes Paket 5A.** Wir müssen zwei Fragen getrennt beantworten. Hat Veyndo die beabsichtigte Änderung korrekt umgesetzt? Und hat diese Änderung tatsächlich etwas verbessert? Für die zweite Frage halten wir vor der Freigabe fest, welche Wirkung wir erwarten, woran wir sie erkennen und wann wir den Versuch abbrechen. Erst dann lassen sich spätere Ergebnisse als Beleg für eine Verbesserung verwenden.

## Ein Kreislauf mit sechs Fähigkeiten

Das Diagramm zeigt die Zielarchitektur. Der erreichte Stand ist für jedes Paket weiter unten ausgewiesen.

```mermaid
flowchart TD
    G["Ergebnis und Grenzen festlegen"] --> W["Wissen und Belege prüfen"]
    W --> P{"Lässt sich das Ziel planen?"}
    P -->|Fähigkeit fehlt| E["Erweiterung erzeugen und prüfen"]
    E --> R["Unabhängig freigeben und privat installieren"]
    R --> W
    P -->|Plan vorhanden| S["Alternativen in einer Kopie simulieren"]
    S --> F{"Änderung freigegeben?"}
    F -->|Nein| G
    F -->|Ja| A["Mit aktuellen Rechten ausführen"]
    A --> B{"Wirkung belegt?"}
    B -->|Unklar| U["Anhalten und Wirkung klären"]
    B -->|Ja| L["Erwartung mit Wirkung vergleichen"]
    L --> G
```

| Fähigkeit | Was der Kern wissen oder leisten muss | Woran wir es erkennen |
| --- | --- | --- |
| Verstehen | Wissensgraph, Verträge, Ressourcen, Rechte und beobachteten Zustand im jeweiligen Mandanten verbinden | Jede verwendete Aussage hat Quelle, Gültigkeitsbereich und Version. Unbekanntes bleibt sichtbar. |
| Planen | Vom gewünschten Ergebnis rückwärts über typisierte Abhängigkeiten planen | Die Auswahl erklärt Voraussetzungen, Alternativen, fehlende Fähigkeiten und Grenzen. |
| Erschaffen | Eine Lücke als prüfbaren Auftrag ausdrücken, vorhandene Anbieter nutzen oder eine Erweiterung erzeugen | Ein unabhängiger Prüfer kann eine inkompatible Lösung ablehnen. Nach Installation wird das unveränderte Ziel erneut geprüft. |
| Simulieren | Denselben Auftrag in versionierten Kopien unter gleichen Annahmen ausführen | Unterschiede lassen sich reproduzieren. Externe Wirkungen bleiben abgeschaltet. |
| Ausführen | Einen freigegebenen Plan mit aktuellen Rechten ausführen, Beobachtungen sichern und Unterbrechungen überstehen | Ein Rechteentzug stoppt weitere Arbeit. Eine unklare Wirkung löst keine automatische Wiederholung aus. |
| Lernen | Erwartung und tatsächliche Wirkung vergleichen und eine Änderung vorschlagen | Neue Daten bestätigen oder widerlegen die Verbesserung. Eine Veröffentlichung erfordert eine eigene Entscheidung. |

## Gemeinsame Architektur

Das Modell hat vier miteinander verknüpfte Teile. **Wissen** beschreibt Zusammenhänge und Annahmen. **Verträge** definieren mögliche Handlungen und deren Voraussetzungen. **Beobachtungen** halten fest, was eine geprüfte Quelle in einem bestimmten Zustand geliefert hat. **Ziele** beschreiben, welche Beobachtungen als Erfolg gelten. Eine Behauptung im Wissensgraphen allein darf weder eine Berechtigung erteilen noch ein Ergebnis bestätigen.

Der [gemeinsame Compiler](../capability-synthesis.md) verbindet bereits native Programme und die Installationsreihenfolge von Erweiterungen über dieselbe Suche. Der Planer kann jetzt einen explizit geprüften Verweis aus einer Erweiterung als Eingabe für eine eingebaute Funktion verwenden. Der Wissensgraph ist noch kein vollständiges ausführbares Unternehmensmodell. Die Eigentümer der Daten und Operationen behalten die fachliche Entscheidung. Der bestehende Auftragsdienst, seine Belege und der Paketinstaller bleiben die einzigen Ausführungswege.

## Arbeitsreihenfolge und Abnahme

Die folgende Reihenfolge steuert die Entwicklung. Die älteren Versionsziele weiter unten bleiben als Anforderungen erhalten. Frühere Zeitfenster und Beispiele bestimmen die Reihenfolge der Arbeiten nicht mehr. Auch bei M4 und M5 gilt der Fokus dem allgemeinen Kern. TRANSCEND bleibt zurückgestellt.

| Meilenstein | Arbeitspakete in Reihenfolge | Abnahme vor dem nächsten Meilenstein | Stand |
| --- | --- | --- | --- |
| M0 · Komposition | 0A Vertragsgraph und Suche. 0B Übersetzung in Programme und Paketabhängigkeiten. 0C Unabhängiger Abgleich. | Alle 3.584 kleinen Graphanfragen stimmen bei Erreichbarkeit und minimaler Aufrufzahl mit der Vorwärtssuche überein. | Für den begrenzten Suchraum erfüllt, siehe [b7f77565](https://github.com/veyndo/veyndo/commit/b7f77565). |
| M1 · Nachweisbare Ergebnisse | 1A Typisierte Zielbedingungen und Beobachtungen. 1B Prüfung an echten und wiederhergestellten Belegen. 1C Unterbrechung und unklare Wirkung. | Ein technisch erfolgreicher Aufruf kann ein Ziel verfehlen. Fehlende Belege bleiben offen. Nach Neustart entstehen weder zusätzlicher Schreibvorgang noch erfundener Erfolg. | Für deklarierte Beobachtungen und die beiden geprüften Unterbrechungen erfüllt. |
| M2 · Erweiterung aus einer Lücke | 2A Fehlende Schnittstelle und Version ermitteln. 2B Passende Fähigkeiten aus Beispielen erzeugen und mit getrennten Gegenproben prüfen. 2C Unabhängig freigeben, installieren und denselben Auftrag erneut auflösen. | Ein unbekanntes Ziel wechselt von offen über geprüft zu erfüllt. Falsche Version, manipulierte Prüfung, fehlende Freigabe oder fehlende Rechte verhindern den Abschluss. | Für private deklarative Erweiterungen mit vorgegebenen Verläufen erfüllt. |
| M3 · Ausführbares Unternehmensmodell | 3A Wissensquellen mit überprüfbaren Aussagen und Herkunft verknüpfen. 3B Mehrere Instanzen, Revisionen und Zustandsübergänge ausdrücken. 3C Native und installierte Fähigkeiten in einem Plan kombinieren. | Eine neue Anforderung ist ohne Kernänderung ausführbar. Ein Entzug während des Laufs sperrt alle abhängigen Schritte. Unabhängige Zweige bleiben planbar. | 3A bis 3C im beschriebenen Umfang erfüllt. Geprüft mit Dokumenten und privaten Erweiterungen. |
| M4 · Vergleichbare Zukunft | 4A Modell und Ausgangszustand einfrieren. 4B Alternativen unter identischen Annahmen ausführen. 4C Konflikte, selektive Übernahme und Rückkehr prüfen. | Zwei Wiederholungen liefern dieselbe nachvollziehbare Differenz ohne Außenwirkung. Änderungen im Original erzwingen eine neue Prüfung. | 4A bis 4C für die geprüfte Konfiguration erfüllt. Reale Folgewirkungen bleiben offen. |
| M5 · Lernen aus Wirkung | 5A Erwartung vorab festhalten. 5B Tatsächliche Wirkung samt Unsicherheit messen. 5C Verbesserung auf unabhängigen Daten prüfen. | Ein schlechter Vorschlag wird verworfen. Ein bestätigter Vorschlag gelangt mit Belegen zur Freigabe. | Offen |
| M6 · Unabhängige Gesamtabnahme | 6A Neue Anforderung durch Dritte. 6B Zweiter Mandant und anderes Modell. 6C Rechteentzug, Wiederanlauf und Rücknahme. | Der vollständige Kreislauf funktioniert ohne neue Sonderlogik im Kern. Ein unabhängiger Prüfer kann ihn wiederholen. | Offen |

**Arbeitsregel für jedes Paket.** Zuerst die allgemeine Fähigkeit und ihre Grenzen festlegen. Dann in den bestehenden Kern einbauen, mit wechselnden Verträgen und Gegenproben prüfen und am realen Ausführungspfad nachweisen. Erst danach weitere konkrete Anwendungsfälle bearbeiten. Ein Meilenstein bleibt offen, solange eine Abnahme fehlt. Der Status nennt Code, Nachweis und Restlücke.

## Arbeitsliste und Zuständigkeiten

**Nachweise für M1 und M2.** Die Abnahme von M1 und M2 ist für den beschriebenen Umfang in [capability_runtime.py](../../scripts/capability_runtime.py) reproduzierbar. Die Integration umfasst zwei separate Benutzer im selben Testmandanten, zwei abhängige Pakete, einen erzwungenen Verlust des letzten Vertrags, einen gesperrten Benutzer und zwei Prozessabbrüche. Das ist noch keine unabhängige Gesamtabnahme nach M6.

Die Nummern verweisen auf die Meilensteine oben. Der nächste Schritt ist jeweils das erste offene Paket mit erfüllten Voraussetzungen.

### M1 · Ziel und Ergebnis

- [x] **1A · Compiler.** `expect` drückt prüfbare Bedingungen aus. `after` bindet eine Beobachtung an ihre Vorgänger. Unzulässige Felder und Zyklen ergeben keinen auswählbaren Plan. [Implementierung und Gegenproben](../../crates/commerce-ir/src/program/outcome.rs)
- [x] **1B · Worker.** Freigegebene und wiederhergestellte Ergebnisse durchlaufen dieselbe Prüfung von Schema und Identität. Ein Auftrag ohne Prüfbedingung liefert keinen positiven Zielentscheid. [Ausführung](../../src/agent_runs/commerce.rs)
- [x] **1C · Wiederanlauf.** Einen aktiven Worker unmittelbar vor dem Speichern des Belegs und nach dem Speichern vor dem Abschluss beenden. Im ersten Fall bleibt der Zustand unklar, im zweiten wird der Beleg wiederverwendet. In beiden Fällen genau eine Änderung. [Datenbanktest](../../scripts/capability_runtime.py)

**Grenze.** Der Nachweis gilt für die geprüften Unterbrechungen und deklarierte Vergleiche mit Pflichtfeldern. Er begründet keine Garantie für beliebige externe Wirkungen. Ein unklarer Zustand muss aufgeklärt werden.

### M2 · Erweiterung

- [x] **2A · Auflösung.** Ein Ziel benennt die benötigte Schnittstelle und den Versionsbereich. Die Auswahl beschränkt sich auf benötigte Module und ihre Abhängigkeiten. [Auflösung](../../src/capabilities/extension/targets.rs)
- [x] **2B · Erzeugung.** Aus bereitgestellten positiven Verläufen leitet der Compiler Datentypen, Pflichtfelder und Übergänge ab. Getrennte Prüfbeispiele testen erlaubte und verbotene Übergänge. [Compiler](../../crates/commerce-ir/src/examples.rs) und [Prüfung](../../src/capabilities/extension.rs)
- [x] **2C · Installation.** Ein zweites Konto prüft die Änderung. Der Installer liest die gespeicherten Verträge in derselben Transaktion neu und prüft das Ziel erneut. Abnahme verlangt Rücknahme bei Verlust des letzten Vertrags, erneute Abfrage ohne neue Installation und Abweisung eines gesperrten Nutzers. [Installer](../../src/capabilities/extension/admission.rs)

**Grenze.** Der Compiler erhält strukturierte Verläufe und getrennte Gegenproben von außen. Automatisches Beschaffen dieser Informationen und neuartige Implementierungen außerhalb des deklarativen Modells bleiben offen. Die Verfügbarkeit eines Anbieters sagt noch nichts über das Ergebnis eines Aufrufs aus.

### M3 · Eine gemeinsame Sprache für Wissen und Handlung

| Paket | Voraussetzung und Eigentümer | Konkreter Auftrag und Gegenprobe |
| --- | --- | --- |
| 3A · erfüllt für Textstellen | M1, [Wissen](../knowledge-workspace.md) und [Compiler](../../crates/commerce-ir/src/program.rs) | Eine Aussage mit Mandant, Quelle, Revision, Zweck und Herkunft an den Plan binden. Vor dem Gebrauch die Quelle erneut prüfen. Eine Änderung, ein Widerruf und eine gleichnamige fremde Quelle müssen die Aussage unbrauchbar machen. |
| 3B · erfüllt für benannte Aufrufe | 3A, [Komposition](../../crates/commerce-ir/src/synthesis.rs) | Mehrere Aufrufe derselben Fähigkeit über unterschiedliche Ressourcen und Revisionen darstellen. Zwei Instanzen mit gleichem Typ müssen getrennt bleiben. Eine neue Revision darf nur abhängige Belege entwerten. |
| 3C · erfüllt für geprüfte Verweise | M2 und 3B, [Registry](../../src/capabilities/registry.rs), App Gateway und Worker | Einen geprüften Ausgabevertrag eines installierten Anbieters an einen nativen Eingang binden. Die Verbindung muss Typ, Identität, Version und Rechte über einen Neustart erhalten. Den Anbieter während des Laufs sperren und den abhängigen Schritt vor der Wirkung stoppen. |

**Nachweis 3A.** Der [Compiler](../../crates/commerce-ir/src/program/basis.rs) bindet den Zweck und die genaue Fundstelle an einen Schritt. Der [Worker](../../src/capabilities/runner.rs) liest die Quelle im aktuellen Mandanten erneut. Im [Integrationstest](../../scripts/capability_runtime.py) wurde eine gültige Quelle nach der Freigabe zurückgezogen. Keiner der beiden geplanten Schritte lief an.

**Nachweis 3B.** Der [Planer](../../crates/commerce-ir/src/program/derive.rs) gibt jeder Verwendung einer Fähigkeit eine eigene Kennung. Im Test lief dieselbe Funktion für zwei verschiedene Objekte mit eigenen Versionen. Eine Änderung am ersten Objekt änderte die Prüfwerte genau für dessen Zweig. Im zweiten Zweig blieben sie gleich. Vertauschte Objekte, falsche Versionen, fehlende Produzenten und zyklische Abhängigkeiten scheiterten. Ein [unabhängiger Vergleich](../../scripts/testing/commerce_ir.py) prüfte alle 64 möglichen Vorwärtsgraphen auf vier fest angeordneten Aufrufen. Bei jeder der 256 einzelnen Versionsänderungen stimmte die Menge der betroffenen Aufrufe überein.

**Nachweis 3C.** Ein privater Anbieter lieferte zwei Verweise. Der [Adapter](../../src/capabilities/extension/projection.rs) prüfte die Verweise und der [Worker](../../src/agent_runs/commerce.rs) verwendete sie in derselben Ausführung für zwei native Lesevorgänge. Mit gültigem Anbieter führte der Worker nach einem erzwungenen Neustart die Folgeänderung genau einmal aus. Mit entzogener Installation blieb sie aus. Eine unabhängige Aufgabe konnte separat erneut geplant werden. Eine konkurrierende Änderung an der gelesenen Quelle scheiterte während der Schreibfreigabe. Nach einem Abbruch und zwischenzeitlicher Archivierung der Quelle erkannte der Worker die veraltete Version und stoppte die Änderung.

**Grenze.** Die Herkunft einer Aussage ist prüfbar, ihre inhaltliche Richtigkeit bleibt offen. Verknüpft werden derzeit vorab benannte und bestätigte Dokumentverweise oder Produktkennungen aus einer begrenzten Liste. Der vollständige Test nutzte Dokumentverweise. Bei einem Konflikt stoppt der laufende Auftrag. Unabhängige Zweige lassen sich neu planen und freigeben. Automatische Fortsetzung, freie Übertragung beliebiger Daten und das unbeschränkte Erzeugen neuer Programme bleiben offen.

### M4 · Vergleichbare Zukunft

Die Vergleichseinheit ist eine Entscheidung mit ihren Voraussetzungen. Veyndo hält fest, was bei einer Entscheidung bekannt war, welche Annahmen der Nutzer gemacht hat und welche Werte sich ändern sollten. Der historische Vergleich und die heutige Erlaubnis zur Ausführung haben unterschiedliche Gültigkeit.

- [x] **4A · Ausgangszustand erfassen.** Der [Adapter](../../components/studio/src/service/staging/comparison.rs) liest Original und Arbeitskopie in einer konsistenten Datenbanktransaktion. Er bindet die beobachteten Werte, Versionen, Regeln, installierten Verträge, den Akteur und seine Rechte an den Vergleich. Ein verschlüsselter Beleg erlaubt das spätere Nachrechnen im selben Berechtigungskontext.
- [x] **4B · Alternativen vergleichen.** Der [Rechenkern](../../components/studio/src/domain/decision.rs) bewertet den unveränderten Stand und bis zu 16 Varianten mit denselben Zielbedingungen. Er zeigt für jede Variante, welche Werte sich ändern und welche Ziele offen bleiben. Der Kern hat keinen Zugriff auf Uhr, Zufall, externe Dienste oder Schreiboperationen.
- [x] **4C · Geprüfte Änderung übernehmen.** Die [Freigabe](../../components/studio/src/service/staging/release.rs) ermittelt die gewählten Einheiten samt Voraussetzungen aus dem Beleg. Sie prüft Rechte, Zustand und Zielergebnis erneut. Die zuständigen Dienste führen die Änderung aus. Abweichungen beim erneuten Lesen verhindern den Abschluss der gesamten Transaktion. Nur wenn PostgreSQL den Abbruch wegen einer parallelen Änderung bestätigt, darf Veyndo den gesamten Vorgang samt Prüfung erneut beginnen. Eine Rücknahme braucht einen neuen Vergleich und eine eigene Freigabe.

**Nachweis.** Die [Integration](../../scripts/staging.py) prüft zwei Änderungen und eine Wissensquelle in einem isolierten Mandanten. Die erste Variante verfehlt das gemeinsame Ziel. Die zweite bezieht die notwendige Änderung mit ein. Nach Archivierung der Quelle bleibt der alte Vergleich reproduzierbar, die Übernahme scheitert. Separate Gegenproben entziehen Schreibrechte und deaktivieren einen Anbieter. Ein neu geprüfter gemeinsamer Stand und seine Rücknahme stimmen jeweils mit den vorausberechneten Beobachtungen überein. Im zweiten Versuch bleibt der abgewählte Entwurf privat. Ein erzwungener Datenbankabbruch nach dem Schreiben führt zu zwei Versuchen und genau einer gespeicherten Veröffentlichung. Die [Lean Aussagen](../../proof/Commerce/Claims/Agents.lean) decken die logische Freigabebedingung ab. Die Datenbank und die fachliche Richtigkeit des Modells bleiben außerhalb dieses Beweises.

**Grenze.** Der [Vertrag](../capability-synthesis.md#from-a-frozen-comparison-to-an-observed-release) vergleicht Kombinationen vorgemerkter Konfigurationsänderungen. Je Einheit gibt es pro Umgebung einen Entwurf. Der Anwender gibt Beobachtungen, Ziele und Abhängigkeiten vor. Die Freigabe gilt für die gesamte ausgewählte Einheit, die Zielprüfung nur für die benannten Werte. Die Rücknahme umfasst die letzte reversible Änderung an Produkttexten oder der Überschrift einer Experience. Reale Nachfrage, operative Bestände und beliebige externe Abläufe werden hier nicht simuliert. Ein erfülltes Konfigurationsziel belegt noch keine wirtschaftliche Wirkung.

### M5 und M6 · Weitere Arbeitspakete

**Architektur für M5.** Der vorhandene [Versuchsplan](../../components/intelligence/src/domain/experiment_model.rs) kennt bereits Kontrollgruppe, Laufzeit, Nachlauf und Mindestgröße. Die [Auswertung](../../components/intelligence/src/store/experiments.rs) berücksichtigt unter anderem zurückgezogene Beobachtungen und vorzeitigen Abbruch. Diese Logik ist heute an bestimmte Versuche gebunden. Was fehlt, ist die dauerhafte Verbindung einer beliebigen geprüften Entscheidung mit ihrer späteren Wirkung.

Für 5A werden Modell, gewählte Variante, erwartete Wirkung und Messverfahren vor dem ersten Versuch gemeinsam versioniert. Die Freigabe verknüpft diesen Stand mit der tatsächlichen Veröffentlichung. Für 5B liefern die jeweiligen Datenquellen Beobachtungen mit Herkunft. Für 5C dürfen die zur Auswahl verwendeten Beobachtungen nicht noch einmal als unabhängige Bestätigung zählen. Auch negative und unklare Ergebnisse bleiben erhalten. Ein realer Versuch erfordert die ausdrückliche Freigabe des Verantwortlichen.

| Paket | Eingang | Ergebnis und Gegenprobe |
| --- | --- | --- |
| 5A · als Nächstes | M4, Vergleich und gewählte Variante | Erwartung, Messgröße, Datenquelle, Vergleichsgruppe, Zeitfenster und Abbruchkriterien vor dem Versuch an die Entscheidung binden. Nachträgliche Änderungen erzeugen einen neuen Versuch. |
| 5B | 5A, tatsächliche Beobachtungen | Herkunft, Verzögerung und Unsicherheit pro Beobachtung erfassen. Fehlende, doppelte oder zu frühe Daten dürfen keine Verbesserung vortäuschen. |
| 5C | 5B, unabhängige Prüfung | Einen Vorschlag gegen zurückgehaltene Daten prüfen. Eine Verschlechterung wird verworfen. Ein bestätigter Vorschlag gelangt mit Belegen zur menschlichen Entscheidung. |
| 6A | M5 | Eine außenstehende Person wählt eine unbekannte Anforderung. Änderungen am Kern während der Abnahme brechen den Versuch ab. |
| 6B | 6A | Das Artefakt in einem zweiten Mandanten mit anderem Modell und anderen Rechten reproduzieren. |
| 6C | 6B | Entzug, Neustart und Rücknahme protokollieren. Erst nach unabhängiger Wiederholung die Gesamtabnahme erklären. |

## Ausgangslage und frühere Arbeiten

Die folgenden Unterlagen dokumentieren die bisherigen Bausteine und die ursprünglichen Produktziele. Sie sind kein Nachweis für den vollständigen Kreislauf.

## Delivery record and remaining work

The [Atelier study](../venture.md) links one 500 item catalogue to three reviewed model drafts, application manifests, private installations, native quotes, paired economic experiments and a second round on fresh markets. [Try the offline demo](../venture-demo.html). The same app now accepts further groups of products under its locked manifest. The model families and settlement rules are specified by the operator. New capabilities, external author adoption and real merchant outcomes still require separate evidence.

On 14 December the [commerce pilot](../commerce-pilot.md) connected a generated business, a private native trial, a selected release, a synthetic checkout, aggregate feedback and a reviewed second price trial. The local run includes two real model drafts and a limited provider comparison. The evidence covers a vertical slice of the release train.

Only completed parts are struck out. An open acceptance test keeps its release gate open. See [the implementation guide](../commerce-ir.md) and [the six compiled examples with native cart runs](../business-demo.html). The initial commits on this branch correspond to the [first GitHub snapshot](https://github.com/veyndo/veyndo/commit/91fcc949fd5c733e4bcde976af2e9f73e3fa31c1).

| Release | Delivered and checked locally | Still open |
| --- | --- | --- |
| 2.0 | ~~Registry export, semantic ports, graph compiler, Studio preview, generated SDKs~~ | Remaining outputs, provider uncertainty, verified resource handoffs across all cohorts |
| 2.1 | ~~Four source formats, native views and actions, catalogue generation, buyer guides, workflow matrices, price probes, package locks~~ | General expressions and rules, signed upgrades with existing records |
| 2.2 | ~~Approved work digest, sandbox cursor, durable program admission, encrypted receipt path, recovery tests with an in memory journal~~. ~~Goal compiler, delegated scopes and budgets, verified branching, exhaustive bounded basket preflight, ranked fallback, Studio and CLI review, cancellation and offline replay~~ ~~Queued PostgreSQL recovery across a server restart and one bounded basket comparison with four models~~ | Mid effect restart and revocation tests, reconciliation for ambiguous effects, independent agent credentials, broader provider comparison, scheduling and broader write support |
| 2.3 | ~~Generated workspaces, named source merges, scoped shop revisions, live conflict review, presentation undo, limited page allocation and local fallback~~ ~~PostgreSQL stock concurrency, stale fork refusal, selective release and presentation rollback~~ | Versioned synthetic fixtures, shared error budget and independent schema and money rollout |
| 2.4 | ~~Provider schema, Studio and CLI authoring, capability resolution, independent test evaluation, static catalogue discovery, pinned imports from separate mirrors, sealed review and private install code, SDK examples~~ | Fresh provider trials, PostgreSQL installation and rollback evidence, external authors, hosted discovery and adoption |
| 2.5 | ~~Cohorts, native cart quotes, seeded demand, delayed settlement, replay, policy disqualification and paired outcomes~~ ~~Aggregate availability feedback, paired price selection with separate training and validation markets, private repricing and a second native trial~~ | Server clock, hidden challenges, independent model comparisons and live outcomes |
| 3.0 | ~~TRANSCEND adapter, native manifest checks, executable settings and record cases, seven original declaration files~~ | Selection constraints, original runtimes, full trace parity, external packages and performance measurements |

The current registry exposes 232 operations. 33 declare typed result projections. These cover the producer on 45 of 91 prerequisite edges. 120 semantic ports span 50 operations. Schema coverage does not establish a safe field transfer. Use `python3 scripts/testing/operation_coverage.py` for current numbers.

**Evidence.** Six authored business variants produce ten buyer journeys. The offline worker dispatches thirty calls through an in memory cart adapter with native quantity and price calculation. It reconstructs the cursor from receipts after every call, checking the dispatch count, product, quantity, currency, scale and gross total. The Studio test exercises explicit approval and a failing comparison. The separate database suite in `scripts/app_generation.py` requires PostgreSQL and HTTP listeners. Only that suite can demonstrate private provisioning and worker integration together. The existing license is unchanged.

**Delegated goals.** The [mission compiler and worker](../commerce-missions.md) turn an objective and merchant approved options into bounded roles. The [interactive lab](../mission-demo.html) replays 24 native runs across three catalogues. With two fixed model choices the original café run resumes eleven times. Native preflight identifies one failing path among three. Reserving three more calls for an allowed substitute covers all three paths at the same price limits. The recovered path resumes fourteen times. The team shares one private owner. The pilot covers one real provider comparison and queued restart. Independent agent credentials and comprehensive interruption coverage remain open.

**Reproducible market runs.** The [interactive demo](../business-demo.html) covers six versions of three businesses, twelve paired seeds each, 90 days per strategy and 27,532 simulated orders. Native cart prices feed a synthetic model. See [market assumptions and limitations](../world.md). There is no live performance claim.

**Acceptance demo.** From a clean checkout, an independent developer starts a synthetic shop, connects an agent of their choice and asks for a new business capability. The agent finds missing operations, builds a versioned package, creates both buyer and merchant experiences, tests it against a fork and submits a review. A second shop installs that package with a different model and different permissions. Neither shop needs a core patch. Revoke a grant halfway through the demo and the affected work must stop.

Use three unrelated reference businesses to prevent a solution tailored to one demo. Start with configurable furniture and dealer approval, then digital subscriptions and a wholesale catalogue with negotiated terms. A fourth, independently chosen business stays unseen until acceptance. Each must support an ordinary browser and an external agent. Start each with synthetic data and simulated payment. A real provider journey needs separate evidence.

## Original staffing assumptions and delivery process

The schedule below assumes three parallel workstreams of two engineers each, with shared product, design, operations and legal support. Weeks are relative to kickoff. These are estimates for pilot gates, not release dates. Reestimate after the first two weeks using measured throughput. Keep the existing server and component ownership. Each pull request must ship a usable path, a regression test, an upgrade note and a way to disable the new behavior.

| Track | Owns | First deliverable | Depends on |
| --- | --- | --- | --- |
| A · Contracts and execution | Registry, SDKs, IR, compiler, task worker, verification | Check one typed cart journey from Rust through an SDK | Existing domain owners |
| B · Product and ecosystem | App Studio, agent UX, registry, SDK onboarding, external adapters | An external developer reproduces the journey locally | A publishes versioned fixtures |
| C · Evidence and operations | Twins, experiments, benchmarks, releases, reliability | Record exact baseline, run negative controls, test interruption | Existing sandbox, outbox and payment ledger |

**Decision boundary.** The domain components retain price, inventory, order, tax, payment and approval authority. Models suggest a typed change. Every eventual write runs through the original handler with fresh rights, tenant, revision and budget checks. No extra ledger or queue. Keep current `v1`, Store API, MCP and protocol clients working. Introduce new representations behind explicit versions and compare old and new results before switching callers.

## Original first ten working days · acceptance checklist

| ID | Owner | Completed | Outstanding evidence or implementation |
| --- | --- | --- | --- |
| K1 | A | ~~Four native cart outputs, typed SDK handoff, registry, planner, OpenAPI and WIT~~ | Retain counterexamples as regression coverage |
| K2 | C | ~~Coverage export, nine contract mutations, offline SDK chain, live fixture in sdk_smoke~~ ~~Ran Python, TypeScript and Rust against a disposable PostgreSQL shop~~ | Retain in regression suite |
| D1 | B | | Observe three independent developers, time first call, extension and review, log every intervention |
| K3 | A | ~~Result schemas for merchant.order, merchant.run.create and knowledge.source.detail~~ | Complete identity, redaction and recoverable error fixtures for all admitted variants |
| K4 | C | ~~Wrong cart, stale revision, denied scope, changed owner and receipt replay controls in isolation~~ | Prove two shop boundaries, lost response recovery, revocation and durable event counts together |
| D2 | B | ~~CLI doctor, existing server sandbox bootstrap, scoped review and status commands~~ | Single local setup, first run measurements on macOS and Linux |
| K5 | A | ~~Versioned bindings, source and destination pointers, semantic and resource checks, guarded replay~~ | Add guarded optional bindings and extend the cohorts |
| K6 | A + B | ~~Studio and CLI compilation previews with separate approval, buyer trial review and result views~~ | Complete parity on missing inputs, compensation and live authority changes |
| K7 | C | ~~Recorded deterministic replay path~~ ~~Three completed runs each from four models on one basket choice, six uncertain jobs retained~~ | Remaining scenarios, identical IDs in different shops, variance, refusal quality, latency, cost and failures |
| Review | All | | Independent review of K1 through K7 and recorded decision for the next cohort |

The baseline at `64c4f8ad` had 227 operations, one declared result and 89 prerequisite edges from 54 producers. The first patch raised result coverage to five and covered eight edges. The counts at the top supersede that checkpoint. Prioritize remaining producers by production use and risk. Discriminate multiple success shapes or document exclusions. Empty schemas do not count.

## Release train and acceptance criteria

These sections retain the full design and release gates. Use the delivery record above for current status.

### 2.0 · Semantic kernel · weeks 1–6 · A and C

1. Keep input, result, problem type, facts, preconditions and effect classification beside each domain operation. Extend the existing export. Generate MCP discovery, SDKs, WIT and OpenAPI from it. Map HTTP v1 operation IDs to the corresponding owner where semantics agree. Test discrepancies instead of assuming protocol equivalence.
2. Add semantic types for scoped IDs, revision clocks, money with currency and scale, credentials, approvals and provider receipts. Require a binding to match the type and the identity of the resource. Do not equate any two strings. Distinguish ordering constraints, external prerequisites and actual value transfer.
3. Introduce separate results for admissibility, complete inputs, approval and execution readiness. A name earlier in a list cannot certify successful execution. Explicitly carry unresolved requirements through planning. Never infer approval from a valid plan.
4. Ship cohorts for cart, catalogue, order, automation, B2B, payment and apps. Preserve external uncertainty. A malformed provider result after a write requires reconciliation. Never automatically repeat a payment.

**Gate.** Every dependency producer on a released journey has validated output, typed bindings and a replay fixture. All declared writes have identified irreversible effects. Negative tests deliberately change one result field, actor, currency or revision. Block breaking changes through the existing component version check. Target full native coverage before declaring stable 2.0.

### 2.1 · CommerceIR and the compiler · weeks 4–10 · A and B

Extend the canonical Manifest and package contracts. Keep source intent, normalized intermediate representation and signed executable artifact as three separate records linked by digests. The first IR supports entities, fields, references, commands, events, typed expressions, decisions, state transitions, user views, policies, tests, resources and port imports. Use explicit versioned migrations and stable identifiers. Store display labels in the existing language system.

Compiler stages in order:

1. Parse and validate a size bounded document. Resolve package versions, namespaces and imports. Reject undeclared capabilities and cycles that have no bounded execution semantics.
2. Infer types, join required permissions and affected data, calculate effect summaries and check invariants. Require explicit human review for privilege expansion.
3. Emit the existing app manifest, native views, Flow definitions, WIT hooks, app data definitions, MCP contracts, tests and a change report. Use trusted templates for generated code. Keep arbitrary builds outside the serving process.
4. Run frozen examples and negative mutations. Sign the package digest and pin its dependencies. Install through the current app gateway. Recompiling identical inputs with a pinned toolchain must yield identical canonical artifacts.

**Gate.** A developer can build a new capability, install it in two shops, upgrade it with existing data, revoke one permission and revert a compatible version. A separate reader in another language passes the same conformance corpus. Unsupported operations produce explicit diagnostics with source paths.

### 2.2 · Agent runtime · weeks 6–12 · A and C

Extend `tasks`, existing run leases, worker checkpoints, outbox and agent grants. Persist a goal with owner, tenant, permitted objects, success measure, time horizon, budget, cancellation policy and an approved plan digest. Model provider and version are logged per decision. Keep private memory scoped to actor, shop, purpose and retention period.

* Lifecycle from proposed to validated, simulated, awaiting approval, running, reconciled and finished. Include cancelled, blocked and uncertain states. Interrupt after each boundary and resume from a recorded receipt.
* ~~Delegation checks scope containment and reserves parent budgets for every role during compilation. One cancellation covers the entire team.~~ Verify cascading revocation against PostgreSQL and separate credentials. A reviewer cannot approve its own proposed expansion of authority.
* Implement scheduled observations using the existing durable workers. Compare two interchangeable model providers and one local replay. Only an authorized executor invokes business operations. Separate external agents from local inference budgets.

**Gate.** Interrupt every transition in the reference journeys. No duplicate charge, wrong tenant mutation or spend past the authorized ceiling. Demonstrate cancellation during an in-flight call and reconciliation of an ambiguous provider response.

### 2.3 · Forkable shops and generated workspaces · weeks 8–15 · B and C

* ~~Record scoped versions for configuration, installed app manifests and schemas, workflows, views and knowledge units. Bind reviewed selections to their shop, fork, two baselines, current values and proposed result.~~ The lock is calculated from the stored snapshots. Add a portable clone archive with policy engine versions, signed publisher locks and reproducible synthetic fixtures.
* ~~Reconcile by stable resource ID. Show affected parts, both edits and conflicts in Studio and the CLI. Keep coupled commerce fields and ordered actions together.~~ The first split strategies cover catalogue copy, translations, layout headlines and automation names. Other native units remain atomic.
* ~~Publish through the original writers and keep the last reversible presentation delta per unit.~~ Inventory clocks, customer data, payment and order history remain outside the branch. ~~Ran the stock change and rollback scenario in `scripts/staging.py` against a disposable PostgreSQL shop.~~
* ~~Prepare and explicitly start limited page variants, refresh assignment under consent, return to control on missing pages, failed product requests or render exceptions.~~ Local fallback protects the current visit. A shared error threshold and automatic shop wide stop still require measured operational telemetry. See [review and rollout](../commerce-ir.md#shop-versions-and-limited-rollout).

Generate a merchant workspace and a buyer view from typed capabilities using existing A2UI and component slots. Support saved layouts and human edits, content language inheritance, accessibility, deep links, multiple devices and scope filtering. Disallow untrusted script execution in generated views. Repeat a journey after revoking access and changing the default locale.

**Gate.** ~~CLI and Studio consume the same diff. Conflicting edits to a shared part block publication.~~ Verify the inventory interleaving and real page exposure on a disposable shop. Exercise a global stop under an injected failure rate. Schema and money changes require independent rollout rules.

### 2.4 · Agents that extend the platform · weeks 11–18 · A and B

~~Resolve native operations, installed ports and signed mirror candidates. Compile missing workspaces from histories. Bind separate acceptance cases, derived screens, permissions and effects into the reviewed artifact. Require a second identity for the sandbox installation.~~ See [connected extensions](../commerce-ir.md#build-connected-extensions).

~~Provide CLI and Studio workflows, offline package checks, signed sources, license and host metadata, upgrade notes, revocable trust keys and examples in three SDKs.~~ ~~Build static catalogues, search verified sources by port or publisher and assemble the same pinned request from separate catalogues.~~ The [conformance kit](../extension-exchange.md) uses two synthetic publishers, five merchant checks and two independently signed sources. Hosted discovery, independent key governance and automated upgrades are open. Check authorship is a process requirement. The host enforces disjoint records and distinct reviewer identity.

**Gate.** Two third-party developers each implement a different extension without monorepo changes. One package consumes a versioned port from the other. Reject incompatible upgrades and undeclared privileged access. A user can reproduce the published result from the source bundle.

### 2.5 · Veyndo World and controlled learning · weeks 12–22 · C

Use the real Rust server and synthetic tenants as the environment. Inject a controllable clock at domain boundaries in test builds. ~~Generate opening inventory shocks, demand, competitors, failed payments, returns and delayed deliveries from seeds. Provide reset, observation, action, step, reward and trace export through a thin research client.~~ [World](../world.md) starts from native catalogue inventory and quotes. Full server execution remains open. Run ordinary agents against the same admitted operations. No production service depends on the research client.

1. Separate recorded regression tests, fresh model runs, synthetic market experiments and live causal evidence in every report. Keep benchmark labels and hidden fixtures inaccessible to agent tools.
2. Score completed goals, net contribution after returns and fulfillment, policy breaches, human interventions, latency and inference cost. Compare against a fixed policy and a human-reviewed plan with equal budgets. ~~A policy violation disqualifies a run regardless of reward.~~
3. ~~Test one synthetic day, 30 and 90 days, then one year against deterministic ledger replay. Publish replay seeds for public cases.~~ Rotate hidden cases and version each market model. Keep a challenge set with new businesses and new model providers.
4. Extend the existing experiment owner with preregistered hypotheses, one primary outcome, allocation, stopping rules, guardrails and delayed settlement. Run a real pilot only with explicit merchant approval. Store both negative results and their assumptions. Cross-shop sharing is opt-in and limited to reviewed, non-identifying templates.

**Gate.** Repeated seeded runs reproduce state and ledger totals under recorded actions. A stopped simulation cannot send real mail, initiate real payment or move live inventory. A successful simulation alone never changes a live shop. Publish uncertainty and inconclusive results.

### 3.0 · Portable commerce capabilities · weeks 16–28 · A and B

~~Read Shopware graphs and project WooCommerce and Magento settings through the pinned TRANSCEND compiler. Run normalized observations on native Veyndo declarations.~~ [Results](../portability.md) include all nine synthetic cases and nine of ten cases on upstream declarations. WooCommerce weight units lose their finite selection. This is an open difference. None of the three source platforms passes the full release gate.

Coordinate with [TRANSCEND](https://github.com/sthamann/shopware-transcend) through a versioned interchange specification. TRANSCEND owns parsing and compatibility hosts. Veyndo owns the target compiler, admission and runtime. Start with Shopware, then WooCommerce and Magento. Keep the Veyndo runtime useful without installing another commerce system.

| Class | Execution | Acceptance |
| --- | --- | --- |
| Native | Compiled IR and bounded WIT hooks | Equivalent domain outcomes, lifecycle and UI behavior on held-out traces |
| Hybrid | Explicit isolated residual service calls | Every residual declared, bounded and traced, failures recoverable |
| Compatibility | Original runtime in an isolated host | Named platform and version, supported entry points, measured latency |
| Unsupported | No installation | Exact missing hook, dynamic behavior or permission and a reproducible example |

Cover configuration, migrations, catalogue and tax context, cart recalculation, admin and storefront state, assets, translations, scheduled jobs and uninstall. Compare original and target systems on synthetic traces before each upgrade. Report functional coverage per entry point and affected journey. An unexecuted path remains unknown. Block native classification on any unexplained financial or authorization difference.

**Gate.** Run at least three independently authored and appropriately licensed extensions per source platform. Include one UI extension, one business rule and one integration. Publish a support matrix and measured cold start, throughput and p95 overhead against the unextended host. Opening an extension file or parsing its entry points does not count as successful execution.

## Open source and distribution · parallel from week 1

* **Weeks 1–2.** ~~Inventory tracked files, dependency locks, imported snapshots, declared images, asset hashes and the prior root license change.~~ [Distribution evidence](../distribution-review.md) records package coverage and the private service boundary. Check authorship and rights history. Record whether each contribution can be relicensed, needs consent or must be replaced. The current [license](../../LICENSE) stays in force until the applicable rights holders authorize a change.
* **Weeks 3–6.** ~~Propose Apache 2.0 for cleared kernel, IR, runtime, SDKs and conformance fixtures. Document a proposed decision process for governance, maintainers, compatibility policy, trademarks and security releases.~~ Obtain independent review and record the decisions. Offer a self-hostable reference setup with synthetic providers. Keep paid hosting, operations and support commercially separable.
* **Weeks 4–10.** Distribute signed binaries, images, SDK packages and a single local bootstrap. A new developer should reach the first agent call in under five minutes on a documented reference machine, including the first download. Report cold and warm starts separately. Avoid requiring access to private services.
* **Weeks 8–16.** ~~Document the [registry protocol, mirror tooling, extension tutorial and compatibility kit](../extension-exchange.md).~~ Recruit independent mirror operators and start with ten external teams. Track time to first working package, first upgrade, repeat contributors, independent installations and monthly active deployments with opt-in measurement. Publish the evidence before claiming adoption.

## Operating decisions and release evidence

| Risk | Required control | Stop or recover |
| --- | --- | --- |
| Correct operation applied to the wrong shop | Bind the user's intended shop and actor to plan, approval, effect and receipt | Block ambiguous targets, request clarification and discard stale approval |
| Two agents contend for a resource | Bind resource identity and expected revision, reserve budget transactionally | Replan from current state, preserve original intent |
| Response lost after a write | Durable idempotency key and effect receipt | Reconcile before resuming, never blind retry |
| A generated package requests more rights | Compare permissions and dependencies against the previous signed version | Require independent approval and pin the last safe version |
| Documentation or SDK drifts | Regenerate from compiled registry, validate negative controls and check clean diff | Fail the change and report the owning module |
| Regression in production | Shadow comparison, limited rollout, latency and error budgets | Disable new path, keep historical transactions and use forward repairs |

For every gate attach the commit, toolchain, fixture version, test command, failures, metrics, remaining exclusions and deployment scope. Test old clients against new servers and the reverse. Compare p95 and throughput under fixed load. Investigate any regression above 5% before release. Budget and latency thresholds are proposed pilot criteria.

## Reproduce the first patch

Run from the root with repository prerequisites and frontend dependencies installed.

```sh
cargo build --locked --bin veyndo
cargo test --locked --bin veyndo
cargo test --locked -p veyndo-checkout --lib
python3 scripts/testing/operation_contracts.py --check
python3 scripts/testing/operation_coverage.py
python3 scripts/structure.py
frontend/node_modules/.bin/tsc -p sdks/typescript/tsconfig.json
node sdks/typescript/tests/typed-cart.ts
python3 scripts/formal.py
python3 scripts/formal/mutations.py
```

For the server journey, follow [testing](../testing.md) with an isolated PostgreSQL fixture and built workspace binaries. Run `python3 scripts/verify_integration.py --only sdk_smoke agent_gateway` with that fixture. Check the [typed example](../../sdks/typescript/examples/typed-cart.ts) and [coverage check](../../scripts/testing/operation_coverage.py). The offline SDK test uses a stub transport and does not prove a database commit. Formal checks cover the extracted kernel policies. The new registry and result projection are tested Rust code outside that proof boundary.
