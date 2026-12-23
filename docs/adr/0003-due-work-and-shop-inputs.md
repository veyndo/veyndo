# ADR-003: Fälliges, Ereignisse aus Verträgen und Eingaben eines Shops

Status: Entschieden für V5 (2026-12-22); der Eigentümer bestätigt sie mit dem Merge von `feat/v5-unified-business`.
Betrifft: ADM3 in den Abschnitten 4 und 5.1 des [Masterplans](../plans/agent-commerce/MASTERPLAN.md).
Grundlage: [ADR-001](0001-atomic-economy-microkernel.md), [ADR-002](0002-reserved-authority-and-pinned-terms.md).

## Kontext

Verträge kennen Fälligkeiten und Tarife. Es fehlten der Zeitpunkt, zu dem der Shop von selbst handelt, die Nachricht
darüber an Flows und Apps, und eine Form, in der ein Flow ohne Adressen und Kennungen eines anderen Shops auskommt.

## Entscheidung

### 1. Der Abrechnungszeitraum gehört zu den Bedingungen

- `terms.billing` hält Intervall und Nachlauf fest. Perioden folgen dem Kalender in UTC. Ein vereinbartes Intervall
  bleibt, weil Tarife je Periode gelten; eine angenommene Änderung kann einem Vertrag nur sein erstes geben.
- `kernel_billing_schedule` ist ein Plan, keine Tatsache: je Vertrag die nächste offene Periode. Abschluss, Buchung und
  Plan der Folgeperiode sind eine Transaktion. Wer eine Periode sperrt, schließt sie; der andere Arbeiter geht weiter.
- Shops wechseln sich mit je einem begrenzten Schritt ab. Ein Fehlschlag betrifft einen Vertrag und wird mit
  wachsendem Abstand wiederholt; Rückstand, Alter und Grund sind sichtbar.
- Der Arbeiter handelt für den Shop. Die Historie nennt `shop:worker`; niemand sonst kann diesen Namen tragen.
- Mit einem Intervall gelten nur Perioden dieser Länge, die der Shop noch abrechnet. Sonst läge Verbrauch in einer
  Periode, die niemand schließt.
- Eine Grundgebühr fällt an, solange die Verbrauchszeile an der Reihe und nicht beendet ist. Eine stornierte Bestellung
  schuldet für den Zeitraum der Stornierung nur gemessenen Verbrauch.
- Wer mehrere Sperren braucht, nimmt erst alle Abonnements eines Vertrags in fester Reihenfolge, dann den Vertrag.

### 2. Die Historie meldet, was geschehen ist

- Ein Trigger auf `kernel_state_events` schreibt die typisierten Ereignisse in die Outbox. Durch diese eine Stelle geht
  jede Änderung, egal wer sie macht, und beides steht in einer Transaktion.
- Ein Ereignis nennt Vertrag, Bestellung und Verpflichtung, keine Person und keinen Betrag, der nicht im Vertrag steht.
- `veyndo.kernel_events = off` gilt nur für Transaktionen, die eine vergangene Historie anlegen oder einspielen.

### 3. Beziehungen zwischen Teilen sind Kanten

Ersetzt durch [ADR-005](0005-relations-between-parts.md). Bis dahin galt:

- Der Server nimmt nur Beziehungen an, die er ausführt: `depends_on` wird zu Kanten zwischen den Verpflichtungen,
  `parallel` ist eine geprüfte Aussage. Jede andere Art wird mit Namen abgelehnt.
- Sie liegen im Modell, und der geprüfte Digest deckt sie ab.

### 4. Ein Flow nennt Werte eines Shops beim Namen

- `input:<Art>:<Name>` steht an der Stelle des Werts; `automation_inputs` hält ihn je Shop. Speichern benennt, was
  noch wörtlich dasteht. Gespeichertes ändert sich nie von selbst.
- Fehlt ein Wert, läuft der Flow nicht, auch nicht sein erster Schritt, und nennt den Namen. Aktionen, Steuern und
  Einstellungen entscheiden im Warenkorb und dürfen deshalb nur Eingaben mit Wert benutzen, über eine Regel.
- Ein Wert, den ein Flow benutzt, ist Teil dieses Flows: Wer ihn ändert, braucht dessen Rechte.
- Der Auftrag eines Flows trägt die eingesetzten Werte, wie er auch die übrigen Fakten einfriert.

## Folgen

- **Schema:** nur additiv (`core/0029`, `marketing/0029`, `studio/0029`). Während des Ausrollens liest der vorige
  Release einen Namen als Wert: Eine neu gespeicherte Bedingung trifft dort nicht zu, bis er abgelöst ist.
- **Bestand:** Offene Verpflichtungen, deren Fälligkeit schon vorbei ist, werden nach dem Ausrollen einmal als
  überfällig gemeldet. Verträge ohne Intervall schließt weiter der Händler.
- **Datenschutz:** Die Löschung einer Person nimmt ihre Adresse aus allen Eingaben und deren Historie.

## Verworfen

- **Ereignisse in jeder aufrufenden Funktion schreiben:** Jeder neue Weg könnte sie vergessen.
- **Ein eigener Planer oder eine eigene Warteschlange:** Der vorhandene Arbeiter und PostgreSQL reichen.
- **Werte beim Übertragen eines Flows ersetzen:** Fremde Adressen wären bis dahin im anderen Shop, und niemand sähe,
  welche Stelle gemeint ist.
- **Alle gespeicherten Flows umschreiben:** Eine Änderung ohne Auftrag des Händlers ließe sich nicht prüfen.
