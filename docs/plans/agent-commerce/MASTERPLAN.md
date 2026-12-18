# Veyndo – Masterplan für komponierbare Geschäftsmodelle und agentisch erzeugte Anwendungen

> **Für umsetzende Agenten:** Mit `superpowers:subagent-driven-development` oder `superpowers:executing-plans` nach der Abhängigkeitsreihenfolge arbeiten. Jedes Paket endet mit unabhängig reproduzierbarer Abnahme; kein Abhaken aufgrund von Dokumentation, Fixture-Ausgaben oder positiven Statusflags. Verbindlicher Arbeitsauftrag vom 18. Dezember 2026 auf `feature/modular-commerce-01`. Keine Freigabe für Merge, produktive Transaktionen oder Veröffentlichung an Kunden.

**Ziel:** Aus beliebig kombinierbaren, unabhängig betreibbaren wirtschaftlichen Fähigkeiten werden echte Anwendungen erzeugt, betrieben und weiterentwickelt. Storefront, Admin, eingebettete Oberflächen und Agenten nutzen dieselben autorisierten Operationen. Die UI ist frei gestaltbar, Geschäftsentscheidungen bleiben deterministisch und überprüfbar.

**Architektur:** Ein kleiner Rust-Host lädt versionierte Modulverträge und kompiliert ein Projekt zu einem konkreten, ausführbaren Lock. Geschäftsmodell-Releases verbinden Modulinstanzen, Bedingungen, Preise, Verpflichtungen und Aufgaben. Die Agenten entwickeln versionierte Anwendungen auf den typisierten Verträgen; ausschließlich geprüfte Artefakte gehen live. Kein LLM entscheidet Preise, Verfügbarkeit, Zahlung oder bereits geschlossene Verpflichtungen.

**Tech Stack:** bestehende Rust/Axum/Tokio/SQLx/PostgreSQL- und Wasmtime/WIT-Architektur; existierende React/Vite/OpenUI-UI und SDK-Generatoren; React-Codegenerierung zusätzlich, optional Next.js für öffentliche indexierbare Storefronts; isolierte Builds (E2B als erster Kandidat), Playwright/axe, versionierte Artefakte, OpenTelemetry. Alternative Infrastruktur erst anhand echter Ausfall-, Kosten- und Lastmessungen auswählen.

**Spec:** Abschnitt 2–7 dieser Datei; Umsetzungspakete in Abschnitt 8. Alle vorgeschlagenen neuen Typen/Pfade sind Entwurfsentscheidungen. Bestehende Pfade sind gegen den genannten Branch geprüft; konkrete Dateinamen neuer Dateien an bestehende Ownership-Konventionen anpassen, ohne neue parallele Runtime einzuführen.

**Ausgangspunkt** · Die Vorlage bezieht sich auf `bc5059c5`. Der Umbau setzt auf dem späteren Stand `f78ede2ebb684327d9949e573c3cb7772628d2ba` von `feature/modular-commerce-01` auf. Die ursprüngliche Bestandsaufnahme in Abschnitt 1 dokumentiert die Motivation. Maßgeblich für den heutigen Stand sind das [Prüfprotokoll](../../evidence/architecture-v2/README.md) und die [offenen Anforderungen](CHECKLIST.md).

## Verbindliche Prioritäten nach der Gegenprüfung von f78ede2e

[Arbeitsstand](CHECKLIST.md) · [Prüfprotokoll](../../evidence/architecture-v2/README.md)

Dieser Abschnitt hat Vorrang vor früheren Ist-Aussagen. Die frühere Abnahme bleibt als Historie erhalten. Auch ein erfolgreich gestarteter Server, ein geladenes UI oder ein gültiger Operationsname belegt allein keinen Geschäftsabschluss. Wir messen vom leeren Projekt bis zum gespeicherten Ergebnis nach Neustart. Die alten Nummern P0.1 bis P2 aus der Nachprüfung sind unten den elf Paketen zugeordnet.

| Reihenfolge | Umsetzung | Verbindliche Gegenprobe |
|---|---|---|
| 1 · P00 | Prüfungen korrigieren. L02–L04 wieder offen. | Frischer Clone vor SDK-Build, Struktur, Doku, Roadmap. Kein grüner Release ohne aktuelle, zum Build passende Belege. Alle offenen Pflichten zählen, auch jenseits der ersten 25 Zeilen. |
| 2 · P01/P02 | Basispolicy gehört zum Checkout. Obligatorische Ports im Lock prüfen, optionale Anbieter ohne Restzugriffe weglassen. | Zwölf eigene minimale Builds und Schemata. Elf vollständige Käufe ohne Marketing oder Automation als Hilfsmodul. Das zwölfte Modell rechnet Verbrauch ohne Warenkorb ab. Vermietung mit externer Ressource ohne Katalog, Kundenkonten, Versand oder Shop-UI. |
| 3 · P03/P05 | Eine Modellversion regelt Beteiligte, Ressourcen, Bedingungen, Zeit, Preis, Rechte, Zustandswechsel, Ereignisse und Folgepflichten. Beim Abschluss Angebot, Modell und Anbieter einfrieren. | Jahresbindung gegen monatliche Position, fremde Identität und veränderten Preis testen. Bei Abweichung keine Teilbuchung. Haltebeleg 9000–9720 darf 13000–13720 nicht decken. Auch falsche Menge, Ressource, Mandant, doppelter Verbrauch und unbekannter Pool müssen scheitern. |
| 4 · P03/P07 | Unveränderliche Versionen einschließlich aller rekursiven Abhängigkeiten. | Dasselbe Modell erneut publizieren ist idempotent. Veränderte Periode erfordert neue Version. Eltern-Digest gilt nicht für ein Kind. Export enthält nur die erreichbaren Versionen. Manipulierte Bindungen vor dem ersten Import-Schreibzugriff verwerfen. Alten Vertrag nach Upgrade und Rückkehr weiter bedienen. |
| 5 · P04/P06 | Aufgaben folgen Rolle, fachlichem Ziel, Zustand und installierten Fähigkeiten. Interaktionen erzeugen prüfbare Wirkungen. | Autorisieren, Zahlungseinzug, Auszahlung, Erfüllung und Abgleich unterscheiden. Keine Auswahl des ersten Produkts, festen Termine, Beispielargumente oder impliziten Monatstarife. 36 Abschlüsse mit neu geladenen Belegen, zusätzliche Embeds. Fünf Bildschirmbreiten, drei eigenständige Anwendungen, drei Designs je Aufgabe. |
| 6 · P07–P10 | Unabhängig entwickeln, übergeben, optimieren und betreiben. | 30 unbekannte Briefings in je drei unabhängigen Agentenumgebungen pro Variante. Nur öffentliche SDKs, leere Installation, Dokumentation und isolierte Deployment-Rechte. Vorab Zeit- und Tokenbudget festlegen. Pro Lauf Funktion, Dauer, Kosten, Kernänderungen, Gestaltung und Übernahme durch zweiten Agenten messen. Mindestens vier von fünf unabhängigen Testpersonen erreichen das Ziel. Piloten und Produktivfreigabe getrennt entscheiden. |

Die vorgelegte Nachprüfung nutzte PGlite. Ihre Befunde begründen die Testfälle. PostgreSQL-Sperren, Rollen, konkurrierende Prozesse und reale Browser erfordern eigene Messungen. Die Reifeprozente der Einschätzung fließen in keine Abnahme ein.

## 1. Bestand und der tatsächliche Engpass

Die bisherige Feature-Arbeit hat erheblichen Wert. Host und reine lokale Module, 246 veröffentlichte Operationen laut Branch-Nachweis, Projektauflösung, rekursive Komposition, Agreements, Kapazitätsreservierungen, Rechte, Mieten, Verbrauch, Splits, Aufgabenpläne, Web Components und SDKs existieren. 100/100 bisherige Pakete sind als erledigt registriert. Die Qualität der zusätzlichen Architekturbehauptungen muss getrennt geprüft werden.

| Befund auf dem Feature-Commit                                                                                                                                                                                                                                                                                                     | Konsequenz für die neue Architektur                                                                                                                                                                                               |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `components.json`: 127 deklarierte Abhängigkeiten und 58 ausgewiesene Fremdtabellen-Gruppen (main: 145/72). Checkout 12→6 deklarierte Abhängigkeiten, core und checkout ohne deklarierte Fremdtabellenzugriffe.                                                                                                                   | Fortschritt behalten; kein Rückbau auf main. Alle verbleibenden zustandsbehafteten Module wirklich installierbar und ausschaltbar machen, statt nur ihre Routen auszublenden.                                                     |
| `crates/host/src/module.rs` beschreibt Module, klassifiziert Ringe aber noch über zentralen Match. Nur die drei lokalen Funktionen und die nachgewiesenen B2B/POS-Varianten sind echte Build-Auswahlen; die P0.2-Evidenz führt 20 weitere Servermodule als offen.                                                                 | Registry mit echten Lifecycle-, Ressourcen-, Dispatch- und Migration-Verträgen; keine vollständige kommerzielle App als implizite Host-Abhängigkeit.                                                                              |
| `crates/host/src/composition.rs`: `CompiledEntry` hat Capability-String, Version, Unit, Namespace; Parameterbindings werden auf Namen geprüft, fließen aber nicht in das Ergebnis oder den Digest ein.                                                                                                                            | Compiler muss Werte, Typen, Einheiten, Anbieter und Semantik bis in einen unveränderlichen `ModelLock` auflösen.                                                                                                                  |
| `src/modular_commerce.rs::load_profile` verwendet eingebaute Profile; dieselbe API löst persistierte freie Modelle nicht allgemein bis zur UI auf. `bind_checkout_obligations` bindet Checkout an `checkout-mixed-offer`, Version `1.0.0`, `order:<id>` und `catalog:1`, nicht an die wirklich akzeptierte Modellversion.         | Tatsächlicher ModelLock muss die gemeinsame Quelle von Quote, Checkout, Agreement, Fulfillment, TaskSpec und UI sein. Keine Sonderfälle pro Geschäftsmodell.                                                                      |
| `components/orders/src/store/commerce_models.rs::save_model_definition` kann Definition/Digest bei identischer ID+Version per Upsert ändern. `priced_products` im Checkout lädt Katalogprodukte; P03 legt für nichtphysische Leistungen Dummy-SKUs an. Clientseitige Angebotsdetails dürfen nicht die bindende Fachwahrheit sein. | Immutable Offers/Agreements und serverseitige Angebots-/Tarifauflösung; keine Produktattrappen für Termin, Recht, Vertrag oder Nutzung. Das ist eine zu prüfende Integritätslücke; kein ausgenutzter Sicherheitsfehler behauptet. |
| `crates/host/src/tasks.rs` zentraler Fallback-Match, leere `missing_bindings` und fest verdrahtete Aktionen. Die 36 bisher gezählten Traces prüfen vor allem planbare Tasks/HTTP- und MCP-Metadaten.                                                                                                                              | Jede benannte Operation muss aus dem aktuellen Projektregister auflösbar und ausführbar sein. Abnahme durch tatsächliche Browser-, SDK- und Agenten-Ausführung bis zum persistierten Resultat.                                    |
| `crates/host/src/design_system.rs`: drei fest definierte Designrichtungen mit hinterlegten Kontrastwerten. `design_publish_http` gibt JSON zurück, ohne in diesem Handler eine echte individuelle Anwendung zu bauen, zu speichern und zu deployen.                                                                               | Tatsächliche freie Codegenerierung, visuelle Interaktion, Bildprüfung, persistierte Revision, immutable Build/Deployment.                                                                                                         |
| `crates/host/src/operations.rs`: feste Release-Daten, z. B. 12 Modelle/36 Traces und `can_switch_version_safely:true`; Handover verwendet Statusflags und Approval-Bool.                                                                                                                                                          | Status nur aus nachgewiesenen realen Releases, Messungen und signierten Freigaben ableiten. Kein statischer Status als Beweis.                                                                                                    |

Die genannten Befunde stammen aus Quelleninspektion und vorhandener Evidenz, nicht aus einer erneut gestarteten vollständigen Featuresuite. Bestehende Tests sind nützlich, beweisen aber nur ihren tatsächlichen Scope. Der Live-Hauptzweig ist ein anderer Commit und arbeitet mit simulierten Zahlungen. Neue Abnahme heißt nicht, dass die alte Arbeit wertlos ist.

## 2. Verbindliche Zielarchitektur

```
Nutzer / externer Agent / Entwickler
                      |
              Project & Model Studio
              Plan / Resolve / Review
                      |
 Versionierte Modulbibliothek ---------- ProjectSpec + ProjectLock
          |                              ModelDefinition + ModelLock
          |                              OfferVersion -> Agreement
          v                                       |
       Typed Operation Registry <-----------------+
          |                 |                      |
       HTTP/MCP/SDK      Task Graph             Rules + State
          |                 |                      |
       Rust Host / mandated authorization / policies / units
          |            |                |           |
   Native modules    Wasm modules   Adapter ports  Outbox/Inbox
   Own tables        scoped host      external PSP  crash recovery
          |                              |
   Shared ACID boundary when local; asynchronous effects outside

ModelLock + Task Graph -> Experience Compiler / Coding Agent
       -> typed SDK + shared headless client -> source + manifest
       -> isolated twin/build -> actual interaction & visual review
       -> immutable signed artifact -> Preview -> approval -> deploy
       -> outcome telemetry -> controlled improvement
```

### 2.1 Die drei voneinander getrennten Formen der Komposition

1. **Modulkomposition:** welche Fähigkeiten und Implementierungen existieren im Projekt? Technische Abhängigkeiten, Versionen, Rechte, Ressourcen, Migrationen und externe Anbieter werden aufgelöst. Ein Modul muss ersetzt, ergänzt oder deaktiviert werden können, soweit keine fortbestehenden Verpflichtungen dem widersprechen.
2. **Geschäftsmodellkomposition:** welche Teilnehmer vereinbaren zu welchen Bedingungen welche Leistungen, Zahlungen und Rechte? Modelle können typisierte Submodelle enthalten und mehrfach mit unterschiedlichen Parametern verwendet werden. Ein Geschäftsmodell besitzt keine eigene monolithische Kopie von Produkt, Bestellung, Kunde oder Zahlung.
3. **Komposition der Benutzererfahrung:** welche Aufgaben, Daten, Ergebnisse und verfügbaren Zustandsübergänge werden für welche Rolle und welchen Kanal angeboten? UI, MCP und SDK sind Projektionen desselben tatsächlichen Fachverhaltens. Design ist keine Geschäftsautorität.

Diese Trennung vermeidet drei typische Architekturfallen: ein einziges universelles DSL, das alles ausdrücken soll; ein Shop-Monolith mit zusätzlichen Featureflags; ein KI-Generator, der pro Händler eine Kopie der Backend-Logik erzeugt.

### 2.2 Eine kleine Runtime, nicht 50 Microservices

- **Leerer Host:** Konfiguration, Registry, Versionsauflösung, Availability/Readiness, Dispatch, Lifecycle, optional Speicher-/Identity-Ports; ohne Fachmodule und im leeren lokalen Modus ohne Datenbank. Es gibt keine implizite Abhängigkeit von Shop, Product, Cart, Order oder Customer.
- **Native Fachmodule:** Rust-Crates; jedes besitzt seine Daten, Verträge und Invarianten. Kompilierbare Build-Varianten enthalten nur ausgewählte vertrauenswürdige Implementierungen. Runtime-Installation bestimmt pro Projekt/Mandant die tatsächlich verfügbaren Fähigkeiten. Eine statisch kompilierte Komponente ist nicht automatisch aktiviert.
- **Drittmodule:** deklarierte Fähigkeiten und WIT-Schnittstellen über die bestehende Wasmtime-Runtime; Ressourcenlimits, explizite Host-Imports, kein ungeprüfter Netzwerk-/FS-/SQL-Zugriff. Ein natives vertrauenswürdiges Modul und ein isoliertes Drittmodul erfüllen denselben fachlichen Vertrag, besitzen aber verschiedene Ausführungs- und Vertrauensgrenzen.
- **Datenbesitz:** pro Modul eigene PostgreSQL-Tabellen, Migrationen und Schreiboperationen, RLS plus autorisierter Kontext. Gemeinsam atomar zu buchende Module bleiben zunächst in einem PostgreSQL-Transaktionsraum, sprechen über Ports. Abhängigkeit von optional fremden Tabellen/FKs entfällt. Modulübergreifende Lesedaten über öffentliche Queries oder rebuildbare versionierte Projektionen; kein vollständiges Database-per-Service-Rewrite.
- **Verteilte externe Wirkungen:** nach lokalem Commit über durable Outbox, Inbox-Deduplizierung, Idempotenzschlüssel und dokumentierte Kompensation/Reconciliation. Ein Providerergebnis kann unbekannt sein; niemals blind nochmal belasten/auszahlen.
- **Keine künstliche Fragmentierung:** eine Rechenfunktion kann zustandslos als kleine Capability exportiert werden. Mehrere eng zusammenhängende Operationen mit gemeinsamer Datenautorität bleiben ein Fachmodul. Separates Deployment nur wenn Isolation, Skalierung oder Betrieb es nachweislich verlangt.

### 2.3 Die verbindlichen Schnittstellen (Vorschlag)

| Artefakt                        | Pflichtinhalt und Semantik                                                                                                                                                                                                                                                                                                 |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CapabilitySpec`                | Stabile namespaced ID und SemVer, bereitgestellte/benötigte/optionale Fähigkeiten, Input/Output/konkrete Fehler, Zustands- und Berechtigungsanforderungen, Side-Effect-Klasse, Idempotenz, Ereignisse, Task-Beiträge, Datenbesitz, Migrationen. Unbekannte Bindung oder zwei unaufgelöste Anbieter verhindern Aktivierung. |
| `ModuleRelease`                 | Publisher, ID/Version, Ressourcen-/WIT-Artefakt-Digest, Contract-Digest, Runtime-Lifecycle (validate/install/readiness/dispatch/drain/uninstall), Signatur; keine impliziten Privilegien.                                                                                                                                  |
| `ProjectSpec` → `ProjectLock`   | Angeforderte Modulinstanzen, Provider-Bindung, Optionalkonfiguration, Versionen, Migrations-/Artifact-Digests, aktiv delegierte Fähigkeiten. Deterministische Lösung, canonical serialization und Hash, keine Secrets. Jeder Mandant/Environment hat aktiven Lock und erlaubte Nachlaufversionen.                          |
| `ModelDefinition` → `ModelLock` | Typisierte Parameter (mit Einheiten und Bereich), Namespaces je Instanz, fachliche Exporte, zeitliche Bedingungen und Preis-/Fulfillment-Bindungen. Alle tatsächlichen Werte und exakt aufgelösten Provider-Versionen im Digest. Keine eingebaute Liste privilegierter Profile.                                            |
| `OfferVersion` / `Quote`        | Veröffentlichte immutable Leistungs-/Bedingungsfassung; serverseitig gebundene Auswahlparameter, Positionen, Währung/Steuern, aktuelle vs künftige Forderungen, Gültigkeit, Reserve/Verfügbarkeit, Quote-Digest. Kunde sendet keine verbindlichen Preise oder Fulfillment-Pläne.                                           |
| `Agreement` / `Commitment`      | Unveränderliche Akzeptanz von Quote + Offer + ModelLock; Parteien/Rollen, Rechte, Verpflichtungen, ChargePlan, genauer Provider und Version, Fristen, Belege. Neue Bedingungen ausschließlich über Amendment; Status aus tatsächlichen offenen/erfüllten Verpflichtungen.                                                  |
| `TaskSpec`                      | Modul-/Instanzreferenz, konkrete Operations-ID, Rolle, erforderliche Daten und Queries, Eingabe- und Resultattyp, Zustand/Fehler/Folgeaktion, notwendige Bestätigung, semantische UI-Beiträge, i18n/a11y. Registry prüft jede Verbindung.                                                                                  |
| `OperationReceipt`              | Operation/Revision/tenant/actor, IdempotencyKey, Ergebnis/Fehler, betroffene Objekt-IDs, Events, externer Status, zulässige nächste Schritte. UIs und Agenten zeigen Resultat des Servers, keine behaupteten Erfolge.                                                                                                      |
| `ExperienceRevision`            | ProjectLock-/ModelLock-/Contract-Digests, Source-Version, SDK-Version, Route-/Surface-Manifest, SecurityPolicy, Style-Tokens, Artifact-Digest, Parent, Testnachweis-Digest, Approvals. Freigabe und Aktivierung referenzieren denselben Build.                                                                             |

Illustration der Host-Schnittstelle (keine Implementierung):

```
trait CapabilityModule {
    fn manifest(&self) -> ModuleRelease;
    fn register(&self, registry: &mut Registry) -> Result<(), ContractError>;
    // Host führt Migration/Lifecycle über deklarierte Ports aus.
}
fn resolve(spec: ProjectSpec, releases: &[ModuleRelease]) -> Result<ProjectLock, ResolveError>;
fn compile_model(def: ModelDefinition, lock: &ProjectLock) -> Result<ModelLock, CompileError>;
async fn execute(scope: RequestScope, op: OperationRef, input: Value,
                 idempotency: IdempotencyKey) -> Result<OperationReceipt, OperationError>;
```

JSON/Schema am Transport, präzise Rust-Typen und Fachlogik innerhalb des Moduls. Keine dynamische freie SQL-/Rust-Code-Auswertung durch LLM. Die Serveridentität kommt aus authentifiziertem Request/Worker, nie aus generierter UI. Rechte werden bei jedem Zugriff erneut geprüft.

## 3. Wirtschaftliche Bausteine statt Shop-Sonderfälle

Die grundlegenden Fragen sind nicht Produkt/Bestellung, sondern: Wer verspricht wem welche Leistung? Welche knappe Ressource wird gebunden? Wie entstehen Forderung, Recht, Ausgleich und tatsächliche Erfüllung? Welche Regel bleibt nach Vertragsabschluss unverändert?

| Baustein / Modulgruppe          | Primitive, die die Gruppe tatsächlich beherrscht                                                                                                                                                                                            |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Parteien, Identität, Vertretung | Externe/native PartyRef, Rollen (Käufer, Zahler, Empfänger, Anbieter, Vermittler), Delegation, Zustimmung, Genehmigung, Adress-/Kontakt-Ports.                                                                                              |
| Ressourcen & Angebote           | ResourceRef(owner, kind, id, revision), externe Ressource, OfferVersion, Auswahl, Varianten, Einheiten, Pakete, verhandelte Fassung. Optionaler klassischer Katalog ist ein Anbieter, keine Voraussetzung.                                  |
| Menge/Zeit/Kapazität            | Verfügbarkeit, Bestand, Exklusivfenster, diskrete Slots, Ressourcenpool, Quoten, Hold/TTL, Reservierung, Commit, Freigabe, Storno; Nebenläufigkeit.                                                                                         |
| Tarif, Preis, Steuer            | Exakte minor units/decimal, Währung, Preislisten, Mengen-/Zeittarif, Staffel, Kontingent, Rabatt, Mindestmenge, Steuern, Rundung, Reihenfolge; versioniert; keine Schätzung als bindende Summe.                                             |
| Vereinbarung & Verpflichtung    | Immutable Acceptance, Parties, Commitment graph, Fristen, Dependency, Teilleistung, State, Beleg, Anspruch/Schuld, Änderung, Stornoregeln, Reconciliation.                                                                                  |
| Nutzungsrecht & Zugang          | Entitlement, Laufzeit, Berechtigte, Quota, Nutzung, Entzug, Transfer wo erlaubt. Zahlung ist nicht automatisch das Nutzungsrecht.                                                                                                           |
| Verbrauch & Perioden            | Autoritative Messquelle, dedup immutable reading, unit, period calendar/timezone, late adjustments, close-once, Tarifversion, erneuerbarer Periodenplan.                                                                                    |
| Abrechnung & Journal            | ChargePlan und Forderung/Invoice, Fälligkeit, Prepaid/Postpaid, Abschlag/Meilenstein, Guthaben/Kaution; append-only Geldjournal mit Gegenbuchungen und cent-genauer Summe.                                                                  |
| Zahlung & Verteilung            | Intent/Authorize/Capture/Refund, Payment Provider, Aufteilung/Provision, Auszahlung, Verifikation, Reconciliation. Externe Zahlungen sind nie atomar mit der DB, Ausfallzustände explizit.                                                  |
| Erfüllung                       | Providervertrag für validate/prepare/local commit/external dispatch/reconcile/compensate, Shipment, Download, Zugang, Termin, Übergabe/Rückgabe, Milestone, Service. Neue Form als registriertes Modul, kein globaler FulfilmentKind-Match. |
| Zusatzfähigkeiten               | Katalog, Content/DAM, Marketing/CRM, Partner/Vendor, B2B, POS, Steuer-/Versandadapter, Schaden/Retouren, Verkaufskanäle, Angebots-/Vertragsverhandlung und Automatisierung. Bedarf bestimmt Installation.                                   |

**Wichtig:** Eine monatliche Forderung, ein monatlich erneuertes Nutzungsrecht und ein monatlicher Zahlungseinzug sind drei unabhängig bindbare Sachverhalte. Ein Anbieter kann eine jährlich vorausbezahlte Leistung mit nutzungsabhängigen Monatsrechnungen, Kaution und mehreren Begünstigten kombinieren; dafür darf es keinen Fall im Host geben.

### 3.1 Breiter Katalog – Profile sind deklarative Pakete, keine Sonderpfade

Die erste Auslieferung umfasst die folgenden Modellfamilien; Profile enthalten konkrete Modulkonfigurationen, Tests und UI-Aufgaben, aber keine zentrale Modellauswahl im Rust-Host. Ziel ist eine erweiterbare Plattform, nicht eine numerische Liste als Selbstzweck.

| Familie                                       | Erforderliche Bausteine                                                  |
| --------------------------------------------- | ------------------------------------------------------------------------ |
| DTC/Warenhandel                               | Offer + Stock + Charge + Shipment                                        |
| Vorbestellung / Backorder                     | Offer + Future commitment + ETA + Deposit/charge                         |
| Digitale Produkte / Lizenz                    | Offer + Entitlement + delivery/activation                                |
| Einzel-/Gruppentermin                         | Resource + capacity/participants + booking + refund policy               |
| Ticketing / Events                            | Time + capacity + admission entitlement + check-in                       |
| Raum/Fahrzeug/Gerätemiete                     | Exclusive allocation + rental + return + deposit/compensation            |
| Service on demand                             | Scope + provider assignment + deadline + service acceptance              |
| Projekt-/Agenturgeschäft                      | Negotiation + milestone + partial settlement + acceptance                |
| Klassisches Abo                               | Period + agreement + recurring charge + entitlement                      |
| Verbrauchsabrechnung                          | Meter + quota + rating + period close + invoice                          |
| SaaS / Seat-based                             | Party/organization + entitlement + seat count + renewal + usage          |
| Mitgliedschaft / Club                         | Status + access policy + renewal + entitlements                          |
| Kredit-/Guthabenpaket                         | Prepaid charge + balance + decrement/expiry policy                       |
| Pay-per-use / API                             | Verified usage + tariff/tiers + limit + settlement                       |
| Preisstaffeln / B2B-Konditionen               | Agreement + price lists + role + approval + term                         |
| Beschaffung                                   | Buyer organization + budget/approval + quote + fulfillment               |
| Angebotsverhandlung / RFQ                     | Request + versioned terms + expiration + bilateral approval              |
| Multi-Vendor-Marktplatz                       | Multiple parties + assignment + split + payout + dispute                 |
| Vermittlung / Provision                       | Provider/customer relation + service proof + commission                  |
| Plattform mit Reservierung & Gebühren         | Capacity + booking + split + fee return                                  |
| Vermietung mit Kaufoption                     | Rental + entitlement/return + conditional sale amendment                 |
| Wartungs-/Servicevertrag                      | Recurring entitlement + resources + scheduled service + SLA              |
| Bundle / Produkt-Service                      | Nested submodels with required/optional lines and dependencies           |
| Spenden / freiwillige Zahlungen               | Contribution + payment + receipt + purpose/refund rules                  |
| Crowdfunding/Vorfinanzierung                  | Conditional obligation + threshold/deadline + conditional capture/refund |
| Verbrauchs-/Kapazitätsvertrag                 | Commitment for allowance + reservation + metered overage                 |
| Mehrkanal/POS                                 | Common agreements + channels + inventory/reservation + receipt           |
| Flexible Preislogik (z. B. dynamische Tarife) | Versioned deterministic price policies + quote validity + guardrails     |

Keine Zusage, dass regulatorische Besonderheiten aller Branchen ohne Zusatzmodule abgedeckt sind. Realzahlungen, Steuer, Rechtsanforderungen, Gesundheits-/Finanzdienstleistungen maximal über geeignete geprüfte Anbieter und gesonderte Abnahme. Keine neue Modellfamilie darf Backend-Fallunterscheidung nach ihrem Namen benötigen. Ein Modul wird nur ergänzt, wenn eine bisher fehlende wirtschaftliche Invariante Eigentümerschaft und Zustand braucht.

### 3.2 Unabhängige Kompositionsnachweise (nicht vorab einprogrammieren)

Ein zweites Team erhält nur Modul-/SDK-Dokumentation und später die konkreten Aufgaben; die Kernimplementierung kennt ihre Profile nicht. Vier Aufgabenfamilien für die unabhängige Prüfung, konkrete Daten/Policies separat erst bei Abnahme:

- Geräteflotte: Vermietung, monatlicher Service, verbrauchsabhängige Zusatzleistung, Kaution, Rückgabe und Partneranteil. Gleiche Ressourceninstanz wird mehrfach zu unterschiedlichen Bedingungen verwendet; neue Bedingungen gelten nur für neue Verträge.
- Bildungs-/Veranstaltungsplattform: Gruppenplatz/Termine, digitale Lizenz, Mitgliedschaft, Zusatzcoachings, Stornierung und Teil-Erstattung. Kapazität gegen zwei parallele Käufe durchsetzen, Ausfall einer Leistung korrekt abrechnen.
- B2B-Infrastruktur: Geschäftskunde bestellt über genehmigte Limits auf Vertragskonditionen, mietet Kapazitäten, bucht variable Nutzung und erhält periodische Abrechnung; externer ResourceRef ohne native Katalog-/Kundenattrappen.
- Dienstleistungsmarktplatz: Anfrage, verhandelter Projektumfang, Teilabnahmen, Ressourcenbindung, Meilensteinzahlungen, Provision, payout nach Verifikation, Rückabwicklung/Reconciliation bei unbekanntem Providerstatus.

Zusätzlich eine bis zur Abnahme nicht bekannte Kombination und ein neues unabhängiges Drittmodul mit eigener Capability/Task/Provider; kein Patch an Host, Checkout oder UI-Registry erlaubt. Nicht nur Task-Plan erstellen: Angebot veröffentlichen, handeln, abrechnen, erfüllen, ändern, zurückabwickeln und neu starten; alle Belege gegen echtes PostgreSQL.

## 4. Agentisch erzeugte Oberflächen – die gemeinsame Wahrheit, zwei Rendering-Formen

Amboras' Lernkurve übernehmen: zentral versionierte Storefront-Funktion, persönliche Designs, echte Codegenerierung, Sandbox, Preview, Release. Nicht ihre Einschränkung auf ein fest vorgegebenes Shop-Modell oder JSX-Codemod-Plugins kopieren.

### 4.1 Technische Oberfläche

- **`@veyndo/sdk`:** existierende SDKs aus der echten Operation Registry erzeugen; Input UND konkretes Output-/Error-/Continuation-Schema, TypeScript/Rust/Python. Ein generierter Client muss nicht hunderte globale Tools kennen, sondern konkrete ProjectLock-Bindungen.
- **`@veyndo/ui-headless` (vorgeschlagen):** stabile React Hooks und SDK-Bindungen für Query, Operation, Receipt, task, permission, pending/error/empty states, identity/checkout/payment, Geldformatierung, pagination and cursor, accessibility states. Keine lokalen Preiskalkulationen, keine Secrets oder zweite Wahrheit.
- **`@veyndo/ui-patterns` (vorgeschlagen):** bestehendes UI-Kit, semantische Komponenten, zugängliche Grundmuster (Form, grid, calendar, timeline, obligation status, payment step, etc.). Optionaler Ausgangspunkt, kein Zwang zur immer gleichen Optik.
- **Controlled renderer:** aus TaskSpec und geprüfter IR/Workspace-Dokumenten dynamisch Formulare, Tabellen, Arbeitsansichten, Agent-Karten, eingebettete Komponenten. Beibehalten und generalisieren; keine Host-Sonderliste für jedes Drittmodul.
- **Free renderer:** Agent schreibt echte React/TypeScript-Quellen, Routen, Layout, Interaktionen, CSS/Tokens, Assets, ggf. SSR/SSG/Next.js. Code darf die Präsentation und unkritische lokale UI-Zustände frei gestalten. Fachaktionen gehen ausschließlich über gebundene SDK-Operationen mit aktueller Auth. Checkout/Payment/Auth-Clientbibliothek und vertrauenswürdige Hostshell sind geschützte Bibliotheken, keine Agent-Kopie. Ein Admin mit frei generiertem Code läuft auf eigener Origin / isoliertem iframe mit eng gebundenem Capability-Gateway, nie mit globalen Admin-Cookies oder privilegiertem Token.
- **Externe Anwendungen:** generierte UI als npm-Paket, React-Komponente, Web Component, standalone URL oder MCP-App mit strukturiertem Fallback. Kunden können eine eigene bestehende Oberfläche behalten. Kanäle besitzen gemeinsame OperationRefs und Receipts, nicht gemeinsame Pixel.

### 4.2 Generierung wie ein professionelles gutes Design-/Entwicklungsteam

1. Agent versteht Ziel, Marke, Produktdaten, Zielgruppe, Bedienaufgaben, Geräte, gewünschte Referenzen und Einschränkungen. Rückfragen nur wenn fachlich entscheidend; keine erfundenen Geschäftsregeln.
2. Aus dem ModelLock werden Rollen, Tasks, Entscheidungen, Navigation, Daten-/Aktionsbindungen und UI-Zustände abgeleitet. Danach erstellt der Agent eine konkrete Informationsarchitektur.
3. Unabhängige Entwürfe mit eigenen Layouts, Typografie, Bildsprache, Komponentenstruktur, responsive Verhalten und Motion. Keine drei vorprogrammierten Farben. Bilder aus Nutzerassets, erlaubten Quellen oder generiert; Designreferenzen dienen Inspiration, keine Kopie fremder proprietärer UI.
4. Agent implementiert reale Routen und Bedienelemente in isolierter Entwicklungsumgebung. Compile/Typecheck, import/dependency allowlist, lint, asset provenance. Agent sieht Browser, DOM/A11y Tree, Screenshots, Interaktions-/Netzwerkresultate und repariert Fehler selbst.
5. Playwright führt Modul-Task-Flows durch: Daten lesen, Aktion durchführen, tatsächlichen serverseitigen Beleg prüfen, Reload/Recovery, Mobil/Keyboard, Berechtigungswechsel. axe automatisiert einen Teil der Accessibility-Prüfung; manuelle Bewertung für nicht automatisierbare Qualität. Visual regression in reproduzierbarer Umgebung, Blindreview für Designqualität, reale Web-Vitals im Pilotbetrieb.
6. Vorschau mit isoliertem Shop-Twin/synthetischen Daten und kontrollierten externen Simulationsports. Nie unkontrollierte Live-Zahlung, Mail, DNS oder Auszahlung beim Build.
7. Veröffentlichung genau des geprüften Artefakts, nicht erneutes LLM oder Build nach Freigabe. Immutable Artefakt/Contract-Digests, Deployment Preview→Review→Canary→Promotion; pointer atomar / mit Compare-and-Swap. Rückkehr zur vorherigen kompatiblen UI-Version ändert keine wirtschaftlichen Verpflichtungen.
8. Spätere Änderungen: referenzierte Regionen oder Dateien präzise bearbeiten; manuell gesperrte Teile und fremde Änderungen respektieren, Diff/Merge statt Neugenerierung des Gesamtprojekts. Versioniertes SDK zentral aktualisieren (Kompatibilitätsprüfung und kontrollierte Wellen), kein per-Shop Fork der Checkout-Logik.

### 4.3 Ein wirklich generierter Admin

Der Kunde soll nicht für jedes Modell einen zentral hardcodierten Menüpunkt bekommen. Aus installed modules + Aufgaben + Rollen entsteht die Administration: Übersicht, Arbeitslisten, Details, Bearbeitung, Audit, Freigaben, individuelle Dashboards und kontextuelle Agenten. Bei einem Buchungssystem ist Kapazitätsplanung prominent; bei Metered Billing period close und offene Forderungen; im Marktplatz die Anbieter/Provision/Disput-Queue. Die freigegebenen Module bestimmen Funktion/Verfügbarkeit, UX-Agent bestimmt Komposition und Stil. Eine unverzichtbare vertrauenswürdige Host-Shell (Login, Shopwechsel, Sicherheit, Providerkonfiguration, Freigabe, Release/Rollback) bleibt erreichbar, auch wenn eine generierte Ansicht fehlerhaft ist.

## 5. Agentisches Entwickeln, Betreiben und Verbessern

### 5.1 Drei getrennte Agentenrollen

| Rolle              | Verantwortung                                                                                                    | Autoritätsgrenze                                                                                     |
| ------------------ | ---------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| Aufbau/Entwicklung | Anforderungen, Module finden, konfigurieren, fehlende Fähigkeiten vorschlagen, UI-Code, Test, Vorschau, Handover | nur Sandbox; Artefakt-Freigabe vom Operator; kein Produktions-Secret                                 |
| Betrieb            | native Aktionen, Auswertung, Auftrags- und Kundenarbeit, Workflows, Preise, Rechte                               | scopes, aktuelle Revision, Limits, Risiko/Approval, Stop Switch; kein Computercode auf Commerce-Kern |
| Optimierung        | messbare Hypothesen und neue Varianten aus Signalen; Tests steuern und auswerten                                 | keine Selbstoptimierung ohne Messgrundlage; relative Risiken, Budget und Abbruchregeln               |

Ein gemeinsamer persistierter AgentRun verwaltet Ziel, ProjectLock, Plan, Tool-/Modelldaten, Quellen, revisionsgebundene Entscheidungen, Artefakte, Beweise, Budget, Zeitlimit und Recovery. Planner, Code-Agent, Tester und Reviewer sind Rollen im Workflow, nicht zwangsläufig fünf neue Dienste. Modelle austauschbar; eigenes Modell für lokale Kosten/Datenschutz, stärkeres Modell für Design/Code, günstiges Modell für Klassifikation. UI/Commerce-Runtime läuft nach Deployment ohne LLM. Tool Discovery zunächst deterministisch nach installiertem Lock, Task-Kontext, Schema, scopes und Risiko, dann semantisch sortieren; unbekannte/unzulässige Operation kann nicht ausgeführt werden.

### 5.2 Erlösrelevanter Optimierungszyklus

- Erfasst konsentierte, versionierte Ereignisse (Besuch, Offer, Checkout, Zahlung, Abbruch, Rückgabe, Storno, Erfüllung, Support) mit channel, ExperienceRevision, OfferVersion und Experimentassignment; Ereignis ist nicht allein Umsatz.
- Analysiert deterministisch Funnel, Anomalien, Reibung, Segment, Kosten, Deckungsbeitrag und Kundenbindung. Erst danach erhält LLM strukturierte Evidenz. Es formuliert Hypothese, erwartete Wirkung, Risiken und Variantenvorschlag; dieser wird als neuer geprüfter Experience-/Offer-Kandidat erzeugt.
- Experimente: vorab definierte Metrik, Guardrails (Retouren, Marge, Beschwerden, Fehler), Randomisierung, unveränderliche Varianten, Analyse-/Stoppregel; consent und tatsächliche Zahlung/Erfüllung. Keine unverblindete dauernde Auswertung bei klassischem fixed-horizon Test. Exposure/assignment entkoppeln von Fulfillment. Bei unzureichenden Daten keine automatische Übernahme.
- Simulierte Browser-Kunden dienen Fehlerprüfung und Usability-Hypothesen, nicht als Umsatznachweis. Ausgewertete realweltliche Tests werden mit Versions-/Kontextangaben gespeichert; Händlerdaten getrennt, aggregierte Lernmuster nur nach klarer Datennutzungsvereinbarung.
- Bei signifikantem/geschäftlich relevantem Erfolg und autorisiertem Budget geprüfte Variante übernehmen; Rollback/Stop bei Guardrail-Auslösung. Zunächst Storefront/Offer-Texte, danach begrenzte Angebots-/Preisexperimente (nie rückwirkend für Agreements), später Workflows. Autonomiestufen: Beobachtung, Vorschlag, freigegebene Ausführung, begrenzte automatische Ausführung.

## 6. Was wir nicht selbst neu erfinden sollten

| Problem                                     | Entscheidung/Option                                                                         | Warum / Prüfkriterium                                                                                                                                                |
| ------------------------------------------- | ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Native Commerce-Invarianten und Komposition | Rust/SQLx/PostgreSQL, vorhandene Fachmodule                                                 | Kern-IP; exakt/atomar, keine Migration zu Medusa allein aufgrund Wettbewerber.                                                                                       |
| Ausführung fremder Business-Module          | vorhanden: Wasmtime/WIT, API-Ports                                                          | klare Host-Capability-Grenzen, Ressourcenlimits; externer Modulvertrag identisch, Laufzeit vertrauensgebunden.                                                       |
| Isolierte AI-Code-Builds                    | E2B erster Pilot; self-hosted gVisor/Firecracker Kandidaten                                 | nicht mit Wasm-App-Sandbox gleichsetzen; überprüfe Egress, Secret-/Netzwerkisolation, Kosten, Preview/Abort, Cleanup und Provider-Exit.                              |
| UI und Web-Framework                        | React/TypeScript, vorhandenes Vite; optionale Next.js-Storefront SSR/SSG                    | keine Pflicht zur Migration des Admins; skalierbare statische oder servergerenderte Artefakte, SDK bleibt unabhängig.                                                |
| Browserprüfung                              | Playwright, axe, vorhandene Vitest-Tests                                                    | echte Nutzerwege und Serverbelege; Screenshots in festem Browser/Fonts/Viewport; manuelle Reviews ergänzen.                                                          |
| Workflows/Recovery                          | vorhandene durable Runs / Outbox zuerst; Temporal gegen einen Spike vergleichen             | robustes Warten/Recover ohne LLM im Hotpath; nicht sofort zweiter Workflow-Engine. Test: verspätetes Providerergebnis, Absturz, Replay, Approval ohne Doppelwirkung. |
| Daten, Search, Observability                | PostgreSQL, Qdrant/FTS, OpenTelemetry; Grafana/Prometheus/kommerzielle Backends nach Bedarf | Projekt- und Fachwahrheit bleibt PostgreSQL, Suchindex rebuildbar, messbare SLOs und Traces über alle Grenzen.                                                       |
| Analytics / Experimente                     | vorhandene Experimentengine; PostHog/ClickHouse als mögliche Analyse-/Ingest-Adapter        | für kausale Abnahme authoritative payment/fulfillment facts aus Veyndo; nicht Klicks als Umsätze zählen.                                                             |
| Payments/Tax/Shipping/Email/Assets          | bestehende Adapter und professionelle Anbieter, secrets broker                              | keine eigene PSP, kein eigener Mailserver, keine globale Steuertabelle als Produktversprechen; echte sandbox/live zertifizierte Flows.                               |
| Artifact Hosting                            | standardisierte OCI/node/static artifacts, S3-kompatibler Store; bestehende Hostinganbieter | portable, deploybarer Build ohne harte Vercel-Abhängigkeit; Preview- und Prod-Credentials getrennt; Artifact-Pinning.                                                |

Jede neue externe Bibliothek bekommt begründete Wahl, Lizenz-/SBOM-Check, Security- und Exit-Test. Amboras' öffentliches npm-Paket ist `UNLICENSED`; als Architekturbeispiel verwenden, nicht ungeprüft kopieren/übernehmen. Medusa bietet modulare Fähigkeiten; gegebenenfalls offene Adapter/Muster prüfen, nicht den Commerce-Kern doppeln.

## 7. Globale Leitplanken und Definition of Done

1. Kein fachlicher Modellname in Host/Checkout/Task-/UI-Dispatch. Kein verpflichtender Katalog/Shop für Buchung, Nutzung, Vertrag oder externe Ressource. Keine zweite API-Wahrheit.
2. Alle Operationen und Tasks lösen sich gegen den wirklichen Lock auf (100 %), konkrete Daten- und Resultatschemas; keine generischen positives-JSON-Fallbacks für unbekannte Operationen. Jede fachliche Invariante besitzt ein Modul.
3. Mutationsrechte/tenant/role/revision/approval/budget erneut am Runtime-Gateway prüfen; generierter Code ist untrusted, keine privilegierten Tokens, Secrets oder Live-DB im Sandbox-Build. Schreibzugriff auf fremde Modultabellen außerhalb vertraglicher Ports = 0.
4. Preis/Stock/Agreement/Payment/Erfüllung unabhängig von UI/LLM und Modellanbieter. Bereits gültige Verträge erhalten ihre Terms/Providers; deaktivierte Fähigkeit verweigert neue Vorgänge; alte Verpflichtungen erhalten Nachlauf oder explizit geprüfte Migration.
5. Kein Status aus selbst gemeldeten Flags. ReleaseLedger aus unveränderlichen Prüfartefakten mit Commit, Toolchain, DB, ModelLock, Resultatdigest, Trace und Ausschlüssen. Rote/unvollständige Prüfung öffnet Gate.
6. Lift, Ticketzahl, Anzahl Komponenten oder Toolzahl sind keine Erfolgsmetrik an sich. Die Abnahme basiert auf unabhängigen Fremdmodellen, realen Transaktionen, tatsächlichen interaktiven UIs und produktiven Betriebsnachweisen.
7. Kein Rewrite, kein pauschales Microservice-Programm. Bestehender Vollshop bleibt Regression und erstes kompatibles Profil. Vorwärtsmigrationen expand/contract; getestete Kompatibilität, Datenarchiv/Nachlauf, kein destruktives Zurückrollen realer Geschäfte.

**Review Focus (fünf Fälle, die unbedingt getestet werden):** (i) zwei gleichnamige Submodelle mit unterschiedlichen Parametern und einem unbekannten Plugin; (ii) neue Vertragsversion während offene alte Verpflichtung, offener Refund oder Periodenabschluss; (iii) parallele Buchung derselben letzten Kapazität + Prozessabsturz nach externem PSP-Call; (iv) bösartiger generierter UI-Code/Rechtewechsel/ungültige Operation/anderer Tenant; (v) manuelle Designänderung plus SDK-Upgrade, Release-Diff und Rollback ohne Belegverlust. Die owning Pakete unten enthalten diese Prüfungen ausdrücklich.

## 8. Umsetzungspakete (Abhängigkeitsplan)

Die Arbeit wird in integrierte Lieferungen gegliedert, nicht in weiteres blindes Abarbeiten der 100 alten Tickets. P00–P04 sind das zentrale kritische Fundament. P05/P06 können ab stabilen Schnittstellen parallel anlaufen. P09 Produktionshärtung läuft ab P00 mit; Abschluss erst nach echter End-to-End-Abnahme. Kein Paket wird ohne numerisch und fachlich nachvollziehbare Resultate geschlossen.

```
P00 Baseline / Gegenproben
  └ P01 Host + Registry + ProjectLock ──┬ P02 Modulgrenzen + Migrationen
                                        ├ P03 ModelLock + Offers ─┐
                                        └ P04 Task/Operation ─────┤
                                                P02+P03+P04 ─────┴ P05 Geschäftsprozesse
  P04 ── P06 generierte Experiences ─┬ P07 Agent lifecycle + Handover
  P05+P06 ───────────────────────────┴ P08 Experiment-/Optimierung
  P00 ── P09 Betrieb/Sicherheit: durchgängig; final nach P05–P08
                  └ P10 unabhängige Produkte/Piloten + Release
```

Für alle Testschritte: erstmals bewusst am eingefrorenen Feature-Commit reproduzieren (bestehende korrekte Fälle grün, neue Gegenproben rot, soweit die Inspektion zutrifft). Nach Umsetzung neue Tests grün, relevante bestehende Suites grün, reale Umgebung/Protokoll/Digests speichern, unabhängigen Reviewer gegen Vertrag prüfen lassen, fokussierten Commit erzeugen. Die genannten neuen Testdateien/Testfunktionen sind verbindliche Ziele; konkrete Testfixtures werden unabhängig erstellt, nicht auf Implementierung optimiert.

### P00 – Abnahme korrigieren, Baseline einfrieren

**Ziel:** Status trennt implementierte Fähigkeit, Testumfang und ausstehende Wirkung.

**Dateien:** `docs/plans/agent-commerce/progress.json`, `CHECKLIST.md`, `scripts/commerce_plan.py`, `crates/host/src/operations.rs`, `scripts/modular_commerce_surfaces_and_release.py`, neue `scripts/testing/architecture_counterexamples.py` und `docs/evidence/architecture-v2/`.

- [ ] Gegenproben für `parameter_changes_digest`, `custom_persisted_model_loads`, `quote_binds_real_model`, `immutable_same_version`, `task_actions_exist`, `published_artifact_serves_browser`, `release_status_requires_artifact`. Assert tatsächlicher Unterschied bzw. Ablehnung statt gleichbleibendem Digest/positivem String. Bestehende Beweise archivieren, nicht überschreiben.
- [ ] `ReleaseEvidence` aus Testaufzeichnung/Resultatdigest der tatsächlichen Umgebung erzeugen; `Verified` nur wenn verlangte Teilbeweise vorhanden, grün, relevant zum exakten Commit und nicht abgelaufen. `/release/status` zeigt Gründe für `Unverified`; nicht hardcodierte Zähler.
- [ ] Baseline auf echtem PostgreSQL und Clientstand erheben, Architekturgraph, SDK/Task-Verträge, Host-Footprint/Startzeit, Checkout-P95 und Fehlerrate mit fixiertem Setup. Kein Testbeweis aus ausschließlich synthetischen Flags.
- [ ] Test: `python3 scripts/testing/architecture_counterexamples.py` und bestehende `python3 scripts/structure.py`; fehlender/unpassender Prüfbericht muss Release blockieren. Testcode, Rohdaten und genaue Kommandos versionieren.
- [ ] Review/Commit. Ergebnis ist eine ehrliche, nach Ausführung bewertete Baseline.

### P01 – Modulvertrag, echte Installation und deterministischer Host

**Abhängigkeit:** P00. **Dateien:** `crates/host/src/module.rs`, `plan.rs`, `local.rs`, `src/project/*`, `src/bootstrap.rs`, Registry und `scripts/build_project.py`, `scripts/testing/project_build.py`; neu `crates/host/src/registry.rs` falls Ownership passend.

- [ ] Tests `new_provider_without_host_patch`, `provider_collision_rejected`, `unknown_capability_rejected`, `optional_provider_inactive`, `manifest_digest_mismatch`, `same_module_two_instances`. Fixture: neuer namespaced Capability-Anbieter mit zwei Instanzen und unterschiedlichen Einheiten, unbekannter Modul-ID; keine zentrale Match-Ergänzung erlaubt.
- [ ] `ModuleRelease`/\`CapabilitySpec\`/Registry implementieren. Registry hält konkrete Handler-/WIT-Adapter, Operationen und Lifecycle; required versus optional versus austauschbare provider-Port-Bindung. Verfügbarkeit ≠ Bereitschaft ≠ Berechtigung. Expliziter provider selection; Resolver liefert verständliche unaufgelöste Referenz inkl. Pfad im Graph.
- [ ] `resolve(ProjectSpec, releases) -> ProjectLock` mit deterministischer Reihenfolge, Hash der tatsächlich gebundenen Artefakte und Migrationen; Runtime-Gateway verweigert nicht installierte Fähigkeiten. Run-/Worker-/HTTP-/MCP-/SDK-/UI-Registrierung aus derselben Auswahl. Neue native Module über standardisierten Build-Adapter, Dritt-Wasm über sichere Runtime.
- [ ] Tests auf leerem, rein zustandslosem, stateful minimalem, Vollshop und zwei Mandanten-Unterschieden durchführen (`cargo test --locked -p veyndo-host`, `python3 scripts/testing/host_process.py`, `project_build.py`). Assert: deaktiviertes Modul besitzt keine aktive Route, Task, Worker, Datenbank-Nutzung oder Operation; explizite historische Nachlaufoperation nur für noch offene Verpflichtung.
- [ ] Review/Commit. Ergebnis: Host ist generisch, der neue Anbieter funktioniert ohne Änderung an Host-/Checkout-Source.

### P02 – Daten-Ownership, Migrationen, lokale und externe Transaktionsgrenzen

**Abhängigkeit:** P01. **Dateien:** `components.json`, `contracts/ownership.json` (falls vorhanden), `scripts/components.py`, `src/ports.rs`, `src/migrations/*`, `components/*/store`, `src/outbox/*`, `tests` und neue `scripts/testing/module_isolation.py`.

- [ ] Tests `foreign_write_fails`, `module_not_installed_no_schema_or_worker`, `external_reference_without_catalog`, `concurrent_last_capacity`, `crash_after_provider_call`, `duplicate_webhook_no_double_effect`, `old_and_new_schema_live_upgrade`. Reales PostgreSQL, zwei Prozesse, keine PGlite-Ersatzabnahme für Locks/RLS.
- [ ] Remaining Foreign-Table-Inventory vollständig klassifizieren. Ersatz durch Owner-Port oder lesende rebuildbare Projektion. Datenautorität für Identity/Stock/Orders/Payments/Entitlements zuerst stabilisieren; Studio/Intelligence/Reporting nur Query-/Projection-Ports. Kein Zugriff auf uninstalled tables, keine Rechteerhöhung durch Fremdmodul.
- [ ] Modulweise Migrationssets und Worker-/Router-/UI-Registrierung aus Lock; alte Daten expand/contract migrieren und Owner-Backfill prüfen, keine Baseline-Text-Zerschneidung. Optionales Modul abwählbar, solange keine offenen Verpflichtungen existieren. Entfernter Provider bleibt ggf. als eingeschränkte Retired-Version für bestehende Agreements gebunden.
- [ ] Unit of Work mit deterministischer Sperrreihenfolge und transaktionalem Outbox-Commit. PSP/Carrier/Mail etc. ausschließlich außerhalb DB-TX; `EffectReceipt`, IdempotencyKey, Retry-/Unknown-Outcome, reconciliation/compensation. Leitregel: keine generische exactly-once-Zusage nach außen, stattdessen deduplizierte fachliche Wirkung plus Abgleich.
- [ ] Relevante bestehende `schema_baseline`, `sqlx_cache`, `store_isolation`, `payments`, `production_foundations` und Replica-/Upgrade-Suiten nach dokumentierten Projektkommandos. Neue Isolation-Suite muss jede stateful module selection und begründete zwingende Providerbeziehung tatsächlich validieren. Ziel 0 unerlaubte Fremdtabellenzugriffe; verbleibende Owner-rechtskonforme projections explizit dokumentieren.
- [ ] Review/Commit in migrationssicheren Einheiten. Ergebnis: minimaler Dienst ohne Katalog, Shop und Customers, sowie vollständige Regression aus denselben Ports.

### P03 – Modellcompiler und immutable Offer-to-Agreement-Pipeline

**Abhängigkeit:** P01, erste P02-Ports. **Dateien:** `crates/host/src/composition.rs`, `profile.rs`, `src/modular_commerce.rs`, `components/orders/src/store/commerce_models.rs`, `components/checkout/src/service/purchase/price.rs`, `src/cart_routes.rs`, `components/pricing/src/store/metering.rs`. Neue Module nach Ownership (z. B. `offers`, `agreements`), nicht noch größere `modular_commerce.rs`-Fassade.

- [ ] Tests `different_bound_parameters_different_digest`, `wrong_unit_fails`, `unbound_export_fails`, `custom_model_executable_after_restart`, `same_version_mutation_fails`, `quote_ignores_client_price_rejects_bad_subject`, `agreement_snapshot_pins_offer_model_provider`. Parametervariationen ändern nachweisbar Vertrag/Preis; Request kann keine günstigere Erfüllung unterschieben. Nichtphysische Leistung und externe Ressource ohne Katalog-SKU.
- [ ] `compile_model(ModelDefinition, &ProjectLock) -> ModelLock` liefert Instanzgraph, typisierte/normalisierte bindings, konkrete provider versions, export/requirement mappings, Offer-/Charge-/Commitment-Graph, TaskGraph und Digest. Keine hardcoded profile lookup; Tenantregistry/digest laden. Unbekannte Werte/Units/Ausdrücke fail closed.
- [ ] Immutable `publish_model`, `publish_offer` APIs: gleicher ID+Version+Digest idempotent, anderer Digest Konflikt. Neue Fassung/Amendment statt overwrite. `quote(OfferVersionRef, Selection, AuthorityContext) -> Quote`; serverseitig alle Bedingungen/Availability/Price/Tax und Laufzeit, aktuell/künftig/Schätzung unterscheiden. Accept lädt gespeicherten gültigen Quote und prüft Version, Bindung, Actor/Delegation und verbliebene Kapazität atomar.
- [ ] `accept_quote(QuoteId, IdempotencyKey) -> AgreementReceipt` speichert konkret akzeptierte Terms, Resource/Party/CommitmentRefs und Lock/provider digests. Native DTC-Kompatibilität aus alten Cart-/Catalog-Ports adaptieren; gemischte nichtphysische Zeilen brauchen keine Dummy-SKUs. Die alte hardcoded `checkout-mixed-offer`-Bindung ablösen, historische Daten deterministisch migrieren oder explizit als Legacy kennzeichnen, keine erfundenen Terms nachtragen.
- [ ] `cargo test -p veyndo-host` und fortgeschriebener `scripts/modular_commerce_p03.py` gegen echte PG: unabhängige Modelle, konkurrierende letzte Kapazität, Quote expiry, falsches Binding, alter Vertrag nach Upgrade und rollback/replay. Review/Commit.

### P04 – Typisierte Operationen, Tasks, dynamische Beiträge, SDK

**Abhängigkeit:** P01, Bindings aus P03. **Dateien:** `crates/host/src/tasks.rs`, `agent_surface.rs`, `src/capabilities/*`, `extensions/sdk/generated/operations.json`, `scripts/sdks/generate.py`, `sdks/{typescript,python,rust,cli}`, `crates/ui-catalog/`.

- [ ] Tests `each_action_has_real_registry_operation`, `no_catchall_result`, `instance_binding_required`, `scope_revoked_before_dispatch`, `result_drives_next_state`, `unknown_plugin_contributes_task`, `same_receipt_across_channels` für ALLE aktiven Tasks/Module; negative Testfälle für falsch benannte Operation, fehlenden Output, nicht aktives Modul. Alte 36 GET-Tests zählen nicht als Abschluss.
- [ ] `OperationContract`: schema inklusive diskriminierter Ergebnisse (`ok`, `needsInput`, `requiresApproval`, `awaitingExternal`, `conflict`, `rejected`), konkrete ErrorCodes, Rechte, Risiken, Wirkung, idempotency/revision, events/receipts, next op. Generieren aus Eigentümer-Verträgen; generische Prefix-Schemata ersetzen.
- [ ] `TaskSpec`-Beiträge von Modulen/Instanzen, `compile_surface_plan(ProjectLock, ModelLock, Channel, Role) -> SurfacePlan`. Compiler validiert Task-Operation, Inputs/Outputs/permission/state und PartSpec, keine leere missing-list als Default. Zwei Instanzen gleicher Capability ergeben getrennte Aufgaben. Role-Sichtbarkeit zusätzlich zu Serverprüfung.
- [ ] SDK/CLI/MCP gemeinsam aus Registry; Discovery erst active/rights/state filter, anschließend semantisches Ranking und bedarfsgerechte Schemas, keine hunderte globalen Tools im Prompt. API-Adapter rufen denselben Dispatcher.
- [ ] Contract-/SDK-Smoke und reale Ausführung jedes operation binding über geeignete Fixture; `scripts/testing/operation_contracts.py`, `scripts/sdks/generate.py`, `scripts/sdk_smoke.py`, neue task-binding Suite. Review/Commit. Ergebnis: SDK erzeugt nicht nur schöne Typen, sondern alle öffentlich behaupteten Aktionen sind auflösbar und ausführbar.

### P05 – Komplette wirtschaftliche Lifecycle-Module und Modellbibliothek

**Abhängigkeit:** P02, P03, P04. **Dateien:** vorhandene `components/{orders,inventory,pricing,payments,...}`, `crates/host/src/extensions.rs`, `crates/host/profiles`, `templates/projects.json`, neue Fachmodule nur bei eigener Invariante.

- [ ] Tests pro Lifecycle: `reserve_commit_expire_release_atomic`, `fulfillment_provider_via_registry`, `partial_acceptance_refund`, `period_close_once_late_correction`, `split_refund_payout_reconcile`, `retire_provider_blocks_until_actual_commitments_settled`, `amendment_keeps_original_terms`. Tests verwenden reale bestätigte Objekte und Autorität, keine clientseitig frei vorgegebenen charge tariffs.
- [ ] Standard-CommitmentProvider: validate/prepare/local commit/external dispatch/read/transition/compensate/reconcile. Registernachweis gegen lock, globalen `FulfilmentKind`-Switch entfernen. Erweiterung mit unbekanntem Typ über dokumentierten Port; fehlender Provider scheitert, nie stiller No-op.
- [ ] Native Owner-Lifecycles für Ressourcen/Kapazitäten, Entitlements, Miete, Perioden, Messung, Service/Meilenstein, Forderung/Journal, Zahlung/Split. Persistente individuelle Verpflichtungszustände und Belege; open count nur abgeleitet. MeterSource und Tarif gepinnt; immutable rating/once period close, Korrekturen als Ausgleich. Kaution getrennt von Erlös und Zahlung. Nutzung von offiziellen PSP-/Accounting-Adapterverträgen.
- [ ] Externe und native Party/ResourceRefs; minimal installierbare Modelle ohne klassischen Katalog, Admin, Shop oder Customers. Vorhandene zwölf Profile in rein deklarative Modellpakete überführen. Restliche Modellfamilien aus Abschnitt 3 real ausliefern, zusätzliche Primitive nur falls eine unabhängige fachliche Invariante fehlt.
- [ ] Unbekannten Kombinationstest von zweitem Team mit public contracts durchführen: echte offer→quote→agreement→fulfillment→payment/reconcile, version change, cancellation. Mechanische Simulation ohne reale Abrechnung reicht nicht; Sandbox-PSP belegt Integration, Live-PSP separat P09. Review/Commit.

### P06 – Generative Experience-Plattform, zwei Renderer, echte Releases

**Abhängigkeit:** P04, echte Testoperationen aus P05. Entwickle UI-Agent/isolierte Pipeline parallel, Integration auf finalen Verträgen. **Dateien:** `frontend/src/kit`, `extensions/apps/site-builder`, `components/studio`, `crates/host/src/design_system.rs`, `src/modular_commerce.rs::design_publish_http`; neue versionierte SDK-Pakete und Build-/Artifact-Service außerhalb Commerce-Prozess, `frontend/tests/browser/generated-experience.spec.ts` (Zielpfad).

- [ ] Tests `new_module_ui_without_registry_edit`, `three_distinct_rendered_designs_same_bindings`, `native_receipt_verified_after_browser_reload`, `admin_scope_revoked`, `iframe_cannot_access_parent_secret`, `generated_code_no_raw_db`, `publish_exact_preview_digest`, `concurrent_publish_cas`, `manual_region_survives_sdk_upgrade`, `rollback_does_not_change_agreement`. Bestehende Pixel-/Task-Pläne reichen nicht.
- [ ] Semantische UI-Parts, `@veyndo/sdk`/\`ui-headless\`/\`ui-patterns\` aus P04 verbinden. Controlled renderer mit dynamischen modularen Beiträgen; freie React-Oberfläche mit Source + manifest + versionierten SDK-Imports. Fester Trusted Shell für Admin, isolierte Origin der generierten App, scoped typed action/message gateway und CSP/egress policy. Kein immer gleiches Template, kein zentraler Modelltyp-Switch. SSR/SSG bei SEO/öffentlicher Storefront nach realem need; kein pauschal neues Framework für Admin.
- [ ] Agentische Generierung als persistierte Pipeline (Anforderungen, Task-Graph, Designentwürfe, Build/patch, Browser-Reparatur). E2B-Spike mit realem synthetic twin und separaten ephemeren Credentials; alternative Anbieter vergleichen. Abhängigkeitshash, allowlist, SBOM, asset rights, resource limits, cleanup. Sichere separate Preview-URLs; keine produktiven PSP-/Mail-Credentials.
- [ ] `ExperienceRevision` persistent + immutable artifact digest, `preview`, `approve`, `promote(expected_active_digest)` und `rollback(revision)`; operator approval serverseitig an Actor, Project, Umgebung, Diff, Artefakt, Revision und Ablauf binden. Freigabe des geprüften Artefakts, kein erneuter Build. Storefront/Admin/Embed/Agent aus demselben Semantikstand; code/Diffs und Brand Tokens editierbar, geschützte Regionen behalten fremde Änderungen. Backward compatibility der SDKs überprüfen.
- [ ] Abnahme: 12 Modelle × 3 Kanäle echte Geschäftsabschlüsse, zusätzliche vier Embed- und Fremdmodule-/Custom-Model-Flows; Browser-Test assert native Receipt/Data nach Refresh; gleiche fachliche Wirkung Agent/Admin/Storefront. Für drei strukturell verschiedene Aufgaben je drei visuell eigenständige echte Designs (Blindreview, responsive desktop/mobile, real a11y, keine broken links). 20 gespeicherte Experiences durch SDK-Update und Rollback ohne kopierte Commerce-Logik. Fehlerfälle/negativer Scope- und XSS/Isolationstest. Review/Commit.

### P07 – Vollständiger Agent-Lifecycle, Dev UX und Handover

**Abhängigkeit:** P04–P06. **Dateien:** `src/agent_runs/*`, `crates/host/src/autonomous.rs`, `src/modular_commerce.rs` handover, `crates/automation`, SDK/CLI, `components/apps/`.

- [ ] Tests `resume_after_worker_death`, `model_timeout_does_not_claim_success`, `unavailable_operation_is_rejected`, `approval_bound_to_digest_actor_env`, `revoked_scope_mid_run`, `signed_handover_no_secrets`, `new_operator_previews_and_runs`, `published_app_works_without_llm`. Tatsächliches Widerrufsereignis, Secret-scan, Import und Ausführung zweiter Mandant; kein bool als Beweis.
- [ ] Bestehende PG leases/checkpoints, authority ceilings und scoped Agent keys weiterentwickeln: Run lock, typed tools, plan/receipt link, state machine, budgets pro Modell/Aktion/Euro/Zeitraum, audit, retry/cancel/unknown result. Tool output und Kunden-/Webcontent untrusted. Rollentrennung builder/operator/optimizer, Operatorfreigabe getrennt.
- [ ] Entwickler-CLI `init/add/remove/compose/plan/check/dev/preview/release/export/import` über dieselben Verträge. Repo-independent SDK, portable ProjectSpec/Lock, model/experience digests, docs/tests, keine Produktionsschlüssel oder personenbezogenen Testdaten. Export scan/signed manifest, revoke actual short-lived identities. Independently installed project restores model and experience from artifacts, not flags.
- [ ] Vergleich Native-run vs Temporal nur anhand gleicher Crash-/Warte-/Retry-Tests und Betriebskosten; Entscheidung in ADR. Kein zweiter Orchestrator ohne Grund.
- [ ] Echte Aufgabe: Agent eines unabhängigen Teams erhält ausschließlich API/CLI/SDK, baut ein Modell mit UI/Integration, übergibt es, andere Person ändert ein Modul/Design und veröffentlicht. Ganzer Run muss nach Neustart fortsetzbar sein, kein Session- oder interner Quellcodezwang. Review/Commit.

### P08 – Kontinuierliche Verbesserung, Experimente und echte Daten

**Abhängigkeit:** P05–P07. **Dateien:** `components/intelligence/src/domain/experiment_model.rs`, bestehende visitor/knowledge pipelines, `components/intelligence/src/service/experiments.rs`, ExperienceRelease, Autopilot-Policies und Analytics adapter.

- [ ] Tests `stable_assignment_and_exposure`, `synthetic_events_excluded`, `consent_withdrawal_handled`, `no_adopt_with_insufficient_data`, `guardrail_stops`, `margin_budget_bound`, `variant_artifact_verified`, `old_agreement_unchanged`. Record/replay mit randomization und sample-ratio checks; real metrics separat.
- [ ] Consent-bound event contract mit Offer-/Model-/Experience-/ExperimentRef, dedup/retention. Deterministische Signalengine (Funnel/Reibung/Anomalie/Segmente) gegen echte Belege, keine Modellinterpretation roher vertraulicher Eventtabellen ohne Zweck/Policy. LLM generiert strukturierte Hypothese und geprüften VariantRelease.
- [ ] Bestehende Fixed-Horizon-Präregistrierung, reale Payment-/Settlement- und Consent-Prüfungen anerkennen und erweitern; A/B/n, sichere Variantenbindung, Guardrail (z. B. Marge/Fehler/Retouren), explizite Stopping/Adoption. Experimental feature flags über überprüften Anbieter; GrowthBook/OpenFeature als Optionen, nicht zweiter Wahrheitsbestand. Simulierte Tests pre-screen funktional, nicht kausaler Umsatz-Proof.
- [ ] Opt-in scoped autonomy pro Aktion, Risiko, Budget, Zeit, Approval; Service-/Buchungsziele neben CVR berücksichtigen. Keine unlimitierte Preisänderung und keine Änderung bestehender Verträge. Voller Nachweis vom deterministisch erkannten Signal über echte Designvariante, Browserprüfung, Assignment, Auswertung und autorisierte Promotion/Rollback. Review/Commit.

### P09 – Produktion, Sicherheit, Skalierung und Betrieb

**Abhängigkeit:** parallel früh beginnen; endgültiger Gate nach P05/P06/P07. **Dateien:** `deploy/`, `src/bootstrap.rs`, `components/identity`, `src/auth/`, `crates/host/src/operations.rs`, vorhandene test scripts; neue `scripts/testing/recovery_and_release.py`.

- [ ] Test matrix: unauthorized cross-tenant read/write, delegated actor cannot elevate, stale approval, malicious WASM/import/egress, live-like webhook spoof/duplicate, interrupted migration, backup/restore to fresh env, node drain/read replica catchup, first/last item concurrent, expired hold release, provider status unknown, blocked retired provider, build failure no deploy. Untrusted extension und generierte UI separate trust boundaries.
- [ ] Hosting: API-/worker-fleet, tenants/shards erst bei Messbedarf, native PG primary für authoritative writes, replicas nur sichere reads/lag routing; queue fairness, per-tenant limits, rate limits, retries, secrets vault, redacted logs, resource ceilings. OpenTelemetry trace/correlation über API→commit→outbox→provider→receipt→experiment; keine personenbezogenen Daten als trace-attribute. Alerts/SLOs, Failure runbooks.
- [ ] Provider certification: echte PSP Sandbox complete/capture/refund/dispute/webhook und reconciliation, dann explizit genehmigter produktiver Pilot; Stripe/Shopware Payments etc. nicht pauschal als austauschbare Garantie ausgeben. Tax/Shipping/Email je provider und Region prüfen; tenant privacy and data-export/delete; payment data nicht in generated frontend runtime.
- [ ] Schema upgrade/compatibility, signed module/experience registries, SBOM/Dependency audit, backup restore und failover mit Messwerten; alter Vertragsstand und UI-Rollback ohne Datenverlust. Keine pauschale Releasefreigabe aus compile-test. Replikationsregression vom bisherigen Nightly wiederholen.
- [ ] Load/latency tests mit fixiertem Hardware-/DB-Profil, p50/p95/p99 und Fehlerquote vs Baseline; beantrage Lastbudget vor neuer Infrastruktur. Operativer ReleaseLedger speist sich aus wirklichen Tests, incident drills und measured readiness. Review/Commit.

### P10 – Unabhängige Plattformabnahme und Marktreife

**Abhängigkeit:** P01–P09. **Dateien:** `evaluations/`, `docs/evidence/architecture-v2/`, `docs/plans/agent-commerce/` für neue, nicht historisch überschreibende Abnahme; Testpakete von getrenntem Team.

- [ ] Holdout-Testset einfrieren: 24+ deklarative Geschäftsmodellpakete, zwölf Kernmodelle je drei reale Kanäle, mindestens vier unabhängige gemischte Modelle plus unbekanntes fremdes Modul. Ziel: 100 % korrekte erlaubte Prozesse/erwartete Ablehnungen im vereinbarten Umfang; keine Dummy-SKU/Hardcoded-Modellswitches. Independent agent bekommt nur public contracts, nicht versteckte Vorlagen für Testaufgaben.
- [ ] Mindestens 10–20 bewusst ausgewählte reale Pilotanwendungen unterschiedlicher Modelle mit Genehmigung und echten betriebsfähigen Anbietern. Pilot nicht gleich GA; reale wirtschaftliche Wirkung separat belegen. Bestehenden DTC-Shop ohne Regression übernehmen.
- [ ] UX-Blindvergleich mit Amboras/Alternativen auf gleichen neutralen Merchant-Briefs: Time-to-first preview, Time-to-first successful transaction, editing time, task success, aesthetic preference, responsive, Accessibility, runtime cost/agent tokens/build cost. Niemals Wettbewerbsdesign kopieren. Protokoll und Grenzen offenlegen.
- [ ] Technisches Ziel: keine zusätzliche Kerncodeänderung fürs Holdout-Modell; echte Kompositions-, Versions-, Isolation-, Recovery- und UI-Nachweise vorhanden. Keine kritische ungeklärte Datenintegritäts-/Security-Lücke, dokumentierte Einschränkungen pro Provider/Region, independent review und Pilotnachweise vor Produktionsfreigabe.
- [ ] Übergabe an Produktteam: lösungsorientiertes Onboarding aus Gefühl/Idee → Vorschau → erstes echtes Geschäft; Marktplatz für kompatible Module und Designpatterns erst jetzt attraktiv. Freigabe und branch merge ausdrücklich getrennt von diesem Plan.

## 9. Reihenfolge, Parallelisierung und messbare Meilensteine

| Lieferung   | Was danach wirklich möglich ist                                                    | Gate / Messung                                                                                          |
| ----------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| R1: P00–P01 | Fremde Fähigkeiten installieren/ersetzen und Projekte deterministisch auflösen     | unabhängiges Modul läuft, ohne Codepatch; kleine Projekte starten ohne unnötige Fachmodule              |
| R2: P02–P03 | beliebige veröffentlichte Modellgraphen binden echte Angebote und Verträge         | alternativer Provider, externer ResourceRef, kein Dummy-SKU, alte Terms erhalten; concurrency, recovery |
| R3: P04–P05 | breitere echte Commerce-Lifecycles über beliebige Kanäle bedienen                  | 100 % Registry-Auflösung, tatsächliche Zustands-/Geldwirkung, unabhängige Holdouts                      |
| R4: P06–P07 | Agent erzeugt und deployt eine vollständig individuelle Anwendung und übergibt sie | freie Codegenerierung; UI-/Backend-Belege, immutable Release, Handover und SDK-Update                   |
| R5: P08–P09 | Anwendung wird betreibbar und kontrolliert selbstoptimierend                       | realer Experimentzyklus, Betriebsnachweise, provider-level Zertifizierung                               |
| R6: P10     | Dritte wählen Plattform für bisher nicht vorgesehene Geschäftsmodelle              | unabhängige Use Cases und genehmigte Pilottransaktionen, keine hardcoded Änderungen                     |

**Parallelisierung:** Team A Host/Registry/Isolation; Team B wirtschaftliche Semantik/Checkout und Lifecycles; Team C typed tasks/SDK plus UI-Generator; Team D Agent-Ausführung/Runtime/Deployment; unabhängiges Team für Gegenbeweise. Grenzen erst gemeinsam fixieren, Teams arbeiten gegen dieselben Verträge. Integrationslieferungen regelmäßig, keine monatelange Architekturarbeit ohne laufende Software. Keine harte Deadline ohne Aufwand-/Code- und Teamabschätzung; nach R1 tatsächliche Durchlaufzeiten messen. Optional erste UI-Generierung früh auf stabilen DTC-Verträgen, aber nicht als Nachweis der Modularität verkaufen.

**Vorgeschlagene Zielmetriken (nach Baseline kalibrieren, keine gemessenen Zusagen):**

- Leerer Host: null Commerce-Fachmodule, null Geschäfts-Tabellen, null Geschäftsoperationen; kein Modellprovider nötig. Minimalmodell: nur aufgelöste Module/Worker/Routen. Kein unnötiger fachlicher Build-Link.
- 0 unautorisierte Fremdtable write/read path; jeder erlaubte Cross-domain-Port ist versioniert und getestet. 100 % konkreter Operation-/Task-Bindings und installierter Module aufgelöst. Vorwärtskompatibilität nach Vertragsversion.
- 4+ unabhängige komplexe Kombinationen und mindestens ein unbekanntes Modul; keine zentrale Fallunterscheidung oder Backend-Quellcode-Änderung. 24+ reale deklarative Profile; die Qualität zählt, nicht Anzahl der JSON-Dateien.
- 36+ tatsächlich ausgeführte Agent-/Storefront-/Admin-Journeys (plus Embed/Fremdapp), echte Belege, Funktionen nach Refresh, keine Daten-/Kanalabweichung. 3 × 3 hochwertige unterschiedliche generierte Experiences mit blindem Review. 20 SDK-/Release-Upgrade-Rollback-Tests.
- Erstansicht eines Standardgeschäfts in wenigen Minuten, komplexer Workflow iterativ; Zielvorgabe für Standardbrief nach Baseline z. B. p90 < 5 min bis interaktive Preview. Keine Schnelligkeitsmetrik ohne funktionalen Checkout und echte UI-Qualität. Gemessene Modell-/Buildkosten pro erfolgreiche Veröffentlichung, p95 Commerce-hotpath nicht schlechter als reproduzierbare Baseline ohne begründete Korrektheitserfordernis.
- 0 doppelte fachliche Wirkung bei erzwungenem Retry/Crash in Tests, 0 tenant leakage in Prüfmatrix; reale Backup-Restore-/Provider-Reconcile-Zeiten dokumentieren. Keine universelle 0-Fehler-Produktionszusage.

## 10. Ausführungsreihenfolge und Freigabe

1. `f78ede2e` als Ausgangspunkt und die vorhandenen Evidenzen unverändert erhalten. Keinen weiteren generierten Demonstrationsshop und keine neue Feature-Liste als Ersatz für den Kernnachweis bauen.
2. Zuerst P00 und P01 ausführen. Gleichzeitig P03-Quote/ModelLock-Vertrag als verbindliche Schnittstelle entwerfen und P04 OperationContract/TaskSpec festlegen, damit die UI-Entwicklung parallel nicht auf fiktive Schnittstellen baut.
3. Sobald die Verträge stabil sind, mit isolierter echter generativer UI für den vorhandenen DTC-Shop beginnen und denselben Generator dann unverändert auf ein fremdes nicht-Shop-Modell anwenden.
4. Release erst dann als vollständig bezeichnen, wenn die unbekannten Modelle samt echten Oberflächen/Transaktionen und der Betrieb nachgewiesen sind. `main` und der Live-Pilot bleiben bis zur gesonderten Freigabe unverändert.

## Quellen und Einstieg

- Feature-Commit: [https://github.com/veyndo/veyndo/tree/bc5059c526d4ec73b512d9602c51fdab2018489b](https://github.com/veyndo/veyndo/tree/bc5059c526d4ec73b512d9602c51fdab2018489b)
- Bestehender Plan: [https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/docs/plans/agent-commerce/UMBAUPLAN.md](https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/docs/plans/agent-commerce/UMBAUPLAN.md)
- P0.2/P0.3/P1.1/P1.2/Release-Evidenz: [https://github.com/veyndo/veyndo/tree/bc5059c526d4ec73b512d9602c51fdab2018489b/docs/evidence](https://github.com/veyndo/veyndo/tree/bc5059c526d4ec73b512d9602c51fdab2018489b/docs/evidence)
- Modellcompiler: [https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/crates/host/src/composition.rs](https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/crates/host/src/composition.rs)
- Modul/Lifecycle-Fassade und reale Bindung: [https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/src/modular_commerce.rs](https://github.com/veyndo/veyndo/blob/bc5059c526d4ec73b512d9602c51fdab2018489b/src/modular_commerce.rs)
- Amboras' Architekturhinweis: [https://www.npmjs.com/package/@amboras-dev/storefront-core](https://www.npmjs.com/package/@amboras-dev/storefront-core) ; [https://github.com/Amboras/store-my-store-7sr1/blob/main/storefront/CLAUDE.md](https://github.com/Amboras/store-my-store-7sr1/blob/main/storefront/CLAUDE.md)
- Wasmtime: [https://docs.rs/wasmtime/latest/wasmtime/component/index.html](https://docs.rs/wasmtime/latest/wasmtime/component/index.html)
- Playwright/axe: [https://playwright.dev/docs/accessibility-testing](https://playwright.dev/docs/accessibility-testing) ; [https://playwright.dev/docs/test-snapshots](https://playwright.dev/docs/test-snapshots)
- Temporal: [https://docs.temporal.io/durable-execution](https://docs.temporal.io/durable-execution) ; [https://docs.temporal.io/activities](https://docs.temporal.io/activities)
- OpenTelemetry: [https://opentelemetry.io/docs/](https://opentelemetry.io/docs/)
- Next.js deployment: [https://nextjs.org/docs/pages/getting-started/deploying](https://nextjs.org/docs/pages/getting-started/deploying)
- E2B: [https://e2b.dev/docs](https://e2b.dev/docs) ; MCP Apps: [https://github.com/modelcontextprotocol/ext-apps](https://github.com/modelcontextprotocol/ext-apps)

**Stand und Freigabe.** Maßgeblich sind die [aktuelle Checkliste](CHECKLIST.md) und die reproduzierbaren Prüfungen am jeweiligen Commit. Produktionspilot und Merge bleiben getrennte Entscheidungen.
