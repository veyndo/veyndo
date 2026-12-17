# Veyndo · Business Models as Software

[Gesamtplan](README.md) · [Umbauplan](UMBAUPLAN.md) · [Prüfbelege](progress.json)

**100 von 100 Paketen** · 6 von 6 Architekturbeweisen abgenommen · 36 von 36 Bedienwegen geprüft · Freigabe belegt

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

- [x] N07 · Aufgaben als öffentlichen Teil jedes Moduls anbieten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] G01 · Die Generierung vom Nutzerziel her planen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] G02 · Komponenten mit Verhalten ausstatten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] G03 · Daten und Aktionen an den Host binden · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] G06 · Handarbeit und Agentenänderungen vereinen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] G07 · Sprachen und Bedienbarkeit systemweit verankern · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] E05 · Pakete mit UI Beiträgen ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] H01 · Arbeitsansichten im Gespräch erzeugen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] H02 · Einen Auftrag unterbrechbar machen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] H03 · Aus einer Abfrage einen Arbeitsbereich machen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] H04 · Hostfähigkeiten zur Laufzeit berücksichtigen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] I03 · Echte Kaufbausteine im Editor anbieten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] I04 · Kaufweg und Nachbetreuung gestalten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] I05 · Eine Komponente in ein fremdes Projekt setzen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] J01 · Eine vollständige Admin Oberfläche ableiten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] J02 · Listen und Entscheidungen gestalten · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] J03 · Formulare und Geschäftsaktionen generieren · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] J04 · Einrichtung und laufenden Betrieb trennen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] J05 · Admin als eigenständige Oberfläche veröffentlichen · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] Gesamtabnahme P1.1a · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)

## P1.1b · Generative Marken- und Design-Qualität

Markenregeln, Seitenplanung, drei visuell differenzierte Gestaltungsrichtungen, automatische Qualitätsprüfung und visuelle Weiterbearbeitung im Editor arbeiten auf denselben `TaskSpec`-Bindungen wie `P1.1a`, ohne fachliche Entscheidungslogik in die Darstellung zu duplizieren.

- [x] G04 · Eine überprüfbare Gestaltung ableiten · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] G05 · Entwerfen, rendern, prüfen und korrigieren · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] I01 · Seiten und Navigation zuerst planen · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] I02 · Marken sichtbar differenzieren · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] I06 · Seiten ausliefern und weiterentwickeln · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] I07 · Gestaltungsprüfung als Funktion integrieren · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)
- [x] Gesamtabnahme P1.1b · [Nachweis](../../../docs/evidence/modular-commerce-p11b.md)

## P1.2 · Autonome Entwicklung, Generalisierung und Übergabe

Ein Agent untersucht über öffentliche Werkzeuge ein leeres Projekt oder eine bestehende Anwendung, setzt die sechs abgeleiteten Modellfamilien (`D04`, `D05`, `D08`, `D10`, `D11`, `D12`) ohne Änderungen an Host oder Kern zusammen, prüft sie in einer isolierten Vorschau und übergibt genau den geprüften Stand. Ein zweites Team ändert und betreibt das Ergebnis ohne den ursprünglichen Agenten. Damit liegen alle 36 Bedienwege mit reproduzierbaren Belegen vor.

- [x] F01 · Temporäre Projekte bereitstellen · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F02 · Eine eigene Entwicklerrolle schaffen · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F03 · Werkzeuge gezielt auffindbar machen · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F04 · Vorschau, Ausführung und Fortsetzung verbinden · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F05 · Einen Startbefehl ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F06 · Vollständige Vorschau bereitstellen · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F07 · Projekt übernehmen und kontrolliert veröffentlichen · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] F08 · Gemeinsame Entwickleroberfläche ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] N08 · Übertragbare Projekte unabhängig reproduzieren · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D04 · Buchung und Kapazität als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D05 · Dienstleistung als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D08 · Mitgliedschaft und Zugang als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D10 · Geschäftskunden mit Vertrag als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D11 · Verhandeltes Geschäft als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D12 · Vermittlung und Marktplatz als Profil ausliefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] K05 · Den gesamten Ablauf als Produkt liefern · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] K06 · Vertrieb über Entwicklerwerkzeuge vorbereiten · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] Gesamtabnahme P1.2 · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)

## Release · Betrieb, Skalierung und unabhängige Gesamtabnahme

Kapazitäts-Sharding, Lese-Skalierung und Wiederherstellung (`K01–K03`), alle sechs integrierten Architekturbeweise, alle 36 durchgängigen Bedienwege und unveränderte Schutzprüfungen liegen vor. Unabhängige Teams vergleichen vollständige Lösungen einschließlich Betrieb, Änderung und Übergabe. Die Einführung bleibt eine eigene Entscheidung. Zehnfache Produktivität ist eine zu prüfende Hypothese.

- [x] K01 · Kapazität modular bereitstellen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] K02 · Lesewege und Hintergrundarbeit skalieren · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] K03 · Betrieb und Wiederherstellung ermöglichen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] K07 · Gesamtsystem vor Spezialisierung abnehmen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L01 · Öffentliche Einstiegspfade vergleichen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L02 · Unbekannte Geschäftsmodelle prüfen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L03 · Visuelle Qualität verbindlich machen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L04 · Den gesamten Bedienablauf prüfen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L05 · Störungen und Konkurrenz einspielen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L06 · Echte Betriebsfreigabe entscheiden · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] Gesamtabnahme Release · [Nachweis](../../../docs/evidence/modular-commerce-release.md)

## Nachweise für die Bedienwege

- [x] D02.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D02.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D02.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D03.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D03.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D03.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D04.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D04.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D04.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D05.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D05.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D05.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D06.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D06.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D06.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D07.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D07.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D07.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D08.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D08.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D08.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D09.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D09.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D09.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D10.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D10.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D10.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D11.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D11.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D11.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D12.agent · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D12.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D12.admin · [Nachweis](../../../docs/evidence/modular-commerce-p12.md)
- [x] D13.agent · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D13.storefront · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
- [x] D13.admin · [Nachweis](../../../docs/evidence/modular-commerce-p11a.md)
