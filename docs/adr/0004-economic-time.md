# ADR-004: Die wirtschaftliche Zeit eines Shops

Status: Entschieden für V5 (2026-12-23); der Eigentümer bestätigt sie mit dem Merge von `feat/v5-unified-business`.
Betrifft: TWIN1 in Abschnitt 5.2 des [Masterplans](../plans/agent-commerce/MASTERPLAN.md).
Grundlage: [ADR-002](0002-reserved-authority-and-pinned-terms.md), [ADR-003](0003-due-work-and-shop-inputs.md).

## Kontext

Ein Händler will zwei Varianten eines Geschäfts vergleichen, bevor er eine davon anbietet. Dafür läuft jede Variante in
ihrer Sandbox durch ein Jahr, mit denselben Buchungen, Verträgen und Perioden wie im Betrieb. Ein Jahr in Minuten geht
nur, wenn die Sandbox eine eigene Zeit hat. Fristen, Reservierungen und Perioden müssen ihr folgen. Leases, Anmeldungen,
signierte Tickets und die Outbox dürfen es nicht: Die gemeinsamen Arbeiter verlassen sich auf sie.

## Versuch

Vier Träger der Zeit standen zur Wahl. Der Versuch lief gegen PostgreSQL 17.11 mit allen Migrationen dieses Stands.

**A. Eine eigene Funktion `now()` vorn im `search_path`.** Gescheitert. Die Sitzung stand auf dem 4. März 2031:

| Beobachtet | Ergebnis |
| --- | --- |
| geschriebenes `now()` | 2031-03-04 05:06:07 |
| `current_timestamp`, `current_date`, `statement_timestamp()` | 2026-12-23, also die echte Zeit |
| Vorgabe `expires_at` einer neuen Reservierung | 2026-12-24; sie gilt im selben Augenblick als beendet (`t`) |
| Lease des Laufs, eine Minute lang genommen | endet in 1532 Tagen und 2:55 Stunden |
| Ein anderer Arbeiter übernimmt den Lauf eines toten | nein (`f`), vier Jahre lang |
| Ereignis mit fünf Sekunden Abstand | wird in 1532 Tagen zugestellt |

Spaltenvorgaben und Schlüsselwörter sind an `pg_catalog` gebunden, Leases derselben Sitzung dagegen nicht mehr. Die
Zeit wird also genau dort falsch, wo sie richtig bleiben muss, und umgekehrt.

**B. Eine verschobene Systemuhr.** Nicht ausgeführt. Sie gilt für die ganze Datenbank: Tickets, Sitzungen und jeder
andere Mandant rückten mit.

**C. Gespeicherte Zeitpunkte verschieben.** Nur als Gegenprobe in Tests brauchbar. Im Betrieb schriebe das Geschichte um,
und die Historie des Kernels verbietet es.

**D. Eine ausdrückliche Funktion.** `public.economic_now()` liest die Uhr der Sandbox, sonst `now()`. In einer
Transaktion mit der Uhr auf dem 1. Januar 2031 endet eine Reservierung nach einem Tag dieser Uhr, der Lease nach einer
Minute echter Zeit. Eine Reservierung über 900 Sekunden gilt bei 899 Sekunden und bei 901 nicht mehr. Der Live-Shop
daneben und ein Arbeiter über alle Shops lesen `now()`.

Eine Einstellung der Sitzung ohne Tabelle (`SET veyndo.time`) schied aus: Fehlt sie auf einer Verbindung, gilt still die
echte Zeit, und die Datenbank kann einem Live-Shop nichts verweigern.

## Entscheidung

### 1. Eine Quelle für SQL und Rust

- SQL fragt `public.economic_now()`, Rust fragt `veyndo_core::economic_time`. Beide lesen dieselbe Zeile.
- Ihr folgen: Reservierungen, Fälligkeit und Überfälligkeit, Verträge, Bedingungen und Änderungen, Messwerte und
  Perioden, Zugangsrechte, Abonnements, Angebote und Anfragen, Steuerdatum, Lieferdaten, Aktionen, Budgets und die
  Zeitpunkte der Historie.
- Auf der echten Uhr bleiben: Leases, Anmeldungen, signierte Tickets, Mandate und Freigaben, Outbox und Flows,
  Zahlungsaufträge an Anbieter, Wechselkurse, die technische Lebensdauer eines Warenkorbs und `updated_at`.
- `scripts/economic_time.py` läuft mit der Strukturprüfung. Ein neuer direkter Aufruf der Systemuhr in wirtschaftlichem
  Code, in einer Vorgabe einer Werttabelle oder in einer Datenbankfunktion schlägt fehl, bis er mit Grund eingetragen ist.

### 2. Nur eine private Sandbox hat eine Uhr

- `sandbox_clocks` hält je Sandbox einen Zeitpunkt. Der Server lehnt einen Live-Shop ab, und ein Trigger lehnt ihn ab,
  gleich wer die Zeile schreibt. Eine geteilte Vorschau ist keine private Sandbox.
- Die Uhr steht, bis jemand sie stellt. So sieht jede Verbindung eines Schrittes denselben Augenblick, und derselbe
  Lauf ergibt dasselbe Ergebnis.
- Sie geht nur vor, und niemand nimmt sie weg. Sonst lägen Verträge in der Zukunft ihres Shops.

### 3. Der Lauf tut die Arbeit seiner Sandbox selbst

- Die gemeinsamen Arbeiter übergehen jeden Shop mit eigener Uhr (`keeps_own_time`): Perioden, Überfälligkeit, beendete
  Reservierungen, Abonnements und offene Kernel-Wirkungen. Auch die Anzeige des Rückstands zählt ihn nicht mit.
- Der Lauf stellt die Uhr und ruft dieselben Schritte für seinen Shop auf (`due::catch_up`). Es gibt keinen zweiten Weg.

## Folgen

- **Kosten:** PostgreSQL setzt `economic_now()` in die Anweisung ein. Für einen Live-Shop kostet ein Aufruf einen
  Vergleich, gemessen 65 Nanosekunden (eine Million Zeilen: 165 statt 99 Millisekunden). In einer Sandbox liest er die Uhr;
  Filter über viele Zeilen schreiben deshalb `(SELECT economic_now())` und lesen sie einmal.
- **Schema:** nur additiv (`core/0039` und je eine Migration mit Vorgaben in den Besitzern). Der vorige Release schreibt
  weiter `now()` und kennt keine Uhr.
- **Arbeit über alle Shops** hat keinen Mandanten und liest `now()`. Wer dort wirtschaftliche Zeit braucht, arbeitet im
  Mandanten des Shops oder fragt mit dessen Namen.
- **Anmeldungen und Freigaben** laufen in der Sandbox in echter Zeit ab, auch wenn dort ein Jahr vergangen ist.
