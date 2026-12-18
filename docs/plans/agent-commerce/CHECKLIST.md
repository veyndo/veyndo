# Veyndo · Architektur und Abnahme

[Masterplan](MASTERPLAN.md) · [Prüfprotokoll](../../evidence/architecture-v2/README.md)

**0 von 11 Paketen abgenommen** · Produktionsfreigabe offen

Einzelprüfungen zählen erst mit unabhängiger Gesamtabnahme für das jeweilige Paket.

## P00 · Abnahme korrigieren, Baseline einfrieren

- [Freigabe prüft Build, Projekt, Ablaufzeit und elf getrennte Nachweise. Fehlende Belege liefern Gründe.](../../../scripts/testing/test_release_evidence.py)
- [Startzeit und Bestellabschluss des Ausgangsstands gemessen](../../../docs/evidence/architecture-v2/f78ede2e.json)
- [Je 20 physische Bestellungen einschließlich Wiederholung auf dem alten und dem neuen Stand gemessen](../../../docs/evidence/architecture-v2/README.md)
- [Die CLI vergleicht den aktiven Mandanten mit Commit und Projekt. Der Prüfer liest elf Rohprotokolle und das festgelegte Manifest vor und nach dem Abruf. Offene Verpflichtungen und möglicher Versionswechsel sind getrennt ausgewiesen.](../../../scripts/testing/test_release_evidence.py)
- [Je 20 Starts von drei separat gebauten Programmen mit null, einer und zwei Funktionen gemessen. Modulauswahl und Paket vor und nach jedem Messblock geprüft](../../../scripts/testing/project_footprint.py)
- [ ] Unabhängigen Lauf mit echten Rohprotokollen, extern bestätigter Prüfsumme und passendem Zielsystem nachweisen. L02–L04 bleiben offen.

## P01 · Modulvertrag, echte Installation und deterministischer Host

- [Fremder Rust-Anbieter mit zwei Instanzen, WIT-Ausführung und Zurückweisung eines manipulierten Locks](../../../scripts/testing/host_process.py)
- [Der Projektbau prüft die vom Host aufgelöste Lockdatei, das Programm und alle UI-Dateien. Der Empfänger kann das Paket vor dem Start mit einer separat übermittelten Prüfsumme abgleichen](../../../scripts/testing/project_build.py)
- [ ] Alle zustandsbehafteten Fachdienste auch aus dem Server-Build entfernen können. Externe Anbieter über den geprüften Preisadapter hinaus isolieren.

## P02 · Daten-Ownership, Migrationen, lokale und externe Transaktionsgrenzen

- [Installation, Schemaerweiterung, Rollen und aktive Worker folgen der Projektauswahl](../../../scripts/testing/module_isolation.py)
- [Elf Warenkörbe und Vereinbarungen ohne Marketing. Verbrauchsabrechnung ohne Checkout.](../../../scripts/testing/architecture_counterexamples.py)
- [Im Minimalshop einen physischen Artikel anlegen, bestellen und die Bestellung mit demselben Schlüssel wiederholen](../../../scripts/testing/architecture_counterexamples.py)
- [ ] 49 lesende und acht schreibende Fremdtabellenzugriffe über geprüfte Ports führen oder ablösen. Beschaffung und Freigabe in der B2B-Auswahl ergänzen.

## P03 · Modellcompiler und immutable Offer-to-Agreement-Pipeline

- [Vertrag und Beleg sind an Käufer, Modell, Version, Bedingungen und Angebotsannahme gebunden. Der gemischte Kauf schreibt alle vier Datensätze in einer Transaktion.](../../../scripts/modular_commerce_p03.py)
- [In sieben Minimalprojekten nach Modellwechsel und Prozessneustart den ursprünglichen Vertrag weiter bedienen und den Beleg ohne Doppelbuchung wiederholen](../../../scripts/testing/profile_lifecycles.py)
- [Versionierte Modelle lokal kombinieren, dieselbe Definition mit eigenen Parametern mehrfach einsetzen und das Ergebnis rekursiv weiterverwenden. Der Server prüft den Entwurf beim ausdrücklichen Speichern](../../../scripts/cli_client.py)
- [ ] Sofort fällige Zusatzbeträge in gemischten Angeboten bis zur Provider-Abrechnung führen. Langfristige Weiterbedienung eingefrorener Verträge über Upgrades prüfen.

## P04 · Typisierte Operationen, Tasks, dynamische Beiträge, SDK

- [29 Aktionen aus Moduldateien auflösen, autorisieren und ausführen. Fehlerhafte Eingaben, fremde Käufer und veraltete Bestätigungen abweisen.](../../../scripts/testing/task_bindings.py)
- [Die CLI zeigt Modul, Instanz und Zustand an und führt die ausgewählte Aktion über das Rust-SDK aus. Nur ein erfolgreicher Aufruf mit Folgezustand zählt als Abschluss.](../../../docs/evidence/architecture-v2/README.md)
- [ ] 36 vollständige Endabläufe mit fachlich verschiedenen Ergebnissen und 20 SDK- und Releasewechseln prüfen.

## P05 · Komplette wirtschaftliche Lifecycle-Module und Modellbibliothek

- [Reservierungen an Käufer, Zeit, Menge und Ressource binden. Abgelaufene Plätze ohne Worker freigeben.](../../../scripts/testing/recovery_and_release.py)
- [Abgeschlossene Nutzungsperioden gegen nachträgliche Ereignisse und Tarifänderungen schützen](../../../scripts/testing/architecture_counterexamples.py)
- [ ] Mindestens 24 echte Modellpakete und vier unabhängige Kombinationen inklusive Folgeabrechnung, Storno und Rückabwicklung durchspielen.

## P06 · Generative Experience-Plattform, zwei Renderer, echte Releases

- [Drei React-Varianten als freigegebene Revisionen ausliefern und bei Modellwechsel sperren. Beleg in Storefront und Embed wieder aufrufen.](../../../scripts/modular_commerce_surfaces_and_release.py)
- [ ] Freie Generierung aus Briefings in isolierten Builds. Neun Varianten, fünf Bildschirmbreiten, vollständige Barrierefreiheitsprüfung und Blindvergleich.

## P07 · Vollständiger Agent-Lifecycle, Dev UX und Handover

- [Erreichbare Modellversionen signieren und vor Import neu kompilieren. Bearbeitbare Anwendung zwischen zwei Mandanten derselben Installation übertragen.](../../../scripts/modular_commerce_surfaces_and_release.py)
- [ ] Abbruch und Wiederanlauf in jeder Phase, Übernahme mit fremdem Vertrauensanker und unabhängiger Nachweis der Build-Herkunft.

## P08 · Kontinuierliche Verbesserung, Experimente und echte Daten

- [Einwilligung, Stichprobenverhältnis, Zahlungen und Rückerstattungen vor automatischer Übernahme erneut prüfen](../../../scripts/cognitive_experiments.py)
- [ ] Vorab definierte Ziele und autorisierte Änderungen an realen Daten mit ausreichender Stichprobe, Rücknahme und Kostenmessung prüfen.

## P09 · Produktion, Sicherheit, Skalierung und Betrieb

- [Kaltes PostgreSQL-Backup in frischer Datenbank einspielen und dieselbe Annahme ohne zweite Vereinbarung wiederholen](../../../scripts/testing/recovery_and_release.py)
- [ ] Verbindungsabbrüche unter Last klären, Failover und Wiederanlauf testen. Dienstleister in ihren Sandboxes und anschließend mit expliziter Pilotfreigabe prüfen.

## P10 · Unabhängige Plattformabnahme und Marktreife

- [ ] Bewertung und Manipulationsprüfungen stehen bereit. Unabhängige Ergebnisse für 30 unbekannte Briefings in je drei Agentenumgebungen pro Variante, Blindvergleich und 10–20 genehmigte Pilotanwendungen fehlen.

## Historische Abnahme

Der frühere Bericht bleibt nachvollziehbar. Seine Freigabe und die 36 Aufgabenpläne gelten nur für den alten Umfang.

Früherer Stand · 100 Arbeitspakete, 6 Berichte und 36 Aufgabenpläne. Die Prüfpunkte L02, L03 und L04 sowie die Freigabe wurden wieder geöffnet.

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
- [ ] L02 · Unbekannte Geschäftsmodelle prüfen · [Früherer Bericht](../../../docs/evidence/modular-commerce-release.md)
- [ ] L03 · Visuelle Qualität verbindlich machen · [Früherer Bericht](../../../docs/evidence/modular-commerce-release.md)
- [ ] L04 · Den gesamten Bedienablauf prüfen · [Früherer Bericht](../../../docs/evidence/modular-commerce-release.md)
- [x] L05 · Störungen und Konkurrenz einspielen · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [x] L06 · Echte Betriebsfreigabe entscheiden · [Nachweis](../../../docs/evidence/modular-commerce-release.md)
- [ ] Gesamtabnahme Release · [Früherer Bericht](../../../docs/evidence/modular-commerce-release.md)

## Historische Aufgabenpläne je Kanal

- D02.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D02.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D02.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D03.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D03.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D03.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D04.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D04.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D04.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D05.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D05.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D05.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D06.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D06.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D06.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D07.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D07.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D07.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D08.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D08.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D08.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D09.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D09.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D09.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D10.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D10.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D10.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D11.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D11.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D11.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D12.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D12.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D12.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p12.md)
- D13.agent · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D13.storefront · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
- D13.admin · [Aufgabenplan](../../../docs/evidence/modular-commerce-p11a.md)
