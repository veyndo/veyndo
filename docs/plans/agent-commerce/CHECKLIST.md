# Veyndo · Business Models as Software

[Gesamtplan](README.md) · [Umbauplan](UMBAUPLAN.md) · [Prüfbelege](progress.json)

**48 von 100 Paketen** · 3 von 6 Architekturbeweisen abgenommen · 0 von 36 Bedienwegen geprüft · Freigabe offen

Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. Offene Gesamtprüfungen bleiben auch nach Abschluss der Einzelarbeiten sichtbar.

## P0.1 · Leerer Kernel

Ein eigener Build ohne Fachkomponenten startet aus einem geprüften leeren Projekt. Dasselbe Projekt und derselbe Compiler funktionieren im bisherigen Prozess. Kein Shop, keine Geschäftstabellen, keine Zugangsdaten für externe Dienste, keine Fachrouten, Jobs oder Werkzeuge. Ein ungültiger Stand scheitert vor dem ersten Seiteneffekt. Der klassische Start läuft unverändert. Dokumentieren, welche technischen Funktionen tatsächlich vorhanden sind.

- [x] A01 · Modulverträge aus der laufenden Anwendung ableiten · [Nachweis](../../../docs/evidence/modular-commerce-a01.md)
- [x] A02 · Fähigkeiten versionieren · [Nachweis](../../../docs/evidence/modular-commerce-a02-a03.md)
- [x] A03 · Ein Projekt deterministisch zusammensetzen · [Nachweis](../../../docs/evidence/modular-commerce-a02-a03.md)
- [x] N01 · Den Projektcompiler vom Shop lösen · [Nachweis](../../../docs/evidence/modular-commerce-p01.md)
- [x] N02 · Leeres Projekt starten · [Nachweis](../../../docs/evidence/modular-commerce-p01.md)
- [x] N03 · Den Einstieg für leere und bestehende Anwendungen vereinheitlichen · [Nachweis](../../../docs/evidence/modular-commerce-p01.md)
- [x] Gesamtabnahme P0.1 · [Nachweis](../../../docs/evidence/modular-commerce-p01.md)

## P0.2 · Modulare Laufzeit, Ring-Entkopplung und Kern-Primitives

Vom leeren Prozess über ein einzelnes zustandsbehaftetes Modul bis zum heutigen Shop wird derselbe öffentliche `CapabilityModule`-Vertrag genutzt. Entkopplung erfolgt in fünf Kompositions-Ringen statt über 20 isolierte Baseline-Text-Splits; `core` besitzt keine direkten Lese- oder Schreibzugriffe auf Fachmodultabellen. Neue modulare Installationen nutzen modulare Schemagrenzen, bestehende Voll-Baselines bleiben kompatibel. `B02`, `B06` und `B08` bestehen neben `D02` (Warenverkauf) eine Zweitverbraucher-Gegenprobe (zeitgebundene Ressource) sowie ein minimales Fremd-App-Referenzszenario mit eigenen Nutzer- und Objekt-IDs ohne `catalog` und `customers`. Concurrency-, Lock- und Migrationsprüfungen laufen gegen echtes PostgreSQL.

- [x] N04 · Die erste Fähigkeit unabhängig installieren · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A04 · Modulgrenzen physisch durchsetzen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A05 · Optionale Abhängigkeiten über Ports auflösen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A06 · Datenhoheit und Wechsel der Version verankern · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A07 · Alle öffentlichen Operationen typisieren · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A08 · Ausführung und Wirkungen vereinheitlichen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A09 · Module aktualisieren und stilllegen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] A10 · Grenzen im laufenden System durchsetzen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B01 · Parteien, Rollen und Geltungsbereich trennen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B02 · Ein Angebot an ein fremdes Objekt hängen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B04 · Preisregeln kombinieren · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B05 · Regeln und Freigaben zusammenführen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B06 · Den Kauf gemeinsam abschließen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B07 · Geldbewegungen und Belege führen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] B08 · Verpflichtungen ausführen und abschließen · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] D01 · Profile definieren und aktivieren · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] D02 · Warenverkauf als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)
- [x] Gesamtabnahme P0.2 · [Nachweis](../../../docs/evidence/modular-commerce-p02.md)

## P0.3 · Freie und rekursive Komposition

Eine unabhängige Person setzt aus vorhandenen Fähigkeiten und Erweiterungen (`E01–E04`) ein bisher unbekanntes Modell zusammen und verwendet es in einem weiteren Modell. Änderungen an Host, Checkout, zentralen Routen oder Werkzeugen sind ausgeschlossen. Die sechs orthogonalen Kernfamilien (`D02`, `D03`, `D06`, `D07`, `D09`, `D13`) funktionieren einzeln ohne Vollshop und kombiniert im selben Vertrag. Geänderte Fassungen betreffen neue Abschlüsse, alte Ansprüche bleiben erfüllbar. Der Test umfasst Konkurrenz, Wiederholung, Konflikte, teilweise Erfüllung und Ausgleich gegen echtes PostgreSQL.

- [x] N05 · Modelle als wiederverwendbare Module kompilieren · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] N06 · Vereinbarungen über Modellwechsel hinweg ausführen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] B03 · Mengen und Zeiträume reservieren · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] B09 · Alle Grundbausteine öffentlich nutzbar machen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C01 · Nutzungsrechte als eigenen Baustein führen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C02 · Überlassung und Rückgabe verwalten · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C03 · Wiederkehrende Leistungen aktivierbar machen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C04 · Verbrauch nachweisbar erfassen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C05 · Zeit, Tarife und Kontingente kombinieren · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C06 · Organisationen und Beschaffungswege ermöglichen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C07 · Verhandlungen als Vertragsversionen führen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C08 · Mehrere Leistungserbringer abbilden · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C09 · Anteile und Rückerstattungen abrechnen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] C10 · Erfüllung und Ausgleich herstellen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D03 · Digitale Leistung als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D06 · Miete und Überlassung als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D07 · Abonnement als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D09 · Abrechnung nach Verbrauch als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D13 · Kombinierte Geschäftsmodelle als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] D14 · Modelländerung und freie Kombination bedienen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] E01 · Eigene Daten und Aktionen freigeben · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] E02 · Eigene Entscheidungslogik anschließen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] E03 · Anbieter und Drittsysteme verbinden · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] E04 · Abläufe über Ereignisse fortsetzen · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] K04 · Einen Vorlagenkatalog verwenden · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)
- [x] Gesamtabnahme P0.3 · [Nachweis](../../../docs/evidence/modular-commerce-p03.md)

## P1.1a · Deterministische Bedienbarkeit aus TaskSpec

Ein Modul veröffentlicht Ziel, Aktionen, Daten, Zustände und zulässige Fortsetzungen einmal als `TaskSpec`. Eine bislang unbekannte Kombination funktioniert ohne laufenden LLM-Aufruf im SDK, als eingebettete Web-Komponente (`I05`), in der Storefront, im Admin und für Agenten. Handarbeit überlebt erneute Generierung. Je Rolle gelten dieselben Rechte bis zum Server. Alle 18 Kern-Bedienwege (`D02`, `D03`, `D06`, `D07`, `D09`, `D13` × 3 Kanäle) erhalten reproduzierbare Belege.

- [ ] N07 · Aufgaben als öffentlichen Teil jedes Moduls anbieten
- [ ] G01 · Die Generierung vom Nutzerziel her planen
- [ ] G02 · Komponenten mit Verhalten ausstatten
- [ ] G03 · Daten und Aktionen an den Host binden
- [ ] G06 · Handarbeit und Agentenänderungen vereinen
- [ ] G07 · Sprachen und Bedienbarkeit systemweit verankern
- [ ] E05 · Pakete mit UI Beiträgen ausliefern
- [ ] H01 · Arbeitsansichten im Gespräch erzeugen
- [ ] H02 · Einen Auftrag unterbrechbar machen
- [ ] H03 · Aus einer Abfrage einen Arbeitsbereich machen
- [ ] H04 · Hostfähigkeiten zur Laufzeit berücksichtigen
- [ ] I03 · Echte Kaufbausteine im Editor anbieten
- [ ] I04 · Kaufweg und Nachbetreuung gestalten
- [ ] I05 · Eine Komponente in ein fremdes Projekt setzen
- [ ] J01 · Eine vollständige Admin Oberfläche ableiten
- [ ] J02 · Listen und Entscheidungen gestalten
- [ ] J03 · Formulare und Geschäftsaktionen generieren
- [ ] J04 · Einrichtung und laufenden Betrieb trennen
- [ ] J05 · Admin als eigenständige Oberfläche veröffentlichen
- [ ] Gesamtabnahme P1.1a

## P1.1b · Generative Marken- und Design-Qualität

Markenregeln, Seitenplanung, drei visuell differenzierte Gestaltungsrichtungen, automatische Qualitätsprüfung und visuelle Weiterbearbeitung im Editor arbeiten auf denselben `TaskSpec`-Bindungen wie `P1.1a`, ohne fachliche Entscheidungslogik in die Darstellung zu duplizieren.

- [ ] G04 · Eine überprüfbare Gestaltung ableiten
- [ ] G05 · Entwerfen, rendern, prüfen und korrigieren
- [ ] I01 · Seiten und Navigation zuerst planen
- [ ] I02 · Marken sichtbar differenzieren
- [ ] I06 · Seiten ausliefern und weiterentwickeln
- [ ] I07 · Gestaltungsprüfung als Funktion integrieren
- [ ] Gesamtabnahme P1.1b

## P1.2 · Autonome Entwicklung, Generalisierung und Übergabe

Ein Agent untersucht über öffentliche Werkzeuge ein leeres Projekt oder eine bestehende Anwendung, setzt die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) ohne Änderungen an Host oder Kern zusammen, prüft sie in einer isolierten Vorschau und übergibt genau den geprüften Stand. Ein zweites Team ändert und betreibt das Ergebnis ohne den ursprünglichen Agenten. Damit liegen alle 36 Bedienwege mit reproduzierbaren Belegen vor.

- [ ] F01 · Temporäre Projekte bereitstellen
- [ ] F02 · Eine eigene Entwicklerrolle schaffen
- [ ] F03 · Werkzeuge gezielt auffindbar machen
- [ ] F04 · Vorschau, Ausführung und Fortsetzung verbinden
- [ ] F05 · Einen Startbefehl ausliefern
- [ ] F06 · Vollständige Vorschau bereitstellen
- [ ] F07 · Projekt übernehmen und kontrolliert veröffentlichen
- [ ] F08 · Gemeinsame Entwickleroberfläche ausliefern
- [ ] N08 · Übertragbare Projekte unabhängig reproduzieren
- [ ] D04 · Buchung und Kapazität als Profil ausliefern
- [ ] D05 · Dienstleistung als Profil ausliefern
- [ ] D08 · Mitgliedschaft und Zugang als Profil ausliefern
- [ ] D10 · Geschäftskunden mit Vertrag als Profil ausliefern
- [ ] D11 · Verhandeltes Geschäft als Profil ausliefern
- [ ] D12 · Vermittlung und Marktplatz als Profil ausliefern
- [ ] K05 · Den gesamten Ablauf als Produkt liefern
- [ ] K06 · Vertrieb über Entwicklerwerkzeuge vorbereiten
- [ ] Gesamtabnahme P1.2

## Release · Betrieb, Skalierung und unabhängige Gesamtabnahme

Kapazitäts-Sharding, Lese-Skalierung und Wiederherstellung (`K01–K03`), alle sechs integrierten Architekturbeweise, alle 36 durchgängigen Bedienwege und unveränderte Schutzprüfungen liegen vor. Unabhängige Teams vergleichen vollständige Lösungen einschließlich Betrieb, Änderung und Übergabe. Die Einführung bleibt eine eigene Entscheidung. Zehnfache Produktivität ist eine zu prüfende Hypothese.

- [ ] K01 · Kapazität modular bereitstellen
- [ ] K02 · Lesewege und Hintergrundarbeit skalieren
- [ ] K03 · Betrieb und Wiederherstellung ermöglichen
- [ ] K07 · Gesamtsystem vor Spezialisierung abnehmen
- [ ] L01 · Öffentliche Einstiegspfade vergleichen
- [ ] L02 · Unbekannte Geschäftsmodelle prüfen
- [ ] L03 · Visuelle Qualität verbindlich machen
- [ ] L04 · Den gesamten Bedienablauf prüfen
- [ ] L05 · Störungen und Konkurrenz einspielen
- [ ] L06 · Echte Betriebsfreigabe entscheiden
- [ ] Gesamtabnahme Release

## Nachweise für die Bedienwege

- [ ] D02.agent
- [ ] D02.storefront
- [ ] D02.admin
- [ ] D03.agent
- [ ] D03.storefront
- [ ] D03.admin
- [ ] D04.agent
- [ ] D04.storefront
- [ ] D04.admin
- [ ] D05.agent
- [ ] D05.storefront
- [ ] D05.admin
- [ ] D06.agent
- [ ] D06.storefront
- [ ] D06.admin
- [ ] D07.agent
- [ ] D07.storefront
- [ ] D07.admin
- [ ] D08.agent
- [ ] D08.storefront
- [ ] D08.admin
- [ ] D09.agent
- [ ] D09.storefront
- [ ] D09.admin
- [ ] D10.agent
- [ ] D10.storefront
- [ ] D10.admin
- [ ] D11.agent
- [ ] D11.storefront
- [ ] D11.admin
- [ ] D12.agent
- [ ] D12.storefront
- [ ] D12.admin
- [ ] D13.agent
- [ ] D13.storefront
- [ ] D13.admin
