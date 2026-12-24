# storefront/shell

Store navigation/controller, debounced catalogue and opt-in personalization.

Each file starts with its responsibility. See [the source inventory](../../../../docs/module-inventory.md) for the full map.

## Modules

- [`CatalogNavigation.tsx`](CatalogNavigation.tsx): Public category navigation uses the same tenant/channel tree as the listing API, with translated names.
- [`CollectionView.tsx`](CollectionView.tsx): CollectionView: storefront view composed from the scoped cart/controller.
- [`CompanyLegalPage.tsx`](CompanyLegalPage.tsx): Directly reachable channel legal page; renders only the server's explicit public projection as text.
- [`ConciergeView.tsx`](ConciergeView.tsx): ConciergeView: storefront view composed from the scoped cart/controller.
- [`Storefront.tsx`](Storefront.tsx): Storefront composition root: cart context, routes, customer account and checkout.
- [`StorefrontContext.ts`](StorefrontContext.ts): Local storefront context, scoped to the mounted tenant and sales channel.
- [`StorefrontHeader.tsx`](StorefrontHeader.tsx): StorefrontHeader: storefront view composed from the scoped cart/controller.
- [`StorefrontHome.tsx`](StorefrontHome.tsx): StorefrontHome: storefront view composed from the scoped cart/controller.
- [`StorefrontLanguage.tsx`](StorefrontLanguage.tsx): Shop-configured content languages, including custom locales; the interface keeps its supported language vocabulary.
- [`useCatalog.ts`](useCatalog.ts): Cursor catalogue loading, debounced filters and stale-response protection.
- [`useCompanyIdentity.ts`](useCompanyIdentity.ts): Channel-scoped public brand/legal identity; stale responses cannot leak across tenants or languages.
- [`usePersonalization.ts`](usePersonalization.ts): Opt-in behavior signals and stable product ordering; no authoritative prices are changed.
- [`useStorefrontController.ts`](useStorefrontController.ts): Cart lifecycle, authoritative checkout commands and storefront coordination.
- [`AppReviewFrame.tsx`](AppReviewFrame.tsx): The storefront look around one app view, without header, cart or shop data; the interface review measures the view in it.
- [`BehaviorAnalytics.tsx`](BehaviorAnalytics.tsx): Minimal first-party observations reuse the server consent receipt; no fingerprint or persistent analytics identifier.
- [`ChannelPreview.tsx`](ChannelPreview.tsx): Explain the server-authorized, session-bound preview and clear its HttpOnly cookie on exit.
- [`ConciergeSelection.tsx`](ConciergeSelection.tsx): Editable suggestions reuse native cards; variants and app inputs stay on the native detail page.
- [`ConversationPurchase.tsx`](ConversationPurchase.tsx): Review and confirm an app-linked variant using the current native cart.
- [`ModularStorefrontPage.tsx`](ModularStorefrontPage.tsx): Storefront business-model hub: chooses one published offer and shows its live flow and the trusted Glass surface.
- [`OfferSurfacePage.tsx`](OfferSurfacePage.tsx): The booking page and the marketplace of the shop: the published offers with a time to book, or carried out with partners, in the page document the shop designed for them.
- [`StorefrontCurrency.tsx`](StorefrontCurrency.tsx): Currency switching is a revision-bound server re-quote, scoped to tenant and sales channel.
- [`StorefrontOffers.tsx`](StorefrontOffers.tsx): Connects the shared live offers to the shopper's session: the open cart, the signed-in customer and the storefront transport.
- [`cart-commands.ts`](cart-commands.ts): Native cart lifecycle and revision-bound quantity updates; retain original consent capability after purchase.
- [`storefront-actions.ts`](storefront-actions.ts): Shared native storefront commands for UI, apps and WebMCP; never expose capabilities or submit a financial order.
- [`useShopperAdvice.ts`](useShopperAdvice.ts): Keep editable recommendations across product navigation within the original buyer/channel context.
- [`useStorefrontActions.ts`](useStorefrontActions.ts): Share current native cart commands with UI/browser agents; registration is scoped and removed when the storefront changes.

`useStorefrontAnchors.ts` restores section scrolling after SPA rendering, with reduced-motion support. `ConciergeView` starters prepare an editable question and reuse the existing cart-scoped recommendation API only on explicit submission.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../docs/testing.md); file presence does not mean full test coverage.

`useCompanyIdentity` loads the channel/language-scoped public projection. Header/footer display the effective brand/logo; `CompanyLegalPage` is reachable at `#legal`. Private banking and domestic tax fields never enter this projection.

`useConsentedExperience` assigns experiments after affirmative consent and resets the displayed variant on withdrawal.

`StorefrontHeaderView`, `HomeHero`, `ProductTile` and `StorefrontFooter` are shared presentational views consumed by both the existing native storefront composition and the app-owned design preview. The live controller still owns account/cart/checkout commands, consent and observations; no such controller starts in a design frame. Keep domain-specific editor behavior under `extensions/apps/site-builder/`.
