# Veyndo im Überblick

<!-- veyndo-language: de -->

Veyndo ist die Software, aus der du dein Unternehmen zusammenbaust. Du verkaufst,
verleihst, vergibst Termine, gibst Zugänge, rechnest nach Verbrauch ab oder teilst
Einnahmen mit Partnern, und du kombinierst, was zu dir passt. Website, Buchung, Verträge
und Rechnungen sind dabei.

Ein Beispiel: Ein Betrieb verkauft Maschinen, verleiht sie, rechnet Betriebsstunden ab und
teilt die Zahlung mit einem Servicepartner. Hier ist das ein einziges Angebot aus vier
Teilen. Website, Kasse, Firmenportal und KI-Agenten lesen dasselbe Angebot. Aus jeder
Bestellung wird eine Vereinbarung mit festen Bedingungen.

**Wie weit ist das?** Veyndo ist ein Prototyp, der läuft. Zahlungen sind simuliert. Nimm noch
kein echtes Geld und keine echten Kundendaten dafür. Förmlich abgenommen ist noch nichts: Die
[Checkliste](plans/agent-commerce/CHECKLIST.md) zählt 0 von 7 Phasen und
0 von 28 Arbeitspaketen. Der gehostete Pilot betreibt ein früheres Release. Die
[Statusseite](status.md) sagt, was geprüft ist, der Abschnitt
[Was noch offen ist](#was-noch-offen-ist), was fehlt.

## So fängst du an

1. [Starte Veyndo auf deinem Rechner](first-tour.md). Du brauchst Git, Docker mit Compose und
   OpenSSL, den Rest holt ein Skript. Alle Daten sind erfunden.
2. Lege im Studio dein Geschäft an und wähle unter **Aktive Geschäftsmodelle**, womit du
   arbeitest. [So geht das](modular-business-models.md#choose-the-models-your-shop-runs)
3. Stell unter **Geschäftsmodelle kombinieren** dein erstes Angebot zusammen und veröffentliche es.
   [So geht das](modular-business-models.md#publish-one-offer-from-several-models-in-studio)
4. Bestell es selbst auf deiner Website. Im Studio siehst du danach, was noch offen ist.
5. Ändere etwas in einer Sandbox, also in einer Testkopie, und stell nur diese eine Änderung online.

Das Studio gibt es auf Deutsch. Die verlinkten Anleitungen sind auf Englisch.

## Was du damit machst

| Du willst … | Was passiert | Anleitung |
| --- | --- | --- |
| **etwas anbieten** | Du kombinierst Verkauf, Miete, Termin, Zugang und Verbrauch zu einem Angebot. Änderst du es später, behalten laufende Verträge ihre Bedingungen. | [Geschäftsmodelle](modular-business-models.md) |
| **verkaufen** | Website, Firmenportal und Kasse verkaufen dasselbe Angebot. Auch ein Einkaufsagent kann für einen Kunden suchen, vergleichen und bestellen. | [Checkout](checkout.md), [Einen Agenten einkaufen lassen](agent-purchase.md) |
| **den Tag erledigen** | Das Studio zeigt, was ansteht: übergeben, zurücknehmen, abrechnen, auszahlen. | [Studio](studio-interface.md) |
| **die KI mitarbeiten lassen** | Du sagst „Bereite die Kollektion für Frankreich vor“. Sie bereitet Produkte, Übersetzungen, Kategorien und eine Seite in einer Testkopie vor. Du gibst frei. | [KI-Arbeitsbereich](agentic-workspace.md) |
| **etwas dazubauen** | Du beschreibst eine App mit eigenen Daten, Ansichten und Aktionen, allein oder mit einem Coding-Agenten. | [App Studio](app-studio.md) |
| **es selbst betreiben** | Veyndo läuft auf deinem eigenen Server, und ein laufendes Geschäft kann umziehen. | [Auf dem eigenen Server](deployment.md), [Umziehen](managed-hosting.md#moving-a-running-shop-to-another-installation) |

In allen Fällen entscheidet derselbe Rust-Kern über Preis, Bestand, Rechte und Bestellung.
Alle Funktionen in einer Liste stehen im [Funktionsüberblick](features.md).

## Und wie funktioniert das?

Ab hier geht es ins Innere. Du musst das nicht lesen, um anzufangen.

- **Abschnitte 1 und 2** erklären den Aufbau, das Geschäft und den Kauf.
- **Abschnitte 3 und 4** zeigen, wie ein Geschäftsmodell läuft und wo man es bedient.
- **Abschnitte 5 bis 7** beschreiben Apps, ihre Daten und den Weg in den Live-Shop.
- **Abschnitte 8 und 9** zeigen, wie KI, Agenten und Automatisierung eingebunden sind.
- **Abschnitte 10 bis 12** behandeln Kanäle, Betrieb, offene Punkte und einzelne Bausteine.

## 1. Der Aufbau

```mermaid
flowchart TB
  Human[Menschen: Studio, Shop, POS und Storyfront] --> Entry[HTTP API und aktuelle Identität]
  Agent[Agenten und externe Clients] --> Protocol[MCP und unterstützte UCP-Operationen]
  Protocol --> Entry
  Entry --> Admission[Shop, Kanal, Sprache, Rechte und Revision]
  Admission --> Core[Gemeinsamer Commerce-Kern in Rust]
  Core --> DB[(PostgreSQL: Geschäftsdaten, Aufgaben und Outbox)]
  DB --> Workers[Getrennte Rust-Worker]
  Workers --> Flows[Regeln, Flows und App-Ereignisse]
  Workers --> Knowledge[Shopwissen und Retrieval]
  Knowledge --> Index[(Qdrant: erneuerbarer Suchindex)]
  Knowledge --> Models[Konfigurierte KI-Anbieter]
  Models --> Proposal[Geprüfter Änderungsvorschlag]
  Proposal --> Admission
  Flows --> Gateway[App-Gateway mit aktuellen Rechten]
  Gateway --> Services[Freigegebene App-Dienste und Anbieter]
  Services --> Callbacks[Begrenzte native Rückrufe]
  Callbacks --> Core
```

Der Commerce-Prozess stellt die nativen Operationen bereit. Separate Rust-Prozesse
übernehmen unter anderem Konnektoren, Migration und Marktplätze. Die privaten
Storyfront- und Payments-Dienste haben eigene Implementierungen. Externe Apps
kommunizieren über die Erweiterungsverträge und können andere Sprachen verwenden.
Python dient im Hauptprojekt der Entwicklung und Prüfung.

Der Kern besteht aus 22 Komponenten, die `components.json` mit Quellen, Tabellen und
erlaubten Abhängigkeiten festlegt; die meisten haben eine eigene Crate. Der Server setzt sie
zusammen und hält die HTTP-, GraphQL-, MCP- und UCP-Adapter. Keine zwei Crates hängen
gegenseitig voneinander ab; wo eine Komponente eine andere braucht, spricht sie über einen
Port. SQL steht nur in `store/`-Modulen und wird beim Kompilieren gegen das Schema geprüft.

Eine neue Installation beginnt mit dem Basisschema. Eine laufende Datenbank bekommt nummerierte
Migrationen, die auch dann passen, wenn das vorige Release noch läuft. Datenbanken aus der
Zeit vor dem Basisschema lehnt der Server ab. Geld läuft in ganzen kleinsten Währungseinheiten.
Ausgewählte Geschäftsregeln sind in Lean bewiesen und an die Rust-Funktionen gebunden
([welche](formal-coverage.md)). Komponenten mit eigener Crate lassen sich als eigenständig
geprüfter [Mirror](component-mirrors.md) ausgeben.

Quellen: [Komponentenarchitektur](architecture.md), [Produktionsarchitektur](production-architecture.md),
[Rust-Dienste](rust-services.md), [Modulverantwortung](source-map.md).

## 2. Shop, Verkaufskanal und Sandbox

Ein unabhängiger Händler ist ein eigener Mandant. Ein Mandant kann mehrere
Verkaufskanäle mit eigenem Sortiment, Sprachen, Währungen und Konfigurationen
haben. Storefront, Headless API, POS und Marktplatz sind unterschiedliche
Verkaufskontexte desselben Händlers.

Ein privater Entwurf, die Sandbox, besitzt einen eigenen berechtigten Kontext. Ausgewählte
Änderungen lassen sich nach einer Prüfung veröffentlichen, von einem Produkt bis zu einer
neuen Fassung des Geschäftsmodells mit Angebot, Seiten und Flows. Alles Ausgewählte geht
zusammen live oder gar nicht. Zu jeder Veröffentlichung hält ein Protokoll fest, woraus der
Shop danach besteht ([Release-Protokoll](model-digests.md#release-manifests)).
Bestellungen, Zahlungen, tatsächliche Bestände und andere Laufzeitdaten werden
dabei nicht als Konfiguration zurückgespult. Ein Versionskonflikt verlangt eine
neue Prüfung des aktuellen Stands.

Beim Kauf berechnet der Kern den aktuellen Warenkorb erneut und sperrt die
betroffenen Datensätze. Bestellung, Bestandszuordnung und Ereignis werden
gemeinsam gespeichert. Wiederholte Abschlussanfragen erzeugen über denselben
Kaufschlüssel keine zusätzliche Bestellung. Zahlungsanbieter werden außerhalb
dieser Datenbanksperren über dauerhafte Aufträge angesprochen.

Wenn Storyfront die Abschlussmeldung verpasst, kann es die ursprüngliche
Bestellung anhand des gespeicherten Vorgangs wiederfinden. Eine Statusabfrage
wartet dabei nicht auf die Warenkorbsperre. Erst das ausdrückliche Wiederöffnen
stimmt sich mit einem laufenden Kauf ab. Der lokale Test prüft beide Fälle.
Die [Storyfront-Dokumentation](storyfront.md#responsibilities-and-contracts)
beschreibt den Ablauf und die Reihenfolge der Auslieferung.

Ein Beispielshop zeigt, dass Checkout auch mit einem anderen
Commerce-Dienst arbeiten kann. Checkout speichert die Sitzung. Der Beispielshop
speichert Bestand, Bestellung und Ereignis gemeinsam. Beide greifen auf eigene
Datenbanken zu. Zwei gleichzeitige Käufe des letzten Artikels ergeben genau
eine Bestellung. [Ablauf und Schnittstellen](checkout-component.md#a-purchase-with-a-separate-commerce-host).

[Verkaufskanäle](channel-management.md), [Arbeitsbereich und Veröffentlichung](workbench.md),
[Checkout](checkout.md), [Währungen](currencies.md).

## 3. Geschäftsmodelle

Ein Geschäftsmodell besteht aus Teilen: Ware liefern, ein Gerät verleihen, eine Zeit buchen,
Verbrauch abrechnen, Zugang geben, eine Leistung erbringen, individuelle Bedingungen
vereinbaren oder eine Zahlung unter Partnern aufteilen. Du stellst im Studio ein
Angebot daraus zusammen, veröffentlichst es als feste Version und wählst, mit welchen Modellen
dein Geschäft arbeitet. Dreizehn Modelle sind dabei. Alle 8.191 Kombinationen daraus lassen sich
übersetzen; durchgespielt ist damit noch nicht jede ([Status](status.md#what-was-tested)).

| Baustein | Was er leistet |
| --- | --- |
| Angebot | Hat Versionen. Eine Änderung gilt für neue Käufe; bestehende Vereinbarungen behalten Preis, Tarif und Bedingungen. |
| Vereinbarung | Entsteht mit jeder Bestellung und hält fest, wer wem was schuldet. Eine Bestellung ist erst fertig, wenn nichts mehr offen ist. |
| Belege des Geschäfts | Mieten, Reservierungen, Verbrauch, Zugänge, Anteile und Verträge als Listen mit genauer Anzahl und den Schritten, die gerade erlaubt sind. |
| Mandate und Budgets | Legen fest, was ein Mensch oder ein Agent für dich vereinbaren darf, bis zu welchem Betrag, bis wann, und ab wann jemand anderes freigibt. |
| Fristen | Ein Worker schließt Abrechnungszeiträume, meldet Überfälliges und gibt abgelaufene Reservierungen frei. |

Widerruf, Rückgabe und Erstattung wirken auf dieselben Teile: Zurück geht genau das, was
für die widerrufenen Teile bezahlt wurde, sobald die Ware zurück ist oder ihr Versand belegt ist.

[Geschäftsmodelle](modular-business-models.md), [Mandate und Budgets](kernel-authority.md),
[Widerruf und Erstattung](merchant-operations.md#withdrawals-returns-and-refunds).

## 4. Studio und die Portale

Mit einem aktiven Geschäftsmodell beginnt die Seitenleiste von Studio mit **Dein Geschäft**:
zum Beispiel „Verliehen & reserviert“, „Verbrauch & Rechnungen“ oder „Partner & Auszahlungen“.
Darunter stehen **Meine Ansichten**. Eine Ansicht lässt sich in einem Satz beschreiben, etwa „jeden
Morgen: Mieten, die heute zurückkommen und gefährdet sind“, und zeigt bei jedem Öffnen den
aktuellen Stand mit den eigenen Rechten. Jeder sieht nur, was seine Rolle erlaubt.

Dasselbe Angebot erscheint überall dort, wo Kunden, Partner und Mitarbeitende arbeiten:

| Ort | Für wen und wofür |
| --- | --- |
| Shop, Buchungsseite, Marktplatzseite | Käuferinnen und Käufer |
| Kundenkonto | Bestellungen, Mieten, Buchungen, Zugänge, Verbrauch und verbundene Agenten |
| Firmeneinkauf | Mitarbeitende eines Firmenkunden mit Budget, Freigabe und Angeboten |
| Partnerportal | Mitarbeitende eines Partners mit Anteilen und Auszahlungen |
| Kasse | Verkauf vor Ort mit demselben Warenkorb und Bestand |
| Aufgaben im Team | Übergeben, zurücknehmen, einlassen, leisten |
| Eingebettetes Angebot | Ein Angebot auf einer fremden Website; gekauft wird im Checkout des Shops |

Bis auf das eingebettete Angebot ist jeder dieser Orte eine Seite, die sich unter **Shop
gestalten** anordnen lässt, von Hand oder mit dem Agenten. Feste Bedienelemente bleiben auf der Seite.

[Studio](studio-interface.md), [Gespeicherte Ansichten](saved-views.md),
[Wo ein Geschäft erscheint](modular-business-models.md#where-a-published-business-shows),
[Shop gestalten](personal-workspace-and-shop-design.md), [Seiten aus einem Modell](glass-experiences.md).

## 5. Was eine App umfassen kann

Eine App besitzt ein gemeinsames Manifest mit Version und Inhaltsdigest.
Visueller Editor, Coding-Agent, API und Installation arbeiten mit dieser Definition.

| Bestandteil | Möglichkeiten |
| --- | --- |
| Oberfläche | Native Texte, Tabellen, Karten, Formulare, Eingaben, Buttons, Bilder, Tabs, Kennzahlen und Diagramme; alternativ eine freigegebene eigene Oberfläche im isolierten iframe. |
| Einbauorte | Bereiche im Studio, Produkt-, Kunden- und Bestelldetails sowie Shopseiten, Produktdetail, Header, Warenkorb, Checkout und Kundenkonto. Jede Ansicht hat ihren eigenen Kontext und erlaubte Aktionen. |
| Eigene Daten | Typisierte Felder, mehrsprachige Inhalte, Geld mit expliziter Einheit, Medien, Beziehungen, eindeutige Werte und begrenzte indizierte Filter. |
| Erweiterte Kernobjekte | Versionierte Felder an Produkt, Kunde, Bestellung und Firma, mit Anbindung an native Details, Grids, exakte Filter und berechtigte Operationen. |
| Einstellungen | Deklarierte Texte, Zahlen, Schalter und Geheimnisse; installierte Konfiguration ist zentral erreichbar. Geheimnisse bleiben verschlüsselt und werden nur passenden privaten Dienstaktionen aufgelöst. |
| Aktionen | Deklarierte native oder externe Vorgänge über das App-Gateway. MCP und Flow erhalten nur ausdrücklich freigegebene Aktionen. |
| Ereignisse | Abonnements und eigene Ereignisse mit stabiler Identität, gefilterten Nutzdaten und dauerhafter Zustellung. |
| Lange Arbeit | Jobs mit Fortschritt, Ergebnis, begrenzten Wiederholungen, Laufzeitgrenzen und privaten Artefakten. |
| Commerce-Logik | Begrenzte Wasm-Komponenten für Preis-, Rabatt-, Versand- und Validierungsentscheidungen. App Studio schreibt solche Regeln auch aus einer Beschreibung. Der Kern prüft die Ergebnisse. |
| Zustände | Deklarierte Abläufe für App-Datensätze und unterstützte Bestell- beziehungsweise Angebotszustände mit geprüften Übergängen. |
| Verteilung | Unveränderliche Pakete, Freigabe des genauen Inhalts, signierte Herausgeber, Abhängigkeiten und Versionsprüfung. |

Ein konkretes Beispiel ist der [Möbelkonfigurator](furniture-configurator.md):
Materialien und Maße erzeugen einen geprüften Zuschlag. Die Firma genehmigt den
konkreten Einkauf. Die Bestellung speichert die akzeptierte Auswahl. Eine spätere
Nachbestellung verwendet die aktuellen Regeln, während die alte Bestellung ihren
ursprünglichen Stand behält.

[App-Plattform](app-platform.md), [App Studio](app-studio.md),
[Einbauorte und Einstellungen](app-studio-workspace.md),
[Kernobjekte](app-core-extensions.md), [Zustandsabläufe](app-native-lifecycles.md).

## 6. App-Daten ohne Tabellenwachstum

Verwaltete Apps verwenden vier gemeinsame physische Tabellen für logische Modelle,
Datensätze, Suchwerte und Beziehungen. Mandant, App und Modell gehören immer zum
Schlüssel. App-Installation erzeugt keine eigenen SQL-Tabellen oder frei gewählten
Datenbankindizes. Die Projektionen werden vom Kern gepflegt.

Die Grenzen betragen unter anderem 12 Modelle je Paket, 16 Felder je
Modell sowie 100.000 gezählte Zeilen und 64 MiB logischen Speicher je Shop und App.
Diese Grenzen sind konfiguriertes Verhalten und keine zugesicherte Lastkapazität.

Schemaänderungen können Felder umbenennen, entfernen, konvertieren und ergänzen.
Der begrenzte Onlinepfad validiert die Daten und speichert einen Wiederherstellungsstand.
Größere Änderungen benötigen einen gesonderten Migrationsplan. Als
`operational: true` deklarierte Daten bleiben von Konfigurationskopien und
Veröffentlichung ausgeschlossen.

[Speichermodell und Grenzen](app-data-storage.md).

## 7. Wie Apps ausgeführt und freigegeben werden

```mermaid
flowchart LR
  Intent[Idee und App-Definition] --> Build[Validieren und Version speichern]
  Build --> Private[Privat installieren und testen]
  Private --> Review[Fünf getrennte Prüfungen]
  Review --> Compare[Änderungen und Konflikte prüfen]
  Compare --> Release[Ausgewählte Konfiguration veröffentlichen]
```

Eine gespeicherte App-Version enthält einen geprüften Inhalt. Installation und
Upgrade verlangen den genauen Digest und die erforderlichen Berechtigungen.
Alte Versionsnummern dürfen nicht mit anderem Inhalt überschrieben werden.
Pakete und einzelne Datensätze sind getrennte Veröffentlichungsentscheidungen.

Eine Version aus App Studio geht erst live, wenn fünf getrennte Prüfungen genau dieser
Version bestanden sind: Architektur, Sicherheit, Verhalten, Oberfläche und Wirtschaftlichkeit.
Eine geprüfte Version einer App, eines Flows oder eines Geschäftsmodells lässt sich den anderen
Shops derselben Installation anbieten. Der Anbieter sieht jedes Feld, das seinen Shop verlässt;
der andere Shop bekommt eine private Kopie. Einen öffentlichen Katalog gibt es nicht.

Native Ansichten verwenden den gemeinsamen Renderer. Eigene HTML-Oberflächen
werden nur aus konfigurierten, mit Hash freigegebenen Quellen geladen. Ihre
Sandbox erhält keine Händleranmeldedaten. Daten und Aktionen laufen über zeitlich
begrenzte, an Akteur und Ansicht gebundene Freigaben.

Wasm-Komponenten erhalten begrenzte, lesbare Ausschnitte des Warenkorbs und
deklarierter Daten. Speicher, Rechenzeit und Zugriffe sind beschränkt. Sie besitzen
keinen allgemeinen SQL-, Netzwerk- oder Dateisystemzugriff. Ein unabhängiger
App-Dienst besitzt wiederum seinen eigenen Prozess und begrenzte Rückrufe in den
Kern.

Checkout-Regeln aus App Studio sind kleine TypeScript-Programme. Sie werden in einem Container
ohne Netzwerk, Schlüssel und beschreibbare Platte gebaut und mit festen Beispielen geprüft.
Dienste mit eigenem Quellcode baut und betreibt ihr Herausgeber selbst.

[App Studio](app-studio.md#five-reviews-before-a-release), [Fähigkeiten teilen](shared-capabilities.md),
[App-Sicherheit](app-security.md), [App-Plattform](app-platform.md).

## 8. Wie die KI eingebunden ist

| Ebene | Aufgabe |
| --- | --- |
| Händler-Agent | Kennt den ausgewählten Arbeitskontext, recherchiert berechtigte Daten und bereitet prüfbare Änderungen vor. Auf einen Bedarf antwortet er mit einem Weg: vorhandenes nutzen, verbinden, installieren, übernehmen, neu bauen oder begründet ablehnen. |
| Dauerhafte Aufgaben | Speichern Gespräch, Fortschritt und abgeschlossene Schritte. Worker können Arbeit fortsetzen, abbrechen und verspätete Ergebnisse verwerfen. |
| Shopwissen | Verknüpft Produkte, Dokumente, Quellen, Beziehungen und zulässige Beobachtungen mit ihrer Herkunft. |
| Retrieval | Kombiniert native Suche und optionale Vektorsuche. PostgreSQL bleibt maßgeblich; Qdrant ist ein erneuerbarer Index. |
| Modellanbindung | Zentrale Konfiguration und Werkzeugprotokolle für OpenAI, Anthropic und Ollama. Modellantworten werden validiert. |
| App-Erstellung | Der Assistent bereitet Änderungen an derselben App-Definition vor, die auch der visuelle Editor verwendet. Externe Coding-Agenten verwenden Export und geprüften Import. |
| Shopgestaltung | Text, Referenz-URLs und Bilder können Vorschläge für den bestehenden Seiten- und Gestaltungsentwurf liefern. Manuelle und agentische Änderungen verwenden dasselbe Modell. |
| Einkaufsassistent | Verwendet echte Produkte und Varianten, zeigt eine bearbeitbare Auswahl und führt zum nativen Warenkorb. |
| Kundensimulator | Gespeicherte fiktive Kunden testen native Suche, Budgets, Warenkörbe und simulierte Käufe im privaten Shop. |
| Simuliertes Geschäft | Händler, Kunde, Mitarbeiterin, Buchhaltung und Partner führen Vermietung, Marktplatz oder Firmeneinkauf in der Sandbox, jede Rolle mit eigener Identität und eigenen Rechten. |
| Ein Jahr im Voraus | Ein Angebot läuft bis zu 366 Tage in einer Sandbox mit eigener Uhr. Das Ergebnis trennt Berechnetes von Angenommenem. |
| Ziele und Experimente | Ein Ziel nennt Verbesserung, Grenzen, Budget und Frist. Experimente vergleichen zwei Fassungen, halten bei verletzten Grenzen an und holen auch nach der Veröffentlichung die vorige Fassung zurück. |

Beispiel: Der Händler nennt zwei Produkte und den französischen Kanal. Der Agent
bereitet Übersetzungen, Kategorie und Landingpage als zusammenhängende Aufgabe
vor. Die Vorschau zeigt den tatsächlichen Entwurf. Die Freigabe prüft erneut
Rechte, Ausgangsversion und gewählte Änderungen.

Gespeicherte Quellen und Beobachtungen verändern keine Modellgewichte. Ein
erfolgreicher Kundensimulator prüft seine nativen Kaufhandlungen; er bewertet
damit noch nicht automatisch die Verständlichkeit jeder Browseroberfläche.

[Agentischer Arbeitsbereich](agentic-workspace.md), [Kognition](cognitive-commerce.md),
[Shopwissen, Ziele und Experimente](knowledge-workspace.md), [Kunden und Geschäfte simulieren](customer-scenarios.md).

## 9. Agenten, Rechte und Automatisierung

Ein delegierter Planungsagent besitzt eine eigene widerrufbare Identität, explizite
Leserechte, ein bestimmtes Modell und begrenzte Modellkontingente. Aktuelle
Mitgliedschaft und Rechte werden erneut geprüft. Diese Identität kann keine
eigenen Rechte erhöhen oder Vorschläge selbst freigeben. Der Not-Aus stoppt
zugehörige Aufgaben im Live-Shop und seinen privaten Entwürfen. Ein Agent, der im Namen
des Händlers Geld ausgibt, braucht dafür ein Mandat (Abschnitt 3). Ein persönlicher Agent
kauft für seinen Kunden nur in den Grenzen, die dieser im Kundenkonto gesetzt hat.

Die Modellkontingente rechnen konservativ reservierte Aufrufe. Sie ersetzen keine
Abrechnung des tatsächlichen Anbieterverbrauchs. Persönliche Nutzung und externe
App-Dienste haben ihre eigenen Konfigurationen und Grenzen.

Für bestimmte Preisvorschläge kann der Händler ausdrücklich begrenzte Autonomie
erlauben. Gespeicherte Preisgrenzen, Tagesgrenzen und native Validierung bleiben
wirksam. Das Einschalten einer Grenze startet allein keinen wiederkehrenden Agenten.

Flows verbinden Ereignisse, Bedingungen und freigegebene Aktionen. Sie starten auch bei
Ereignissen einer Vereinbarung, etwa einer überfälligen Rückgabe, erfüllen oder überspringen
aber nie einen Teil der Vereinbarung selbst. Wiederverwendete
Agentenarbeit beginnt als inaktiver Flow-Entwurf. Die Outbox besitzt getrennte
Verarbeitungsstände für ihre Verbraucher. Worker beanspruchen Aufgaben über
dauerhafte Leases; unklare externe Wirkungen verlangen eine bewusste Klärung.

[Agentenrechte](agent-authority-controls.md), [persönliche Agenten](personal-agents.md), [dauerhafte Arbeit](durable-agent-runs.md),
[Flows und Regeln](automation.md), [Besucherverhalten](behavior-intelligence.md).

## 10. Was auf diesem Fundament aufsetzt

Standardshop und originale Storyfront-Experiences verwenden den gemeinsamen
Commerce-Vertrag. Der Standardshop wird über die Site-Builder-App gestaltet;
Storyfront behält seinen originalen Editor. Seiten, Formulare und deren private
Antworten behalten die jeweiligen App-Verantwortlichkeiten.

POS verwendet native Warenkörbe, Preise, Bestände, Bestellungen und Belege.
B2B ergänzt Firmen, Einkaufsbereiche, Budgets, Angebote, Freigaben und Listen.
EDI besitzt begrenzte EDIFACT-, UBL- und cXML-Profile in einer eigenen App.
Marktplätze verwenden ein separates Rust-Gateway für Angebote und Bestellübernahme.
Produktfeeds beliefern Google Merchant Center, Meta und ChatGPT, sobald deren Konten verbunden sind.
Migration übernimmt unterstützte Daten aus bestehenden Shops nach Veyndo.

[POS](pos.md), [B2B](b2b-commerce.md), [EDI](edi.md),
[Marktplätze](marketplaces.md), [Produktfeeds](product-feeds.md), [Migration](agentic-migration.md),
[Dienstanbindungen](service-integrations.md).

## 11. Betrieb und offene Punkte

HTTP, GraphQL, MCP und unterstützte UCP-Verträge verwenden dieselben nativen Operationen.
Die [API-Referenz](reference/README.md) wird aus dem Quellcode erzeugt. Der Preisrechner rechnet
mit exakten Dezimalzahlen und rundet jeden Betrag einmal.

Mandantenprüfungen, getrennte eingeschränkte Datenbankrollen, signierter
Datenbankkontext und erzwungene Zeilenregeln schützen den Zugriff. Worker und
Dienste lassen sich als getrennte Prozesse betreiben. Datierte lokale
[Messungen](benchmarks.md) mit einer Million Produkten existieren; sie sind keine
zugesicherte Kapazität.

Ein laufender Shop kann in eine andere Installation umziehen, mit offenen Zahlungen, Kautionen,
Buchungen und nicht abgerechnetem Verbrauch. Der Shop ist dabei geschlossen. Zwischen den
Installationen tragen Menschen eine Datei und vier kurze Texte: den Schlüssel des Ziels, den
Fingerabdruck der Datei und zwei Codes. Bis zum letzten Schritt an der Quelle lässt sich der
Umzug zurücknehmen.
[Shop umziehen](managed-hosting.md#moving-a-running-shop-to-another-installation).

### Was noch offen ist

- **Nicht nachgewiesen:** Zahlungen bei einem echten Anbieter mit diesem Stand, ein
  Buildcontainer auf einem entfernten Server, ein Lasttest auf zwei Servern, zehn Geschäftsmodelle, die Außenstehende beschreiben, und eine unabhängige Prüfung.
- **Nicht gebaut:** ein Geschäft als signiertes Paket für fremde Server, das Übernehmen von
  Verbesserungen des Ursprungs und das Zurücknehmen einer Veröffentlichung in einem Schritt.
- **Nicht automatisch:** die Verteilung von Shops auf Datenbanken und Umzüge ohne Unterbrechung.
- **Eigene Abnahme nötig:** Mailzustellung, Wiederherstellung und jede einzelne externe Integration.

Shopware-Kompatibilität ist kein Ziel; Shopware bleibt nur als Datenquelle für den
Import bestehender Shops unterstützt. Veyndo ist mit einsehbarem Quellcode unter der
Veyndo Sustainable Use License verfügbar ([Lizenz](licensing.md)).

[Status und Abnahmen](status.md), [Checkliste](plans/agent-commerce/CHECKLIST.md),
[Verifikation](formal-verification.md), [Installation](deployment.md).

## 12. Bausteine einzeln nutzen

Du kannst dein ganzes Geschäft auf Veyndo betreiben. Wer nur ein Modul braucht, kann es mit einem
bestehenden System einsetzen. Der Commerce-Kern bleibt in beiden Fällen zuständig für den
verbindlichen Preis, die Bestandsbuchung und die Bestellung.
[Komponenten und Einstiege](one-shop-components.md).

| Baustein | Was er für sich allein leistet | Anleitung |
| --- | --- | --- |
| Checkout | Führt durch den Kauf, auch aus einer eigenen Oberfläche oder mit einem anderen Commerce-Dienst. Geht die Antwort verloren, bleibt der ursprüngliche Beleg abrufbar. | [Checkout](checkout-component.md) |
| JavaScript SDK | Liest Katalog, Warenkorb, Konto und Bestellungen mit typisierten Aufrufen. | [SDKs](sdks.md) |
| Wissensdienst | Sucht über Dokumente und Produkttexte. Fällt er aus, verkauft der Shop weiter. | [Wissensdienst](knowledge-component.md) |
| Automatisierung | Prüft Regeln und Flows mit Beispieldaten und arbeitet gespeicherte Aufträge in einem eigenen Prozess ab. | [Automatisierung](automation-component.md) |
| App-Laufzeit | Führt Preis-, Versand-, Rabatt- und Prüfregeln als Simulation aus. | [App-Laufzeit](app-runtime-service.md) |
| Konnektoren | E-Mail, Slack, Google, Stripe und weitere Anbieter mit eigener Warteschlange. | [Konnektoren](connector-component.md) |

Eine installierte App kann ihre Ansicht auch in die Antwort eines Assistenten einbetten. Im Shop
filtert jemand zum Beispiel Pflegehinweise, in Studio sieht das Team private Sortimentsnotizen
durch. Der Chat vermittelt den Aufruf, und die App prüft die Rechte mit dem aktuellen Shopkontext.
[Interaktive Ansichten und Dienstgrenzen](agentic-component-ui.md#one-capability-two-ways-to-present-it).

![Freigegebener Vorschlag im privaten Studio](assets/apps/product-guide-sandbox-applied-20261111.jpg)

Das Bild stammt aus dem gehosteten Piloten, der ein früheres Release betreibt: Der Agent las eine
private Notiz und schlug einen Pflegesatz vor, der nach der Freigabe in der Sandbox erschien.
