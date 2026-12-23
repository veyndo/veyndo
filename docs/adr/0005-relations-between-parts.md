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
- Ein Modell mit einer der sechs neuen Arten nimmt kein Produkt mit Abo-Plan auf: Eine Verlängerung würde jeden Teil erneut
  berechnen. Es kann auch nicht selbst Teil eines anderen Angebots sein, weil seine Regeln für den eigenen Kauf gelten.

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
  eigenen Inhalt. Gleiche Auswahl ergibt dasselbe Lock.
- Es ist der Beleg hinter einem Vertrag. Es wird nie gelistet und nie verkauft.

### 5. Folgen eines Ereignisses

- `parts::follow` vergleicht nach jeder neuen Tatsache, was geschehen ist, mit dem, was die Beziehungen verlangen. Jede
  Wirkung hat einen Schlüssel und geschieht in derselben Transaktion genau einmal.
- Bedingungen sind eine geschlossene Liste von Tatsachen: `started`, `returned`, `damaged`, `fulfilled`. Eine gespeicherte
  Regel wird abgelehnt, weil sie sich zwischen Kauf und Ereignis ändern kann.
- „Enden“ heißt: Die geliehene Sache ist zurück, unbeschädigt oder beschädigt, oder der Teil wurde widerrufen. Ablaufende
  Tage und ein von Hand entzogenes Recht lösen nichts aus.
- Ein beendeter Teil wird erledigt, nicht storniert. Eine stornierte Verpflichtung würde alles blockieren, was auf sie wartet.

### 6. Geld

- Bei der Rückgabe bewegt sich kein Geld. Bei einem Widerruf geht der Preis des widerrufenen Teils zurück, ebenso der eines
  Teils, der nie begonnen hat, und der eines Teils mit `cascade`. Was `terminate` beendet, nachdem es begonnen hat, bleibt
  bezahlt; deshalb gilt `terminate` nur für Zugang und Verbrauch.
- Anteile richten sich nach dem Geld, das wirklich bezahlt ist, nicht nach dem Preis. Jede Erstattung senkt sie im
  Verhältnis. Eine Auszahlung wartet, bis zugesagte Erstattungen gebucht sind.

## Folgen

- **Bestand:** Kein vorhandener Digest ändert sich. Bestehende Verträge nennen keine der neuen Arten.
- **Ausrollen:** Der vorige Release kann ein Lock mit dem zusätzlichen Schritt nicht als Angebot lesen. Ein solches Modell
  wird erst veröffentlicht, wenn alle Server den neuen Release haben.
- **Schaden:** Eine Schadensmeldung hält jetzt auch fest, dass die Sache zurück ist.

## Verworfen

- **Eine eigene Kantenart für den Beginn:** Zugang startet nur hinter `depends_on`; ein zweiter Name hätte ihn nie gestartet.
- **Alle Teile vereinbaren und die abgewählten stornieren:** Tarife, Fristen und Preise des anderen Teils stünden im Vertrag.
- **Bedingungen als gespeicherte Regel beim Kauf:** Sie kennt keinen späteren Schaden und kann sich ändern.
- **Anteile aus dem Preis:** Nach einer Erstattung bekäme der Partner mehr, als vereinbart ist.
- **Eigene Schritte für Rückgabe, Ende und Auszahlung:** Eine offene Auszahlung hielte die Bestellung offen.
