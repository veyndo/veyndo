# shared/glass/patterns

The views of the interface patterns, one component per pattern, grouped by the records they show:

- `offers.tsx`: search, filters, cards, comparison, alternatives, variants, quantity prices, price breakdown and tariffs of the published offers.
- `capacity.tsx`: calendar, time slots, occupancy, bookings per resource and the quantity that reservations and quotes take.
- `agreements.tsx`: quote review, consent, change proposals, terms before and after, record table, details, board, timeline, checklist and progress.
- `operations.tsx`: settings of an action, several actions at once, approvals, comments and the history of an order.
- `figures.tsx`: counts of the business, consumption and the ledger of an agreement.

Public interface: the components `PatternSurfaceRenderer.tsx` maps to pattern IDs. Dependencies: `pattern-view.tsx` for the surface context, `pattern-data.ts` for typed records, `pattern-input.ts` for arguments, `kit/ui`, `kit/storefront` and `shared/commerce`. No view requests data or talks to an endpoint itself.
