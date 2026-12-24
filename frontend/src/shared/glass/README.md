# shared/glass

Interface components for any business model, over the 14 universal EIS v1 verbs:

- `ControlledWorkspaceRenderer.tsx`: deterministic, LLM-free operator surface rendering any model's `ActionSpace`, Obligation DAG, conserved multi-unit Ledger, and Mandate approvals.
- `PatternSurfaceRenderer.tsx`: lays out the interface patterns the tasks of a business call for. `pattern-catalog.ts` lists the patterns, the records each one reads and the task tokens it answers; a token without a pattern is named on the surface. A unit test compares the list with `UNIVERSAL_PATTERNS` of `crates/host/src/ui_generator.rs` and the tokens with `components.json`.
- `usePatternData.ts` and `pattern-data.ts`: read only the records the shown patterns name and turn each answer into typed rows. Loading, failed, withheld by the role and "choose an agreement first" are states of their own (`Source`); they are never shown as an empty list or as zero.
- `pattern-input.ts`: what a person enters, as arguments the chosen action accepts by its input schema. A value without a place there has no control.
- `patterns/`: the views, by the records they show: offers, capacity, agreements, operations and figures. A view reads the surface through `usePatternView` and shows a source with `Shown`.
- `MandateQueue.tsx`: the refused actions that wait for another person, with the button only for people who may approve them.
- `TrustedHostShell.tsx`: immutable host boundary for tenant switching, mandate approval, CAS `promote`/`rollback`, and isolated `<iframe sandbox="allow-scripts allow-forms">` execution via scoped `postMessage`.

A new pattern needs a source of records, an entry in `pattern-catalog.ts`, a view, its name in `pattern-i18n.ts`, the same entry in `ui_generator.rs` and an expected value in `tests/unit/pattern-surface.test.tsx`. A pattern without a source is left out of the list. `run` of the surface returns how an action ended; a text that something was carried out appears only after `done`.
