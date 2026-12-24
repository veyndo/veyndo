# Behavioral knowledge workspace

`BehaviorView` requests the native channel/window report. `BehaviorGraph` projects
coarse browser groups, current products and confirmed semantic intents. Products
use the Studio navigation. `BehaviorJourney` renders permission-gated
native customer/order links; customer references use the canonical CRM email key.
`types.ts` declares bounded native read projections. Styles live in
[`../behavior.css`](../behavior.css), the typed EN/DE/FR/ES vocabulary in
`frontend/src/shared/i18n/behavior-i18n.ts`.

Reports are aggregate reads; private timelines require current `customers.pii`.
No client identity, event ledger or commerce calculation is owned here. Scope changes
invalidate pending report/journey results. Tests: `frontend/tests/unit/behavior.test.tsx` and
the registered suite `behavior_intelligence` against PostgreSQL. See
[behavior intelligence](../../../../../../docs/behavior-intelligence.md) for consent, retention and geographic boundaries.
