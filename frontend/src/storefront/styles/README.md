# storefront/styles

Ordered stylesheet fragments; parent imports define cascade order.

Each file starts with its responsibility. See [the source inventory](../../../../docs/module-inventory.md) for the full map.

## Modules

- [`checkout.css`](checkout.css): One-page checkout: calm responsive workspace with a sticky, readable order review.
- [`company-identity.css`](company-identity.css): Public company branding and readable legal identity across storefront channels.
- [`mobile-header.css`](mobile-header.css): Compact storefront header below 760px: one row (menu, brand, search, bag) and a menu drawer; wider screens keep the full header.
- [`shop.css`](shop.css): Ordered shop stylesheet entry; domain rules live in the adjacent folder.
- [`checkout-fields.css`](checkout-fields.css): Checkout-owned form layout, independent of previously mounted account/admin stylesheets.
- [`concierge-selection.css`](concierge-selection.css): Native product shortlist: responsive cards and reversible selection controls.
- [`conversation-purchase.css`](conversation-purchase.css): Inline, native purchase review for a product referenced by an app response.
- [`cross-selling.css`](cross-selling.css): Merchant-selected product tiles retain the storefront grid and its native responsive breakpoints.
- [`experience-polish.css`](experience-polish.css): Shared storefront interaction layer: stable navigation, editorial surfaces and catalogue-grounded AI discovery.
- [`order-completion.css`](order-completion.css): Order receipt page and finite transform-only celebration; honors reduced motion.
- [`payment-instructions.css`](payment-instructions.css): Recipient details use the same payment surface, with wrapping for small embedded checkouts.
- [`saved-payments.css`](saved-payments.css): Saved-method choices and account revocation retain the storefront's shared tokens and native form controls.
- [`storefront-polish.css`](storefront-polish.css): Warm editorial surfaces and responsive navigation, catalogue and product pages.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../docs/testing.md); file presence does not mean full test coverage.
