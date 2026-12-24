# ADR-005: Beziehungen zwischen den Teilen eines Angebots

Status: Entschieden für V5 (2026-12-23); der Eigentümer bestätigt sie mit der Übernahme von V5.
Betrifft: Business-Modelle mit mehreren Teilen, vom Veröffentlichen bis zur letzten Abrechnung.
Grundlage: [ADR-001](0001-atomic-economy-microkernel.md), [ADR-002](0002-reserved-authority-and-pinned-terms.md),
[ADR-004](0004-economic-time.md). Ersetzt Abschnitt 3 von [ADR-003](0003-due-work-and-shop-inputs.md).

## Kontext

Ein Angebot kann aus mehreren Modellen bestehen. ADR-003 nahm davon nur `depends_on` und `parallel` an. Ein Geschäft, das
eine Maschine verleiht und mit ihr Zugang, Einweisung und Abrechnung verkauft, braucht mehr: Der Zugang beginnt und endet mit
der Leihe, der Kunde wählt eines von zwei Extras, eine Prüfung kommt nur nach einem Schaden dazu, und ein Partner bekommt
seinen Anteil am bezahlten Geld.

## Entscheidung

### 1. Einmal beurteilen, überall lesen

- `relations::judge` ist die eine Stelle, die sagt, was der Server ausführt. Prüfung, Vorschau, Veröffentlichung und Import
  fragen dort. Eine Ablehnung hat einen Code, beide Namen und einen Satz.
- `relations::edges` liest nur. Was vor einer neuen Regel veröffentlicht wurde, wird weiter verkauft wie vereinbart.
- Widersprüche werden unabhängig von der Reihenfolge der Liste gefunden, auch über dritte Teile und über Startzeitpunkte.
- Ein Zeitraum eines Abo-Plans ist eine eigene Bestellung, die jeden Teil der ersten erneut verspricht und berechnet. Die
  Reihenfolge der Teile, eine Wahl und Anteile bedeuten darin dasselbe wie beim Kauf, also verlängert sich ein Angebot mit
  `depends_on`, `parallel`, `alternative` und `shared_settlement`. Bei `conditional`, `shared_resource`, `compensates_with` und
  `temporal_coupling` ist offen, was ein neuer Zeitraum wiederholt. Sie werden mit einem Plan abgelehnt (`renews`), ebenso ein
  bezahlter Teil ohne Plan (`renews_alone`) und ein Teil, der mehr verspricht als Ware, Zugang oder Leistung (`renews_kind`).
- Ein Angebot kann mit allen Arten Teil eines anderen sein. `Composition` liest beide als eine Liste: Die Teile des inneren
  heißen dort `<Angebot>:<Teil>`, seine Beziehungen gelten nur zwischen ihnen, und das äußere nennt das innere als Ganzes.
  Beurteilt, verkauft, beendet und geteilt wird nach dieser einen Liste. Ein inneres Angebot mit Auswahl steht nicht selbst zur
  Wahl und kommt nicht später (`choice_inside`), weil seine Käufer beim Kauf wählen.
- Eine Ablehnung nennt alle Gründe auf einmal (`400`, `reasons` mit `code`, `from`, `to` und Satz). Die Prüfung im Studio
  sagt zusätzlich, was folgt, ohne dass es jemand festgelegt hat (`implied`).

### 2. Was die Arten bedeuten

| Art | Bedeutung |
| --- | --- |
| `depends_on` | Jede Zeile des zweiten Teils wartet, bis jede Zeile des ersten erfüllt ist |
| `parallel` | Keiner wartet auf den anderen, auch nicht über dritte Teile |
| `alternative` | Der Käufer nimmt genau einen Teil der Gruppe; der andere kommt nie in den Vertrag |
| `conditional` | Der Teil ist beim Kauf nicht versprochen und kommt durch eine Tatsache dazu |
| `shared_resource` | Beide Teile nutzen dieselbe Buchung |
| `shared_settlement` | Die Teile werden als ein Betrag bezahlt; Partner erhalten ihren Anteil am bezahlten Geld |
| `compensates_with` | Was mit dem zweiten Teil geschieht, wenn der erste endet |
| `temporal_coupling` | Der zweite Teil beginnt oder endet in einem Abstand zum ersten |

### 3. Kanten und ein zusätzlicher Schritt

- Jede Reihenfolge ist eine Kante der Art `depends_on` zwischen Verpflichtungen. Eine eigene Kantenart gibt es nicht.
- Eine Leihe gilt erst als erfüllt, wenn sie abgeschlossen ist. Zählt ihr Beginn, bekommt sie eine zweite Verpflichtung
  `<Zeile>:hand_over` vom vorhandenen Typ `veyndo:rental:handover`. Kanten zu einem Teil erreichen auch sie, Kanten von
  einem Teil gehen nur von seinen Zeilen aus.
- Es gibt keine neue Tabelle, keinen neuen Verpflichtungstyp und kein neues Verb des Kernels.

### 4. Was gekauft wurde, hat ein eigenes Lock

- Bei einer Auswahl oder einem späteren Teil leitet die Bestellung aus dem veröffentlichten Lock eines ab, das nur die
  gekauften Teile enthält: Version `<Version>+parts.1.<16 Hex>`, `partsTaken` und `soldAs`. Der Digest geht über seinen
  eigenen Inhalt. Gleiche Auswahl ergibt dasselbe Lock. Die Beziehungen stehen nicht noch einmal darin; gelesen werden die
  der veröffentlichten Version, die `soldAs` nennt.
- Es ist der Beleg hinter einem Vertrag. Es wird nie gelistet und nie verkauft.

### 5. Folgen eines Ereignisses

- `parts::follow` vergleicht nach jeder neuen Tatsache, was geschehen ist, mit dem, was die Beziehungen verlangen. Jede
  Wirkung hat einen Schlüssel und geschieht in derselben Transaktion genau einmal.
- Bedingungen sind eine geschlossene Liste von Tatsachen: `started`, `returned`, `damaged`, `fulfilled`. Eine gespeicherte
  Regel wird abgelehnt, weil sie sich zwischen Kauf und Ereignis ändern kann.
- „Beginnen“ heißt bei einem Teil, der etwas verleiht, die Übergabe, sonst der Beginn seines Zugangs. „Enden“ heißt: Die
  geliehene Sache ist zurück, unbeschädigt oder beschädigt, oder der Teil wurde widerrufen. Ablaufende Tage und ein von Hand
  entzogenes Recht lösen nichts aus. `damaged` gilt, sobald eine geliehene Sache beschädigt ist; `started` und `returned`
  gelten, wenn alle es sind.
- Eine Bedingung an einen Teil, den der Käufer nicht genommen hat, tritt nie ein.
- Ein beendeter Teil wird erledigt, nicht storniert: Er bleibt im Vertrag als etwas, das geschehen ist.
- Ein späterer Teil gibt Zugang zu den Bedingungen der Angebotsversion, die die Bestellung nennt, mal der gekauften Menge.
- Ein Abstand zählt von dem Moment, an dem der Beginn festgehalten wurde; das vereinbarte Ende ist die späteste Rückgabe der
  geliehenen Zeilen. Ein ganzer Teil wird widerrufen, nie ein Stück davon, und die Vorschau nimmt denselben Weg wie die
  Ausführung und wird zurückgerollt.

### 6. Geld

- Bei der Rückgabe bewegt sich kein Geld. Bei einem Widerruf geht der Preis des widerrufenen Teils zurück, ebenso der eines
  Teils, der nie begonnen hat, und der eines Teils mit `cascade`. Was `terminate` beendet, nachdem es begonnen hat, bleibt
  bezahlt; deshalb gilt `terminate` nur für Zugang und Verbrauch.
- Anteile richten sich nach dem Geld, das wirklich bezahlt ist, nicht nach dem Preis. Jede Erstattung senkt sie im
  Verhältnis. Eine Auszahlung wartet, bis zugesagte Erstattungen gebucht sind. Die Anteile gelten für die ganze Gruppe, auch
  wenn die Beziehung, die sie nennt, einen nicht genommenen Teil nennt. Niemand teilt eine solche Bestellung von Hand.
- Eine Rechnung über Verbrauch gehört nicht zum Preis der Bestellung. Was für sie bezahlt oder erstattet wurde, wird je Beleg
  einmal im Kernel gebucht, höchstens bis zum Betrag der Rechnung. Ihre Anteile entstehen, wenn sie ganz bezahlt ist.
- Eine bezahlte Bestellung wird erst erstattet und dann storniert (`refundFirst`); das gilt auch für zusammengesetzte Angebote.

### 7. Zugang, sein Geld und sein Zeitraum

- **Weggelassene Schritte halten nichts auf.** Lassen beide Seiten einen Schritt mit einer Änderung weg, wartet niemand mehr auf
  ihn. Die Regel steht im Kernel (`advance_obligations`) und gilt für jede Kante. Zugang, dessen eigener Schritt weggelassen
  wird, wird zurückgenommen.
- **Jeder bezahlte Zeitraum eines Abos gibt seinen Zugang.** Die Bestellung einer Verlängerung verspricht ihn zu den Bedingungen
  der gekauften Angebotsversion. Er beginnt mit der Zahlung dieses Zeitraums und wird zurückgenommen, wenn sie ausbleibt. Wie
  lange er läuft, legt der Händler mit `days` fest.
- **Was eine volle Erstattung bewirkt, legt der Händler fest.** `afterFullRefund` in `accessTerms` sagt `stays` oder `ends`.
  Ein Kulanzbetrag und eine Rückabwicklung sehen im Geld gleich aus, deshalb kann der Server es nicht erraten. Schweigt ein
  Angebot, bleibt der Zugang wie bisher, und die Liste der Angebote zeigt das an. Ein verlorener Streitfall über den ganzen
  Betrag zählt wie eine Erstattung, einbehaltenes Geld noch nicht.

## Folgen

- **Bestand:** Kein vorhandener Digest ändert sich. Bestehende Verträge nennen keine der neuen Arten.
- **Ausrollen:** Der vorige Release kann ein Lock mit dem zusätzlichen Schritt nicht als Angebot lesen. Ein solches Modell
  wird erst veröffentlicht, wenn alle Server den neuen Release haben. Dasselbe gilt für ein Angebot mit `afterFullRefund`.
- **Weggelassene Schritte in Verträgen von früher:** Was hinter einem solchen Schritt wartet, öffnet sich mit der nächsten
  Tatsache oder Änderung dieses Vertrags.
- **Simulation:** Ein simuliertes Jahr spielt auch ein Angebot mit Auswahl oder späterem Teil. Der Plan nennt, wie viele von
  hundert Käufern welchen Teil nehmen; ein späterer Teil kommt wie im Betrieb durch die Tatsache, auf die er wartet.
- **Schaden:** Eine Schadensmeldung hält jetzt auch fest, dass die Sache zurück ist.

## Verworfen

- **Eine eigene Kantenart für den Beginn:** Zugang startet nur hinter `depends_on`; ein zweiter Name hätte ihn nie gestartet.
- **Alle Teile vereinbaren und die abgewählten stornieren:** Tarife, Fristen und Preise des anderen Teils stünden im Vertrag.
- **Bedingungen als gespeicherte Regel beim Kauf:** Sie kennt keinen späteren Schaden und kann sich ändern.
- **Anteile aus dem Preis:** Nach einer Erstattung bekäme der Partner mehr, als vereinbart ist.
- **Das Recht der ersten Bestellung verlängern:** Was ein Zeitraum gibt, hinge an einer Bestellung, die ihn nicht bezahlt. Eine
  Rückgabe oder ein Streitfall träfe dann den falschen Zeitraum.
- **Zugang endet immer mit einer vollen Erstattung:** Wer aus Kulanz erstattet, nähme dem Kunden, was er ihm lassen will.
- **Eigene Schritte für Rückgabe, Ende und Auszahlung:** Eine offene Auszahlung hielte die Bestellung offen.
