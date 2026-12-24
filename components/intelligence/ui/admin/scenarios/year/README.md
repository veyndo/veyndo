# Simulated years

The part of the simulator in which an offer of the selected private sandbox runs
through up to a year of the sandbox's own time. `YearSimulator` starts, follows
and stops a run; `YearForm` holds its settings; `YearReport` shows the result.

- The result keeps two parts apart. The calculated figures are counted by the
  server from bookings; each opens the records behind it (`YearEvidence`). The
  assumption sheet (`AssumptionSheet`) holds what a person claims about
  customers, with low, high and source. Neither is mixed into the other.
- An offer with a choice or a later part shows it in `OfferFacts`, asks in
  `ChoiceShares` how many of 100 buyers take each part, and gets a column per part
  in `PartFigures`. `year-offer.ts` reads what an offer lends, meters and sells.
- No text calls a result a forecast, prediction or prognosis in any language. A
  unit test reads the whole vocabulary for such words.
- `YearComparison` lays two finished years beside each other: how the sandboxes
  are set up, what was assumed and what the shops did.
- `SandboxClock` shows the clock of the sandbox and sets it forward. The first
  time takes a confirmation, because the sandbox never returns to the real time.
- `year-i18n.ts` has a word for every figure, assumption, unit, source, outcome
  and reason in EN, DE, FR and ES. A unit test reads the server's own names and
  fails when one has no word. Days are shown in UTC, as the sandbox counts them.
- `year-types.ts` holds what the server answers; `year-format.ts` writes amounts, days
  and moments.
- The server decides about rights, bounds and the earliest day. The form only
  spares a person a request that would be refused.
