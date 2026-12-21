# Veyndo: Architektur, Apps und KI im Zusammenhang

<!-- veyndo-language: de -->

Stand 21. Dezember 2026. Auf der [Projektseite](https://veyndo.github.io/veyndo/#platform) lässt sich zwischen Verkauf und Vermietung wechseln. Bei der Miete bindet die Storefront den gewählten Zeitraum an die Übergabe. Die Vorschau zeigt echte React-Komponenten mit Beispieldaten.

Im [Modellbaukasten](https://veyndo.github.io/veyndo/?models=1712#prototype) lassen sich alle zwölf Profile kombinieren. Die Vorschau zeigt beispielhafte Aufgaben für Kunden, Betreiber und Agenten. Unter „Source“ stehen die tatsächlichen Anforderungen der Profile. Der [Rust-Test](evidence/architecture-v4/p2-model-composition.md) kompiliert 511 der 4.095 Auswahlen. Bei 3.584 unterscheiden sich die Herkunftsangaben in `derivedFrom`. Von 286 Paaren und Dreiergruppen bestehen 168 den Lebenszyklustest, 118 werden vorher abgewiesen.

Mit [V4 P0](evidence/architecture-v4/p0-foundation.md) zeigt der Server außerdem Abweichungen zwischen bisherigen Vertragsdaten und der neuen Kernel-Sicht. Eine generierte Glass-Oberfläche gilt erst nach einer passenden Browserprüfung als geprüft. Vollständig automatisch erzeugte Anwendungen und die autonome Entwicklung neuer Module bleiben [Entwicklungsziele](plans/agent-commerce/MASTERPLAN.md).

Die [Statusseite](status.md) ordnet Implementierung, öffentliche Auslieferung und
tatsächlich durchgespielte Abläufe ein.

Veyndo ist ein Shop für Menschen und Agenten. Ein Kunde klickt sich durch das
Storefront oder lässt einen Assistenten suchen, vergleichen und bestellen. Ein
Händler bearbeitet ein Produkt in Studio oder lässt einen Agenten die Änderung
vorbereiten. Eine Entwicklerin baut eine App von Hand oder beschreibt sie einem
Coding-Agenten. In allen Fällen entscheidet derselbe Rust-Kern über Preis,
Bestand, Rechte und Bestellung.

| Agenten … | Was passiert | Einstieg |
| --- | --- | --- |
| **kaufen** | Ein Einkaufsagent liest den Katalog, erhält ein verbindliches Angebot und bestellt über denselben Checkout wie das Storefront. | [Einen Agenten einkaufen lassen](agent-purchase.md) |
| **arbeiten** | Ein Händleragent stellt eine Arbeitsansicht zusammen, bereitet Änderungen privat vor und führt nur freigegebene Schritte aus. | [KI-Arbeitsbereich](agentic-workspace.md) |
| **bauen** | Du beschreibst eine App. Studio und Coding-Agenten teilen eine versionierte Definition mit eigenen Daten, Ansichten und Aktionen. | [App Studio](app-studio.md) |

Die verlinkten Anleitungen sind auf Englisch. Die [Startseite des Handbuchs](start-here.md)
führt in fünf Minuten durch die Idee.

## So liest du diese Seite

- **Abschnitte 1 und 2** erklären den Aufbau, den Shop und den Kauf.
- **Abschnitte 3 bis 5** beschreiben das App-System.
- **Abschnitte 6 und 7** zeigen, wie KI, Agenten und Automatisierung eingebunden sind.
- **Abschnitte 8 und 9** behandeln Kanäle, Betrieb und offene Punkte.
- **Abschnitt 10** sammelt datierte Beobachtungen aus Tests und dem gehosteten Betrieb.

## Die Idee an einem Beispiel

Veyndo verbindet einen Shop, eine Händlerverwaltung, erweiterbare Apps und Agenten
auf einem gemeinsamen Commerce-Kern. Ein Ziel wie „Bereite die Kollektion für
Frankreich vor“ kann dadurch Produkte, Übersetzungen, Kategorien und eine
Landingpage zusammenführen. Preise, Bestand und Bestellungen bleiben bei den
zuständigen Geschäftsoperationen.

## 1. Der Aufbau

```mermaid
flowchart TB
  Human[Menschen: Studio, Shop, POS und Storyfront] --> Entry[HTTP API und aktuelle Identität]
  Agent[Agenten und externe Clients] --> Protocol[MCP und unterstützte UCP Operationen]
  Protocol --> Entry
  Entry --> Admission[Shop, Kanal, Sprache, Rechte und Revision]
  Admission --> Core[Gemeinsamer Rust Commerce-Kern]
  Core --> DB[(PostgreSQL: Geschäftsdaten, Aufgaben und Outbox)]
  DB --> Workers[Getrennte Rust Worker]
  Workers --> Flows[Regeln, Flows und App Ereignisse]
  Workers --> Knowledge[Shopwissen und Retrieval]
  Knowledge --> Index[(Qdrant: erneuerbarer Suchindex)]
  Knowledge --> Models[Konfigurierte KI Anbieter]
  Models --> Proposal[Geprüfter Änderungsvorschlag]
  Proposal --> Admission
  Flows --> Gateway[App Gateway mit aktuellen Rechten]
  Gateway --> Services[Freigegebene App Dienste und Anbieter]
  Services --> Callbacks[Begrenzte native Rückrufe]
  Callbacks --> Core
```

Der Commerce-Prozess stellt die nativen Operationen bereit. Separate Rust-Prozesse
übernehmen unter anderem Konnektoren, Migration und Marktplätze. Die privaten
Storyfront- und Payments-Dienste haben eigene Implementierungen. Externe Apps
kommunizieren über die Erweiterungsverträge und können andere Sprachen verwenden.
Python dient im Hauptprojekt der Entwicklung und Prüfung.

Der Kern besteht aus 22 Komponenten, die `components.json` mit Quellen, Tabellen und
erlaubten Abhängigkeiten festlegt; 19 davon haben eine eigene Crate (unter
`components/` und `crates/`). Der Server setzt sie zusammen und hält die HTTP-, MCP-
und UCP-Adapter. Keine zwei Komponenten hängen gegenseitig voneinander ab; wo eine
Komponente eine andere braucht, spricht sie über einen Port. SQL steht nur in
`store/`-Modulen und wird beim Kompilieren gegen das Schema geprüft. Jede Komponente
besitzt genau ein Basisschema; eine Installation ist immer neu, einen Upgrade-Pfad
von früheren Releases gibt es nicht. Geld läuft in ganzen kleinsten
Währungseinheiten; 74 Geschäftsregeln sind in Lean bewiesen und an die Rust-Funktionen
gebunden. Jede Komponente mit Crate hat einen eigenständig geprüften Mirror.

Quellen: [Komponentenarchitektur](architecture.md), [Produktionsarchitektur](production-architecture.md),
[Rust Dienste](rust-services.md), [Modulverantwortung](source-map.md).

## 2. Shop, Verkaufskanal und Sandbox

Ein unabhängiger Händler ist ein eigener Mandant. Ein Mandant kann mehrere
Verkaufskanäle mit eigenem Sortiment, Sprachen, Währungen und Konfigurationen
haben. Storefront, Headless API, POS und Marktplatz sind unterschiedliche
Verkaufskontexte desselben Händlers.

Ein privater Entwurf besitzt einen eigenen berechtigten Kontext. Ausgewählte
Konfigurationsänderungen lassen sich nach einer Prüfung veröffentlichen.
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

Ein lokaler Beispielshop zeigt, dass Checkout auch mit einem anderen
Commerce-Dienst arbeiten kann. Checkout speichert die Sitzung. Der Beispielshop
speichert Bestand, Bestellung und Ereignis gemeinsam. Beide greifen auf eigene
Datenbanken zu. Zwei gleichzeitige Käufe des letzten Artikels ergeben genau
eine Bestellung. [Ablauf und Schnittstellen](checkout-component.md#a-purchase-with-a-separate-commerce-host).

[Verkaufskanäle](channel-management.md), [Arbeitsbereich und Veröffentlichung](workbench.md),
[Checkout](checkout.md), [Währungen](currencies.md).

## 3. Was eine App umfassen kann

Eine App besitzt ein gemeinsames Manifest mit Version und Inhaltsdigest.
Visueller Editor, Coding-Agent, API und Installation arbeiten mit dieser Definition.

| Bestandteil | Möglichkeiten |
| --- | --- |
| Oberfläche | Native Texte, Tabellen, Karten, Formulare, Eingaben, Buttons, Bilder, Tabs, Kennzahlen und Diagramme; alternativ eine freigegebene eigene Oberfläche im isolierten iframe. |
| Einbauorte | Bereiche im Studio, Produkt-, Kunden- und Bestelldetails sowie Shopseiten, Produktdetail, Header, Warenkorb, Checkout und Kundenkonto. Jede Ansicht hat ihren eigenen Kontext und erlaubte Aktionen. |
| Eigene Daten | Typisierte Felder, mehrsprachige Inhalte, Geld mit expliziter Einheit, Medien, Beziehungen, eindeutige Werte und begrenzte indizierte Filter. |
| Erweiterte Kernobjekte | Versionierte Felder an Produkt, Kunde, Bestellung und Firma, mit Anbindung an native Details, Grids, exakte Filter und berechtigte Operationen. |
| Einstellungen | Deklarierte Texte, Zahlen, Schalter und Geheimnisse; installierte Konfiguration ist zentral erreichbar. Geheimnisse bleiben verschlüsselt und werden nur passenden privaten Dienstaktionen aufgelöst. |
| Aktionen | Deklarierte native oder externe Vorgänge über das App Gateway. MCP und Flow erhalten nur ausdrücklich freigegebene Aktionen. |
| Ereignisse | Abonnements und eigene Ereignisse mit stabiler Identität, gefilterten Nutzdaten und dauerhafter Zustellung. |
| Lange Arbeit | Jobs mit Fortschritt, Ergebnis, begrenzten Wiederholungen, Laufzeitgrenzen und privaten Artefakten. |
| Commerce Logik | Begrenzte Wasm-Komponenten für Preis-, Rabatt-, Versand- und Validierungsentscheidungen. Der Kern prüft die Ergebnisse. |
| Zustände | Deklarierte Abläufe für App-Datensätze und unterstützte Bestell- beziehungsweise Angebotszustände mit geprüften Übergängen. |
| Verteilung | Unveränderliche Pakete, Freigabe des genauen Inhalts, signierte Herausgeber, Abhängigkeiten und Versionsprüfung. |

Ein konkretes Beispiel ist der [Möbelkonfigurator](furniture-configurator.md):
Materialien und Maße erzeugen einen geprüften Zuschlag. Die Firma genehmigt den
konkreten Einkauf. Die Bestellung speichert die akzeptierte Auswahl. Eine spätere
Nachbestellung verwendet die aktuellen Regeln, während die alte Bestellung ihren
ursprünglichen Stand behält.

[App Plattform](app-platform.md), [App Studio](app-studio.md),
[Einbauorte und Einstellungen](app-studio-workspace.md),
[Kernobjekte](app-core-extensions.md), [Zustandsabläufe](app-native-lifecycles.md).

## 4. App Daten ohne Tabellenwachstum

Verwaltete Apps verwenden vier gemeinsame physische Tabellen für logische Modelle,
Datensätze, Suchwerte und Beziehungen. Mandant, App und Modell gehören immer zum
Schlüssel. App-Installation erzeugt keine eigenen SQL-Tabellen oder frei gewählten
Datenbankindizes. Die Projektionen werden vom Kern gepflegt.

Die derzeitigen Grenzen betragen unter anderem 12 Modelle je Paket, 16 Felder je
Modell sowie 100.000 gezählte Zeilen und 64 MiB logischen Speicher je Shop und App.
Diese Grenzen sind konfiguriertes Verhalten und keine zugesicherte Lastkapazität.

Schemaänderungen können Felder umbenennen, entfernen, konvertieren und ergänzen.
Der begrenzte Onlinepfad validiert die Daten und speichert einen Wiederherstellungsstand.
Größere Änderungen benötigen einen gesonderten Migrationsplan. Als
`operational: true` deklarierte Daten bleiben von Konfigurationskopien und
Veröffentlichung ausgeschlossen.

[Speichermodell und Grenzen](app-data-storage.md).

## 5. Wie Apps ausgeführt und freigegeben werden

```mermaid
flowchart LR
  Intent[Idee und App Definition] --> Build[Validieren und Version speichern]
  Build --> Review[Inhalt und Berechtigungen prüfen]
  Review --> Private[Privat installieren und testen]
  Private --> Compare[Änderungen und Konflikte prüfen]
  Compare --> Release[Ausgewählte Konfiguration veröffentlichen]
```

Eine gespeicherte App-Version enthält einen geprüften Inhalt. Installation und
Upgrade verlangen den genauen Digest und die erforderlichen Berechtigungen.
Alte Versionsnummern dürfen nicht mit anderem Inhalt überschrieben werden.
Pakete und einzelne Datensätze sind getrennte Veröffentlichungsentscheidungen.

Native Ansichten verwenden den gemeinsamen Renderer. Eigene HTML-Oberflächen
werden nur aus konfigurierten, mit Hash freigegebenen Quellen geladen. Ihre
Sandbox erhält keine Händleranmeldedaten. Daten und Aktionen laufen über zeitlich
begrenzte, an Akteur und Ansicht gebundene Freigaben.

Wasm-Komponenten erhalten begrenzte, lesbare Ausschnitte des Warenkorbs und
deklarierter Daten. Speicher, Rechenzeit und Zugriffe sind beschränkt. Sie besitzen
keinen allgemeinen SQL-, Netzwerk- oder Dateisystemzugriff. Ein unabhängiger
App-Dienst besitzt wiederum seinen eigenen Prozess und begrenzte Rückrufe in den
Kern. Das Manifest-Build kompiliert noch keinen beliebigen Rust- oder
TypeScript-Quellcode in einer vom Betreiber bereitgestellten isolierten Buildfarm.

[App Sicherheit](app-security.md), [Tatsächlicher Umsetzungsstand](app-platform.md).

## 6. Wie die KI eingebunden ist

| Ebene | Aufgabe |
| --- | --- |
| Händler-Agent | Kennt den ausgewählten Arbeitskontext, recherchiert berechtigte Daten und bereitet prüfbare Änderungen vor. |
| Dauerhafte Aufgaben | Speichern Gespräch, Fortschritt und abgeschlossene Schritte. Worker können Arbeit fortsetzen, abbrechen und verspätete Ergebnisse verwerfen. |
| Shopwissen | Verknüpft Produkte, Dokumente, Quellen, Beziehungen und zulässige Beobachtungen mit ihrer Herkunft. |
| Retrieval | Kombiniert native Suche und optionale Vektorsuche. PostgreSQL bleibt maßgeblich; Qdrant ist ein erneuerbarer Index. |
| Modellanbindung | Zentrale Konfiguration und Werkzeugprotokolle für OpenAI, Anthropic und Ollama. Modellantworten werden validiert. |
| App Erstellung | Der Assistent bereitet Änderungen an derselben App-Definition vor, die auch der visuelle Editor verwendet. Externe Coding-Agenten verwenden Export und geprüften Import. |
| Shopgestaltung | Text, Referenz-URLs und Bilder können Vorschläge für den bestehenden Seiten- und Gestaltungsentwurf liefern. Manuelle und agentische Änderungen verwenden dasselbe Modell. |
| Einkaufsassistent | Verwendet echte Produkte und Varianten, zeigt eine bearbeitbare Auswahl und führt zum nativen Warenkorb. |
| Kundensimulator | Gespeicherte fiktive Kunden testen native Suche, Budgets, Warenkörbe und simulierte Käufe im privaten Shop. |

Beispiel: Der Händler nennt zwei Produkte und den französischen Kanal. Der Agent
bereitet Übersetzungen, Kategorie und Landingpage als zusammenhängende Aufgabe
vor. Die Vorschau zeigt den tatsächlichen Entwurf. Die Freigabe prüft erneut
Rechte, Ausgangsversion und gewählte Änderungen.

Gespeicherte Quellen und Beobachtungen verändern keine Modellgewichte. Ein
erfolgreicher Kundensimulator prüft seine nativen Kaufhandlungen; er bewertet
damit noch nicht automatisch die Verständlichkeit jeder Browseroberfläche.

[Agentischer Arbeitsbereich](agentic-workspace.md), [Kognition](cognitive-commerce.md),
[Shopwissen](knowledge-workspace.md), [Kundensimulator](customer-scenarios.md).

## 7. Agenten, Rechte und Automatisierung

Ein delegierter Planungsagent besitzt eine eigene widerrufbare Identität, explizite
Leserechte, ein bestimmtes Modell und begrenzte Modellkontingente. Aktuelle
Mitgliedschaft und Rechte werden erneut geprüft. Diese Identität kann keine
eigenen Rechte erhöhen oder Vorschläge selbst freigeben. Der Not-Aus stoppt
zugehörige Aufgaben im Live-Shop und seinen privaten Entwürfen.

Die Modellkontingente rechnen konservativ reservierte Aufrufe. Sie ersetzen keine
Abrechnung des tatsächlichen Anbieterverbrauchs. Persönliche Nutzung und externe
App-Dienste haben ihre eigenen Konfigurationen und Grenzen.

Für bestimmte Preisvorschläge kann der Händler ausdrücklich begrenzte Autonomie
erlauben. Gespeicherte Preisgrenzen, Tagesgrenzen und native Validierung bleiben
wirksam. Das Einschalten einer Grenze startet allein keinen wiederkehrenden Agenten.

Flows verbinden Ereignisse, Bedingungen und freigegebene Aktionen. Wiederverwendete
Agentenarbeit beginnt als inaktiver Flow-Entwurf. Die Outbox besitzt getrennte
Verarbeitungsstände für ihre Verbraucher. Worker beanspruchen Aufgaben über
dauerhafte Leases; unklare externe Wirkungen verlangen eine bewusste Klärung.

[Agentenrechte](agent-authority-controls.md), [dauerhafte Arbeit](durable-agent-runs.md),
[Flows und Regeln](automation.md), [Besucherverhalten](behavior-intelligence.md).

## 8. Was auf diesem Fundament aufsetzt

Standardshop und originale Storyfront-Experiences verwenden den gemeinsamen
Commerce-Vertrag. Der Standardshop wird über die Site-Builder-App gestaltet;
Storyfront behält seinen originalen Editor. Seiten, Formulare und deren private
Antworten behalten die jeweiligen App-Verantwortlichkeiten.

POS verwendet native Warenkörbe, Preise, Bestände, Bestellungen und Belege.
B2B ergänzt Firmen, Einkaufsbereiche, Budgets, Angebote, Freigaben und Listen.
EDI besitzt begrenzte EDIFACT-, UBL- und cXML-Profile in einer eigenen App.
Marktplätze verwenden ein separates Rust-Gateway für Angebote und Bestellübernahme.
Migration übernimmt unterstützte Daten aus bestehenden Shops nach Veyndo.

[POS](pos.md), [B2B](b2b-commerce.md), [EDI](edi.md),
[Marktplätze](marketplaces.md), [Migration](agentic-migration.md),
[Dienstanbindungen](service-integrations.md).

## 9. Betrieb, Schnittstellen und verbleibende Entwicklung

HTTP, MCP und unterstützte UCP-Verträge verwenden dieselben nativen Operationen.
Die Operation-Registry liefert Eingabeverträge; die vollständige Generierung aller
Antworttypen ist noch offen. Geld läuft in ganzen kleinsten Währungseinheiten; der
Preisrechner rechnet mit exakten Dezimalzahlen und rundet jeden Betrag einmal.

Mandantenprüfungen, getrennte eingeschränkte Datenbankrollen, signierter
Datenbankkontext und erzwungene Zeilenregeln schützen den Zugriff. Worker und
Dienste lassen sich als getrennte Prozesse betreiben. Lokale Messungen mit einer
Million Produkten existieren; automatische Mandantenverteilung und Umzüge ohne
Unterbrechung sind noch keine abgenommenen Betriebsabläufe.

Offen sind außerdem vollständige historische Checkout-Neuberechnung, isolierte
Quellcode-Builds, umfassende Kompatibilitätsprüfungen über installierte Apps und
automatisch bereitgestellte Enterprise-Umgebungen. Echte Anbieterzahlungen,
Mailzustellung, Wiederherstellung und einzelne externe Integrationen benötigen
ihre eigenen Abnahmen. Öffentliche Kaufbelege verwenden simulierte Zahlungen.

Shopware-Kompatibilität ist kein Ziel; Shopware bleibt nur als Datenquelle für den
Import bestehender Shops unterstützt. OpenUI bleibt ein gesonderter lokaler Versuch für
agentisch zusammengestellte Arbeitsansichten.

[Status und Abnahmen](status.md), [Architekturentwicklung](business-capabilities.md#the-operation-registry-underneath),
[Lastmessungen](benchmarks.md), [Verifikation](formal-verification.md).

## 10. Beobachtungen aus Tests und Betrieb

Die folgenden Absätze halten fest, was in lokalen Tests und im gehosteten
Lumen-Pilot tatsächlich durchgespielt wurde. Sie ergänzen die Abschnitte oben
um den jeweiligen Beleg.

Veyndo lässt sich als ein Shop betreiben. Wer nur ein Modul braucht, kann
beispielsweise das SDK, die App-Laufzeit oder den Marktplatzdienst mit einem
bestehenden System einsetzen. In beiden Fällen bleibt der Commerce-Kern
zuständig für den verbindlichen Preis, die Bestandsbuchung und die Bestellung.
Checkout führt durch den Kauf. Hintergrunddienste übernehmen Aufgaben wie
E-Mail, Synchronisierung und Suche. [Komponenten und Einstiege](one-shop-components.md).

Eine installierte App kann ihre Ansicht direkt in eine Antwort einbetten. Im
Shop kann jemand zum Beispiel Pflegehinweise filtern, im Studio kann das Team
private Sortimentsnotizen durchsehen. Der Chat vermittelt den Aufruf, und die
App prüft die Rechte mit dem aktuellen Shopkontext. MCP Apps beschreibt diese
Verbindung. OpenUI kann eine passende Ansicht während einer Modellantwort
zusammenbauen. A2UI zeigt in Studio die jeweils freigegebene Arbeitsansicht
für Produkte, Bestellungen oder Kunden. Die Bearbeitung nutzt die vorhandenen
Rechte und Aktionen des Shops. Externe Anwendungen können dieselbe A2UI
Anbindung aus dem SDK verwenden. [Arbeitsansicht in Studio](agentic-component-ui.md#open-an-a2ui-working-view-in-studio).
Im öffentlichen Lumen Shop hat der Produktratgeber Preis und Lieferung für
einen konkreten Artikel prüfen lassen. Erst der Klick legte ihn in den
Warenkorb. In Studio las der Agent eine private Sortimentsnotiz und schlug
einen neuen Pflegesatz vor. Nach Freigabe erschien der Satz in der Sandbox.

![Freigegebener Vorschlag im privaten Studio](assets/apps/product-guide-sandbox-applied-20261111.jpg)

Die [englische Abnahme](status.md#hosted-pilot-earlier-release)
zeigt beide Abläufe. [Interaktive Ansichten und Dienstgrenzen](agentic-component-ui.md#one-capability-two-ways-to-present-it).

Ein Entwickler kann den Checkout auch mit einer eigenen Shopoberfläche
verbinden. Der lokale Beispielshop hat den Kauf über das JavaScript SDK
durchgespielt und die ursprüngliche Bestellung nach einer unterbrochenen
Antwort wiedergefunden. Der separate Rust Dienst führt durch die Kaufschritte.
Core berechnet den Preis, bucht den Bestand und speichert die Bestellung.
Im gehosteten Lumen Pilot liefen beide Kaufwege über diesen Checkout bis zur
Rückkehr mit leerem Warenkorb und zur Erstattung in der PayPal Sandbox. Für
die durchgehende Abnahme fehlt noch die zugestellte Bestellmail zum selben
bezahlten Kauf. [Beispielshop](checkout-component.md#external-reference-storefront) ·
[Stand der Abnahme](status.md#platform-at-a-glance).
Für diesen Weg bietet das SDK typisierte Aufrufe an. Geht die Antwort
auf eine Bestätigung verloren, kann die Oberfläche den ursprünglichen
Beleg über Core abrufen. [Checkout im SDK](checkout-component.md#use-the-checkout-relay-from-the-sdk).
Vor dem Kauf kann eine eigene Oberfläche Preis und Lieferung einer
Warenkorbänderung anzeigen. Core übernimmt die Änderung, wenn der geprüfte
Stand noch gilt. [Warenkorb im SDK](checkout-component.md#review-a-cart-change-from-the-sdk).
Die Oberfläche kann auch Versand und Zahlungsart auswählen. Danach liefert
Core den Betrag und den Liefertermin für die gewählte Kombination.
[Versand und Zahlung im SDK](checkout-component.md#choose-shipping-and-payment-from-the-sdk).
Connected Shop zeigt die SDK Aufrufe zusammen mit einem Produktratgeber.
Der Beispielshop prüft eine Variante und zeigt nach dem simulierten Kauf
den ursprünglichen Beleg. [Connected Shop starten](agentic-component-ui.md#run-a-guide-and-checkout-in-an-external-host).
Für ein eigenes Kundenkonto kann die Oberfläche die Bestellungen des
angemeldeten Käufers samt sichtbaren Belegen abrufen.
[Bestellhistorie im SDK](merchant-operations.md#read-order-history-with-the-sdk).
Mit dem Katalogclient im JavaScript SDK liest eine eigene Oberfläche dieselben
Produkte und Varianten wie der öffentliche Shop. Core liefert die passende
Sprache, Währung und das Sortiment des Verkaufskanals. Der Checkout prüft
beim Kauf den aktuellen Preis und Bestand.
Das SDK Paket enthält ein Browserbeispiel, das sich lokal starten lässt
und direkt im öffentlichen Lumen Sortiment sucht.
[Browserbeispiel starten](one-shop-components.md#run-the-browser-example).
Bei Storyfront ist der Warenkorb Teil der Experience. Nach der Zahlung fragt
Storyfront den Stand der ursprünglichen Bestellung bei Core ab. Erst die
bestätigte Bestellung leert den Warenkorb. [Abnahme für den Betrieb](storyfront.md#accept-a-hosted-release).
Für Firmenkäufe prüft Commerce beim Bestellen die aktuelle Freigabe,
Mitgliedschaft und das Budget. Diese Regeln gelten auch für einen Checkout,
der in einem eigenen Prozess läuft. [Geprüfte Fälle](checkout-component.md#current-buyer-channel-and-company-authority).
Im lokalen Ausfalltest konnten der normale Shop und die Storyfront Übergabe
weiter Bestellungen anlegen. Core wickelte den bereits gestarteten
Zahlungsversuch ab. Nach dem Neustart war derselbe Beleg wieder abrufbar.
[Ablauf und Rückweg](checkout-component.md#pause-and-resume-checkout-confirmation).

Der Wissensdienst hat eine eigene Suche über Dokumente und Produkttexte. Im
Ausfalltest konnte der Shop weiter verkaufen. Die Produktänderung blieb in
der Warteschlange und war nach dem Neustart als aktuelle Quelle verfügbar.
[Wissensdienst und Schnittstellen](knowledge-component.md).

Ein Agent kann Regeln mit Beispieldaten im separaten Dienst ausprobieren.
Der Shop wertet dieselben Regeln mit seinem aktuellen Warenkorb aus. Im
Ausfalltest hat der Shop den Rabatt berechnet, die Bestellung angelegt und
die Rechnung über den Flow erstellt. [Regeln und Ausfalltest](automation-component.md).
Für externe Anwendungen kann der Vorschauprozess denselben Shopzugang prüfen.
Der Händler erstellt dafür einen eigenen Schlüssel mit Leserecht für Regeln.
Im lokalen Test wirkte der Widerruf bereits beim nächsten Aufruf.
[Einrichtung und Rechte](automation-component.md#connect-the-service-to-veyndo-core).
Beim Speichern und beim späteren Ausführen prüft dieselbe Rust Bibliothek,
ob alle Schritte im Flow erreichbar sind und ihre Verbindungen gültig sind.
Nach einer Wartezeit findet der Worker den nächsten Schritt direkt über
seine Kennung. [Flow Graph](automation-component.md#flow-graph-contract).
Entwickler finden die eingebauten Flow Ereignisse und Aktionen über HTTP,
MCP und dieselbe Rust Bibliothek. Core prüft pro Shop, welche Apps
installiert sind und welche Aktionen der aktuelle Nutzer ausführen darf.
[Flow Katalog](automation-component.md#built-in-flow-catalog).
Nach dem Kauf übernimmt ein Worker den Flow aus der Warteschlange.
Bei einer Wartezeit speichert er die Frist und gibt den Auftrag frei.
Beim Fortsetzen prüft er die aktuellen Rechte und speichert Fortschritt
nur für den Versuch, den er übernommen hat.
[Wie Flow Aufträge gespeichert werden](automation-component.md#durable-flow-job-storage).
Die Rust Bibliothek liefert dem Worker die nächste Anweisung aus der
gespeicherten Definition. So kann ein separat laufender Worker nach einem
Neustart beim richtigen Schritt weitermachen, während der Shop Bestellungen
weiter annimmt. Core kann die App Verarbeitung gezielt an einen eigenen
Prozess übergeben. Dazu zählen Flows, geplante App Aufgaben und
Zustellungen. Beide Prozesse greifen auf dieselben gespeicherten Aufträge
zu. So bleiben auch beim Wechsel und bei der Rückkehr zum gemeinsamen
Betrieb die Aufträge erhalten.
[Anweisungen und Prozessgrenzen](automation-component.md#portable-flow-directives) ·
[Worker einrichten](automation-component.md#move-the-app-worker-out-of-core).
Der App Prozess misst das Alter der ältesten fälligen Aufträge und
Zustellungen. So lässt sich beim Wechsel erkennen, ob Arbeit liegen
bleibt. Die Messung läuft im Hintergrund und enthält keine Auftragsdaten.
[Warteschlange prüfen](automation-component.md#read-the-worker-queue-logs).
