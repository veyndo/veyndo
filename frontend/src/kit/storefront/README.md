# kit/storefront

The storefront kit. Each part has one typed contract (`definePart`): a Zod schema
of serializable props and a configuration schema (what a merchant sets in the
Visual Builder, such as which product), from which come the TypeScript types, validation of untrusted
props (attributes, stored blocks, model output), the JSON Schema used by builder
forms, MCP tools and the server, and the React component. Parts are styled through
design tokens only and carry their own four-language vocabulary; hosts pass the
locale and data, and receive buyer intents as callbacks (`onAddToCart`,
`onCheckout`).

## Modules

- [`index.ts`](index.ts): The public interface.
- [`parts.ts`](parts.ts): The `parts` list in builder order and `partById`.
- [`contract.ts`](contract.ts): `definePart` and shared field shapes (locale, currency, amount, safe URL).
- [`storefront-i18n.ts`](storefront-i18n.ts): Part vocabulary in English, German, French and Spanish; money formatting.
- [`ProductCard.tsx`](ProductCard.tsx): Product card.
- [`ProductSummary.tsx`](ProductSummary.tsx): Purchase area of a product page.
- [`swatch-colours.ts`](swatch-colours.ts): The colour of a variant's dot from its name in four languages.
- [`CartSummary.tsx`](CartSummary.tsx): Priced cart lines with quantity controls, discounts, taxes, totals and when each delivery arrives from the server cart.
- [`CheckoutSteps.tsx`](CheckoutSteps.tsx): Checkout progress; never implies a confirmed payment.
- [`OfferBundle.tsx`](OfferBundle.tsx), [`CapacitySlot.tsx`](CapacitySlot.tsx), [`EntitlementList.tsx`](EntitlementList.tsx), [`UsageMeter.tsx`](UsageMeter.tsx): The four parts of a published offer; hosts pass live data from [`shared/commerce`](../../shared/commerce/README.md).
- [`RecordList.tsx`](RecordList.tsx): Rentals, bookings, contracts or payouts with their state, time and amounts; accounts, portals and agents show the same rows.
- [`AccountOverview.tsx`](AccountOverview.tsx): The account home (greeting, counts, recent orders) and the order list part.
- [`elements.tsx`](elements.tsx): `registerPartElements` defines `<veyndo-<id>>` web elements that validate their `props` attribute, upgrade server-rendered fallback markup (islands) and emit `veyndo:add-to-cart`, `veyndo:checkout`, `veyndo:quantity` and `veyndo:open` events.
- [`PartForm.tsx`](PartForm.tsx): The Visual Builder form of a part's configuration, generated from its configuration JSON Schema; hosts supply localized labels and pickers for special formats such as `product-id`.
- [`standalone-styles.ts`](standalone-styles.ts): Injects the token, ui and part styles for entries that load without the app stylesheet.
- [`mcp-app.tsx`](mcp-app.tsx): The MCP App view: speaks the MCP Apps bridge (`2026-01-26`), renders the part payload of a tool result and sends buying to the shop through `ui/open-link`; `renderMeta` lets [kit/catalog](../catalog/README.md) add documents. Its bundle entry lives in kit/catalog.
- [`CommerceFlow.tsx`](CommerceFlow.tsx): The steps an offer declares for shoppers with the names of their actions; the host does what an action says.
- [`storefront.css`](storefront.css): Part styles; the architecture check refuses colour literals here.

Prices, stock and totals always come from the server; parts only show them.

## Where the parts run

- **Storefront app.** Every purchase surface renders kit parts through thin
  adapters: product tiles (`shell/ProductTile`), the product page purchase area
  (`catalog/ProductPurchase`, the buy box with variants, quantity prices and app
  slots), the checkout order review and order completion (cart summary), checkout
  steps, the account home and order lists, and the account order detail. Adapters
  translate shop data and keep navigation, app slots and cart rules; the storefront
  theme styles the kit classes. The chat purchase review (`ConversationPurchase`)
  stays its own explicit confirm flow, and B2B quote lines belong to the B2B owner.
- **Site builder.** Pages place the product card, the buy box , the four offer parts and the record list as
  `kind: "part"` blocks (see `extensions/apps/site-builder/README.md`); the inspector is
  `PartForm`, and Rust validates the stored configuration against the schema
  generated from these contracts.
- **Islands.** For deep-linked product pages Rust (`src/storefront_islands.rs`)
  renders `<veyndo-product-summary>` into the document root: props from the Store
  API product owner and escaped, language-neutral fallback markup, so crawlers,
  agents and visitors without JavaScript see the product. The storefront app then
  mounts over it; a host that loads `elements.js` hydrates it instead.
- **Embedding.** Another site loads
  `<script type="module" src="https://<shop>/assets/elements.js">` and writes
  `<veyndo-product-card props='{"product":{…}}' locale="de-DE">`. The element
  validates the attribute with the part schema (invalid props keep the fallback
  and set `data-invalid`) and emits `veyndo:add-to-cart`, `veyndo:checkout`,
  `veyndo:quantity` and `veyndo:open` events; the host decides what they do. The shop serves its built scripts to every
  origin. `<veyndo-commerce-flow>` in the same script sells one published offer; see
  [storefront/embed](../../storefront/embed/README.md).

- **Agents (MCP Apps).** The hosted `/mcp` server links `catalog.detail`,
  `catalog.search`, `cart.create`, `cart.quote` and `cart.replace` to the view
  `ui://veyndo/kit/storefront`
  (`_meta.ui.resourceUri`, plus the `openai/outputTemplate` alias ChatGPT still
  honours) and serves it as a self-contained `text/html;profile=mcp-app` document
  built from these contracts (`src/mcp/storefront_views.rs`). Each result carries
  its part props in `_meta["ai.veyndo/part"]`, derived from the same Store API
  answer the model sees (buy box, product cards, cart summary); hosts do not pass
  `_meta` to the model. The view never takes payment: add to cart opens the shop's
  own product page, the agent's cart is shown read-only with its lines linking to
  their product pages (changing it and purchase stay with the agent's native tools),
  and only HTTPS links leave the sandbox. Images and links need
  `COMMERCE_PUBLIC_ORIGIN`; without it the view shows the parts without them.
  The business-model and kernel tools use the same view (`src/mcp/business_views.rs`):

  | Part               | Tools                                                                                                                          | What the answer shows                                                                                               |
  | ------------------ | ------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------- |
  | `offer-bundle`     | `commerce.models.compile`, `eis.discover_offers`, `eis.request_quote` and the `eis.port.*` price rules, `eis.commit_agreement` | Lines of a model or published offer; a quote with its price and the time it holds; the newest terms of an agreement |
  | `capacity-slot`    | `commerce.capacity.reserve`, `eis.reserve_allocation`, `commerce.records.list` of pools and reservations                       | Booked windows per resource, or how much of a pool is free now                                                      |
  | `entitlement-list` | `commerce.entitlements.grant`, `commerce.entitlements.transition`, `commerce.records.list` of entitlements                     | Rights per holder with their state and use                                                                          |
  | `usage-meter`      | `commerce.metering.record`, `commerce.metering.rate`, `eis.close_billing_period`, `commerce.records.list` of usage             | Counted units, the included quota and the charge once the period is rated                                           |
  | `record-list`      | `commerce.records.list` of rentals, agreements and splits                                                                      | Rentals with due date and deposit, contracts with open promises, and each partner's share with its payout           |
  | `commerce-flow`    | `commerce.tasks.plan`                                                                                                          | The steps of an offer with the names of their actions                                                               |

  A number the answer does not state is left out, so an offer whose price a product
  decides shows no price here. A control appears only when the shop has a page for
  it: published offers open their page in the shop. The ledger and attestations have no
  kit part and are not linked. `fixtures/business-tool-views.json`
  holds one case per tool for the server test and the view test.

## Verification

Run `npm test -- kit-storefront` and `npm run architecture` from `frontend/`.
