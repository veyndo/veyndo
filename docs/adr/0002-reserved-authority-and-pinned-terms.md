# ADR-002: Reservierte Befugnisse und festgeschriebene Bedingungen

Status: Entschieden für V5 (2026-12-22); der Eigentümer bestätigt sie mit dem Merge von `feat/v5-unified-business`.
Betrifft: `P0_KERNEL_WRITE_AUTHORITY_A1`, Zeilen *Bedingungen* und *Befugnisse* in Abschnitt 5 des
[Masterplans](../plans/agent-commerce/MASTERPLAN.md). Grundlage: [ADR-001](0001-atomic-economy-microkernel.md).

## Kontext

Die 7 Atome und die 14 EIS-Verben tragen bereits Felder für Budget, Freigabe, Vertragsänderung und Bewertung.
Ihre Regeln waren aber nur je Anfrage formuliert, nicht über den Verlauf eines Vertrags. Ein Budget braucht eine
Summe, eine Freigabe einen Verbrauch, eine Änderung zwei Parteien und ein Vertrag seine eigenen Bedingungen.
Die Atome und Verben bleiben dieselben; diese ADR legt fest, was sie im Verlauf garantieren.

## Entscheidung

### 1. Ein Budget wird mit der Handlung reserviert

- Jede Handlung, die Geld bindet, schreibt in **derselben Transaktion** eine Zeile in `kernel_mandate_spend`:
  Mandat, Verb, Bezug (der Idempotenzschlüssel des Befehls), Einheit, Betrag. Die Mandatszeile ist dabei gesperrt.
- `kernel_mandates.spent_minor` ist die Summe dieser Zeilen und wird nur zusammen mit ihnen geändert. Ein
  gespeichertes Mandat nimmt nie einen Verbrauch aus der Anfrage an, und Speichern setzt ihn nicht zurück.
- Eine Wiederholung mit demselben Schlüssel reserviert nichts Zweites. Eine abgelehnte Handlung reserviert nichts.
- Ein Budget wird nicht von selbst wieder frei, auch nicht durch Storno oder Rückzahlung. Wer mehr erlauben will,
  hebt die Grenze ausdrücklich an. So kann niemand durch Bestellen und Stornieren über die Grenze kommen.
- **Ergänzung (2026-12-23, Vorschlag mit Migration `0046`, vom Eigentümer noch zu bestätigen):** Zwei Mandate begrenzen,
  was jemand im Shop einkauft: das Limit eines persönlichen Agenten und das Budget einer Einkaufseinheit. Sie haben eine
  Periode (`budget_period`) und keine gespeicherte Summe; `kernel_mandate_bound` zählt die Zeilen der laufenden Periode.
  Eine Bestellung, die storniert wird, deren Zahlungsfrist abläuft oder die ganz widerrufen wird, gibt ihren Betrag
  genau einmal zurück, als eigene Zeile (`returns_id`) und in der Periode, in der sie gezählt hat. Eine Erstattung oder
  Teilrückgabe gibt nichts zurück. Der Grund des Verbots trifft hier nicht zu: Eine stornierte Bestellung bindet kein
  Geld, und der Betrag aller gleichzeitig offenen Bestellungen bleibt unter der Grenze. Für alle anderen Mandate gilt der
  Satz davor unverändert.
- Ein Mandat mit `delegated_from` ist nie stärker als sein Ursprung: Der Betrag zählt auf jeder Stufe, und ein
  widerrufener, abgelaufener oder fehlender Ursprung sperrt auch das abgeleitete Mandat.

### 2. Eine Freigabe gilt einmal, für genau eine Handlung, von einer anderen Person

- Der **Server** berechnet, was freigegeben wird: Mandant, Mandat, Verb, Gegenstand (Angebot, Änderung, Wirkung),
  Betrag und Einheit. Eine abgelehnte Handlung nennt diesen Digest, damit ein Mensch ihn prüfen und freigeben kann.
- Eine Freigabe ist eine Zeile in `kernel_mandate_approvals` mit Freigebendem, Ablauf und Verbrauch. Sie wird in der
  Transaktion der Handlung verbraucht; eine zweite Verwendung wird abgelehnt. Nur die Wiederholung derselben
  Handlung mit demselben Schlüssel liefert das frühere Ergebnis.
- Der Freigebende ist nicht der Inhaber des Mandats und handelt nicht unter einem Mandat, das von ihm abgeleitet ist.
- Frühere freie Texte in `scope.approvals` gelten nicht mehr. Sie waren an keine Handlung gebunden.

### 3. Eine Vertragsänderung braucht die andere Partei

- Vorschlagen und annehmen darf nur, wer Partei des Vertrags ist. Annehmen darf nur eine andere Partei als die
  vorschlagende; ein Händlerkonto handelt für die Verkäuferseite.
- Angenommen wird genau das Gespeicherte: Die Annahme nennt den Digest des Vorschlags, und der Kernel wendet die
  gespeicherte Änderung an, nie eine mitgeschickte. Ein nicht lesbarer Vorschlag wird abgelehnt, nicht als leere
  Änderung angenommen.
- Bindet die Änderung Geld, gelten Budget und Freigabe wie beim Abschluss.

### 4. Der Vertrag trägt seine Bedingungen

- `kernel_agreements.terms` hält beim Abschluss unveränderlich fest: Modell mit Version und Sperrdigest, je Position
  Betrag oder Tarif, die Preisregel mit Name, Version und Digest, Währung mit Nachkommastellen, Steuerbasis und die
  Fälligkeitsregel. Eine Verpflichtung hat eine Fälligkeit (`due_at`).
- Ein Periodenabschluss nennt nur Vertrag und Periode. Einen Tarif in der Anfrage lehnt der Kernel ab.
- Bedingungen ändern sich nur durch eine angenommene Änderung (Abschnitt 3) und nur für Perioden, die danach beginnen.
- Verträge von vor dieser Änderung haben keine Bedingungen. Sie bleiben lesbar und erfüllbar; ihr nächster
  Periodenabschluss braucht einmalig eine angenommene Änderung, die den Tarif festschreibt.

### 5. Preiscode gehört einem Shop

- Eine Preisregel wird mit Shop, Name, Version **und** Digest geladen und gesucht. Nur mitgelieferte native Regeln
  gelten für alle Shops, und ein Shop kann ihren Namen nicht belegen.
- Der Digest im Vertrag entscheidet. Fehlt der Code zu diesem Digest, schlägt der Abschluss sichtbar fehl; der
  Kernel rechnet nie ersatzweise mit einer anderen Regel.
- Der Checkout übergibt der Preisregel die Uhrzeit des Servers und die Steuer des Warenkorbs, keine festen Werte.

## Folgen

- **Schema:** neue Tabellen und Spalten nur additiv (`core/0026` Bedingungen, `core/0027` Befugnisse), mit
  erzwungener Mandantentrennung und ohne Zugriff auf Löschen oder Ändern der Verbrauchszeilen für die
  Laufzeitrolle. Der vorige Release kann während des Ausrollens weiter schreiben; seine Zeilen zählen nicht
  rückwirkend als Verbrauch.
- **Historie:** Verbrauch, Freigabe und Annahme erscheinen in `kernel_state_events` und lassen sich daraus
  wiederherstellen. Die Zeilen enthalten Verweise, keine Namen.
- **Clients:** `approvalDigest` ist künftig der vom Server genannte Wert. `tariff` beim Periodenabschluss entfällt.
- **Beweis:** Die Gegenproben aus Abschnitt 5 des Masterplans laufen gegen echtes PostgreSQL. Die Regeln *Budget
  reicht* und *Freigabe unverbraucht* kommen als Lean-Aussagen zu den vorhandenen Kernel-Beweisen.

## Verworfen

- **Verbrauch aus dem Ledger berechnen:** Nicht jede gebundene Handlung bucht sofort, und eine Summe ohne gesperrte
  Zeile lässt zwei parallele Handlungen durch.
- **Budget bei Storno freigeben:** macht die Grenze umgehbar und braucht eine Zuordnung von Teilstornos.
- **Tarif beim Periodenabschluss mitschicken und nur prüfen:** Der Aufrufer bliebe Quelle der Bedingungen.
