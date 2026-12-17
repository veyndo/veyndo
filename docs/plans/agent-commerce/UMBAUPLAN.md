# Technischer Umbau zum ausführbaren Geschäftsmodell

[Architekturbeweise und Paketfolge](README.md) · [Checkliste](CHECKLIST.md) · [Bestehende Mandantenprofile](../../evidence/modular-commerce-a04.md)

**Arbeitsstand ab 17. Dezember 2026 (revidiert).** Die Reihenfolge folgt den sechs Architekturbeweisen im Gesamtplan. Die Analyse weiter unten bezieht sich auf [main @ a1389fb4](https://github.com/veyndo/veyndo/commit/a1389fb4c6b44cb2822e16d2a5463e0c5d8bb16e). Die historischen Kennungen bleiben erhalten.

| Nachweis | Erster Eingriff | Gegenprobe |
| --- | --- | --- |
| P0.1 | Die bisherige Auflösung aus `src/project` in eine neutral baubare Bibliothek ziehen. Den geprüften Prozessstart vor die Fachinitialisierung legen. | Abhängigkeitsbaum ohne Fachkomponente, leere Installation ohne DB und realer Vollstart mit derselben Prüfung. |
| P0.2 | `core`-Fremdzugriffe ablösen, einheitlichen `CapabilityModule`-Vertrag für zustandslose und zustandsbehaftete Module einführen, in fünf Kompositions-Ringen entkoppeln und `OfferVersion`/`Agreement`/`Commitment` umsetzen. | Kein Baseline-Text-Splitting für 20 weitere Module; Zweitverbraucher (zeitgebundene Ressource) + Mini-Fremd-App ohne `catalog`/`customers`; PostgreSQL-Prüfung. |
| P0.3 | Den bisherigen Projektgraphen um typisierte Modellinstanzen, Exporte und Erweiterungen (`E01–E04`) erweitern. Vertragslaufzeit und aktuelle Verkaufsversion getrennt halten. | Sechs orthogonale Kernmodelle (`D02`, `D03`, `D06`, `D07`, `D09`, `D13`), unbekannte verschachtelte Kombination, kein zentraler Modellschalter. |
| P1.1a | Beiträge aus dem gemeinsamen `TaskSpec`-Vertrag deterministisch ohne LLM zur Laufzeit für Agent, Embedded, Storefront und Admin auflösen. | 18 Kern-Bedienwege abnehmen. Rechtewechsel, eigene Ansicht und erneute Generierung prüfen. |
| P1.1b | Markenregeln, drei visuelle Richtungen und Design-Qualitätsprüfung auf denselben `TaskSpec`-Bindungen ausbauen. | Drei visuell differenzierte Entwürfe ohne duplizierte Fachlogik. |
| P1.2 | Dieselbe Auflösung und Ausführung in einer isolierten Vorschau für fremde Agenten anbieten und die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) ohne Kernänderung zusammensetzen. | Zweite Person setzt das Projekt ohne Sitzung und internen Zugang fort; alle 36 Bedienwege belegt. |
| Release | Kapazitäts-Sharding, Lese-Skalierung, Wiederherstellung (`K01–K03`) und unabhängige Gesamtprüfung (`L01–L06`). | Reale Last-, Störungs- und Übergabeprüfung gegen echtes PostgreSQL. |

### Architektur-Leitplanken für P0.2 (Stop-Rules)

1. **Kein Baseline-Text-Splitting für weitere Module:** `src/migrations/selection.rs` bleibt auf die bestehende B2B-Kompatibilität begrenzt. Neue modulare Installationen erhalten saubere modulare Schemagrenzen ohne Cross-Modul-Foreign-Keys zwischen optionalen Modulen; `core` verliert sämtliche direkten SQL-Zugriffe auf Fachmodultabellen (beginnend mit Outbox-Retention).
2. **Fünf Kompositions-Ringe statt 20 Einzelfeatures:** Ring 0 (`host`, `core`, `identity`), Ring 1 (`pricing`, `inventory`, `automation`), Ring 2 (`catalog`, `customers`, `shop`, `checkout`, `orders`, `payments`, `shipping`), Ring 3 (`b2b`, `pos`, `marketing`, `apps`, `connectors`), Ring 4 (`studio`, `intelligence`, `inference`, `protocols`).
3. **Ein gemeinsamer `CapabilityModule`-Vertrag:** Zustandslose (`crates/modules`) und zustandsbehaftete Servermodule (`components/*`) registrieren ihre Fähigkeiten, Migrationen, Ports, Operationen, Routen, Events und UI-Beiträge über denselben Vertrag statt über zwei parallele Host-Welten.
4. **Zweitverbraucher- & Fremd-App-Regel:** Kein neues Primitive (`B02`, `B06`, `B08`) gilt allein mit `D02` (Warenverkauf) als abgenommen. Jeder Vertrag muss eine zweite strukturell andere Nutzung (zeitgebundene Ressource) sowie ein minimales Fremd-App-Szenario ohne `catalog` und `customers` tragen.
5. **Echtes PostgreSQL lokal für Concurrency und Migrationen:** Offene PGlite-Anomalien werden gegen echtes PostgreSQL geklärt; PGlite ersetzt keine Lock-, RLS- oder Multi-Connection-Abnahme.

**Die zentrale Entscheidung ist die Granularität.** Ein Fachmodul besitzt Regeln und Daten. Ein Angebot kombiniert einzelne Leistungen. Jede Leistung verbindet eine Ressource mit Preis, Zeit, Bedingungen und Erfüllung. Ein Geschäftsmodell ist eine bearbeitbare Vorlage für solche Kombinationen. Ein tatsächlicher Abschluss hält fest, wer wem ab wann was schuldet.

Dieser Vorschlag konkretisiert den [bestehenden Plan A bis L](https://github.com/veyndo/veyndo/blob/a1389fb4/docs/plans/agent-commerce/README.md). Die Namen neuer Typen und Dateien sind Entwurf. Die Befunde beziehen sich auf den angegebenen Commit. Die neuen Fähigkeiten sind noch nicht abgenommen.

## 1. Wo die Kopplung heute sitzt

| Geprüfter Bereich | Befund auf main | Konsequenz für die Umsetzung |
|---|---|---|
| [Komponenten](https://github.com/veyndo/veyndo/blob/a1389fb4/components.json) | 22 Komponenten, 145 deklarierte Beziehungen, 72 Einträge für fremde Tabellen. Checkout hat 12 direkte Abhängigkeiten, Studio 14. | Erlaubte Beziehungen, tatsächlich verwendete Schnittstellen und zwingend installierte Fähigkeiten getrennt erfassen. Die Zahlen allein sagen nichts über die benötigte Laufzeitkonfiguration. |
| [Warenkorb](https://github.com/veyndo/veyndo/blob/a1389fb4/components/pricing/src/domain/cart.rs#L7-L10) und [Preisprüfung](https://github.com/veyndo/veyndo/blob/a1389fb4/components/checkout/src/service/purchase/price.rs#L57-L83) | Eine Position trägt ID und ganzzahlige Menge. Die Preisprüfung prüft Bestand für jede Position. | Eine Angebotsreferenz mit fachlich typisierten Positionen einführen. Eine Leistung kann eine Ware, ein Termin oder ein Recht sein. |
| [Abschluss](https://github.com/veyndo/veyndo/blob/a1389fb4/components/checkout/src/service/purchase/commit.rs#L338-L371) | Der Kaufpfad ruft unter anderem die Vergabe von Downloads auf und führt vor dem Commit die Bestandsbuchung für sämtliche Positionen aus. | Aus den Positionen ableiten, welche Module beteiligt sind. Garantien des bisherigen Warenkaufs einschließlich später Bestandssperren erhalten. |
| [Abonnement](https://github.com/veyndo/veyndo/blob/a1389fb4/components/payments/src/service/subscriptions.rs) | Bei geeigneter Einwilligung wird der Einstieg aus bezahltem Auftrag und Planprodukten abgeleitet. | Den Periodenplan auch für externe Leistungen verfügbar machen. Zahlung, Fälligkeit und Laufzeit des Rechts einzeln modellieren. |
| [Operationen](https://github.com/veyndo/veyndo/blob/a1389fb4/extensions/sdk/generated/operations.json) und [Ergebnisschema](https://github.com/veyndo/veyndo/blob/a1389fb4/src/capabilities/schema.rs#L11-L26) | 227 exportierte Eingabeschemata. Nur `automation.validate_flow` besitzt dort ein explizites Ausgabeschema. API v1 hat daneben 55 Methodeneinträge. | Bestehende Antworttypen wiederverwenden. Den Export aus dem jeweiligen Eigentümer ableiten. Aus der Lücke im Export folgt keine Aussage über fehlende Rust Typen. |
| [Storefront](https://github.com/veyndo/veyndo/blob/a1389fb4/frontend/src/kit/storefront/parts.ts) und [Seiteneditor](https://github.com/veyndo/veyndo/blob/a1389fb4/extensions/apps/site-builder/storefront/CommerceLayout.tsx) | Sechs Teile sind im Storefront Katalog registriert. Die Vorlage bindet native Bereiche ein. Der Hinzufügen Handler nimmt Produkt und Menge entgegen. | Aufgabengebundene Auswahl und Bestätigung ermöglichen. Vorhandene Produktseiten bleiben als kompatible Variante erhalten. |
| [Studio](https://github.com/veyndo/veyndo/blob/a1389fb4/frontend/src/admin/shell/registry/first-party.ts) und [generierter Arbeitsbereich](https://github.com/veyndo/veyndo/blob/a1389fb4/components/studio/src/domain/workspace_document.rs#L14-L45) | 23 eingebaute Erweiterungen werden registriert. Der generierte Arbeitsbereich kennt separat `Directory`, `Intake` und `ShippingPolicy`. | Die vorhandenen Erweiterungen als Beiträge verwenden. Den generierten Bereich aus denselben zugelassenen Aufgaben zusammensetzen. |

## 2. Die kleinste sinnvolle Architektur

Vier Verträge verbinden Entwicklung, Einrichtung und Betrieb. Sie können zunächst im bestehenden Rust Dienst und in PostgreSQL umgesetzt werden.

| Vertrag | Erzeuger | Inhalt | Verbraucher |
|---|---|---|---|
| `CapabilitySpec` | Fachmodul | Stabile ID, Version, Anbieter, erforderliche und optionale Fähigkeiten, Ressourcen, Migrationen, Operationen, Ereignisse und Aufgaben | Projektauflösung und Strukturprüfung |
| `ProjectSpec` und erzeugtes `ProjectLock` | Betreiber oder Agent, danach Host | Gewünschte Module, konkrete Versionen, Anbieter, Bindungen und Prüfsummen. Eine Freigabe verweist auf genau diesen Stand. | Host, Worker, SDK, Studio und Storefront |
| `OfferVersion` und `Agreement` | Fachliche Konfiguration, danach Abschluss | Veröffentlichte Leistungspakete und jeweils tatsächlich vereinbarte Bedingungen, Parteien, Mengen, Fristen, Ansprüche und Pflichten | Preisberechnung, Checkout, Zahlung, Erfüllung und Nachbetreuung |
| `TaskSpec` | Fachmodul | Aufgabe, Rolle, erlaubte Daten, Operation, Eingaben, mögliche Ergebnisse, Folgeschritte, erforderliche Bestätigung und passende Darstellungsmuster | Agent, generierte Storefront, Admin und eingebettete Ansicht |

**Eine Quelle je Entscheidung.** Das Modul definiert die fachliche Operation. Der Host löst ihre Verfügbarkeit auf. Die Anwendung beschreibt, wie sie angeboten wird. Der Server prüft beim Aufruf erneut die aktuelle Identität, Rechte, Revision und Freigabe. Ein gespeicherter Projektstand enthält keine dauerhaften Nutzerrechte.

**Drei Arten von Erweiterung.** Vorhandene Fähigkeiten neu verbinden ist Konfiguration. Eine neue Berechnungsregel, ein Anbieter oder ein Spezialeditor nutzt den bestehenden App Vertrag. Erst wenn eine neue wirtschaftliche Verpflichtung eigenen Zustand und Garantien benötigt, entsteht ein neues Fachmodul.

### Was kombiniert werden kann

| Frage an den Betreiber | Baustein | Fachliche Verantwortung |
|---|---|---|
| Wer handelt für wen? | Partei, Rolle, Vertretung, Zustimmung | Identity, Customers und B2B |
| Was wird angeboten? | Eigene oder externe Ressource, Version, Leistung, Einheit | Catalog und Angebotsverwaltung |
| Was ist knapp? | Bestand, Zeitraum, Kapazität, Vormerkung, Freigabe | Inventory und zuständiger Ressourcenanbieter |
| Wie wird berechnet? | Festpreis, Tarif, Kontingent, Rabatt, Währung, Steuer | Pricing |
| Wann entsteht der Anspruch? | Einmalig, Periode, Messung, Meilenstein, Abnahme | Vertragsführung und zuständiges Zeitmodul |
| Wie wird erfüllt? | Versand, Zugang, Übergabe, Rückgabe, Termin, Teilleistung | Zuständiges Fachmodul je Verpflichtung |
| Wie fließt Geld? | Forderung, Zahlung, Aufteilung, Erstattung, Auszahlung | Payments und vorhandene Buchungslogik |
| Wer muss entscheiden? | Limit, Freigabe, Gültigkeit, Widerruf | B2B und zuständige Richtlinien |

Ein monatlicher Preis, ein monatlich erneuertes Nutzungsrecht und ein monatlicher Zahlungseinzug sind drei getrennte Entscheidungen. Ein Unternehmen kann dreißig Zugänge jährlich im Voraus bezahlen und Zusatzverbrauch monatlich begleichen. Ein einzelnes Feld `subscription=true` könnte das nicht ausdrücken.

### Beispiel einer Angebotsdefinition

Vereinfachter Entwurf. Die geschäftlichen Entscheidungen sind lesbar. Anbieter, erlaubte Operationen, technische Versionen und Prüfsummen werden separat aufgelöst. Alle Preise im Beispiel sind frei gewählt.

```yaml
offer: messdienst
version: 3
currency: EUR
lines:
  - id: device
    subject: catalog:sensor-01@7
    commitment: deliver
    reserve: stock
    charge: {kind: once, minor: 12900}
  - id: access
    subject: app:analytics@2
    commitment: grant_access
    term: {period: month, renew: true}
    charge: {kind: recurring, minor: 2900, timing: advance}
    activate_on: payment_confirmed
  - id: data
    subject: app:measurements@1
    commitment: process_usage
    meter: {source: verified_measurements, unit: reading}
    charge: {kind: metered, included: 1000, minor_per_unit: 2,
             period: calendar_month, timing: arrears, timezone: Europe/Berlin}
```

Ein gemeinsamer Abschluss erzeugt drei unterscheidbare Pflichten. Nur das Gerät bindet Lagerbestand. Die erste Zugangsperiode kostet 29 Euro. Bei 1.300 bestätigten Messungen entstehen zusätzlich 6 Euro am Monatsende. Ein Mengenzähler je Vertrag und Periode sowie eindeutige Messereignisse verhindern doppelte Abrechnung. Die Vorschau trennt heutige Beträge, künftige Grundgebühren und die verbrauchsabhängige Schätzung.

**Regeln beim Kombinieren.** Jede Position braucht einen zuständigen Anbieter und definierte Einheiten. Abhängigkeiten werden über stabile IDs und Versionen aufgelöst. Zwei konkurrierende Anbieter für dieselbe exklusive Entscheidung, ein unbekannter Messwert oder eine fehlende Rückgaberegel stoppen die Veröffentlichung mit einem konkreten Verweis auf die betroffene Position. Die Reihenfolge unabhängiger Positionen darf den Preis nicht verändern. Fachlich relevante Reihenfolgen wie Rabatt und Steuer werden ausdrücklich festgelegt.

## 3. Technische Arbeiten an den bestehenden Komponenten

Die sechs Abschnitte präzisieren A01 bis A10 innerhalb von P0.1 und P0.2. Die Prüfungen sind Abnahmekriterien für künftige Änderungen. Die vorhandene Vollkonfiguration bleibt während des Umbaus der Vergleichsfall.

### Arbeit 1 · Modulverträge erfassen und durchsetzen · A01

**Einstieg im Code**

`components.json`, `scripts/components.py`, `contracts/ownership.json` und die Prüfung der Frontendimporte. Für jede der 22 Komponenten festhalten, welche Daten sie schreibt und welche Entscheidungen sie trifft. Jede Beziehung als zwingende Fähigkeit, austauschbaren Anbieter, gelesene Projektion oder reine Verbindung im Host klassifizieren. Direkte Fremdzugriffe mit Ziel und Migrationsweg dokumentieren.

**Umsetzung**

Eine generierte Liste von Rust Imports, Ports, Tabellen, Ereignissen, UI Beiträgen und ihren tatsächlichen Aufrufern. Erster Prüfpfad ist `cart.replace → cart.quote → checkout.select → checkout.complete`. Zusätzlich den Browserpfad über `checkout-order.ts` verfolgen. Die Operationen sind Einstiegspunkte für dieselben Fachentscheidungen, die Adapter müssen keine identischen Protokolle haben.

**Abnahme**

In allen Komponenten ist der Eigentümer nachvollziehbar. Ein neuer ungenehmigter Zugriff auf eine fremde Tabelle oder ein direkter UI Import über eine Modulgrenze lässt die Strukturprüfung scheitern. Die alte Vollkonfiguration bleibt funktionsfähig.

### Arbeit 2 · Fähigkeiten und Projektstand auflösen · A02 bis A03

**Einstieg im Code**

`src/capabilities/registry.rs`, `components/core/src/operation_facts.rs` und `src/bootstrap.rs`. Der Katalog beschreibt, was der Build mitbringt. Der Projektstand bestimmt, welche Versionen gebunden sind. Betriebsbereitschaft und Rechte werden zusätzlich zur Laufzeit geprüft. `merchant.operations.check` prüft heute Pläne. Die Projektauswahl gehört in eine getrennte, deterministische Auflösung, die denselben Katalog liest.

**Umsetzung**

Projektdefinition, aufgelöster Stand und eine maschinenlesbare Änderungsansicht. Sie nennt betroffene Daten, Migrationen, Vorgänge, Dienste, Aufgaben und fehlende Voraussetzungen. Operationen erhalten von Anfang an Referenzen auf Eingaben, Ergebnisse und bedienbare Aufgaben.

**Abnahme**

Gleiche Definition und gleiche verfügbaren Versionen erzeugen denselben Stand. Eine fehlende oder doppelt gebundene Pflichtfähigkeit stoppt die Aktivierung. Eine vorübergehende Störung bei einem Zahlungsanbieter verändert die gespeicherte Projektversion nicht.

### Arbeit 3 · Installation tatsächlich wirksam machen · A04

**Einstieg im Code**

`src/routes.rs`, `src/workers.rs`, `src/capabilities/admission.rs`, `frontend/src/admin/shell/registry/first-party.ts` und die Einstiegspunkte der Storefront. Den Projektstand pro Mandant und Umgebung bei Aufruf, Hintergrundarbeit, Tools und Bedienwegen durchsetzen. Der Host behält die Kontrolle über ausführbaren Code.

**Abnahme**

Zwei Mandanten laufen im selben Prozess mit unterschiedlichem Umfang. Ist B2B in einem unbenutzten Projekt deaktiviert, gibt es dort keine neue B2B Aktion über UI, HTTP, MCP oder Worker. Ein direkter Aufruf wird serverseitig abgewiesen. Das zweite Projekt arbeitet unverändert. Bestehende Verpflichtungen behalten den jeweils benötigten Nachlauf.

### Arbeit 4 · Checkout und Datenzugriffe entkoppeln · A05 bis A06

**Einstieg im Code**

`components/checkout/src/ports.rs`, `src/ports.rs`, `service/purchase/price.rs`, `lock.rs` und `commit.rs` im Checkout. Zuerst die direkten Prüfungen und Buchungen für B2B, Aktionen und digitale Bereitstellung über fachliche Schnittstellen führen. Preisprüfung und verbindliche Bestandsbuchung müssen dieselbe Menge betroffener Positionen verwenden. Im bestehenden Warenprofil bleiben das alle Warenpositionen. Die neue Positionssemantik folgt in B.

**Umsetzung**

Die vorhandenen Module entscheiden weiter selbst. Der Checkout koordiniert Prüfen, verbindliches Buchen und Ergebnis. Sperrreihenfolge und Wiederholungsschutz bleiben zentral. Kein beliebig sortierbarer Pluginaufruf darf innerhalb der Kauftransaktion externe Dienste ansprechen. Fremdlesen wird durch ausdrücklich freigegebene Abfragen oder Projektionen ersetzt. Danach dieselbe Trennung auf Katalog, Aufträge, Zahlungen und Identität anwenden.

**Abnahme**

Gleiche Beträge, Lagerbewegungen und Ereignisse wie bisher. Zwei parallele Käufer können das letzte Stück nur einmal erwerben. Ein Fehler vor dem Commit hinterlässt keine Teilbuchung. Neue Spalten über Vorwärtsmigration einführen, Daten nachziehen und beide Softwarestände gemeinsam prüfen.

### Arbeit 5 · Ergebnisse und Fortsetzungen garantieren · A07 bis A08

**Einstieg im Code**

`src/capabilities/schema.rs`, `registry.rs`, `src/api_v1/routes.json`, `scripts/testing/operation_contracts.py` und die SDK Generierung. Zuerst den gesamten Kaufweg typisieren, dann alle öffentlichen Operationen. Vorhandene Antworttypen und Fehler verwenden. Jeder Aufruf unterscheidet beispielsweise erledigt, Eingabe erforderlich, Freigabe offen, externe Antwort offen und abgelehnt. Jede Fortsetzung referenziert eine konkrete Operation mit ihren benötigten Daten.

**Abnahme**

Reale Antworten gegen das veröffentlichte Schema prüfen. Im jetzigen Export von 1 auf 227 explizit beschriebene Ergebnisse kommen, bei wachsendem Umfang 100 Prozent der freigegebenen Operationen. Ein beliebiges JSON Objekt ohne fachliche Aussage genügt nicht. HTTP, SDK, MCP, Flow und UI führen bei gleicher Identität und Ausgangslage zur gleichen fachlichen Entscheidung. Wiederholte Anfragen mit demselben Schlüssel erzeugen nur eine Buchung.

### Arbeit 6 · Versionen und Lebenszyklus schließen · A09 bis A10

**Einstieg im Code**

`components/studio/src/service/staging/release.rs`, `components/apps/src/store/package_fence.rs` und `scripts/structure.py`. Den geprüften Änderungsstand an eine eindeutige Version binden. Aktivierung schaltet neue Vorgänge um. Frühere Verträge bleiben bearbeitbar. Geänderte Nutzerrechte gelten unmittelbar auch für alte Vorgänge. Ein Modul mit offenen Pflichten darf erst nach Übernahme oder Abschluss entfernt werden.

**Abnahme**

Vollprofil, reduziertes Profil, Wechsel und Rückkehr gegen dieselbe Datenbank prüfen. Ein älterer Stand kann keine bereits gebuchten Wirkungen rückgängig machen. Für P0.2 den echten Host mit wechselnden Modulen betreiben und die Einzelbelege samt Gesamtnachweis in `progress.json` hinterlegen.

## 4. Vom Projekt zum eigenen Geschäftsmodell

### B und C · Geschäftliche Bausteine ausführen

1. **Bestehende Positionen weiter lesen.** Die bisherige ID und Menge als Warenleistung interpretieren. Neue Positionen erhalten eine unveränderliche Angebotsversion, eine eindeutige Positionskennung und einen Bezug auf die fachliche Ressource. Eine fremde Anwendung darf ihre Nutzer und Objekte behalten.
2. **Preis und Erfüllung trennen.** Jede Position kann mehrere Preisbeiträge, Bedingungen und Pflichten besitzen. Pricing liefert einen gemeinsamen, erklärbaren Betrag je Währung und Fälligkeit. Der Abschluss prüft dieselbe Angebotsversion und die bestätigten Bedingungen.
3. **Ressourcen gezielt binden.** Für Ware Bestand, für einen Termin Kapazität, für Zugang ein Recht. Bei kombinierten Positionen alle lokalen Buchungen gemeinsam bestätigen oder verwerfen. Ein externer Dienst bekommt nach dem Commit einen wiederholbaren Auftrag über die vorhandene Outbox. Sein Ergebnis entscheidet über den nächsten Zustand.
4. **Zeit und Beteiligung ergänzen.** Vorhandene Abonnements, B2B Konditionen und Zahlungsbuchungen wiederverwenden. Messung, Kontingent, Verlängerung, Rückgabe und Aufteilung erhalten jeweils ihren eigenen Zustand. Zwei Lieferanten können verschiedene Teile desselben Auftrags erfüllen. Rückabwicklung referenziert den jeweiligen Anteil.

### D · Vorlagen aus denselben Fähigkeiten zusammensetzen

| Profil im Plan | Entscheidende Kombination | Unverzichtbarer Nachweis |
|---|---|---|
| D02 Warenverkauf | Bestand, Preis, Versand | Konkurrenz um das letzte Stück |
| D03 Digitale Leistung | Zugang, Aktivierung, Entzug | Freischaltung ohne Lager und Versand |
| D04 Buchung | Zeitraum, Kapazität, Bestätigung | Keine Doppelbelegung |
| D05 Dienstleistung | Meilensteine, Abnahme, Forderung | Teilabnahme macht exakt den vereinbarten Anteil fällig |
| D06 Miete | Besitz auf Zeit, Übergabe, Rückgabe | Rücklauf gibt die Ressource korrekt frei |
| D07 Abonnement | Einwilligung, Perioden, Kündigung | Ein Abschluss je fälliger Periode |
| D08 Mitgliedschaft | Status, Rechte, Gültigkeit | Änderung des Status passt Rechte zum vereinbarten Termin an |
| D09 Verbrauch | Messung, Kontingent, Tarif | Doppelte Messung verändert die Rechnung nicht |
| D10 B2B | Organisation, Limit, Freigabe | Geänderte Konditionen erfordern erneute Prüfung |
| D11 Verhandlung | Version, Gültigkeit, Zustimmung | Nur die akzeptierte Fassung bindet |
| D12 Marktplatz | Anbieter, Anteil, Auszahlung | Auszahlungen und Erstattungen gehen rechnerisch auf |
| D13 Kombination | Mehrere Leistungen und getrennte Laufzeiten | Ein gemeinsamer Abschluss mit einzeln fortsetzbaren Pflichten |

**D13 ist der wichtigste Architekturtest.** Die Kombination soll ohne Verzweigung nach Modellnamen in Checkout, UI oder Agent funktionieren. Zwei Leistungen derselben Art, etwa zwei Abos mit verschiedenen Intervallen, müssen nebeneinander möglich sein. Eine Menge globaler Ein/Aus Schalter reicht dafür nicht.

### E und F · Das Erstellen selbst zum Produkt machen

Der Betreiber beginnt mit einer Vorlage, einer leeren Zusammenstellung oder einer Beschreibung. Er fügt Leistungen hinzu, wählt je Leistung Preis und Erfüllung und verbindet sie über Bedingungen. Der Editor bietet nur kompatible Anschlüsse an und erklärt fehlende Fähigkeiten in Fachsprache. Ein Agent schreibt denselben Änderungsentwurf.

**Vorgeschlagener gemeinsamer Ablauf für Editor, CLI und SDK**

1. Ausgangsprojekt und verfügbare Fähigkeiten lesen.
2. Eine Änderung mit Bezug auf die Ausgangsversion vorschlagen.
3. Abhängigkeiten, Konflikte, erforderliche Dienste und Folgen für laufende Verträge anzeigen.
4. Im privaten Projekt echte Fachoperationen mit synthetischen Daten ausführen. Die Übergabe enthält den geprüften Versionsstand und reproduzierbare Ergebnisse.
5. Die zuständige Person gibt genau diese Fassung frei. Bei veränderter Ausgangslage wird die Vorschau erneuert.

Für neue Fachlogik den [bestehenden App Vertrag](https://github.com/veyndo/veyndo/blob/a1389fb4/docs/business-capabilities.md) mit Rechten, Prüfbeispielen und Staging verwenden. Anbieter laufen über den Connector. Eine neue Berechnungsregel erhält keinen freien Datenbankzugriff.

## 5. Aus Geschäftslogik werden bedienbare Oberflächen

**Eine gemeinsame Aufgabenbeschreibung, drei verschiedene Bedienwege.** Ein Datenschema kennt die verfügbaren Felder. Für eine gute Oberfläche braucht Veyndo zusätzlich das Ziel, die Reihenfolge der Entscheidungen, die Wichtigkeit der Informationen und den Weg nach einem Fehler. Diese Angaben gehören zum Fachmodul. Das konkrete Layout bleibt beim jeweiligen Kanal.

### G · Gemeinsame Grundlage

1. **Aufgabe beschreiben.** Jede Aufgabe definiert stabile ID, Rollen, Vorbedingungen, gewünschtes Ergebnis, benötigte Daten, gültige Aktionen und alle relevanten Zustände. Ein Beispiel ist „Rückgabe entgegennehmen“. Die Aufgabe liest die laufende Überlassung, zeigt die erwartete Rückgabe und löst die geprüfte Rücknahme aus. Der Kunde sieht als eigene Aufgabe „Rückgabe planen“.
2. **Daten und Aktionen auflösen.** Der Host kombiniert die aktive Projektversion mit der aktuellen Rolle. Eine Bindung verbindet ein Ergebnisfeld mit einer Komponente und ein Ereignis mit einer typisierten Operation. Fehlende Pflichtfelder, unzulässige Aktionen und unvereinbare Versionen erzeugen vor Veröffentlichung einen verständlichen Fehler. Der Server prüft jede Ausführung erneut.
3. **Muster ergänzen.** Den [Katalog](https://github.com/veyndo/veyndo/blob/a1389fb4/frontend/src/kit/catalog/define.ts) mit 29 vorhandenen Einträgen um wiederverwendbare Muster für Zeitraum, Kapazität, Preisaufschlüsselung, Tarifvergleich, Nutzungsstand, Statusverlauf und Bestätigung erweitern. Jedes Muster beschreibt Laden, Leerzustand, Fehler, Erfolg, schmale Displays, Tastatur und Übersetzungen. Den bestehenden [Renderer](https://github.com/veyndo/veyndo/blob/a1389fb4/frontend/src/kit/catalog/CatalogView.tsx) und die Rust Prüfung beibehalten.
4. **Gestaltung unabhängig halten.** Marke, Typografie, Bildsprache, Raster und Dichte sind eine eigene Schicht. Inhalt, Bindungen und Fachlogik erhalten getrennte Versionen. Gesperrte Abschnitte und manuelle Änderungen bleiben bei erneuter Generierung erhalten. Bei widersprüchlichen Änderungen an derselben stabilen ID verlangt der Editor eine Entscheidung.
5. **Spezialeditoren zulassen.** Eine einfache Liste kann generiert werden. Ein Kalender mit Kapazitätsplanung braucht einen geeigneten Editor. Ein Modul darf ihn als geprüfte Komponente liefern. Er akzeptiert die gleichen Daten und Operationen wie die Standardansicht.

### H bis J · Die drei Ausgaben

| Ziel | Was entsteht | Wo im Code ansetzen |
|---|---|---|
| Agent | Beschränkte Werkzeugauswahl, fehlende Eingaben, strukturierte Ergebnisse und mögliche Folgeschritte. Ein Host mit UI Unterstützung erhält bei Bedarf eine passende interaktive Ansicht. | `src/capabilities/planner.rs`, `src/mcp/catalog_documents.rs`, `components/intelligence/src/service/agent_runs.rs` |
| Storefront | Aus dem Kaufziel entsteht ein Seitenweg. Nur Versand verlangt Lieferoptionen, nur die Buchung benötigt freie Zeiten. Bestätigung trennt einmalige, wiederkehrende und variable Beträge. Im Kundenkonto folgen Termine, Rechte und laufende Verträge. | `frontend/src/kit/storefront/contract.ts`, `parts.ts`, `frontend/src/storefront/shell/Storefront.tsx`, `CommerceLayout.tsx` und `CheckoutPanel.tsx` |
| Administration | Aus Rolle und offener Arbeit entstehen Navigation, Arbeitsvorrat, Listen, Detail, Aktionen, Historie und Einrichtung. Spezialisierte Ansichten werden nur bei Bedarf geladen. | `frontend/src/admin/shell/registry/`, `navigation.ts`, `workspace_document.rs`, `GeneratedWorkspace.tsx`, `grid_plan.rs` und `AgenticGrid.tsx` |

### Die Admin Generierung konkret

**Schritt 1.** Aus den bestehenden `studio-extension.ts` Beiträgen einen beim Build geprüften Katalog erzeugen. Das heutige `first-party.ts` und die feste `Tab` Aufzählung schrittweise durch generierte IDs und eine allgemeine Route für deklarierte Arbeitsbereiche ergänzen. Die Projektversion wählt registrierte Beiträge aus. Aus einem Modell darf kein beliebiger JavaScript Import entstehen.

**Schritt 2.** Die doppelte Liste der drei Steuerelemente in Rust und React durch dieselbe versionierte Beschreibung der zugelassenen Beiträge ersetzen. `view_components.rs`, `workspace_document.rs`, `workspace-presentation.ts` und `GeneratedWorkspace.tsx` gemeinsam umstellen. Den aktuellen Bereich für Produkte, Kunden und Aufträge über Adapter abbilden. Rust und Browser müssen dieselben Dokumente annehmen und ablehnen.

**Schritt 3.** Pro Ressource definieren, wie Listen gelesen, gefiltert, sortiert und paginiert werden. Pro Aktion Eingabemaske, Risiko, Bestätigung und Ergebnis angeben. Daraus mit dem bestehenden Grid Listen und Detailbereiche erzeugen. Ein Statuswechsel wie „Rückgabe verbuchen“ bleibt ein Fachbefehl. Ein direkt editierbares Statusfeld wäre falsch.

**Schritt 4.** Beiträge für dieselbe Aufgabe gruppieren. Ein Auftrag mit Gerät, Termin und Zugang erhält eine gemeinsame Übersicht mit drei getrennten Erfüllungsständen. Das Lager sieht die Übergabe, die Disposition den Termin und die Buchhaltung die offenen Forderungen. Einrichtung und tägliche Arbeit haben getrennte Einstiege.

**Schritt 5.** Dieselbe Aufgabe als vollwertigen Studio Bereich, fokussierte Admin App oder eingebettete Ansicht anbieten. Widgets erhalten nur erlaubte Felder. Bei Rollenwechsel werden veraltete Daten und Aktionen verworfen. Ein Bedienweg muss auch ohne laufenden Modellaufruf vollständig funktionieren.

## 6. Woran wir die Modularität messen

Die Integrationsprüfung P1.1 umfasst alle 36 Kombinationen aus zwölf Profilen und drei Bedienwegen. Für jede Kombination wird eine reale Aktion bis zum gespeicherten Ergebnis verfolgt. Zusätzlich sollten die folgenden Kriterien für die abschließende Freigabe gelten.

| Prüfung | Erwartetes Ergebnis |
|---|---|
| Ein bekanntes Modell ändern | Verkauf wird Miete. Neue Nutzer erhalten die neuen Bedingungen, Altverträge bleiben unverändert und bedienbar. |
| Eine unbekannte Kombination bilden | Bei vollständig vorhandenen Fähigkeiten sind null Änderungen an Rust, React, zentralen Routen und Agentenwerkzeugen nötig. Nur Definition, Bindungen und Inhalte ändern sich. |
| Ein neues Fachmodul einbauen | Das Modul liefert Daten, Operationen, Aufgaben und bei Bedarf Spezialeditoren. Die bestehenden Fachmodule und die Shell benötigen für seine konkrete Identität keine Sonderverzweigung. |
| Eine Fähigkeit entfernen | Für neue Vorgänge verschwinden abhängige Aktionen in allen Kanälen. Nicht erfüllte Altverträge verhindern eine verfrühte Stilllegung. |
| Gleiche Aktion in drei Kanälen auslösen | Bei denselben Rechten, Daten und Revisionen identisches fachliches Ergebnis. Unzulässige Aktionen scheitern auch bei direktem Aufruf. |
| Eine Oberfläche neu erzeugen | Gesperrte Layoutbereiche, eigene Texte und gespeicherte Ansichten bleiben erhalten. Nicht mehr gültige Bindungen werden vor der Veröffentlichung gemeldet. |
| Bedienbarkeit testen | Zeit bis zum ersten gültigen Modell, notwendige Rückfragen, manuelle Codeänderungen und erfolgreiche Aufgaben je Kanal messen. Vor einer Zielvorgabe die heutige Ausgangslage messen. |
