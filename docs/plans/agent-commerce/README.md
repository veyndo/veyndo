# Veyndo · Business Models as Software

**Verbindlich ist der [Masterplan P00–P10](MASTERPLAN.md).** Die historische Abnahme belegt keine Produktionsreife. [Aktueller Stand](CHECKLIST.md).

[Fortschritt](CHECKLIST.md) · [Technische Umsetzung](UMBAUPLAN.md) · [Modulverträge](../../module-contracts.md) · [Nachweise](progress.json)

**Ziel vom 17. Dezember 2026** · Jede Software kann ein Geschäftsmodell bekommen und es wechseln, ohne ihre eigenen Daten, Nutzer oder Oberflächen neu aufzubauen. Ein vollständiger Shop entsteht über dieselben öffentlichen Verträge, die einem fremden Entwickler zur Verfügung stehen. Ein Geschäftsmodell kann selbst Bestandteil eines anderen Modells sein.

Das Ergebnis gehört dem Betreiber. Die Definition ist lesbar, versionierbar, exportierbar und ohne laufenden Modellaufruf ausführbar. Entwickler und Agenten können eine einzelne Fähigkeit in eine laufende Anwendung einbauen, mit einem leeren Projekt beginnen oder eine fertige Lösung anpassen. Sie können jede generierte Oberfläche ersetzen. Eine Installation muss für ihre tatsächlichen Aufgaben bezahlen, auch bei Startzeit, Speicher, Migrationen und Hintergrundarbeit.

## Historische Abnahme vom 17. Dezember

Die folgenden Paketlisten dokumentieren die erste Ausbaustufe. A bis L bleiben stabile fachliche Referenzen. Ihre alphabetische Reihenfolge ist aufgehoben. Pro Beweis führen wir früh einen vollständigen Weg durch die betroffenen Schichten und erweitern ihn dann auf die gesamte angegebene Breite. Ein später benötigter Vertrag wird beim ersten produktiven Verbraucher entwickelt. Die Reihenfolge der Beweise beschreibt, welche Architekturbehauptung zuerst belastbar sein muss.

**Revidierte Steuerung (17. Dezember 2026).** P0.2 konzentriert sich auf die modulare Laufzeit, Ring-Entkopplung und Kern-Primitives (`A04–A10`, `B01–B08`, `D01–D02`) mit verpflichtender Zweitverbraucher- und Fremd-App-Gegenprobe. Skalierung und Betrieb (`K01–K03`) wechseln in die Freigabephase, Erweiterungen (`E01–E04`) in P0.3. P1.1 trennt deterministische Bedienbarkeit (`P1.1a`, 18 Kern-Bedienwege) von generativer Marken- und Design-Qualität (`P1.1b`). Die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) dienen in `P1.2` als echter Generalisierungsbeweis ohne Kernänderung und vervollständigen dort alle 36 Bedienwege.

### P0.1 · Leerer Kernel

**Pakete** A01 A02 A03 N01 N02 N03

**Abnahme** Ein eigener Build ohne Fachkomponenten startet aus einem geprüften leeren Projekt. Dasselbe Projekt und derselbe Compiler funktionieren im bisherigen Prozess. Kein Shop, keine Geschäftstabellen, keine Zugangsdaten für externe Dienste, keine Fachrouten, Jobs oder Werkzeuge. Ein ungültiger Stand scheitert vor dem ersten Seiteneffekt. Der klassische Start läuft unverändert. Dokumentieren, welche technischen Funktionen tatsächlich vorhanden sind.

[Umsetzung und reproduzierbare Prüfung von P0.1](../../evidence/modular-commerce-p01.md)

### P0.2 · Modulare Laufzeit, Ring-Entkopplung und Kern-Primitives

**Pakete** N04 A04 A05 A06 A07 A08 A09 A10 B01 B02 B04 B05 B06 B07 B08 D01 D02

**Abnahme** Vom leeren Prozess über ein einzelnes zustandsbehaftetes Modul bis zum heutigen Shop wird derselbe öffentliche `CapabilityModule`-Vertrag genutzt. Entkopplung erfolgt in fünf Kompositions-Ringen statt über 20 isolierte Baseline-Text-Splits; `core` besitzt keine direkten Lese- oder Schreibzugriffe auf Fachmodultabellen. Neue modulare Installationen nutzen modulare Schemagrenzen, bestehende Voll-Baselines bleiben kompatibel. `B02`, `B06` und `B08` bestehen neben `D02` (Warenverkauf) eine Zweitverbraucher-Gegenprobe (zeitgebundene Ressource) sowie ein minimales Fremd-App-Referenzszenario mit eigenen Nutzer- und Objekt-IDs ohne `catalog` und `customers`. Concurrency-, Lock- und Migrationsprüfungen laufen gegen echtes PostgreSQL.

### P0.3 · Freie und rekursive Komposition

**Pakete** N05 N06 B03 B09 C01 C02 C03 C04 C05 C06 C07 C08 C09 C10 D03 D06 D07 D09 D13 D14 E01 E02 E03 E04 K04

**Abnahme** Eine unabhängige Person setzt aus vorhandenen Fähigkeiten und Erweiterungen (`E01–E04`) ein bisher unbekanntes Modell zusammen und verwendet es in einem weiteren Modell. Änderungen an Host, Checkout, zentralen Routen oder Werkzeugen sind ausgeschlossen. Die sechs orthogonalen Kernfamilien (`D02`, `D03`, `D06`, `D07`, `D09`, `D13`) funktionieren einzeln ohne Vollshop und kombiniert im selben Vertrag. Geänderte Fassungen betreffen neue Abschlüsse, alte Ansprüche bleiben erfüllbar. Der Test umfasst Konkurrenz, Wiederholung, Konflikte, teilweise Erfüllung und Ausgleich gegen echtes PostgreSQL.

### P1.1a · Deterministische Bedienbarkeit aus TaskSpec

**Pakete** N07 G01 G02 G03 G06 G07 E05 H01 H02 H03 H04 I03 I04 I05 J01 J02 J03 J04 J05

**Abnahme** Ein Modul veröffentlicht Ziel, Aktionen, Daten, Zustände und zulässige Fortsetzungen einmal als `TaskSpec`. Eine bislang unbekannte Kombination funktioniert ohne laufenden LLM-Aufruf im SDK, als eingebettete Web-Komponente (`I05`), in der Storefront, im Admin und für Agenten. Handarbeit überlebt erneute Generierung. Je Rolle gelten dieselben Rechte bis zum Server. Alle 18 Kern-Bedienwege (`D02`, `D03`, `D06`, `D07`, `D09`, `D13` × 3 Kanäle) erhalten reproduzierbare Belege.

### P1.1b · Generative Marken- und Design-Qualität

**Pakete** G04 G05 I01 I02 I06 I07

**Abnahme** Markenregeln, Seitenplanung, drei visuell differenzierte Gestaltungsrichtungen, automatische Qualitätsprüfung und visuelle Weiterbearbeitung im Editor arbeiten auf denselben `TaskSpec`-Bindungen wie `P1.1a`, ohne fachliche Entscheidungslogik in die Darstellung zu duplizieren.

### P1.2 · Autonome Entwicklung, Generalisierung und Übergabe

**Pakete** F01 F02 F03 F04 F05 F06 F07 F08 N08 D04 D05 D08 D10 D11 D12 K05 K06

**Abnahme** Ein Agent untersucht über öffentliche Werkzeuge ein leeres Projekt oder eine bestehende Anwendung, setzt die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) ohne Änderungen an Host oder Kern zusammen, prüft sie in einer isolierten Vorschau und übergibt genau den geprüften Stand. Ein zweites Team ändert und betreibt das Ergebnis ohne den ursprünglichen Agenten. Damit liegen alle 36 Bedienwege mit reproduzierbaren Belegen vor.

### Release · Betrieb, Skalierung und unabhängige Gesamtabnahme

**Pakete** K01 K02 K03 K07 L01 L02 L03 L04 L05 L06

**Abnahme** Kapazitäts-Sharding, Lese-Skalierung und Wiederherstellung (`K01–K03`), alle sechs integrierten Architekturbeweise, alle 36 durchgängigen Bedienwege und unveränderte Schutzprüfungen liegen vor. Unabhängige Teams vergleichen vollständige Lösungen einschließlich Betrieb, Änderung und Übergabe. Die Einführung bleibt eine eigene Entscheidung. Zehnfache Produktivität ist eine zu prüfende Hypothese.

## Arbeitsprinzip

Eine neue Aufgabe muss eine dieser Aussagen entscheiden oder eine fehlende allgemeine Fähigkeit liefern. Einzelfälle dienen als Gegenproben. Bevor ein Sonderweg entsteht, muss geklärt sein, welche allgemeine Eigenschaft fehlt. Widerspricht ein Befund einer früheren Freigabe, öffnen wir den betroffenen Beweis und seine abhängigen Freigaben wieder. Eine Teilleistung steht in der Evidenzdatei. Ein Häkchen gibt es erst mit produktivem Aufrufer und reproduzierbarem Nachweis. Die Checkliste ist eine Sicht auf `progress.json`.

## Wo der Hauptzweig steht

| Bestand in `main` | Was daraus folgt |
| --- | --- |
| `components.json` nennt 22 Komponenten und 145 deklarierte Abhängigkeitsbeziehungen. Der Checkout verweist dort auf zwölf Komponenten. Die Strukturprüfung nennt 72 direkte Zugriffe auf Tabellen anderer Komponenten im Gesamtsystem. `scripts/components.py` und `docs/component-dependencies.md` machen bereits Abhängigkeiten sichtbar. | Die bestehende Struktur liefert den Ausgangspunkt. Der Umbau trennt benötigte Schnittstellen, optionale Mitwirkung und bloß erlaubte Beziehungen. Der installierte Umfang muss zur Laufzeit tatsächlich wirksam sein. |
| `extensions/sdk/generated/operations.json` enthält 227 Operationen mit Eingabeschema. Ein Eintrag trägt explizit `outputSchema`. `src/api_v1/routes.json` enthält daneben 55 Methodeneinträge auf 38 Pfaden mit eigenen Antwortbeschreibungen. | Für Agenten müssen Rückgaben und Fortsetzungen ebenso verlässlich beschreibbar sein wie Eingaben. Bestehende typisierte Verträge wiederverwenden. Der Befund zum Export sagt allein nichts über die Typisierung im Rust Code aus. |
| Rust Fachmodule, PostgreSQL, Outbox, Anbieter, Rechteprüfung, Staging und wiederaufnehmbare Agentenläufe existieren bereits. | Bestehende produktive Aufrufwege übernehmen. Fachentscheidungen bleiben bei genau einem zuständigen Modul. |
| `frontend/src/kit/catalog/catalog.json` hat 29 Einträge. Der generierte Studio Bereich in `workspace_document.rs` kombiniert heute drei native Steuerelemente. Der visuelle Seiteneditor und das vorhandene Grid besitzen eigene Stärken. | Den gemeinsamen Katalog, den Rust Prüfer und die vorhandenen Editoren zu einem durchgängig bedienbaren System verbinden. Die Zahl der Steuerelemente beschreibt nur diesen Studio Bereich. |

**Ausgangslage am 16. Dezember.** Die Arbeitsreihenfolge und die Strukturprüfung sind eingerichtet. Die neuen Plattformfähigkeiten sind zum Planungsstand noch offen. Bereits vorhandene Funktionen zählen nach der Integration in den vereinbarten Gesamtumfang. Den Fortschritt führt `progress.json` im Repository.

## Zielarchitektur

| Ebene | Verantwortet | Grenze |
| --- | --- | --- |
| Kernel | Projektauflösung, Versionen, Lebenszyklus, technische Identitäten, Autorisierung, Transaktionsgrenzen, Ereignisse und Ressourcenlimits | Kennt keine konkrete Branche, Modellfamilie oder Gestaltung. Infrastruktur wird nur bei Bedarf gebunden. |
| Primitives | Resource, Party, Offer, Agreement, Entitlement, Obligation, Availability, Valuation, Settlement und Lifecycle | Gemeinsame Begriffe mit stabiler Identität, Einheiten, Herkunft, Zeit und Version. Fachregeln bleiben bei den zuständigen Modulen. |
| Capabilities | Ausführbare Regeln und Daten für Preise, Verfügbarkeit, Rechte, Abrechnung und Erfüllung | Eigene Datenhoheit, geprüfte Ports, Fehler, Ereignisse, Aufgaben und Tests. Erweiterungen und externe Adapter erhalten dieselben Grenzen. |
| Business Models | Benannte, versionierte Verbindungen von Fähigkeiten und anderen Modellen | Veröffentlichen selbst Eingaben, Ergebnisse und zugesicherte Wirkungen. Eine Instanz hält die vereinbarte Fassung fest. |
| Experiences | SDK, API, MCP, Storefront, Admin, eingebettete und mobile Bedienwege | Lesen erlaubte Aufgaben und Zustand. Freie Gestaltung und eigene Komponenten, gemeinsame Ausführung und Autorisierung. |

**Abhängigkeiten verlaufen nach unten.** Ein Fachmodul bindet ein benötigtes Verhalten über einen Vertrag. Nur die Anwendung kennt ihre konkrete Auswahl. Der bestehende Rust Dienst und PostgreSQL bleiben zunächst die gemeinsame Ausführung für transaktionale Geschäfte. Ein leerer Prozess hat keinen Bedarf an Geschäftsdaten. Die vorhandene Crate `veyndo-kernel` enthält auch fachliche, formal geprüfte Regeln. Ihr Name macht sie noch nicht zum neutralen Plattformkern.

**Vom Modell zur Ausführung.** Der Compiler löst Versionen, Instanzen und Bindungen deterministisch auf. Er meldet Zyklen, nicht erfüllbare Anforderungen, mehrdeutige Entscheidungen und unvereinbare Einheiten am Ursprung. Der geprüfte Stand enthält Herkunft, Abhängigkeiten und Prüfsummen. Der Host bindet ausschließlich die tatsächlich verfügbaren Implementierungen. Änderungen erzeugen einen Vergleich für Daten, laufende Pflichten, Bedienwege und Kosten. Frühere Vereinbarungen werden separat fortgeführt. Ein Agent kann Vorschläge machen, die Freigabe bleibt beim berechtigten Akteur.


### Drei Entscheidungen im Betrieb

1. **Was ist installiert?** Ein Modulvertrag beschreibt ID, Version, öffentliche Operationen, erforderliche und optionale Fähigkeiten, Datenbesitz, Migrationen, Ereignisse und Beiträge zu den Oberflächen. Der Projektstand bindet jede benötigte Fähigkeit an eine konkrete Implementierung und Version.
2. **Was ist hier ausführbar?** Der Host prüft die tatsächliche Umgebung, Anbieter, Konfiguration und Betriebsbereitschaft. Für fehlende Voraussetzungen liefert er die Ursache und den nächsten möglichen Schritt.
3. **Was darf diese Person oder dieser Agent jetzt tun?** Der Server prüft Mandant, Rolle, Delegation, Freigabe, Budget und aktuelle Revision für jeden Zugriff. Eine generierte Ansicht ist keine Berechtigung.

### Wie eine Änderung durchs System läuft

Ein Mensch oder Agent beschreibt die gewünschte Änderung. Der Host ermittelt die betroffenen Module, Daten, Verpflichtungen, Anbieter und Oberflächen. Er erstellt einen überprüfbaren Unterschied zur aktuellen Fassung. Die Vorschau läuft mit getrennten Daten und kontrollierten externen Wirkungen. Eine Freigabe gilt für den geprüften Stand. Erst bei Aktivierung wechseln neue Vorgänge auf diese Fassung. Laufende Verpflichtungen behalten ihre wirksamen Bedingungen. Ein Rückwechsel der Darstellung lässt abgeschlossene Geschäfte unberührt.

Ein Auftrag im Betrieb folgt einem kürzeren Weg. Der zuständige Dienst prüft Aktion und Zustand, entscheidet nach den aktiven Regeln und schreibt den neuen Zustand zusammen mit den Folgeaufträgen. Externe Wirkungen werden danach ausgeführt und abgeglichen. Der Aufrufer erhält Ergebnis, Beleg, gegebenenfalls offene Arbeit und zulässige nächste Schritte.

### Wie ein neues Geschäftsmodell entsteht

**Konfiguration** genügt, wenn sich die gewünschte Leistung durch die vorhandenen wirtschaftlichen Bausteine ausdrücken lässt. **Eine Erweiterung** ist angemessen, wenn eine zusätzliche Datenart, eine begrenzte Entscheidungsregel, ein Anbieter oder eine spezialisierte Ansicht fehlt. **Ein neues Fachmodul** wird erforderlich, wenn eine bisher unbekannte wirtschaftliche Verpflichtung mit eigenem Zustand und eigenen Garantien entsteht. Das neue Modul erhält denselben öffentlichen Vertrag und steht danach allen Profilen offen.

Die zwölf Familien sind meine vorgeschlagene erste vollständige Liefermenge. Sie sind kein abschließender Katalog sämtlicher denkbarer Geschäftsmodelle. Der Nachweis der Erweiterbarkeit besteht darin, dass der Host keinen fest verdrahteten Fall je Geschäftsmodell braucht und später unbekannte Kombinationen integrieren kann.

## Die zwölf Geschäftsmodelle

Jede Zeile beschreibt einen auszuliefernden Vertrag mit eigenem Lebenszyklus. Die Profilkennung verweist auf das zugehörige Arbeitspaket. In D müssen alle Profile über die Fachoperationen funktionieren. Die Bedienwege kommen anschließend hinzu.

| Paket | Modell | Bausteine | Vereinbarung und Abschluss |
| --- | --- | --- | --- |
| D02 | Warenverkauf | Angebot, Menge, Preis, Auftrag, Zahlung, Versand | Verkäufer und Käufer binden Bestand zu einem bestätigten Preis. Die Lieferpflicht endet durch Zustellung oder Rückabwicklung. |
| D03 | Digitale Leistung | Angebot, Zahlung, Berechtigung, Bereitstellung | Der Anbieter erteilt dem Empfänger nach Eintritt der vereinbarten Bedingung ein einlösbares oder dauerhaftes Recht. Einlösung und Entzug sind nachvollziehbar. |
| D04 | Buchung und Kapazität | Zeit, Kapazität, Reservierung, Abschluss, Teilnahme | Ein Veranstalter gibt Kapazität für einen Zeitraum frei. Die Buchung bindet einen Anteil bis zur Teilnahme oder Freigabe. |
| D05 | Dienstleistung | Leistungsumfang, Preis, Auftrag, Teilabschluss, Abnahme | Auftraggeber und Ausführender vereinbaren eine Leistung. Ausführung, Teilergebnis, Abnahme und Fälligkeit können verschiedene Zeitpunkte haben. |
| D06 | Miete und Überlassung | Zeit, Ressource, Tarif, Sicherheit, Übergabe, Rückgabe | Vermieter und Nutzer vereinbaren einen Zeitraum. Übergabe, Rücklauf, Freigabe der Ressource und Ausgleich der Sicherheit gehören zum Vertrag. |
| D07 | Abonnement | Vertrag, Periode, Einwilligung, Fälligkeit, Erneuerung | Anbieter und Zahler binden zukünftige Leistungsperioden. Jede Fälligkeit erzeugt eine nachvollziehbare Leistung und Forderung bis zur Beendigung. |
| D08 | Mitgliedschaft und Zugang | Partei, Status, Leistungsumfang, Berechtigung, Laufzeit | Eine Organisation ordnet Mitgliedern statusabhängige Rechte zu. Beitragsmodell, Laufzeit und konkrete Berechtigung sind separat veränderbar. |
| D09 | Abrechnung nach Verbrauch | Messung, Einheit, Kontingent, Tarif, Abschluss, Beleg | Leistungserbringer und Nutzer vereinbaren eine messbare Einheit. Bestätigte Messungen werden zum Periodenabschluss tarifiert und in Forderungen überführt. |
| D10 | Geschäftskunden mit Vertrag | Organisation, Kondition, Limit, Freigabe, Bestellung, Zahlungsziel | Eine berechtigte Person bestellt für eine Organisation zu bestehenden Vertragsbedingungen. Interne Genehmigung und externe Beauftragung sind getrennt. |
| D11 | Verhandeltes Geschäft | Anfrage, Leistungsumfang, Preisversion, Gültigkeit, Zustimmung | Parteien einigen sich über mehrere Versionen auf einen Leistungsumfang. Die beiderseits verbindliche Fassung geht in Abschluss und Erfüllung über. |
| D12 | Vermittlung und Marktplatz | Mehrere Parteien, Zuordnung, Anteile, Gebühr, Auszahlung | Betreiber, Anbieter und Käufer erhalten getrennte Verantwortungsbereiche. Der Abschluss verteilt Leistungspflichten und wirtschaftliche Ansprüche bis zum Ausgleich. |
| D13 | Kombinierte Geschäftsmodelle | Freie Verbindung von Zeit, Rechten, Nutzung, Wiederholung und Beteiligung | Ein Vertrag bündelt unterschiedliche Leistungen. Jede behält ihren Zeitbezug, die eigene Preisregel und die zuständige Partei. Der Gesamtstand ist für den Vertragspartner verständlich. |

## Generierung für Menschen und Agenten

**Die gemeinsame Quelle ist das Verhalten.** Zu jeder erlaubten Aufgabe gehören Eingaben, fachliche Zustände, Datenquellen, Aktionen, erforderliche Zustimmung und Ergebnis. Die Gestaltung richtet sich nach dem jeweiligen Nutzer. Ein Kunde soll verstehen und entscheiden, ein Betreiber viele Vorgänge überblicken und bearbeiten, ein Agent die nächste erlaubte Handlung zuverlässig bestimmen können.

1. **Aufgabe planen.** Nutzerrolle, Kanal, Ziel, erforderliche Entscheidungen und verfügbare Daten auflösen. Unvollständige Angaben gezielt erfragen.
2. **Struktur entwerfen.** Für Kunden Seitenbaum und Wege, für Betreiber Navigation und Arbeitsbereiche, für Agenten kompakte interaktive Schritte oder strukturierte Antworten aufbauen.
3. **Gestaltung ausarbeiten.** Schrift, Raster, Dichte, Bildsprache, Bildausschnitte, responsive Komposition, Bewegungsverhalten und redaktionelle Hierarchie als eigenständig veränderbare Regeln behandeln. Mehrere Entwürfe mit erkennbar anderer Komposition erzeugen.
4. **Verhalten binden.** Komponenten aus dem bestehenden Katalog mit echten Daten, Feldern, Zustandswechseln und zulässigen Aktionen verknüpfen. Freie Layouts bleiben möglich. Der Host kontrolliert jedes ausführbare Verhalten.
5. **Echt rendern und verbessern.** Vorschau in mehreren Größen mit Interaktionszuständen erzeugen. Ergebnis visuell und anhand der Bedienaufgabe prüfen. Der Agent schlägt gezielte Änderungen vor. Menschen können Bereiche sperren, Varianten vergleichen und einzelne Änderungen übernehmen.
6. **Veröffentlichen und weiterbearbeiten.** Die geprüfte Fassung mit allen Modulversionen ausliefern. Der grafische Editor, die Administration und der Agent bearbeiten denselben versionierten Stand. Inhalte, Layout, Bindungen und Fachregeln bleiben separat nachvollziehbar.

## Die 36 Bedienwege

Die Tabelle ist der Sollumfang. Für jede Zelle muss in K ein durchgängiger Weg von der sichtbaren oder strukturierten Bedienung über die tatsächliche Operation bis zum nachweisbaren Ergebnis vorliegen. Jedes Feld ist bei Planerstellung offen.

| Modell | Agent | Storefront | Admin |
| --- | --- | --- | --- |
| D02 · Warenverkauf | Verfügbarkeit abfragen, Bestellung bestätigen und verfolgen | Produktdetail, Auswahl, Kauf und Versandstatus | Sortiment, Vorrat und Versand bearbeiten |
| D03 · Digitale Leistung | Zugang erwerben und Berechtigung abrufen | Vorschau, Erwerb und persönliche Bibliothek | Inhalt, Lizenzumfang und Rechte verwalten |
| D04 · Buchung und Kapazität | Freie Zeiten vergleichen und verbindlich buchen | Kalender, verfügbare Plätze und Bestätigung | Zeiten planen, Auslastung sehen und Teilnahmen erfassen |
| D05 · Dienstleistung | Umfang klären, beauftragen und Ergebnis abnehmen | Leistung konfigurieren und Fortschritt verfolgen | Aufgaben zuteilen, Leistung melden und Abnahme anfordern |
| D06 · Miete und Überlassung | Zeitraum prüfen, reservieren und Rückgabe einsehen | Verfügbarkeitskalender, Gesamtpreis und Rückgabe | Belegung disponieren und Rücklauf verbuchen |
| D07 · Abonnement | Konditionen erklären, abschließen und verwalten | Tarifvergleich, nächste Fälligkeit und Vertragsverwaltung | Verlängerungen, Pausen und Laufzeiten steuern |
| D08 · Mitgliedschaft und Zugang | Zulässige Leistungen finden und einlösen | Mitgliedsbereich mit Status und verfügbaren Leistungen | Stufen, Mitglieder und Gültigkeit bearbeiten |
| D09 · Abrechnung nach Verbrauch | Verbrauch und Kostenschätzung abrufen, Tarif wählen | Nutzungsübersicht, Grenzen und Abrechnung | Messquellen, Tarifversion und Abrechnung kontrollieren |
| D10 · Geschäftskunden mit Vertrag | Vertragskonditionen abrufen und Bestellung einreichen | Persönliches Sortiment, Bestellliste und Genehmigungsstatus | Rollen, Konditionen, Limits und Genehmigungen verwalten |
| D11 · Verhandeltes Geschäft | Vorschlag erstellen, Versionen vergleichen und Annahme vorbereiten | Anfrage, Vergleich und bestätigte Fassung | Konditionen kalkulieren, freigeben und übergeben |
| D12 · Vermittlung und Marktplatz | Anbieter vergleichen und Teilaufträge verfolgen | Anbieterauswahl, Gesamtpreis und Teillieferungen | Anbieter, Leistungsanteile und Auszahlungen abstimmen |
| D13 · Kombinierte Geschäftsmodelle | Zusammensetzung erklären und gemeinsame Freigabe einholen | Konfiguration, getrennte Bedingungen und gemeinsamer Überblick | Bausteine verbinden und laufende Verpflichtungen steuern |

## Arbeitsweise im Repository

1. `python3 scripts/commerce_plan.py next` zeigt den aktiven Beweis, sein Abnahmekriterium und die offenen Arbeiten. `focus N04` prüft die Zuordnung eines Pakets. Bei `--edge` ist vor der Freigabe ein dokumentierter Grund erforderlich.
2. Neue Nachweise unter `current` in `progress.json` mit `gain`, `implementation`, `caller` und `proof` erfassen. Alle Pfade sind relativ zum Repository. Der Beleg beschreibt Ausführung, Gegenprobe, Ergebnis und offene Grenzen. Erst `python3 scripts/commerce_plan.py checklist`, dann `python3 scripts/commerce_plan.py check` und die regulären Strukturprüfungen ausführen.
3. Ein vollständiger Beweis wechselt unter seiner ID nach `reviews`. `delivered` enthält alle zugehörigen Paketbelege, `integrated` den durchgängigen Nachweis im gleichen Format und `remaining` eine leere Liste. `current` wird dabei geleert. Unter `coverage` ab `P1.1a` alle Wege wie `D02.agent` mit zusätzlicher reproduzierbarer `trace` erfassen. Vor Abschluss von `P1.1a` sind die 18 Kern-Bedienwege (`D02`, `D03`, `D06`, `D07`, `D09`, `D13` × 3 Kanäle) Pflicht, vor Abschluss von `P1.2` alle 36.
4. Eine begrenzte Abweichung braucht unter `blocker` den Grund `architecture`, `disproof` oder `explicit_request`, die `capability`, `evidence`, `minimal_action` und das offene Rückkehrpaket `resume`. Nach Klärung wieder auf `null` setzen. Die Prüfung kontrolliert die Struktur der Nachweise. Ihre fachliche Aussage erfordert weiterhin Review, reale Ausführung und die bestehenden Sicherheitsprüfungen.

## Paketkatalog

Die Kennungen bleiben für historische Belege stabil. A bis L beschreiben Verantwortungsbereiche. Die fünf Beweise verbinden diese Bereiche. N ergänzt die fehlenden Arbeiten an ihrer gemeinsamen Grenze.

## N · Gemeinsame Plattformverträge

### N01 · Den Projektcompiler vom Shop lösen

**Fähigkeitsgewinn** Eine unabhängig baubare Bibliothek löst die bisherigen Definitionen und gespeicherten Versionen auf. Der aktuelle Host benutzt sie auch für die tatsächliche Installation. Kein Import einer Fachkomponente, identische Ergebnisse und Prüfsummen für frühere Projekte, unveränderte Ablehnung manipulierter Stände.

### N02 · Leeres Projekt starten

**Fähigkeitsgewinn** Eine ausdrücklich leere Auswahl ist vom versehentlichen Fehlen der Konfiguration unterscheidbar. Sie lässt sich auflösen, speichern und ohne Fachkomponenten oder Datenbank als Prozess starten, auf Bereitschaft prüfen und beenden. Geschäftsrouten und Fachoperationen fehlen. Negative Tests starten auch bei defekten Dateien keinen Vollshop.

### N03 · Den Einstieg für leere und bestehende Anwendungen vereinheitlichen

**Fähigkeitsgewinn** Bestehender Server und unabhängiger Host verwenden dieselbe Projektprüfung vor dem Start. Leere und volle Installation werden durch den Projektstand bestimmt. Eine hier nicht ausführbare Auswahl meldet die fehlenden Voraussetzungen. Der Standardstart und die bestehenden Mandantenprofile bleiben kompatibel.

### N04 · Die erste Fähigkeit unabhängig installieren

**Fähigkeitsgewinn** Ein einzelner realer Baustein kann über seinen öffentlichen Vertrag ohne Shop genutzt und wieder entfernt werden. Sein Anbieter wird auch durch das Vollprofil verwendet. Die Differenz von Build, Start, Speicher, Migrationen und sichtbaren Aktionen ist reproduzierbar.

### N05 · Modelle als wiederverwendbare Module kompilieren

**Fähigkeitsgewinn** Eine Modelldefinition veröffentlicht benannte Einträge, gebundene Parameter, Typen, Einheiten, Exporte und versionierte Untermodelle. Mehrfache Instanzen trennen ihren Zustand. Zyklische oder mehrdeutige Bindungen scheitern mit einer konkreten Ursache. Unabhängige Einträge dürfen ihre Reihenfolge ändern, ohne die Wirkung zu ändern.

### N06 · Vereinbarungen über Modellwechsel hinweg ausführen

**Fähigkeitsgewinn** Ein Abschluss bindet alle beteiligten Versionen und ihre Pflichten. Neue Abschlüsse verwenden die freigegebene Änderung. Offene Vorgänge funktionieren mit heutigen Berechtigungen weiter. Nach dem letzten Vorgang lassen sich frühere Anbieter kontrolliert ablösen.

### N07 · Aufgaben als öffentlichen Teil jedes Moduls anbieten

**Fähigkeitsgewinn** Dieselben versionierten Aufgabentypen liefern Daten, erlaubte Befehle, Vorbedingungen, Fortschritt, Fehler und Folgeschritte für Werkzeuge und Oberflächen. Fehlen notwendige Bindungen, scheitert die Freigabe. Eigene Darstellungen brauchen keine kopierte Entscheidungslogik.

### N08 · Übertragbare Projekte unabhängig reproduzieren

**Fähigkeitsgewinn** Eine andere Umgebung kann aus Definition, Versionsstand, Bindungen und Prüfungen dieselbe Anwendung rekonstruieren. Geheimnisse bleiben außerhalb des Pakets. Fremde Entwickler und Agenten können Änderungen prüfen und übergeben. Im laufenden Geschäft ist kein generativer Dienst erforderlich.

## A · Modulare Architektur

Veyndo kann einen Satz versionierter Module auflösen, installieren, ausführen und wechseln. Jedes Modul verantwortet seine Daten und Entscheidungen. Alle Zugänge benutzen dieselbe Ausführung.

**Integrierter Nachweis** Ein laufender Host mit austauschbaren Fachmodulen, vollständigen Verträgen und durchgesetzten Modulgrenzen.

### A01 · Modulverträge aus der laufenden Anwendung ableiten

Für alle 22 Komponenten erlaubte Abhängigkeiten, tatsächlich importierte Ports, Tabellenzugriffe, Ereignisse und UI Importe auslesen. Für jede fachliche Entscheidung einen Eigentümer und für jeden Fremdzugriff einen Grund nennen. Die größten Kopplungen zuerst erfassen. Die ersten Änderungen direkt als maschinenlesbare Verträge im bestehenden Komponentenverzeichnis verankern und von der Strukturprüfung einlesen lassen.

**Fähigkeitsgewinn** Für jede vorhandene Komponente sind Istzustand, künftige öffentliche Schnittstelle, Besitz der Daten, verbotene Abhängigkeiten und nötige Umbauten im Repository festgehalten. Der Bericht ist die Grundlage für A02 bis A10.

**Zuständigkeit** Architektur

**Einstieg im Code** `components.json` · `scripts/components.py` · `contracts/ownership.json`

**Vorhandene Prüfgruppen** `schema_contracts` · `testing/component_mirrors_check`

### A02 · Fähigkeiten versionieren

Je fachlicher Fähigkeit stabile ID, Version, Anbieter, benötigte und optionale Fähigkeiten, Ereignisse, erlaubte Oberflächen und Tests deklarieren. Operationen und Rechte über bestehende IDs referenzieren. Aus diesen Quellen die öffentliche Beschreibung generieren.

**Fähigkeitsgewinn** Jede Fähigkeit ist mit einer zuständigen Implementierung, Abhängigkeiten und stabilen Ein und Ausgaben auflösbar. Eine maschinell lesbare Beschreibung wird aus dem implementierten Stand gebaut.

**Zuständigkeit** Core + Protokolle

**Einstieg im Code** `src/capabilities/registry.rs` · `components/core/src/operation_facts.rs` · `components.release.json`

**Vorhandene Prüfgruppen** `schema_contracts` · `event_contracts`

### A03 · Ein Projekt deterministisch zusammensetzen

Aktivierte Fähigkeiten mit Versionen, installierten Apps und verfügbaren Anbietern auflösen. Eine versionierte Projektdatei und ein erzeugtes Sperrprotokoll mit Quellen und Prüfsummen entwerfen. Installation, Laufzeitverfügbarkeit und aktuelle Nutzerrechte getrennt bewerten.

**Fähigkeitsgewinn** Die gleichen Eingaben führen zum selben aufgelösten Stand. Eine Änderung zeigt vorab alle nötigen Installationen, Migrationen, Konflikte, Berechtigungsanforderungen und geänderten Zugänge.

**Zuständigkeit** Host

**Einstieg im Code** `src/bootstrap.rs` · `components.json` · `src/capabilities/planner.rs`

**Vorhandene Prüfgruppen** `platform_setup` · `app_consent`

### A04 · Modulgrenzen physisch durchsetzen

[Vier Modulprofile, separat gebautes Studio ohne Kasse und offene Prüfungen](../../evidence/modular-commerce-a04.md)

Fachlogik, Persistenz, Ports und Beiträge zur Oberfläche je Eigentümer bündeln. Gemeinsame Typen in kleine gerichtete Bibliotheken verschieben. Nur der Host verdrahtet Implementierungen. Buildumfang, Installation im Projekt, Betriebsbereitschaft und Zugriff pro Aufruf getrennt auflösen. Den bisherigen Vollumfang als kompatibles Standardprofil erhalten.

**Fähigkeitsgewinn** Der Host startet mit unterschiedlichen Modulsätzen. Ein deaktiviertes Modul hinterlässt keine aktiven Aufrufer, Jobs, Menüs oder Tools für neue Vorgänge. Der Abhängigkeitsgraph lässt sich überprüfen.

**Zuständigkeit** Architektur + Host

**Einstieg im Code** `Cargo.toml` · `src/bootstrap.rs` · `src/routes.rs` · `frontend/src/kit/README.md` · `scripts/components.py`

**Vorhandene Prüfgruppen** `platform_setup` · `schema_contracts`

### A05 · Optionale Abhängigkeiten über Ports auflösen

[Umgesetzte Schnittstellen und offene Prüfungen](../../evidence/modular-commerce-p02.md)

Direkte optionale Aufrufe im Kaufpfad über schmale Fachports mit typisierten Eingaben umstellen. Host registriert aktive Anbieter. Die gemeinsame Datenbanktransaktion und die vorhandenen Zuständigkeiten für Beträge, Bestellung, Bestand und Zahlung erhalten. Von dort alle optionalen Querverbindungen der übrigen Komponenten umbauen und die Standardkonfiguration beibehalten.

**Fähigkeitsgewinn** Alle optionalen Geschäftsentscheidungen im Bestellweg hängen an registrierten Ports. Die Transaktion bleibt lokal. In Katalog, Auftragsverwaltung, Zahlungen und Identität sind die übrigen optionalen Querverbindungen nach demselben Muster umgebaut.

**Zuständigkeit** Checkout + Host

**Einstieg im Code** `components/checkout/src/ports.rs` · `components/checkout/src/service/purchase/commit.rs` · `src/ports.rs`

**Vorhandene Prüfgruppen** `commerce` · `b2b` · `checkout_failures`

### A06 · Datenhoheit und Wechsel der Version verankern

Pro Tabelle und Projektion genau einen schreibenden Eigentümer bestimmen. Fremdlesen über freigegebene Abfragen oder Projektionen. Mandant, Revision, Konsistenz und Löschregeln durchreichen. Erweiterungen als neue Migrationen einführen, Daten nachziehen und Altspalten erst nach Umstellung aller Aufrufer entfernen.

**Fähigkeitsgewinn** Die Moduldaten sind getrennt zuordenbar. Vorherige und neue Software können während einer schrittweisen Umstellung auf dem erweiterten Schema arbeiten. Bestehende Projekte bleiben nutzbar.

**Zuständigkeit** Core + Datenhaltung

**Einstieg im Code** `components.json` · `src/migrations/schema.rs` · `components/core/migrations` · `components/core/src/store`

**Vorhandene Prüfgruppen** `schema_upgrade` · `schema_baseline` · `tenant_isolation`

### A07 · Alle öffentlichen Operationen typisieren

Für alle exportierten Operationen Ein und Ausgabe, Fehler, Nebeneffekte, Revision, Fortsetzung, zulässige Akteure und erforderliche Freigaben aus den Fachtypen ableiten. Vorhandene v1 Typen übernehmen. TypeScript, Python, Rust, CLI und MCP Beschreibungen erzeugen. Versionswechsel mit Übergangsfrist ausliefern.

**Fähigkeitsgewinn** Jede öffentliche Operation hat einen geprüften Ergebnisvertrag und einen ausführenden Eigentümer. Die installierten Fähigkeiten bestimmen die sichtbaren Operationen. Die Clients bilden auch Fehler und offene Zustände ab.

**Zuständigkeit** Verträge + SDK

**Einstieg im Code** `src/capabilities/registry.rs` · `src/api_v1/routes.json` · `scripts/sdks/generate.py` · `extensions/sdk/generated/operations.json`

**Vorhandene Prüfgruppen** `api_v1` · `sdk_smoke` · `testing/sdk_contracts_test`

### A08 · Ausführung und Wirkungen vereinheitlichen

Identität, Projekt, Rechte, Budget, Zustandsversion und Wiederholungsschutz am gemeinsamen Eintritt prüfen. Zustandsänderung und Ereignis gemeinsam speichern. Für externe Wirkungen Auftrag, Anbieterreferenz, Bestätigung und Abgleich vorsehen. Quoten, Telemetrie und Arbeitsverteilung pro Mandant im Vertrag verankern.

**Fähigkeitsgewinn** Ein Fachbefehl aus API, App, Tool oder UI folgt demselben Prüf und Speicherweg. Externe Dienste laufen außerhalb der lokalen Transaktion. Jede Wirkung lässt sich einer Entscheidung zuordnen.

**Zuständigkeit** Core + Runtime

**Einstieg im Code** `components/core/src/operation_facts.rs` · `src/api_v1/replay.rs` · `src/outbox.rs` · `src/workers.rs`

**Vorhandene Prüfgruppen** `event_contracts` · `outbox_subscribers` · `production_foundations`

### A09 · Module aktualisieren und stilllegen

Installation, Aktivierung, Auslauf und Deaktivierung trennen. Vor dem Wechsel aktive Bestellungen, Abos, Datenmigrationen, Flows und gespeicherte Ansichten prüfen. Bestehende Geschäftsvorgänge behalten ihre vereinbarte Version. Einen alten Client mit neuem Server testen.

**Fähigkeitsgewinn** Die aktive Version kann ohne Verlust laufender Verpflichtungen eingerichtet, gewechselt und außer Betrieb genommen werden. Die Sperrdatei bleibt für bestehende Projekte reproduzierbar.

**Zuständigkeit** Apps + Architektur

**Einstieg im Code** `components/apps/src/store/package_fence.rs` · `extensions/services/app-storage/model/src/evolution.rs` · `components/studio/src/service/staging/release.rs`

**Vorhandene Prüfgruppen** `schema_upgrade` · `app_distribution` · `native_lifecycles`

### A10 · Grenzen im laufenden System durchsetzen

Abhängigkeitsgraph, Eigentümer, Verträge und tatsächliche Registrierung in die vorhandene Strukturprüfung einbinden. Aufrufwege der bestehenden Zugänge bis in die schreibenden und lesenden Module nachvollziehen. Übergangsbrücken mit konkretem Entfernungskriterium führen und vor Abschluss ablösen.

**Fähigkeitsgewinn** Die bestehende Anwendung läuft auf der neuen Verdrahtung. Architekturprüfung und Laufzeit stimmen über alle Komponenten hinweg überein. Kein produktiver Einstieg umgeht die Zuständigkeit oder die gemeinsame Rechteprüfung.

**Zuständigkeit** Architektur + Build

**Einstieg im Code** `scripts/structure.py` · `scripts/components.py` · `scripts/testing/operation_contracts.py` · `.github/workflows/verify.yml`

**Vorhandene Prüfgruppen** `schema_contracts` · `event_contracts`

## B · Grundbausteine des Geschäfts

Parteien, Leistungen, Konditionen, Verfügbarkeit, Vertrag, Geld und Erfüllung können unabhängig verwendet und gemeinsam ausgeführt werden.

**Integrierter Nachweis** Jeder Baustein besitzt Daten, Abfragen, Aktionen, Regeln, Ereignisse und eine nutzbare öffentliche Schnittstelle.

### B01 · Parteien, Rollen und Geltungsbereich trennen

Mandant, Organisation, Person, Käufer, Anbieter und handelnden Agent getrennt referenzieren. Vertretung mit Zweck, Gültigkeit und Grenzen zulassen. Vertriebsweg, Sprache, Region, Einheiten und Währung als bestätigten Kontext auflösen.

**Fähigkeitsgewinn** Jeder Vorgang benennt wirtschaftliche Partei, ausführenden Akteur und Geltungsbereich getrennt. Dieselben Daten sind über die freigegebenen Zugänge konsistent abrufbar.

**Zuständigkeit** Identity + Customers

**Einstieg im Code** `components/identity/src` · `components/customers/src` · `components/shop/src`

**Vorhandene Prüfgruppen** `workspace_roles` · `international_commerce`

### B02 · Ein Angebot an ein fremdes Objekt hängen

Eine stabile externe Referenz mit Mandant, Quelle, Typ, ID und Version auf ein kommerzielles Angebot abbilden. Leistungen, Mengen, Zeitraum, Preisregel und benötigte Rechte getrennt modellieren. Bestehende Artikelpositionen mit ID und Menge bleiben lesbar.

**Fähigkeitsgewinn** Eigene und externe Leistungen haben eine gemeinsame versionierte Angebotsreferenz. Die Art der Leistung, die Preisbildung und die Form der Erfüllung können unabhängig gewählt werden.

**Zuständigkeit** Katalog + Pricing

**Einstieg im Code** `components/pricing/src/domain/cart.rs` · `components/catalog/src` · `components/checkout/src/service/cart_projection.rs`

**Vorhandene Prüfgruppen** `commerce` · `catalog_management` · `api_v1`

### B03 · Mengen und Zeiträume reservieren

Für knappe Ressourcen Intervalle, Kapazität, Gültigkeit und Übergänge von vorläufig über gebunden zu verbraucht oder freigegeben definieren. Konkurrierende Bindungen im Eigentümer der Ressource entscheiden. UTC Speicherung, lokale Anzeige und klare Intervallgrenzen vorsehen.

**Fähigkeitsgewinn** Bestandsmengen, Zeiträume und teilbare Kapazitäten werden über dieselben fachlichen Übergänge vorgemerkt, gebunden und freigegeben. Der Eigentümer stellt die verfügbare Menge und den Bindungsstatus bereit.

**Zuständigkeit** Inventory

**Einstieg im Code** `components/inventory/src/store/reservations.rs` · `components/inventory/src/store/attempt_reservations.rs` · `components/inventory/src/ports.rs`

**Vorhandene Prüfgruppen** `production_foundations` · `checkout_failures`

### B04 · Preisregeln kombinieren

Preis für Menge, Dauer und Recht mit definierter Reihenfolge und unveränderlicher Angebotsversion berechnen. Bestehende Preisregeln, Steuern, Rabatte, Währung und Rundung behalten. Eingabefakten und Herkunft jedes Beitrags in einer Erklärung ausgeben.

**Fähigkeitsgewinn** Es gibt eine einzige verbindliche Berechnung mit Herkunft und Gültigkeit aller Beiträge. Angebotsvorschau und Abschluss referenzieren denselben fachlichen Stand.

**Zuständigkeit** Pricing

**Einstieg im Code** `components/pricing/src/domain/quote.rs` · `components/pricing/src/domain/money.rs` · `extensions/sdk/wit/commerce.wit`

**Vorhandene Prüfgruppen** `currencies` · `international_commerce` · `app_components`

### B05 · Regeln und Freigaben zusammenführen

Geschäftliche Zulässigkeit, menschliche Zustimmung und technische Berechtigung als getrennte Entscheidungen auswerten. Verantwortliche, benötigte Daten, Entscheidungsspielraum, Gültigkeit und Begründung ausgeben. Kritische reine Regeln im bestehenden formalen Prüfpfad verankern.

**Fähigkeitsgewinn** Jede gebundene Entscheidung gehört zu einer bestimmten Aktion und Revision. Ein aufrufendes System weiß, welche Eingabe oder Freigabe zur Fortsetzung nötig ist.

**Zuständigkeit** B2B + Identity

**Einstieg im Code** `components/b2b/src/service/approval.rs` · `components/identity/src` · `src/capabilities/admission.rs`

**Vorhandene Prüfgruppen** `agent_authorities` · `b2b`

### B06 · Den Kauf gemeinsam abschließen

Die lokale Transaktion um die aktiven Ressourcenports ergänzen. Angebot, Version, Erfüllungsart und Erstattungsbedingungen pro Position sichern. Bei externer Zahlung einen wartenden Zustand und eindeutige Folgeereignisse schreiben. Kaufbestätigung und Zahlungsbestätigung getrennt halten.

**Fähigkeitsgewinn** Ein verbindlicher Abschluss speichert Gegenstand, Bedingungen und daraus folgende Verpflichtungen atomar. Eine Bestellung kann aus einer freigegebenen Referenz oder einer Zusammenstellung entstehen. Bestätigung und Zahlung haben eigene Zustände.

**Zuständigkeit** Checkout + Orders

**Einstieg im Code** `components/checkout/src/service/purchase/lock.rs` · `components/checkout/src/service/purchase/commit.rs` · `components/orders/src/store/placement.rs`

**Vorhandene Prüfgruppen** `checkout_review` · `checkout_failures` · `production_foundations`

### B07 · Geldbewegungen und Belege führen

Forderung, Autorisierung, Einzug, Rückzahlung und Ausgleich trennen. Währung, Zahlungsplan, Beleg, Referenz zum Anbieter und Korrekturen pro Verpflichtung speichern. Fähigkeitsprüfung des Zahlungsanbieters schon bei der Aktivierung einbeziehen.

**Fähigkeitsgewinn** Geldfluss, offener Saldo und Beleg sind unabhängig von der Erfüllungsart abrufbar. Die bestehende Zahlungsabwicklung übernimmt alle externen Wirkungen.

**Zuständigkeit** Payments + Orders

**Einstieg im Code** `components/payments/src/store/order_ledger.rs` · `components/payments/src/service/worker.rs` · `components/orders/src/store`

**Vorhandene Prüfgruppen** `payments` · `payment_providers`

### B08 · Verpflichtungen ausführen und abschließen

Leistungspositionen in ausführbare Verpflichtungen mit Verantwortlichem, Fälligkeit, Art, Fortschritt, Ergebnis und Abnahme überführen. Versand, Bereitstellung und bestätigte Dienstleistung als getrennte Implementierungen anschließen. Storno und Rückabwicklung als dokumentierte Folgeaktionen führen.

**Fähigkeitsgewinn** Auftrag, Geldfluss und Erfüllung sind getrennt fortschreibbar und über dieselbe Referenz verbunden. Fällige Arbeit, erfüllter Anteil und offener Rest sind in der API verfügbar.

**Zuständigkeit** Orders + Shipping

**Einstieg im Code** `components/orders/src/store/workflow.rs` · `components/shipping/src` · `src/outbox.rs`

**Vorhandene Prüfgruppen** `shipment_workflows` · `order_projections`

### B09 · Alle Grundbausteine öffentlich nutzbar machen

Für alle Bausteine freigegebene Abfragen, Aktionen, Ereignisse und fachliche Zustandsübergänge registrieren. Bestehende Funktionen in die neue Modulstruktur überführen. Projektionen und Änderungsbelege pro Rolle erzeugen.

**Fähigkeitsgewinn** Ein Host kann jeden Baustein mit seinen tatsächlichen Voraussetzungen nutzen. Der durchgängige Geschäftsvorgang kommt mit und ohne die klassische Shopoberfläche zustande.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/registry.rs` · `components/core/src/operation_facts.rs` · `src/api_v1/routes.json`

**Vorhandene Prüfgruppen** `api_v1` · `commerce` · `event_contracts`

## C · Zeit, Zugang, Nutzung und Beteiligung

Veyndo kann laufende, befristete, verbrauchsabhängige, ausgehandelte und zwischen mehreren Beteiligten geteilte Geschäfte abwickeln.

**Integrierter Nachweis** Alle zusätzlichen wirtschaftlichen Bausteine sind ausführbar und mit den Grundbausteinen verbunden.

### C01 · Nutzungsrechte als eigenen Baustein führen

Bestehende Dateiberechtigungen als ersten Adapter nutzen. Gewährung, Laufzeit, Umfang, Einlösung und Entzug über einen fachlichen Port anbieten. Konten oder explizit ausgestellte Gastrechte binden. Eine Freigabe folgt dem festgelegten Zahlungsstatus.

**Fähigkeitsgewinn** Zugangsrechte lassen sich personenbezogen und befristet erteilen, prüfen, einlösen, erneuern und widerrufen. Den Anlass liefert das zuständige Leistungsmodul.

**Zuständigkeit** Orders + Kunden

**Einstieg im Code** `components/orders/src/store/downloads.rs` · `components/catalog/src/store/order_downloads.rs` · `components/customers/src`

**Vorhandene Prüfgruppen** `customer_accounts` · `store_isolation`

### C02 · Überlassung und Rückgabe verwalten

Besitz, zeitlich begrenzte Nutzung, Übergabe, Rückgabe und erneute Verfügbarkeit als zusammenhängenden Lebenszyklus modellieren. Sicherheitseinbehalt und dessen Freigabe über Zahlungsfähigkeiten auslösen. Termin und Nutzungszeit unabhängig von der Abrechnung führen.

**Fähigkeitsgewinn** Wiederverwendbare Ressourcen lassen sich disponieren, übergeben und wieder freigeben. Die Zustände von Ressource, Vertrag und Geld bleiben separat erkennbar.

**Zuständigkeit** Inventory + Orders

**Einstieg im Code** `components/inventory/src/ports.rs` · `components/orders/src/store/workflow.rs` · `components/payments/src/store/order_ledger.rs`

**Vorhandene Prüfgruppen** `commerce` · `payments`

### C03 · Wiederkehrende Leistungen aktivierbar machen

Vorhandene Abo Logik als Fähigkeit veröffentlichen. Laufzeit, Zustimmung, Testperiode, Verlängerung, Zahlungsverzug und Ende an die Rechtevergabe binden. Enddatum, nächste Belastung und notwendige Aktion auf allen Oberflächen bereitstellen.

**Fähigkeitsgewinn** Ein Vertrag kann Leistungen periodisch fällig stellen, erneuern, aussetzen und beenden. Die Zahlung und die Gültigkeit der zugehörigen Leistungen folgen der vereinbarten Regel.

**Zuständigkeit** Payments + Rechte

**Einstieg im Code** `components/payments/src/domain/subscriptions.rs` · `components/payments/src/service/subscriptions.rs` · `components/payments/src/store/subscriptions.rs`

**Vorhandene Prüfgruppen** `payments` · `agent_payments` · `payment_providers`

### C04 · Verbrauch nachweisbar erfassen

Für Messereignisse eine isolierte Zuständigkeit mit Quelle, externer Ereignis ID, Einheit, Zeitraum, Reihenfolge und Gegenbuchung vorsehen. Exakte Verbrauchssummen und revisionsgebundene Periodenabschlüsse an Pricing übergeben. Keine frei erfundenen Messwerte aus dem Agenten übernehmen.

**Fähigkeitsgewinn** Nutzung aus registrierten Quellen ist in geprüften Einheiten je Abrechnungsperiode abrufbar. Die veröffentlichte Menge bleibt bis zu ihren Messungen nachvollziehbar.

**Zuständigkeit** Neues Modul für Nutzung

**Einstieg im Code** `components.json` · `components/core/src` · `components/identity/src`

**Vorhandene Prüfgruppen** `event_contracts` · `schema_upgrade` · `tenant_isolation`

### C05 · Zeit, Tarife und Kontingente kombinieren

Freimenge, Staffelpreise, Verbrauchsgrenze und Grundgebühr für die abgerechnete Periode zusammenführen. Sowohl Preisschätzung als auch festgestellten Betrag ausgeben. Die vorhandene Abrechnung erhält ausschließlich geprüfte Fakten.

**Fähigkeitsgewinn** Eine Abrechnung kann feste und variable Bestandteile kombinieren. Die Tarifversion bestimmt die Überführung eines gemessenen Verbrauchs in abrechenbare Positionen.

**Zuständigkeit** Pricing + Payments

**Einstieg im Code** `components/pricing/src/domain/quote.rs` · `components/payments/src/service/subscriptions.rs` · `components/payments/src/store/order_ledger.rs`

**Vorhandene Prüfgruppen** `currencies` · `payments` · `formal_differential`

### C06 · Organisationen und Beschaffungswege ermöglichen

Organisation, Einkaufseinheit, Vertragskonditionen, Limit, Zahlungsziel, Bestellberechtigung und Freigabekette verbinden. Rollen und Konditionen pro Geschäftsbeziehung binden. Bestellreferenzen und Rechnungszuordnung ausgeben.

**Fähigkeitsgewinn** Organisationen können auf Basis vereinbarter Konditionen mit delegierten Rechten bestellen und die daraus folgenden Verpflichtungen verwalten.

**Zuständigkeit** B2B + Customers

**Einstieg im Code** `components/b2b/src/service/quick_order.rs` · `components/b2b/src/service/approval.rs` · `components/b2b/src/store/purchase.rs`

**Vorhandene Prüfgruppen** `b2b` · `workspace_roles`

### C07 · Verhandlungen als Vertragsversionen führen

Anfrage, Vorschlag, Änderung, Gültigkeit und Annahme mit Parteien und Bedingungen verbinden. Freigegebene Version an den gemeinsamen Abschluss übergeben. Erlaubte Übergänge und Zuständigkeit maschinenlesbar ausgeben.

**Fähigkeitsgewinn** Ein vereinbarter Preis und Leistungsumfang können nach Zustimmung zum verbindlichen Auftrag werden. B2B und andere Module benutzen denselben Abschluss.

**Zuständigkeit** B2B + Pricing

**Einstieg im Code** `components/b2b/src/domain/quote_lifecycle.rs` · `components/b2b/src/service/quote_contract.rs` · `components/b2b/src/service/quotes.rs`

**Vorhandene Prüfgruppen** `b2b` · `commerce`

### C08 · Mehrere Leistungserbringer abbilden

Verkäufer, ausführenden Anbieter, wirtschaftlich Begünstigte und Käufer auseinanderhalten. Pro Leistungsanteil Verantwortung, Zugriff, Erfüllung und Storno definieren. Bestehende Marktplatzanbindungen bleiben externe Kanäle.

**Fähigkeitsgewinn** Verantwortung und Sichtbarkeit sind je Leistungsanteil festgelegt. Eine gemeinsame Transaktion kann mehrere ausführende und begünstigte Parteien enthalten.

**Zuständigkeit** Orders + Identität

**Einstieg im Code** `components/orders/src/store/placement.rs` · `components/identity/src` · `components/shipping/src`

**Vorhandene Prüfgruppen** `marketplaces` · `store_isolation` · `shipment_workflows`

### C09 · Anteile und Rückerstattungen abrechnen

Getrennte Verantwortlichkeit für Verteilungsregeln, Buchung, Auszahlungsauftrag und externe Bestätigung festlegen. Providerfähigkeit und Betreiberfreigabe prüfen. Gebühren, Rundung, Teilstorno und Gegenbuchungen aus dem unveränderlichen Auftragsstand ableiten.

**Fähigkeitsgewinn** Die Aufteilung je Währung, die Zahlungsverpflichtungen und die Anbieterbestätigungen sind im gemeinsamen Geschäftsvorgang abstimmbar. Jede reale Auszahlung setzt einen freigegebenen Anbieter voraus.

**Zuständigkeit** Payments + Provider

**Einstieg im Code** `components/payments/src/service/payouts.rs` · `components/payments/src/store/order_ledger.rs` · `components/payments/src/store/refund_allocation.rs` · `extensions/apps/stripe`

**Vorhandene Prüfgruppen** `payment_providers` · `stripe_payments` · `payments`

### C10 · Erfüllung und Ausgleich herstellen

Lieferung, Termin und Zugriff auf bestätigte Ereignisse abbilden. Externe Wirkungen über Outbox und bestehende Anbieter ausführen. Für unbekannten Anbieterstatus eine Statusabfrage und manuelle Klärung vorsehen. Freigabe, Rückerstattung und Entzug als neue Wirkung dokumentieren.

**Fähigkeitsgewinn** Zeit, Rechte, Tarife, Freigaben und Beteiligungen funktionieren zusammen. Der laufende Host kennt je Verpflichtung alle erforderlichen Folgeaktionen, deren Aufrufer und den fachlichen Abschluss.

**Zuständigkeit** Orders + Payments

**Einstieg im Code** `components/payments/src/service/worker.rs` · `components/payments/src/store/order_ledger.rs` · `components/orders/src/store/workflow.rs` · `src/outbox.rs`

**Vorhandene Prüfgruppen** `payment_providers` · `startup_recovery` · `outbox_subscribers`

## D · Ausführbare Geschäftsmodelle

Ein Betreiber oder Agent kann ein Geschäftsmodell aus vorhandenen Bausteinen zusammensetzen, in Betrieb nehmen und ändern. Alle zwölf Modellfamilien gehören zum Lieferumfang.

**Integrierter Nachweis** Zwölf ladbare, ausführbare und veränderbare Profile auf denselben Modulen mit vollständigen Lebenszyklen.

### D01 · Profile definieren und aktivieren

Ein versioniertes Profil referenziert Parteien, Ressourcen, Konditionen, verfügbare Operationen, Übergänge, Regeln, Erfüllung, Geldfluss und erforderliche externe Dienste. Eine Bindung ordnet logischen Rollen die konkreten Implementierungen und projektspezifischen Parameter zu. Die Laufzeit lädt nur aufgelöste Profile.

**Fähigkeitsgewinn** Eine öffentliche Schnittstelle kann Profile beschreiben, Voraussetzungen auflösen, Auswirkungen als Änderung zeigen, prüfen, aktivieren und versionieren. Der Host benötigt keine Liste erlaubter Geschäftsmodellnamen.

**Zuständigkeit** Architektur + Fachmodule

**Einstieg im Code** `components.json` · `src/capabilities/planner.rs` · `src/bootstrap.rs` · `components/core/src/operation_facts.rs`

**Vorhandene Prüfgruppen** `business_capability` · `schema_contracts`

### D02 · Warenverkauf als Profil ausliefern

Bausteine verbinden. Angebot, Menge, Preis, Auftrag, Zahlung, Versand. Verkäufer und Käufer binden Bestand zu einem bestätigten Preis. Die Lieferpflicht endet durch Zustellung oder Rückabwicklung. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Warenverkauf“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/catalog/src` · `components/inventory/src` · `components/shipping/src`

**Vorhandene Prüfgruppen** `commerce` · `shipment_workflows`

### D03 · Digitale Leistung als Profil ausliefern

Bausteine verbinden. Angebot, Zahlung, Berechtigung, Bereitstellung. Der Anbieter erteilt dem Empfänger nach Eintritt der vereinbarten Bedingung ein einlösbares oder dauerhaftes Recht. Einlösung und Entzug sind nachvollziehbar. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Digitale Leistung“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/catalog/src` · `components/orders/src` · `components/customers/src`

**Vorhandene Prüfgruppen** `customer_accounts` · `commerce`

### D04 · Buchung und Kapazität als Profil ausliefern

Bausteine verbinden. Zeit, Kapazität, Reservierung, Abschluss, Teilnahme. Ein Veranstalter gibt Kapazität für einen Zeitraum frei. Die Buchung bindet einen Anteil bis zur Teilnahme oder Freigabe. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Buchung und Kapazität“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/inventory/src` · `components/orders/src`

**Vorhandene Prüfgruppen** `commerce` · `order_projections`

### D05 · Dienstleistung als Profil ausliefern

Bausteine verbinden. Leistungsumfang, Preis, Auftrag, Teilabschluss, Abnahme. Auftraggeber und Ausführender vereinbaren eine Leistung. Ausführung, Teilergebnis, Abnahme und Fälligkeit können verschiedene Zeitpunkte haben. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Dienstleistung“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/orders/src` · `components/payments/src`

**Vorhandene Prüfgruppen** `order_projections` · `payments`

### D06 · Miete und Überlassung als Profil ausliefern

Bausteine verbinden. Zeit, Ressource, Tarif, Sicherheit, Übergabe, Rückgabe. Vermieter und Nutzer vereinbaren einen Zeitraum. Übergabe, Rücklauf, Freigabe der Ressource und Ausgleich der Sicherheit gehören zum Vertrag. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Miete und Überlassung“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/inventory/src` · `components/orders/src` · `components/payments/src`

**Vorhandene Prüfgruppen** `commerce` · `payments`

### D07 · Abonnement als Profil ausliefern

Bausteine verbinden. Vertrag, Periode, Einwilligung, Fälligkeit, Erneuerung. Anbieter und Zahler binden zukünftige Leistungsperioden. Jede Fälligkeit erzeugt eine nachvollziehbare Leistung und Forderung bis zur Beendigung. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Abonnement“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/payments/src` · `components/orders/src`

**Vorhandene Prüfgruppen** `payments` · `agent_payments`

### D08 · Mitgliedschaft und Zugang als Profil ausliefern

Bausteine verbinden. Partei, Status, Leistungsumfang, Berechtigung, Laufzeit. Eine Organisation ordnet Mitgliedern statusabhängige Rechte zu. Beitragsmodell, Laufzeit und konkrete Berechtigung sind separat veränderbar. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Mitgliedschaft und Zugang“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/customers/src` · `components/identity/src` · `components/orders/src`

**Vorhandene Prüfgruppen** `customer_accounts` · `workspace_roles`

### D09 · Abrechnung nach Verbrauch als Profil ausliefern

Bausteine verbinden. Messung, Einheit, Kontingent, Tarif, Abschluss, Beleg. Leistungserbringer und Nutzer vereinbaren eine messbare Einheit. Bestätigte Messungen werden zum Periodenabschluss tarifiert und in Forderungen überführt. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Abrechnung nach Verbrauch“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/pricing/src` · `components/payments/src`

**Vorhandene Prüfgruppen** `payments` · `currencies`

### D10 · Geschäftskunden mit Vertrag als Profil ausliefern

Bausteine verbinden. Organisation, Kondition, Limit, Freigabe, Bestellung, Zahlungsziel. Eine berechtigte Person bestellt für eine Organisation zu bestehenden Vertragsbedingungen. Interne Genehmigung und externe Beauftragung sind getrennt. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Geschäftskunden mit Vertrag“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/b2b/src` · `components/customers/src` · `components/identity/src`

**Vorhandene Prüfgruppen** `b2b` · `workspace_roles`

### D11 · Verhandeltes Geschäft als Profil ausliefern

Bausteine verbinden. Anfrage, Leistungsumfang, Preisversion, Gültigkeit, Zustimmung. Parteien einigen sich über mehrere Versionen auf einen Leistungsumfang. Die beiderseits verbindliche Fassung geht in Abschluss und Erfüllung über. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Verhandeltes Geschäft“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/b2b/src` · `components/pricing/src` · `components/orders/src`

**Vorhandene Prüfgruppen** `b2b` · `commerce`

### D12 · Vermittlung und Marktplatz als Profil ausliefern

Bausteine verbinden. Mehrere Parteien, Zuordnung, Anteile, Gebühr, Auszahlung. Betreiber, Anbieter und Käufer erhalten getrennte Verantwortungsbereiche. Der Abschluss verteilt Leistungspflichten und wirtschaftliche Ansprüche bis zum Ausgleich. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Vermittlung und Marktplatz“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/orders/src` · `components/payments/src` · `components/identity/src`

**Vorhandene Prüfgruppen** `marketplaces` · `payments`

### D13 · Kombinierte Geschäftsmodelle als Profil ausliefern

Bausteine verbinden. Freie Verbindung von Zeit, Rechten, Nutzung, Wiederholung und Beteiligung. Ein Vertrag bündelt unterschiedliche Leistungen. Jede behält ihren Zeitbezug, die eigene Preisregel und die zuständige Partei. Der Gesamtstand ist für den Vertragspartner verständlich. Die nötigen Aktionen, Abfragen und Ereignisse als Teil der installierbaren Konfiguration freigeben.

**Fähigkeitsgewinn** Das Profil „Kombinierte Geschäftsmodelle“ ist ohne Sonderzweig im Host aktivierbar. Der Lebenszyklus ist über die Fachoperationen von der Einrichtung bis zum Abschluss ausführbar. Die Rollen erhalten die jeweils erforderlichen Zustände und zulässigen Aktionen.

**Zuständigkeit** Fachmodule + Host

**Einstieg im Code** `src/capabilities/planner.rs` · `components/orders/src` · `components/inventory/src` · `components/pricing/src` · `components/payments/src`

**Vorhandene Prüfgruppen** `business_capability` · `order_projections`

### D14 · Modelländerung und freie Kombination bedienen

Profile als editierbare Zusammenstellungen ausliefern. Beim Hinzufügen, Ersetzen oder Entfernen eines Bausteins Abhängigkeiten, betroffene Verpflichtungen und notwendige Änderungen ermitteln. Die bisherige Version für laufende Geschäfte weiterbedienen. Konflikte mit Angabe des fehlenden Vertrags zurückgeben.

**Fähigkeitsgewinn** Ein Projekt kann im Betrieb seine Erlösform, seine Leistung und seine Zuständigkeiten unabhängig erweitern. Alle zwölf Profile laufen durch dieselbe Aktivierung und Ausführung. Ein zusätzlicher Modellname ist keine Änderung am Kern.

**Zuständigkeit** Architektur + Host

**Einstieg im Code** `components/studio/src/service/staging/release.rs` · `src/capabilities/planner.rs` · `components/apps/src/store/package_fence.rs`

**Vorhandene Prüfgruppen** `business_capability` · `staging` · `schema_upgrade`

## E · Neue Fähigkeiten und externe Systeme

Fremde Teams können eigene Ressourcen, Fachfunktionen, Integrationen und Oberflächenbeiträge mit definierten Rechten installieren und weiterentwickeln.

**Integrierter Nachweis** Ein dokumentierter und ausgeführter Erweiterungsweg für Daten, Logik, externe Dienste, Ereignisse und Darstellung.

### E01 · Eigene Daten und Aktionen freigeben

Versionierte Entitäten, Beziehungen, Indizes, Abfragen und Befehle mit Eigentümer und Berechtigungen deklarieren. Daraus Migrationsschritte, Ressourcenverträge und zulässige Projektionen erzeugen. Das Paket an die bestehende Modulauflösung anbinden.

**Fähigkeitsgewinn** Eine installierte App kann eine neue fachliche Ressource mit eigenen Daten, Aktionen und Rollen einbringen. Die öffentliche Schnittstelle spiegelt den aktiven Stand wider.

**Zuständigkeit** Apps + Storage

**Einstieg im Code** `extensions/services/app-storage/model/src` · `components/apps/src/domain/native_lifecycle.rs`

**Vorhandene Prüfgruppen** `native_lifecycles` · `app_studio`

### E02 · Eigene Entscheidungslogik anschließen

Für reine, begrenzte Regeln die bestehende Wasm Schnittstelle um versionierte Ein und Ausgaben, erlaubte Fakten und Ressourcenbudgets ergänzen. Autoritative Änderungen erfolgen über registrierte Hostoperationen. Transaktionale Kernfunktionen bleiben überprüften Rust Modulen vorbehalten.

**Fähigkeitsgewinn** Eine neue Regel kann über eine freigegebene Schnittstelle eine Entscheidung beeinflussen. Herkunft und Wirkung sind im Beleg sichtbar. Die verfügbare Ausführungsform wird schon bei Installation geprüft.

**Zuständigkeit** Apps + Runtime

**Einstieg im Code** `extensions/sdk/wit/commerce.wit` · `src/apps/gateway.rs` · `components/apps/src/ports.rs`

**Vorhandene Prüfgruppen** `app_components` · `app_consent`

### E03 · Anbieter und Drittsysteme verbinden

Anbieter nach tatsächlichen Fähigkeiten, Regionen, Betriebsart und Vertragsversion registrieren. Verbindungsaufbau, Autorisierung, geheime Schlüssel, Zuordnung externer IDs, Import, Abgleich und ausgehende Aufträge über vorhandene Dienste führen.

**Fähigkeitsgewinn** Externe Quellen und Dienstleister können über austauschbare Adapter teilnehmen. Die Fachlogik kennt den Vertrag und die Referenz zum Anbieter. Die Laufzeit kontrolliert die externen Zugriffe.

**Zuständigkeit** Connectors + Host

**Einstieg im Code** `extensions/services/connector-runtime` · `src/apps/gateway.rs` · `src/apps/secrets.rs`

**Vorhandene Prüfgruppen** `app_distribution` · `payment_providers`

### E04 · Abläufe über Ereignisse fortsetzen

Ereignisse und freigegebene Befehle für Abläufe, zeitgesteuerte Aktionen, wartende Entscheidungen und externe Rückmeldungen zugänglich machen. Verarbeitungsstand, Zuständigkeit und Wiederaufnahme dauerhaft speichern. Vorhandene Warteschlangen nutzen.

**Fähigkeitsgewinn** Ein Vorgang kann mehrere Ausführungszeiten und Anbieter überspannen. Betreiber und Agenten sehen den fachlichen Stand und die zulässigen Fortsetzungen.

**Zuständigkeit** Runtime + Apps

**Einstieg im Code** `src/apps/jobs.rs` · `src/outbox.rs` · `src/workers.rs`

**Vorhandene Prüfgruppen** `outbox_subscribers` · `startup_recovery`

### E05 · Pakete mit UI Beiträgen ausliefern

Paketvertrag um Oberflächenbeiträge, Versionen, Rechte, Datenbindung, Abhängigkeiten, Herkunft und Updatepfad ergänzen. Vorschau, Zustimmung, geprüfte Installation, Upgrade und Rückbau in den Lebenszyklus integrieren. Erweiterung des Komponentenbestands nur über kontrollierte Renderer zulassen.

**Fähigkeitsgewinn** Ein Dritter kann mit den veröffentlichten Werkzeugen ein vollständiges Paket erstellen, installieren, aktualisieren und entfernen. Die Beiträge stehen allen erlaubten Kanälen als typisierte Beschreibung zur Verfügung.

**Zuständigkeit** Apps + SDK

**Einstieg im Code** `components/apps/src/service/package_verification.rs` · `components/apps/src/domain/surface_grant.rs` · `extensions/services/app-storage/model/src/view_binding.rs`

**Vorhandene Prüfgruppen** `app_surfaces` · `app_distribution` · `app_consent`

## F · Projekte durch Agenten erstellen und betreiben

Ein externer Agent kann Fähigkeiten entdecken, eine Lösung zusammenstellen, in einer isolierten Umgebung ausführen, prüfen und einem Betreiber übergeben.

**Integrierter Nachweis** Ein durchgängiger Vorgang ist über CLI, SDK, API und MCP fortsetzbar. Die Testumgebung bleibt vom Livebetrieb getrennt.

### F01 · Temporäre Projekte bereitstellen

Einen separaten Einstieg für befristete synthetische Projekte durch die vorhandene Bereitstellung führen. Kurze Lebensdauer, Bandbreite, Datengröße und Projektzahl begrenzen. Wiederholte Anfragen mit demselben Schlüssel liefern dasselbe Projekt. Keine echten Provider oder unkontrollierten externen Aufrufe zulassen.

**Fähigkeitsgewinn** Ein befristetes Projekt kann über denselben Bereitstellungsdienst lokal oder gehostet erzeugt, fortgesetzt und entfernt werden. Es besitzt eigene Daten, Berechtigungen, Grenzen und einen sichtbaren Ablaufzeitpunkt.

**Zuständigkeit** Host + Identität

**Einstieg im Code** `src/auth/provision.rs` · `src/platform/provision.rs` · `components/shop/src/store/provisioning.rs`

**Vorhandene Prüfgruppen** `platform_setup` · `store_isolation` · `capacity_limits`

### F02 · Eine eigene Entwicklerrolle schaffen

Ein zeitlich, fachlich und auf das Testprojekt begrenztes Entwicklungsrecht einführen. Schreiben nur für synthetische Daten, Designs und installierbare Testpakete im erlaubten Umfang. Vorhandene Leseschlüssel behalten ihre Grenzen. Zugangsdaten im Client verwahren und nur Referenzen zurückgeben.

**Fähigkeitsgewinn** Ein Agent darf im begrenzten Projekt die zugelassenen Fähigkeiten eigenständig konfigurieren und ausführen. Echte Wirkungen und Veröffentlichungen bleiben an die Zustimmung des berechtigten Betreibers gebunden.

**Zuständigkeit** Identität

**Einstieg im Code** `components/identity/src/store/agent_keys.rs` · `components/identity/src/store/agent_authority.rs` · `src/capabilities/admission.rs`

**Vorhandene Prüfgruppen** `agent_authorities` · `agent_gateway` · `tenant_isolation`

### F03 · Werkzeuge gezielt auffindbar machen

Die vorhandene Liste und Planprüfung um Suchbegriffe, Ressourcen, Aufgabe, Umgebung und Ergebnisse erweitern. Kurze Übersicht zuerst, Detailvertrag und Beispiele auf Nachfrage. Bisherige vollständige Auflistung kompatibel halten.

**Fähigkeitsgewinn** Ein fremder Agent findet über eine Aufgabe die erlaubten Methoden ohne vollständigen Katalog im Kontext. Unzulässige Operationen werden durch die Suche nicht ausführbar. Kosten und Freigabe erscheinen vor dem Aufruf.

**Zuständigkeit** Protokolle

**Einstieg im Code** `src/capabilities/planner.rs` · `src/capabilities/registry.rs` · `src/mcp.rs`

**Vorhandene Prüfgruppen** `protocols` · `agent_gateway` · `sdk_smoke`

### F04 · Vorschau, Ausführung und Fortsetzung verbinden

Ziel und verfügbare Fähigkeiten in zulässige Schritte überführen. Fehlende Eingaben, voraussichtliche Kosten, Effekte, erforderliche Freigabe und Revisionsstand vor dem Ausführen zeigen. Eine Zustimmung an die konkrete Änderung binden. Ergebnis samt Beleg und nächster Aktion abrufbar halten.

**Fähigkeitsgewinn** Ein Agent kann die Arbeit mit einem anderen Client fortsetzen. Die Plattform erzwingt die erteilten Grenzen bei der tatsächlichen Ausführung. Das Ergebnis ist maschinenlesbar und einer Projektversion zugeordnet.

**Zuständigkeit** Intelligence + Studio

**Einstieg im Code** `components/studio/src/service/work_execution.rs` · `components/intelligence/src/service/agent_runs.rs` · `src/capabilities/planner.rs`

**Vorhandene Prüfgruppen** `durable_agents` · `proposal_simulation` · `agent_authorities`

### F05 · Einen Startbefehl ausliefern

Als neuen Einstieg veyndo init vorsehen. Lokale Projektdatei, Projekt ID, Testmodus, Vorschau, Ablaufzeit und nächste Schritte zurückgeben. CLI, npm Einstieg, SDK und MCP müssen denselben Dienst benutzen. Ein zweiter Start setzt das Projekt fort.

**Fähigkeitsgewinn** Von einem leeren Verzeichnis aus lassen sich dieselben Projektfunktionen über alle vorgesehenen Clients verwenden. Das Projekt ist lokal wiederauffindbar und mit eigener Berechtigung erneut zu öffnen.

**Zuständigkeit** CLI + SDK

**Einstieg im Code** `sdks/cli/src/main.rs` · `sdks/cli/src/profile.rs` · `sdks/typescript/src/index.ts` · `sdks/python/veyndo_sdk`

**Vorhandene Prüfgruppen** `cli_client` · `sdk_smoke`

### F06 · Vollständige Vorschau bereitstellen

Synthetische Daten für alle aktivierten Fähigkeiten bereitstellen. Rollenabhängige Einladungen, kontrollierte Zeit, Testanbieter, Webhooks und sichtbare Belege an das Projekt binden. Für jede Fähigkeit im Vorschauvertrag ausweisen, welche Integration echt oder simuliert ist.

**Fähigkeitsgewinn** Alle Modellfamilien sind in einer isolierten Umgebung als Kunde und Betreiber ausführbar. Ein Agent sieht Status, simulierte Wirkungen und fehlende Voraussetzungen für den realen Betrieb.

**Zuständigkeit** Studio + Fachmodule

**Einstieg im Code** `components/studio/src/service/staging.rs` · `components/checkout/src/service/purchase.rs` · `components/payments/src/service/worker.rs`

**Vorhandene Prüfgruppen** `staging` · `checkout_review` · `payment_providers`

### F07 · Projekt übernehmen und kontrolliert veröffentlichen

Übernahme durch verifizierten Betreiber mit einmaliger Bindung vorbereiten. Nur geprüfte Konfiguration und freigegebene Inhalte in den Zielmandanten übertragen. Anbieter, Geschäftsdaten und Rechte neu verbinden. Änderungen gegen den geprüften Hash freigeben, temporäre Rechte widerrufen.

**Fähigkeitsgewinn** Der Betreiber kann den geprüften Stand gezielt übernehmen und aktivieren. Temporäre Befugnisse und synthetische Geschäftsdaten enden an der Projektgrenze.

**Zuständigkeit** Host + Studio

**Einstieg im Code** `components/studio/src/service/staging/release.rs` · `src/staging/release_host.rs` · `components/identity/src/http/integrations.rs`

**Vorhandene Prüfgruppen** `staging` · `workspace_roles` · `app_consent`

### F08 · Gemeinsame Entwickleroberfläche ausliefern

Für Erkundung, Profiländerung, Plugininstallation, Ausführung, Vorschau, Diagnose und Übergabe dieselben Request und Ergebnisverträge anbieten. Rohdaten für Automatisierung, kurze nächste Schritte für Menschen und kompakte Schemata für Agenten erzeugen. Verweise auf die passende Vertragsversion beilegen.

**Fähigkeitsgewinn** Ein fremdes Werkzeug kann alle verfügbaren Fähigkeiten samt Grenzen zur Laufzeit erfragen. Die ausgelieferten Clients verwenden denselben Funktionsumfang und melden Unterschiede im Host explizit.

**Zuständigkeit** SDK + Docs

**Einstieg im Code** `sdks/cli/src` · `sdks/typescript/src` · `sdks/python/veyndo_sdk` · `scripts/sdks/generate.py` · `site/llms.txt`

**Vorhandene Prüfgruppen** `cli_client` · `sdk_smoke` · `testing/sdk_contracts_test`

## G · Gemeinsame Generierung der Oberflächen

Veyndo erzeugt aus Aufgabe, Rolle, aktiven Modulen und Marke bedienbare Entwürfe. Menschen und Agenten können sie gezielt ändern und versioniert veröffentlichen.

**Integrierter Nachweis** Ein gemeinsamer Generator mit typisierten Daten, Interaktionen, Gestaltungsregeln, kontrollierter Überarbeitung und getrennten Ausgabeformaten.

### G01 · Die Generierung vom Nutzerziel her planen

Pro Oberfläche Nutzerrolle, wichtigste Aufgabe, Informationsrangfolge, Datenbedarf, unerlässliche Aktionen und alternative Zustände beschreiben. Die Fachmodule liefern Ressourcen und Fähigkeiten. Ein Entwurf referenziert sie über stabile IDs und Versionen.

**Fähigkeitsgewinn** Je Kanal entsteht ein eigener Aufgabenplan aus denselben fachlichen Fähigkeiten. Jede erforderliche Information, Entscheidung und Aktion verweist auf ihren zulässigen Ursprung.

**Zuständigkeit** UI Plattform + Studio

**Einstieg im Code** `frontend/src/kit/catalog/define.ts` · `components/studio/src/domain/views.rs` · `extensions/services/app-storage/model/src/view_binding.rs`

**Vorhandene Prüfgruppen** `ui_documents` · `app_surfaces`

### G02 · Komponenten mit Verhalten ausstatten

Bestehende Einträge um fachliche Muster für Zeitraum, Preisaufschlüsselung, Berechtigungsstatus, Listenaktionen und Bestätigung ergänzen. Slots, responsive Regeln, Tastatur, Ladezustand, Aktionsergebnis und Beispiele verbindlich machen. Katalogartefakte erzeugen.

**Fähigkeitsgewinn** Jedes Muster beschreibt Datenvertrag, Zustände, Platzierung und Bedienverhalten. Rust und Browser verwenden denselben Katalog. Neue Modulbeiträge können ohne paralleles Register eingebunden werden.

**Zuständigkeit** UI Kit

**Einstieg im Code** `frontend/src/kit/catalog/entries.tsx` · `frontend/src/kit/catalog/patterns.tsx` · `frontend/src/kit/storefront/parts.ts` · `crates/ui-catalog/src`

**Vorhandene Prüfgruppen** `component_gallery` · `ui_documents`

### G03 · Daten und Aktionen an den Host binden

Der Host löst Daten über erlaubte Operationen auf, bündelt identische Reads und verwirft veraltete Antworten. Aktionen deklarieren Erwartung, Rechte, Überprüfung und Rücksprung. Editor, Web Components und MCP bekommen dieselben erlaubten Referenzen.

**Fähigkeitsgewinn** Aktionen auf einer erzeugten Ansicht erreichen über typisierte Bindungen die zuständige Operation. Anzeige und Ausführung sind getrennt. Die sichtbaren Daten folgen dem aktuellen Nutzer und der aktiven Projektversion.

**Zuständigkeit** SDK + UI Plattform

**Einstieg im Code** `frontend/src/kit/catalog/validate.ts` · `frontend/src/kit/catalog/CatalogView.tsx` · `components/apps/src/domain/surface_grant.rs` · `src/mcp/catalog_documents.rs`

**Vorhandene Prüfgruppen** `ui_documents` · `app_consent` · `tenant_isolation`

### G04 · Eine überprüfbare Gestaltung ableiten

Aus freigegebenen Markenmaterialien Farben, Typografie, Bildformate, Dichte, Raster, Abstände und Bewegung ableiten. Je drei eigenständige Gestaltungsrichtungen hinterlegen. Markenmerkmale und Bedienbarkeit für Studio, Storefront und Agent unterschiedlich gewichten.

**Fähigkeitsgewinn** Markenregeln steuern Schrift, Rhythmus, Komposition, Medien und Interaktionen. Die Generierung berücksichtigt Geräte, Fokus, Kontraste, Sprachwechsel und reduzierte Bewegung.

**Zuständigkeit** Designsystem

**Einstieg im Code** `frontend/src/kit/tokens/brand-theme.ts` · `frontend/src/kit/tokens/tokens.json` · `extensions/apps/site-builder/brand_theme.rs`

**Vorhandene Prüfgruppen** `visual_workspace` · `site_commands`

### G05 · Entwerfen, rendern, prüfen und korrigieren

Aus Briefing und zugelassenem Katalog zuerst eine Seitenstruktur, dann Komponenten und Inhalte erzeugen. Zwei Varianten mit verschiedenen Layouts rendern. Bildschirmbilder, DOM und Aufgabenfluss prüfen. Korrekturen durch Kostenlimit und Versionsprüfung begrenzen. Verbleibende Befunde zur Bearbeitung vorlegen.

**Fähigkeitsgewinn** Der Entwurf ist als echte bedienbare Ansicht vor der Freigabe sichtbar. Korrekturen können auf einzelne Bereiche begrenzt werden. Aufwand und ungelöste Entscheidungen sind für den Betreiber erkennbar.

**Zuständigkeit** Generierung + Qualität

**Einstieg im Code** `extensions/apps/site-builder/design_agent.rs` · `extensions/apps/site-builder/studio/QualityPanel.tsx` · `components/apps/src/domain/generation_edits.rs`

**Vorhandene Prüfgruppen** `app_generation` · `visual_workspace` · `browser_journeys`

### G06 · Handarbeit und Agentenänderungen vereinen

Stabile Abschnitts IDs, gesperrte Bereiche, Änderungsbefehle und Basisrevision für Agent und Editor nutzen. Text, Struktur, Datenbindung und Verhalten getrennt vergleichen. Konflikte anzeigen, selektiv übernehmen und Entwürfe versionieren.

**Fähigkeitsgewinn** Menschen und Agenten bearbeiten dieselbe Fassung. Manuell geschützte Bereiche bleiben bestehen. Jede Veröffentlichung enthält exakt die überprüfte Version und kann unabhängig von Geschäftsdaten zurückgenommen werden.

**Zuständigkeit** Editor + Release

**Einstieg im Code** `extensions/apps/site-builder/commands.ts` · `extensions/apps/site-builder/commands.rs` · `components/studio/src/service/staging/release.rs`

**Vorhandene Prüfgruppen** `site_commands` · `staging` · `app_preview`

### G07 · Sprachen und Bedienbarkeit systemweit verankern

Beschriftung, Hilfen, Fehlermeldungen, Bindungsnamen und redaktionelle Texte getrennt verwalten. Unterstützte Sprachen der Plattform vollständig bedienen. Semantik, Fokus, alternative Eingabe, Sprachrichtung, Statusansagen und responsive Regeln im Renderer und in der Vorschau umsetzen.

**Fähigkeitsgewinn** Jeder Kanal erhält lokalisierbare und zugänglich bedienbare Bausteine. Eine Fachfunktion kann in verschiedenen Sprachen dargestellt werden, ohne ihre Implementierung zu ändern.

**Zuständigkeit** UI Plattform + Lokalisierung

**Einstieg im Code** `frontend/src/kit` · `frontend/scripts/localization.mjs` · `components/studio/ui`

**Vorhandene Prüfgruppen** `ui_documents` · `component_gallery`

## H · Agentische Bedienung

Eine Aufgabe lässt sich im Gespräch als interaktive Ansicht oder mit rein strukturierten Antworten ausführen und später fortsetzen.

**Integrierter Nachweis** Käufer und Betreiber können zwischen Gespräch, Werkzeug, interaktiver Ansicht und dauerhaftem Arbeitsbereich wechseln.

### H01 · Arbeitsansichten im Gespräch erzeugen

Die drei vorhandenen Studio Steuerelemente um Vergleich, Kalender, Detail, Auswahl und Änderungsprüfung erweitern. Aufgabenkarten aktualisieren sich schrittweise. Hosts ohne UI erhalten strukturierte Daten und verständliche nächste Schritte. Käufer und Betreiber getrennt behandeln.

**Fähigkeitsgewinn** Das Gespräch kann je Aufgabe eine passende interaktive Ansicht mit Vorschau und erlaubten Aktionen erzeugen. Alle Übergänge sind zusätzlich über strukturierte Antworten verfügbar.

**Zuständigkeit** Studio + MCP

**Einstieg im Code** `components/studio/src/domain/workspace_document.rs` · `components/studio/ui/admin/workspace/GeneratedWorkspace.tsx` · `src/mcp/catalog_documents.rs`

**Vorhandene Prüfgruppen** `ui_documents` · `agentic_commerce` · `app_surfaces`

### H02 · Einen Auftrag unterbrechbar machen

Fehlende Eingabe, Kosten, Vorschlag, Prüfung, Ausführung, unbekanntes Ergebnis und Beleg an eine Lauf ID binden. Wiederaufnahme prüft Berechtigung und Version erneut. Bei externen Unklarheiten einen vorhandenen Beleg suchen.

**Fähigkeitsgewinn** Arbeitsschritte, Eingaben, Zustimmung und Beleg sind an einen fortsetzbaren Lauf gebunden. Ein Kanalwechsel erhält den Stand unter der aktuell geltenden Berechtigung.

**Zuständigkeit** Agentenlaufzeit

**Einstieg im Code** `components/intelligence/src/service/agent_runs.rs` · `components/intelligence/src/service/run_journal.rs` · `src/agent_runs`

**Vorhandene Prüfgruppen** `durable_agents` · `agent_authorities` · `proposal_simulation`

### H03 · Aus einer Abfrage einen Arbeitsbereich machen

Eine situative Ansicht anpassen, persönlich anheften und nach Prüfung als Teamansicht versionieren. Nur Layout und zulässige Kriterien speichern. Bei jedem Öffnen Daten und Berechtigungen erneut auflösen. Nicht gespeicherte Eingaben schützen.

**Fähigkeitsgewinn** Eine temporäre Ansicht lässt sich gezielt speichern und im zulässigen Umfang als Arbeitsbereich wieder öffnen. Layout, Daten und Zugriff bleiben getrennt.

**Zuständigkeit** Studio + Identität

**Einstieg im Code** `components/studio/src/domain/workspace.rs` · `components/studio/ui/admin/workspace` · `frontend/src/shared/grid`

**Vorhandene Prüfgruppen** `visual_workspace` · `account_security` · `tenant_isolation`

### H04 · Hostfähigkeiten zur Laufzeit berücksichtigen

Strukturierte Antworten, native Steuerelemente, eingebettete Ansichten und Übergabe an eine gehostete Seite je Clientfähigkeit auswählen. Version, Aktion, geprüfte Eingaben und Fortsetzungsreferenz übergeben. Persönliche Informationen und Zugangsdaten nur im berechtigten Kontext auflösen.

**Fähigkeitsgewinn** Die Agentenoberfläche lässt sich in mehreren Hosts verwenden. Jede unterstützte Darstellungsform erreicht dieselben zulässigen Zustände über dieselben Operationen.

**Zuständigkeit** MCP + Studio

**Einstieg im Code** `src/mcp.rs` · `src/mcp/catalog_documents.rs` · `components/studio/src/domain/workspace_document.rs`

**Vorhandene Prüfgruppen** `protocols` · `agent_gateway` · `ui_documents`

## I · Klassische Storefront und Einbettung

Die Generierung liefert eine komplette, markentypische und bedienbare Website. Ein einzelner Baustein lässt sich unabhängig in eine bestehende Anwendung einbetten.

**Integrierter Nachweis** Durchgehende Seiten, mobile und breite Layouts, frei konfigurierbare Gestaltung, Kaufweg und Kundenbereich.

### I01 · Seiten und Navigation zuerst planen

Vom Geschäftsziel zu Seitenbaum, URLs, Zielgruppen, Navigation, Suchweg, Detail, Kauf, Bestätigung und Kundenbereich. Pflichtseiten und fehlende Inhalte aus den aktiven Fähigkeiten ableiten. Bestehende Konten und Checkout Routen einbinden.

**Fähigkeitsgewinn** Alle erforderlichen Seiten und Routen sind aus dem aktiven Profil und dem Kanal abgeleitet. Jeder Hauptaktion ist ein reales Ziel zugeordnet.

**Zuständigkeit** Site Builder

**Einstieg im Code** `extensions/apps/site-builder/planning.rs` · `extensions/apps/site-builder/model.ts` · `extensions/apps/site-builder/storefront/CommerceLayout.tsx`

**Vorhandene Prüfgruppen** `storefront_urls` · `storefront_listing` · `site_commands`

### I02 · Marken sichtbar differenzieren

Für identische Daten drei Konzepte ausarbeiten. Redaktionell mit großem Leitbild und ruhiger Typografie, funktional mit dichten Vergleichen, serviceorientiert mit Terminwahl im Mittelpunkt. Bildrechte, Bildschwerpunkt, Verhältnis, Bildunterschrift und Hintergrundkontrast erfassen.

**Fähigkeitsgewinn** Ein Betreiber erhält unterscheidbare visuelle Entwürfe mit eigenem Rhythmus, Bildlogik und Typografie. Seine Markenmerkmale sind über alle Seiten hinweg nachvollziehbar.

**Zuständigkeit** Design + Site Builder

**Einstieg im Code** `extensions/apps/site-builder/design_agent` · `extensions/apps/site-builder/studio/DesignReferences.tsx` · `extensions/apps/site-builder/studio/BrandThemeDialog.tsx`

**Vorhandene Prüfgruppen** `visual_workspace` · `media_objects`

### I03 · Echte Kaufbausteine im Editor anbieten

Die sechs vorhandenen Shopteile auf sinnvolle platzierbare Bereiche abbilden. Auswahl, Termin, Vergleich, Preisdetails, Warenkorb, Bestätigung und Kundenrechte mit erlaubten Datenquellen verbinden. Neue Teile per Vertrag in Palette, Agentenbeschreibung und Galerie verfügbar machen.

**Fähigkeitsgewinn** Ein verschobener Baustein behält Bindung und Funktion. Die aktive Leistung bestimmt, welche Komponenten in der Palette und im generierten Entwurf erscheinen.

**Zuständigkeit** Storefront Kit

**Einstieg im Code** `frontend/src/kit/storefront/parts.ts` · `extensions/apps/site-builder/site-parts.tsx` · `extensions/apps/site-builder/part-schemas.json`

**Vorhandene Prüfgruppen** `ui_documents` · `site_commands` · `customer_accounts`

### I04 · Kaufweg und Nachbetreuung gestalten

Gerätespezifische Auswahl, Lieferart, Gast oder Konto, Korrektur, Fehler, Rückkehr vom Zahlungsdienst, Bestätigung und spätere Leistung als zusammenhängenden Weg entwerfen. Zahlungsdaten bleiben im vorgesehenen Providerpfad. Mehrsprachige Inhalte und regionale Formatierung prüfen.

**Fähigkeitsgewinn** Alle für das Profil erforderlichen Kundenaktionen funktionieren im klassischen Webablauf mit den gleichen Fachzuständen und Belegen wie die API. Es wird keine KI Sitzung vorausgesetzt.

**Zuständigkeit** Checkout + Storefront

**Einstieg im Code** `extensions/apps/site-builder/Renderer.tsx` · `extensions/apps/site-builder/storefront/PublishedSite.tsx` · `components/checkout/ui/storefront` · `components/customers/ui/storefront`

**Vorhandene Prüfgruppen** `checkout_handoff` · `checkout_review` · `browser_journeys`

### I05 · Eine Komponente in ein fremdes Projekt setzen

Einen funktionierenden Standard für gehostete Seite, eingebettetes Web Component, React Adapter und reine API anbieten. Übergabe an gehosteten Checkout, Rückkehr und serverseitige Statusabfrage definieren. HTML Grundlage, Metadaten und lokale Stile schützen.

**Fähigkeitsgewinn** Der Käufer kann den freigegebenen Ablauf in einer eigenen Anwendung oder im gehosteten Web durchführen. Die einbettende Anwendung behält Layout und Navigation.

**Zuständigkeit** SDK + Storefront

**Einstieg im Code** `frontend/src/kit/storefront/elements.tsx` · `frontend/src/kit/catalog/element.tsx` · `src/storefront_islands.rs` · `templates/storefront-starter`

**Vorhandene Prüfgruppen** `sdk_smoke` · `merchant_operations` · `browser_journeys`

### I06 · Seiten ausliefern und weiterentwickeln

Serverseitige Grundansicht, interaktive Inseln, responsive Medien und Metadaten aus veröffentlichten Definitionen ableiten. Vorschau und veröffentlichte Ansicht auf denselben Komponenten aufbauen. Kanalvarianten, Übersetzung und gezielte Überarbeitung im Editor erhalten.

**Fähigkeitsgewinn** Der veröffentlichte Stand ist ohne erneuten Modellaufruf aufrufbar und visuell weiter editierbar. Der Host kontrolliert Navigation, Datenherkunft und Veröffentlichungsrechte.

**Zuständigkeit** Storefront + Site Builder

**Einstieg im Code** `src/storefront_pages.rs` · `src/storefront_islands.rs` · `extensions/apps/site-builder/studio/StorefrontCanvas.tsx` · `extensions/apps/site-builder/Renderer.tsx`

**Vorhandene Prüfgruppen** `visual_workspace` · `storefront_urls`

### I07 · Gestaltungsprüfung als Funktion integrieren

Neben den heutigen Modellprüfungen gerenderte Seiten pro Gerät, Kontrast, Textbreite, visuelle Hierarchie, Bildausschnitt, Ladebudget und Erreichbarkeit der Hauptaktion erfassen. Befunde auf betroffene Abschnitte zurückführen. Redaktionelle Freigabe und automatische Prüfung trennen.

**Fähigkeitsgewinn** Im visuellen Editor lassen sich Entwürfe nebeneinander ansehen und ausgewählte Verbesserungen einzeln übernehmen. Das System zeigt offene gestalterische Entscheidungen an.

**Zuständigkeit** Design + Qualität

**Einstieg im Code** `extensions/apps/site-builder/studio/QualityPanel.tsx` · `frontend/src/kit/tokens` · `extensions/apps/site-builder/studio/DesignReview.tsx`

**Vorhandene Prüfgruppen** `visual_workspace` · `component_gallery`

## J · Vollständige Admin Generierung

Aus Geschäftsmodell, Nutzerrolle und Arbeitsauftrag entsteht eine dauerhaft bedienbare Administration. Das Team kann unabhängig vom Agenten arbeiten.

**Integrierter Nachweis** Funktionsfähige Navigation, Listen, Detail, Aktion, Konfiguration, Verlauf, Rollen, gespeicherte Arbeitsbereiche und einbettbare Module.

### J01 · Eine vollständige Admin Oberfläche ableiten

Aus Rollen und Arbeitsaufgaben Navigation, priorisierte Warteschlange, serverseitig filterbare Liste, Detailansicht, Formular, Verlauf und aktive nächste Schritte erzeugen. Fachmodule liefern eigene Editoren für anspruchsvolle Aufgaben. Konfiguration und operative Arbeit trennen.

**Fähigkeitsgewinn** Alle aktiven Ressourcen haben Einstieg, gültige Aktionen und passende Detailbereiche. Fehlende Fachbeiträge sind vor Veröffentlichung sichtbar.

**Zuständigkeit** Studio + Komponenten

**Einstieg im Code** `components/studio/src/domain/view_components.rs` · `components/studio/src/service/grid_plan.rs` · `frontend/src/shared/grid/AgenticGrid.tsx`

**Vorhandene Prüfgruppen** `grid_directory` · `admin_creation` · `workspace_roles`

### J02 · Listen und Entscheidungen gestalten

Serverseitige Filter, Gruppierung, Sortierung, Auswahl, Spalten, Summen, gespeicherte Ansichten und Sammelaktionen nach deklarierten Fähigkeiten erzeugen. Übersichten und Kennzahlen verwenden vorhandene Projektionen. Für Aufgaben zwischen Liste und Detail eine geteilte Ansicht unterstützen.

**Fähigkeitsgewinn** Operatoren können große Datenbestände gezielt bearbeiten. Jede Kennzahl erläutert Zeitraum, Quelle und Filter. Die UI lädt nur die aktuelle Sicht.

**Zuständigkeit** Studio + Grid

**Einstieg im Code** `components/studio/src/domain/grid_criteria.rs` · `components/studio/src/service/grid_plan.rs` · `frontend/src/shared/grid/AgenticGrid.tsx`

**Vorhandene Prüfgruppen** `grid_directory` · `merchant_reports`

### J03 · Formulare und Geschäftsaktionen generieren

Felder nach Aufgabe gruppieren. Beziehungen über geprüfte Auswahlfelder, Bearbeitung mit Revision, fachliche Übergänge als Aktionen und sensible Wirkungen mit Vorschau und Freigabe anbieten. Fachmodule können geeignete Spezialansichten beitragen.

**Fähigkeitsgewinn** Datenerfassung, Prüfung, Ausführung und Beleg sind getrennt erkennbar. Jedes erzeugte Formular ruft eine zugelassene Operation mit typisierten Argumenten auf.

**Zuständigkeit** Studio + Apps

**Einstieg im Code** `extensions/services/app-storage/model/src/form_layout.rs` · `components/studio/src/service/work_plan.rs` · `components/studio/src/service/work_execution.rs`

**Vorhandene Prüfgruppen** `admin_creation` · `app_studio` · `business_capability`

### J04 · Einrichtung und laufenden Betrieb trennen

Aus aktivierten Modulen einen vollständigen Einrichtungsweg mit benötigten Diensten, Rollen und Inhalten erzeugen. Für den laufenden Betrieb offene Arbeit, Status, Entscheidungen, Historie und Zuständigkeit sichtbar machen. Darstellungsänderungen und Geschäftswirkungen getrennt speichern.

**Fähigkeitsgewinn** Ein Team kann die Lösung einrichten und danach selbständig betreiben. Der Betreiber sieht pro Modul, welche Voraussetzung für den produktiven Einsatz noch fehlt.

**Zuständigkeit** Studio + Host

**Einstieg im Code** `components/studio/ui/admin/setup` · `components/studio/ui/admin/environments` · `components/studio/ui/admin/proposals`

**Vorhandene Prüfgruppen** `platform_setup` · `workspace_roles` · `staging`

### J05 · Admin als eigenständige Oberfläche veröffentlichen

Vollständiges Studio, fokussierte Admin App und eingebettete Operatoransicht mit denselben Ressourcen betreiben. Navigationshierarchie, Dichte, Tastaturkürzel, mobile Aufgaben und persönliche Einstellungen getrennt vom Geschäftsmodell speichern. Im Editor gezielte Änderungen an Panels zulassen.

**Fähigkeitsgewinn** Eine geprüfte Ansicht lässt sich mit eigener Navigation oder als Teil eines fremden Hosts laden. Die Rolle bestimmt den Zugriff, die Darstellung bestimmt die Anordnung.

**Zuständigkeit** UI Plattform + Studio

**Einstieg im Code** `frontend/src/admin` · `frontend/src/kit/catalog` · `frontend/src/shared` · `components/studio/ui/admin/workspace`

**Vorhandene Prüfgruppen** `visual_workspace` · `ui_documents` · `grid_directory`

## K · Skalierung, Betrieb und Verteilung

Die gesamte Plattform lässt sich bereitstellen, betreiben, beobachten, aktualisieren und über die vorgesehenen Kanäle installieren.

**Integrierter Nachweis** Betriebsfähiger Gesamtstand mit Builds, Profilen, Oberflächen, SDKs, Kapazitätsmodell, Bereitstellung, Wiederherstellung und Verteilung.

### K01 · Kapazität modular bereitstellen

Die in A festgelegten Grenzen für Datenbankzugriffe, Worker und API pro Projekt umsetzen. Mandantengruppen auf getrennt betreibbare Instanzen mit jeweils eindeutiger primärer Datenhaltung verteilen. Große Projekte in eigene Kapazität verschieben können. Anzahl der Verbindungen je Betriebsgruppe begrenzen.

**Fähigkeitsgewinn** Für jeden Mandanten sind Ort, Budgets, Lastprofile und Upgradepfad bekannt. Eine Betriebsgruppe lässt sich unabhängig bereitstellen. Die erforderliche Trennung ist in den Betriebswerkzeugen sichtbar.

**Zuständigkeit** Plattformbetrieb

**Einstieg im Code** `crates/runtime` · `src/workers.rs` · `components/core/src/store` · `deploy` · `docs/capacity.md`

**Vorhandene Prüfgruppen** `capacity_limits` · `transaction_pooler` · `scalability`

### K02 · Lesewege und Hintergrundarbeit skalieren

Revisionierte Caches, Suchindex, Leseprojektionen und Medienauslieferung gezielt einsetzen. Schreibentscheidungen treffen die zuständigen Fachmodule auf aktuellen Daten. Dienste für Generierung, Indexierung und Erfüllung erhalten getrennte Budgets und Wartezeiten.

**Fähigkeitsgewinn** Der normale Kaufweg benötigt weder Inferenzdienst noch Generierungswarteschlange. Messpunkte weisen die Last der einzelnen Bereiche getrennt aus.

**Zuständigkeit** Core + Betrieb

**Einstieg im Code** `src/workers.rs` · `components/core/src/store` · `src/outbox.rs` · `fixtures/load/slos.json`

**Vorhandene Prüfgruppen** `read_performance` · `public_cache` · `read_replica`

### K03 · Betrieb und Wiederherstellung ermöglichen

Projekt, Anfrage, Freigabe, Ereignis und Anbieterbeleg über gemeinsame Kennungen verknüpfen. Messwerte, Kosten, Ablaufzeiten und offene Verpflichtungen ausgeben. Datensicherung, Wiederherstellung, gestufte Bereitstellung und Rückkehr zur vorherigen Konfiguration dokumentieren und automatisieren.

**Fähigkeitsgewinn** Ein Betreiber kann den Zustand jeder installierten Version und laufenden Verpflichtung ermitteln. Die Verfahren zur Wiederherstellung und zum Wechsel der Softwareversion sind ausführbar.

**Zuständigkeit** Betrieb + Host

**Einstieg im Code** `docs/observability.md` · `docs/cloud-releases.md` · `deploy` · `src/workers.rs`

**Vorhandene Prüfgruppen** `startup_recovery` · `schema_upgrade` · `production_foundations`

### K04 · Einen Vorlagenkatalog verwenden

Die vorhandenen Vorlagen und Studio Muster mit Herkunft, Typ, Startbefehl und Versionsanforderung zusammenführen. Storefront Projekte, App Manifeste und externe Dienste unterschiedlich installieren. Alte Namen erhalten.

**Fähigkeitsgewinn** Alle Vorlagen stammen aus einem maschinenlesbaren Katalog mit Startbefehl und Versionsanforderungen. Der Projektassistent und die CLI liefern die gleichen verfügbaren Einstiege.

**Zuständigkeit** CLI + Studio

**Einstieg im Code** `templates/index.json` · `sdks/cli/src/templates.rs` · `scripts/templates.py` · `sdks/cli/src/apps.rs`

**Vorhandene Prüfgruppen** `cli_client` · `app_studio`

### K05 · Den gesamten Ablauf als Produkt liefern

Einen kurzen Einstieg für Projekt, Aktivierung, Entwurf, Vorschau, Prüflauf und Übergabe dokumentieren. Alle Ausgaben tragen Projekt, Version, Status, aktuelle Sperren und nächsten zulässigen Schritt. Die tiefen APIs bleiben verfügbar.

**Fähigkeitsgewinn** Projektanlage, Fähigkeiten, UI Entwurf, Vorschau, Prüfung und Übernahme sind aus den ausgelieferten Clients erreichbar. Die Dokumentation verweist ausschließlich auf ausführbare Befehle.

**Zuständigkeit** CLI + SDK

**Einstieg im Code** `sdks/cli/src/main.rs` · `sdks/cli/src/agents.rs` · `sdks/typescript/src/index.ts` · `templates/storefront-starter`

**Vorhandene Prüfgruppen** `cli_client` · `hosted_api` · `sdk_smoke`

### K06 · Vertrieb über Entwicklerwerkzeuge vorbereiten

Installierbare Pakete, lokale und gehostete MCP Einrichtung, schlanke Agentenanweisungen und abschnittsweise abrufbare Dokumentation erzeugen. Registry Namen, Versionsbindung und klare Zuständigkeit zwischen SDK Repositories festlegen. Bedingungen für Einbettung und Hosting explizit klären. Externe Veröffentlichungen separat freigeben.

**Fähigkeitsgewinn** Für jeden Client liegen installierbare, versionierte Artefakte und reproduzierbare Einstiegspunkte vor. Offene Vertriebsrechte und Anmeldungen werden getrennt von technischer Einsatzfähigkeit ausgewiesen.

**Zuständigkeit** Distribution + SDK

**Einstieg im Code** `sdks/packages.json` · `.github/workflows/cli-release.yml` · `site/llms.txt` · `scripts/component_releases.py` · `docs/licensing.md`

**Vorhandene Prüfgruppen** `testing/component_releases_test` · `testing/sdk_contracts_test`

### K07 · Gesamtsystem vor Spezialisierung abnehmen

Alle Modellfamilien gegen alle drei Oberflächen mappen. Aus dem aktiven Stand für jedes Feld registrierte Implementierung, produktiven Aufrufer, gewöhnlichen durchgehenden Ablauf, Bedienbarkeit und mögliche Restabhängigkeit nachweisen. Nur vollständige Zeilen zählen. Keine Teilabnahme durch Ersatzdaten oder Screenshots.

**Fähigkeitsgewinn** Zwölf ausführbare Modellfamilien, alle vereinbarten Bausteine, 36 vollständige Oberflächenbelege, operative Auslieferung und Wiederaufnahme sind dokumentiert. Ohne Gesamtnachweis bleibt die Plattformphase offen.

**Zuständigkeit** Architektur + Produkt

**Einstieg im Code** `components.json` · `scripts/structure.py` · `scripts/testing/suites.json` · `docs/architecture.md`

**Vorhandene Prüfgruppen** `business_capability` · `ui_documents` · `sdk_smoke`

## L · Gesamtabnahme und Einführung

Erst jetzt werden unabhängige Anwendungen, Qualitätsvergleiche und konkrete Belastungen untersucht. Der Bericht trennt belegte Fähigkeiten, Grenzen und offene Freigaben.

**Integrierter Nachweis** Unabhängiger Abnahmebericht mit vollständigem Nenner, Systembefunden und Einführungsentscheidung.

### L01 · Öffentliche Einstiegspfade vergleichen

Den dokumentierten Einstieg über TypeScript, REST, MCP und CLI auf einer frischen Umgebung wiederholen. Einen stabilen öffentlichen Demonstrationszugang mit synthetischen Daten und Releaseprüfung bereitstellen.

**Fähigkeitsgewinn** Die veröffentlichten Befehle liefern in einer frischen Sitzung fachlich verwertbare Antworten. Datum, Paketversion, Messung und Umgebung sind sichtbar.

**Zuständigkeit** Entwicklererlebnis

**Einstieg im Code** `docs/hosted-component-api.md` · `sdks/typescript/examples/catalog.ts` · `scripts/hosted_api.py`

**Vorhandene Prüfgruppen** `hosted_api` · `sdk_smoke`

### L02 · Unbekannte Geschäftsmodelle prüfen

30 zuvor verdeckte Aufträge über mehrere Modellfamilien verteilen. Drei unabhängige Agentenumgebungen mit identischem Zeitbudget gegen die vorab festgehaltene Alternative vergleichen. Kein Nachtrainieren an den Aufgaben. Vollständigen Ablauf, Kosten und individuelle Entwicklung ausweisen.

**Fähigkeitsgewinn** Alle 90 Läufe pro Variante sind sichtbar. Fehlende Fähigkeiten, Grenzen des Modells und Fehler der Integration sind getrennt. Die Bewertung folgt den vorab festgeschriebenen Kriterien.

**Zuständigkeit** Produkt + QA

**Einstieg im Code** `evaluations/scenarios` · `scripts/agent_evaluation.py` · `scripts/testing/agent_eval_grading.py`

**Vorhandene Prüfgruppen** `agent_evaluation` · `business_capability`

### L03 · Visuelle Qualität verbindlich machen

Für alle Hauptseiten die Breiten 360, 390, 768, 1280 und 1440 prüfen. Bildvergleich, Fokusreihenfolge, Textvergrößerung, Bewegung, Sprachwechsel, Ladebudget und reale Hauptaufgabe kombinieren. Die drei Entwürfe anonym bewerten lassen.

**Fähigkeitsgewinn** Jede Richtung erreicht die festgelegte Gestaltungsnote. Kein verdeckter Hauptbutton, ungeplanter Seitenüberlauf oder toter Link. Manuelles Urteil und technische Messung werden separat mit Bildern archiviert.

**Zuständigkeit** Design + Qualität

**Einstieg im Code** `extensions/apps/site-builder/studio/QualityPanel.tsx` · `frontend/tests` · `scripts/testing/suites.json`

**Vorhandene Prüfgruppen** `browser_journeys` · `storefront_urls` · `visual_workspace`

### L04 · Den gesamten Bedienablauf prüfen

Agent, klassisches Studio und reine API durch dieselbe fachliche Aufgabe führen. Tastatur, fokussierte Fehlermeldung, kompakten und großzügigen Modus, Ladezustand, leere Liste, Konflikt und erneuten Versuch testen. Vorhandenes Studio als Vergleich behalten.

**Fähigkeitsgewinn** Mindestens vier von fünf unabhängigen Testpersonen erledigen die Hauptaufgabe ohne Hilfe. Medianzeit liegt höchstens beim heutigen Ablauf, sofern er existiert. Kein Rollenwechsel umgeht die Prüfung.

**Zuständigkeit** UX + Qualität

**Einstieg im Code** `frontend/tests/unit` · `components/studio/ui/admin/workspace` · `scripts/testing/suites.json`

**Vorhandene Prüfgruppen** `browser_journeys` · `agent_evaluation` · `grid_directory`

### L05 · Störungen und Konkurrenz einspielen

Definierte Wiederholungen, unterbrochene Zahlung, doppelte Benachrichtigung, konkurrierende letzte Einheit, fehlende Rechte und ausgefallene Modellverbindung über zwei Serverrepliken einspielen. Zustand vor und nach jedem Versuch maschinell vergleichen.

**Fähigkeitsgewinn** Keine Überbuchung, doppelte Belastung oder mandantenfremde Wirkung in den Prüffällen. Unbekannte Zustände bleiben klärbar. Gleiche Lastprofile vor und nach dem Umbau liegen als Rohdaten vor.

**Zuständigkeit** Zuverlässigkeit

**Einstieg im Code** `crates/load` · `fixtures/load/slos.json` · `scripts/testing/suites.json`

**Vorhandene Prüfgruppen** `production_foundations` · `startup_recovery` · `capacity_limits`

### L06 · Echte Betriebsfreigabe entscheiden

Je Anbieter und Betriebsform dokumentierte Zustimmung, tatsächliche Integration, Kapazitätsmessung, verantwortliches Team, Überwachung und Rückweg zusammenführen. Zuerst begrenzte Einführung im genehmigten Umfang. Ohne reale Freigabe den Status als technisch bereit oder gesperrt ausweisen.

**Fähigkeitsgewinn** Der Abschlussbericht unterscheidet implementiert, vollständig integriert, unabhängig geprüft und tatsächlich freigegeben. Ein offener externer Nachweis wird nicht durch einen Testanbieter ersetzt.

**Zuständigkeit** Betrieb + Produkt

**Einstieg im Code** `docs/current-release.md` · `docs/status.md` · `docs/production-smoke.md` · `.github/workflows/production-smoke.yml`

**Vorhandene Prüfgruppen** `production_foundations` · `payment_providers`

## Wie wir die strategische Hypothese prüfen

Die Ausgangswerte werden vor dem Umbau erfasst, die unabhängige Vergleichsprüfung erfolgt zur Freigabe. Die folgenden Werte sind vorgeschlagene Ziele. Sie sind weder aktuelle Messungen noch ein Nachweis der Marktfähigkeit.

| Frage | Vorgeschlagene Bewertung |
| --- | --- |
| Kommen unabhängige Agenten schneller ans Ziel? | 30 bis zur Abnahme unbekannte Aufgaben mit drei Agentenumgebungen je Variante. Das Vergleichssystem, die verfügbaren Dienste, die erlaubten Hilfen und das Budget vorab festlegen. Medianzeit bis zur bedienbaren und geprüften Lösung vergleichen. Ambition sind zehnmal schnellere Abläufe bei gleichwertigem Ergebnis. Abbrüche separat und im Gesamtnenner ausweisen. |
| Ist die Kombination wirklich allgemein? | Mindestens 90 Prozent der 90 Aufträge je untersuchter Veyndo Version sollen das fachliche Ziel ohne Eingriff ins Kernsystem erreichen. Konfiguration, ergänzende Module, handgeschriebener Anwendungscode und manuelle Eingriffe getrennt ausweisen. Eine unabhängige Änderung am bestehenden Geschäft gehört zur Aufgabe. |
| Kann ein Team die Lösung übernehmen? | Für jede Lösung eine nachträgliche Änderung durch einen anderen Akteur vorsehen. Ziel sind mindestens 95 Prozent erfolgreiche Übergaben unter allen geplanten Durchläufen. Bestehende Verpflichtungen, Rechte, Bedienbarkeit und Nachvollziehbarkeit müssen erhalten bleiben. |
| Sind klassische Oberflächen gut gestaltet? | Mindestens drei unabhängige Beurteilungen pro Richtung. Hierarchie, Markeneigenständigkeit, Bildführung, Lesbarkeit und mobile Komposition jeweils auf einer Skala von 1 bis 5 beurteilen. Ziel ist ein Median von mindestens 4 je Dimension. Die Bedienaufgabe und die Zugänglichkeit separat prüfen. |
| Sind die Oberflächen betrieblich tragfähig? | Als Qualitätsziele [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/) und für veröffentlichte Webansichten [Core Web Vitals](https://web.dev/articles/vitals) verwenden. Im 75. Perzentil je Geräteklasse LCP höchstens 2,5 Sekunden, INP höchstens 200 Millisekunden und CLS höchstens 0,1. Messungen aus dem Labor und realen Einsatz unterscheiden. |
| Skaliert die Lösung verantwortbar? | Pro Betriebsform die gemessene Kapazität, Latenzverteilung, Kosten je abgeschlossenem Geschäft, Rückstau, Wiederherstellungszeit und Grenzen gegen das vorab festgelegte Lastprofil ausweisen. Keine Freigabe mit ungeklärter Mandantentrennung, unautorisierten Wirkungen oder ungeklärten Doppelbuchungen. |

**Wann die Strategie überarbeitet werden muss.** Wenn neue Kombinationen regelmäßig Änderungen im zentralen Host verlangen, die Oberflächen eigene Geschäftsregeln benötigen oder ein fremder Agent Änderungen nur mit internem Wissen zuverlässig durchführen kann, ist die Architekturannahme betroffen. Den frühesten verantwortlichen Baustein öffnen, die allgemeine Ursache beheben und erst dann die davon abhängigen Fähigkeiten erneut beurteilen.
