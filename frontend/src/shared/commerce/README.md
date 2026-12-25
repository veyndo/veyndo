# Shared Commerce Readers

Client-side readers of the server's compiled modular commerce contracts (`offerPlan.lines` from `/store-api/commerce/models`), shared by the storefront, the site builder and the Studio shells. They contain no business-model heuristics or pricing formulas: a missing product, pool or term is shown as missing, never replaced by another one.

- [`offer-model.ts`](offer-model.ts): Types of a compiled offer, its lines with products, windows and meters, and the exact cart payload it needs.
- [`offer-session.tsx`](offer-session.tsx): `OfferSession` (models, chosen windows, signed-in buyer) and the hooks `useOffer`, `useOfferList`, `useCapacity` and `useBuyerCommerce`. A session marked as preview reads and never writes. A shop that does not answer is an error, not a missing product.
- [`offer-summary.ts`](offer-summary.ts): An offer reduced to lines, prices, tariffs, times and pools for lists and comparisons, in exact minor units.
- [`capacity.ts`](capacity.ts): The one count of free units in a period, and the days a calendar shows.
- [`OfferDirectory.tsx`](OfferDirectory.tsx): The published offers a surface sells, each with its own flow; every surface chooses only which offers it wants.
- [`RecordPanel.tsx`](RecordPanel.tsx): The buyer's rentals, bookings, contracts and payouts as record lists.
- [`surfaces.ts`](surfaces.ts): What each surface shows for the published commitments, and whether a model has a use for it.
- [`cart-offers.ts`](cart-offers.ts): The lines of an offer in a cart as one unit.
- [`OfferPanels.tsx`](OfferPanels.tsx): The offer, capacity, entitlement and usage panels shown by the offers page and by placed page sections.
- [`offer-flow.tsx`](offer-flow.tsx): `OfferFlow`, one offer in the order a buyer decides (its times, what is included with the price, then a quote where the shop makes one), and its hook `useOfferFlow`; the offers page and `<veyndo-commerce-flow>` on other websites render it.
- [`buyer-actions.ts`](buyer-actions.ts): Runs the actions an offer declares for buyers through the typed operations and reports only what the server confirmed.
- [`activeOfferPlan.ts`](activeOfferPlan.ts): The published offer lines the designer places as sections.
