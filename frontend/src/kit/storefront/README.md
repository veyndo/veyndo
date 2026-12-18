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
- [`CartSummary.tsx`](CartSummary.tsx): Priced cart lines with quantity controls, discounts, taxes, totals and delivery window from the server cart.
- [`CheckoutSteps.tsx`](CheckoutSteps.tsx): Checkout progress; never implies a confirmed payment.
- [`AccountOverview.tsx`](AccountOverview.tsx): The account home (greeting, counts, recent orders) and the order list part.
- [`elements.tsx`](elements.tsx): `registerPartElements` defines `<veyndo-<id>>` web elements that validate their `props` attribute, upgrade server-rendered fallback markup (islands) and emit `veyndo:add-to-cart`, `veyndo:checkout`, `veyndo:quantity` and `veyndo:open` events.
- [`PartForm.tsx`](PartForm.tsx): The Visual Builder form of a part's configuration, generated from its configuration JSON Schema; hosts supply localized labels and pickers for special formats such as `product-id`.
- [`standalone-styles.ts`](standalone-styles.ts): Injects the token, ui and part styles for entries that load without the app stylesheet.
- [`mcp-app.tsx`](mcp-app.tsx): The MCP App view: speaks the MCP Apps bridge (`2026-01-26`), renders the part payload of a tool result and sends buying to the shop through `ui/open-link`; `renderMeta` lets [kit/catalog](../catalog/README.md) add documents. Its bundle entry and the `/assets/elements.js` embed entry live in kit/catalog.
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
- **Site builder.** Pages place the product card and the buy box as `kind: "part"`
  blocks (see `extensions/apps/site-builder/README.md`); the inspector is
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
  `veyndo:quantity` and `veyndo:open` events; the host decides what they do. Cross-origin hosts need the shop to serve
  the script with CORS.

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

## Verification

Run `npm test -- kit-storefront` and `npm run architecture` from `frontend/`.

## Task-bound experiences

The server supplies a scoped SurfacePlan. CommerceFlow uses the installed task
schemas from that plan. The optional released application runs in a sandboxed
frame. The host resolves task and instance identity, asks for confirmation,
and applies the native result. The frame receives the locale, public offer IDs and
versions, operation status and next state. For offers the frame can focus the
trusted quote controls. Requests and confirmations stay in the host. An installed module may add actions without a frontend registry entry.
Legacy bundles without a surface still emit selection events.

For a same-origin embed, load /assets/elements.js as a module and insert the
embedTag returned by GET /store-api/commerce/tasks/{profileId}?channel=embed.
The component pins the version, tenant and embed scope on the public plan.
The host needs the Store API on the same origin. A custom sales-channel
attribute can select the sales channel. Confirmation and receipt recovery
use the same trusted controls as the storefront.

From frontend/, save the authenticated response of POST
/api/merchant/commerce/design/plan as plan.json. The following command writes
a new preview request body and refuses to overwrite a file.

    npm run experience -- plan.json editorial preview.json

The resulting source field is an editable default-export React module. To
rebuild an edited module with fresh task bindings and the current SDK use

    npm run experience -- plan.json editorial next.json Experience.tsx

POST a reviewed JSON artifact to /api/merchant/commerce/design/preview.
Only an operator can approve and publish its pinned revision. The compiler
never imports a merchant module in Node. It bundles allowed SDK and React
imports with the generated source. Run it in an isolated build job with no
secrets, outbound connectivity or production data. Size limits and a static
import policy alone cannot sandbox arbitrary JavaScript or attest provenance.

Run npm run experience:test for local build and DOM tests. Set
EXPERIENCE_TEST_URL to a disposable local Rust server serving the freshly
built assets and install Playwright Chromium to also exercise a new operator,
an external-resource model, three live releases, browser isolation and axe,
a native agreement, then reload and check the same receipt. These tests use
a synthetic offer and never contact a payment provider.
