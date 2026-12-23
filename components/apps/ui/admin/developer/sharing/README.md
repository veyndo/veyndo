# admin/developer/sharing

The Shared tab of the developer workspace: capabilities the shops of one
installation offer to each other. The server decides what may leave, what is
offered to this shop and what a take-over needs; these screens show its answers and
send back a person's decisions ([sharing guide](../../../../../../docs/shared-capabilities.md)).

## Modules

- [`SharedCapabilities.tsx`](SharedCapabilities.tsx): the tab: offers of others with a search by need, versions this shop took over with the withdrawal notice, its own offers and their withdrawal. `SharedEntries` also lists offers in the system index.
- [`OfferVersion.tsx`](OfferVersion.tsx): the owner's way to an offer: version, card, fields, reviews and the approval of exactly what was shown.
- [`LeavingFields.tsx`](LeavingFields.tsx): every held place with its reason and decision, and every field that leaves with its value.
- [`TakeOver.tsx`](TakeOver.tsx): one offer with its complete definition and the step into a sandbox.
- [`InputValues.tsx`](InputValues.tsx): values of the sandbox for the named inputs of an offer.
- [`OfferNavigation.ts`](OfferNavigation.ts): opens an offer from the system index and from the answer to a brief.
- [`sharing-model.ts`](sharing-model.ts), [`sharing-i18n.ts`](sharing-i18n.ts): wire types, decisions and vocabulary in English, German, French and Spanish.

The five reviews of an app are those of its build (`AppReleaseReviews`). The notice on
an installed app is `components/apps/ui/admin/apps/AppSharedOrigin.tsx`.

## Verification

Run `npm test -- shared-capabilities` from `frontend/`, the suite `capability_reuse`
and the Chromium journey `browser_journeys`.
