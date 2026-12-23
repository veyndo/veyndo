# Shopping agents, cart transfer and shop imports

A shopping agent can search your catalog, fill a cart and hand the buyer over
to your checkout. You keep the checkout, prices, stock, order, permissions and
the decision to publish. Veyndo does not export into Shopify and does not buy
at a supplier's checkout.

## Which path do you need?

| You want | Use | Section |
| --- | --- | --- |
| An agent to search, quote and order through tool calls | MCP tools of your shop | [Let an agent buy](agent-purchase.md) |
| An agent to pay with its own credential (ACP Shared Payment Token, AP2 mandate) | ACP checkout sessions, UCP payment handlers | [Agent payments](agent-payments.md) |
| A platform to hand over a filled cart to your checkout | UCP Cart Transfer | [UCP Cart Transfer](#ucp-cart-transfer) |
| A platform to pass the buyer's consent choices | UCP buyer consent | [Explicit buyer consent](#explicit-buyer-consent) |
| An agent inside the shopper's browser to use your storefront | WebMCP tools | [Browser agents](#browser-agents-share-the-actual-cart-commands) |
| Products from another shop or a supplier in your catalog | Reviewed imports | [Merchant entry](#merchant-entry) |
| A shopping surface (Google, Meta, OpenAI) to show your products | Product feeds | [Product feeds](product-feeds.md) |
| An OMS, a warehouse or another channel to exchange orders with you | onX over MCP | [onX](onx.md) |
| A shopper's own assistant to act in their account | Account linking | [Personal agents](personal-agents.md) |

Every purchase path ends in the same native cart and checkout. The
[status page](status.md#hosted-pilot-earlier-release) says what ran on the hosted shop,
which runs an earlier release.

**Agent commerce** in Studio names the ways an agent reaches the shop, says which of them are
connected and counts the calls of the storefront, of MCP and of UCP.

![Agent commerce in Studio: connections for ChatGPT, Claude and MCP, the counted API calls and the UCP order path](assets/screens/agent-commerce.jpg)

*A local shop: the MCP bridge is ready, and no ChatGPT or Claude account is connected.*

## Merchant entry

Open **Sales channels → AI channels & imports** and select a sales channel. The
screen shows whether Cart Transfer and buyer consent are supported for that
channel, which payment modes are configured and where the external onboarding
instructions are.

Technical support is not an approval by Google. The screen reports external
approval as unverified. Reading readiness needs `catalog.read`. Importing
products also needs `catalog.write` and access to a private environment.
Changing the channel never grants a right.

![AI channels and imports: cart transfer and buyer consent are implemented, Poppy is published at the shop's domain, signed offers are active](assets/screens/signed-offers.jpg)

*The three cards at the top of the screen: Google Universal Cart, [Poppy](#poppy-discovery) and
[signed offers](#signed-offers). The cards for imports follow below. The domain is an example.*

### Import products

1. Choose a source from the table below.
2. Review and edit each draft.
3. Select a private sandbox and approve creation.
4. Set stock and fulfilment, then publish the changes you selected.

| Source | What happens | Boundary |
| --- | --- | --- |
| Shopify export | Upload the product CSV; priced variant rows become editable Veyndo drafts, with parent title, description and image inheritance | Up to 50 variants per review. Variants become separate native products. CSV prices are interpreted in the selected Veyndo base currency; verify them explicitly. No invented exchange rate, supplier stock or continuous sync |
| Supplier catalogue | Search the public Shop MCP catalogue, optionally limit by shop domain | Read-only `search_catalog`; up to 10 selected featured variants. Supplier currency must match Veyndo’s base currency. No supplier login, cart, wallet or purchase calls |
| Generic CSV | Upload the native name/description/price/product-number/image format | Deterministic import, no model required |
| Shop URL / product description | A model extracts or writes drafts ([sources](merchant-catalogue-setup.md)) | Requires configured inference and `assistant.use`; external text is untrusted |

Imported products start with **zero stock**. Before you publish, check that you
may use the supplier's text and images and sell the products. The recorded
source tells you where a product came from. It is not a certificate of
authenticity and not a permission to resell. The importer does not synchronise
supplier stock, orders or prices in the background.

The native save records revision, history, events and an idempotency digest, so
repeating an approval does not create duplicates.

Provider-specific parsers and network code live in
[`extensions/apps/catalog-import/`](../extensions/apps/catalog-import/README.md).
They use the shared egress admission and pinned public HTTPS client.
Private DNS, credentials in URLs, redirects, oversize responses, unsupported
currency and unsuccessful responses fail before a draft is accepted.
No per-app or per-shop database table is created.

## UCP Cart Transfer

A platform sends a cart, your shop recalculates it and returns a link where the
buyer finishes in your normal checkout.

1. The platform discovers the shop at `/.well-known/ucp`.
2. It sends `POST /ucp/v1/carts` with native product IDs in
   `line_items[].item.id`, positive integer quantities and optionally a
   supported currency and buyer.
3. The shop recalculates through the native channel, catalogue, stock, tax and
   price owners. Prices or return origins supplied by the caller have no
   authority.
4. The response contains the native totals, an expiry and a canonical
   `continue_url`.
5. The buyer opens that link and completes the order in the shop's checkout
   and payment lifecycle.

What protects the handoff:

- The continuation is a ten-minute, single-use handoff in a URL
  **fragment**, not a bearer in the query string.
- Consuming it rotates the cart capability. Consumption by another tenant and
  replay both fail.
- The continuation pins the cart's content language, so native names and
  shipping and payment labels survive the handoff.
- Repeated order submission keeps the native idempotency contract.

A `UCP-Agent` public HTTPS profile must intersect the requested base
capability. A cart-only platform does not need to claim checkout. Profiles
never grant merchant or customer authority. The separately versioned
[B2B negotiation extension](b2b-ucp-negotiation.md) stays optional and has its
own gate.

Google's merchant enrolment and regional availability still apply. Shipping
this endpoint does not mean Veyndo has been admitted to Google surfaces. See
the [Google Cart overview](https://developers.google.com/merchant/ucp/guides/overview/cart-overview)
and [Merchant Center guidance](https://developers.google.com/merchant/ucp/guides/tools/merchant-center/overview).
Product data reaches Merchant Center, Meta's catalog and OpenAI's product feed through
[product feeds](product-feeds.md).

## Poppy discovery

[Poppy](https://personalagentprotocol.org/docs/1.0/spec), the Personal Agent
Protocol, is how a personal agent finds out what it may do at a business. The
agent fetches one file from the shop's domain before anything else. Veyndo
publishes that file for every shop that has its own domain.

**For merchants.** Open **Sales channels → AI channels & imports**. The **Poppy**
card shows whether the file is published and its address
([picture](#merchant-entry)). There is nothing to switch on. If shops on your
installation have no own domain, the card says so: Poppy requires the file on the
shop's own host.

**What is published.** `https://SHOP.DOMAIN/.well-known/poppy.json`:

```json
{
  "protocol_version": "1.0",
  "organization": { "name": "Roadmap Lab", "domain": "roadmap-lab.example.com" },
  "apis": [
    {
      "type": "mcp",
      "url": "https://roadmap-lab.example.com/mcp",
      "description": "Shopping over MCP: search the catalog, look up price and availability for a delivery country, build a cart, … A personal agent the shopper links to their account (OAuth with PKCE) may also read order history and reorder within the scopes and spending limits the shopper grants. …"
    }
  ],
  "extensions": {
    "veyndo.ai/agent-identity": [
      {
        "version": "1",
        "signatures": {
          "web_bot_auth": { "profile": "draft-ietf-webbotauth-httpsig-protocol-01", "tag": "web-bot-auth", "signature_agent": "required", "key_directory": "fetched from the covered Signature-Agent URL" },
          "visa_tap": { "tags": ["agent-browser-auth", "agent-payer-auth"] }
        },
        "account_linking": {
          "authorization_server": "https://roadmap-lab.example.com/.well-known/oauth-authorization-server",
          "protected_resource": "https://roadmap-lab.example.com/.well-known/oauth-protected-resource/mcp",
          "scopes": ["catalog", "cart", "purchase", "orders", "profile"],
          "registration": "merchant"
        }
      }
    ]
  }
}
```

`organization.domain` is the host that serves the file, as Poppy requires, and
the MCP endpoint is on the same host. The file is answered only on the exact
configured shop domain. Other hosts, former domains and a request that merely
sends a shop header get 404.

Poppy 1.0 has no field for Web Bot Auth (it only recommends signing Poppy
session requests) and no way to announce OAuth account linking outside its own
sign-in. Both are therefore announced in an extension named after a domain, as
Poppy requires for non-protocol extensions; a Personal Agent may ignore it. See
[ChatGPT plugin and personal agents](chatgpt-plugin.md).

**What is deliberately not published.**

| Part of Poppy | Why it is missing |
| --- | --- |
| Poppy sign-in (`auth`, sessions, delegations) | Poppy agents authenticate with private_key_jwt client assertions and session JWTs, which Veyndo's agent authorization server does not accept. Account linking for registered agents is announced in the extension instead. |
| A `ucp` entry | Poppy 1.0 defines only `openapi` and `mcp` API entries. UCP's `dev.ucp.common.ask` is public (ucp.dev 2026-08-25) but would not add a Poppy entry; it is not implemented. |
| Browser sessions and tasks | Not implemented. |

A shop with a UCP profile is reachable over UCP; Poppy does not announce it.

## Signed offers

A buying agent does not have to trust the price it is shown. It can ask the shop
for the cart's quote **with a signature** and check that signature with the
shop's public key, without calling the shop again.

**For merchants.** Open **Sales channels → AI channels & imports**. The **Signed
offers** card shows whether offers are signed on this installation, the key
identifier, how long an offer is valid and the addresses for agents
([picture](#merchant-entry)). There is nothing to switch on per shop; signing needs
the operator's signing key (`FACT_SIGNING_SEED` or the platform secret).

**For agents.** With the cart token in `sw-context-token`:

1. `GET /store-api/checkout/cart/offer` (MCP tool `cart.offer`) returns
   `payload`, `payloadBase64`, `signature`, `algorithm` (`Ed25519`), `keyId` and
   `verificationKeys`.
2. Fetch the public key once from `/.well-known/commerce-facts.json` and verify
   `signature` over the decoded bytes of `payloadBase64`.
3. Read the signed fields: shop, sales channel, cart revision, currency, exact
   total in minor units, each line with quantity and prices, the selected
   country, shipping and payment method, `issuedAt` and `expiresAt` (ten
   minutes).
4. Optional: `POST /store-api/checkout/offer/verify` (MCP tool `offer.verify`)
   with `payloadBase64` and `signature` answers whether the offer is authentic,
   expired, and whether checkout would still confirm it for the cart you hold.

Try it against a running shop:

```sh
python3 scripts/demo/signed_offer.py http://127.0.0.1:8787 atelier lamp
```

**What an offer is and is not.** It states what the shop calculated for one cart
revision at one moment. Checkout confirms exactly that revision and total, or
refuses, and the agent asks for a new offer. It does not reserve stock and it
does not freeze a price the merchant changes afterwards: after such a change the
old offer is still authentic but no longer honoured. It contains no buyer data
and never the cart token. When a UCP platform negotiates the AP2 mandate
extension, the same key signs each checkout as its `merchant_authorization`,
and completion requires a checkout mandate over exactly those terms; see
[agent payments](agent-payments.md#ucp-payment-handlers-and-ap2-mandates).

## Explicit buyer consent

A platform can pass the buyer's consent choices together with the cart. The
optional extension `dev.ucp.shopping.buyer_consent` accepts four registered
purposes: analytics, preferences, marketing and sale/sharing.

| Rule | Behavior |
| --- | --- |
| Who decides | Requests supply explicit `source: "platform"` boolean decisions, with the registered email and SMS marketing segments. |
| Who describes | Descriptions and policy metadata belong to the server. Unknown purposes or segments and asserted business grants are rejected. |
| Sale/sharing | Always disabled, because Veyndo has no corresponding processing purpose. |
| Omitting consent | Preserves the earlier choice. Replacing an explicit purpose replaces its segment choices. |
| Clearing the buyer | Revokes native optional processing. |
| Merchant policy | Can withhold a purpose even when a platform requests it. |
| Completed orders | Keep an immutable policy and consent snapshot. A later revocation governs future processing and does not rewrite historical orders. |

Details that matter when you integrate:

- A PUT without a buyer replaces earlier buyer contact fields and keeps explicit
  consent choices. Required contacts that are missing block completion, and
  required marketing contact information must be present before completion.
- An unrelated update cannot revive a withdrawn or expired native grant.
- Consent and cart mutation commit atomically through the native cart and
  privacy owners.
- Consent is disabled unless a compatible platform profile selects it. Native
  clients can pre-negotiate with `x-veyndo-ucp-consent-version: 2026-08-25`.
  The legacy B2B version header alone never enables consent.
- An unnegotiated caller receives no consent extension and cannot submit
  choices under it. No implicit tracking grant is created.

See the [UCP buyer-consent schema](https://ucp.dev/2026-08-25/schemas/shopping/buyer_consent.json)
and Veyndo’s [legal/privacy owner](european-operation.md).

## Browser agents share the actual cart commands

An agent running in the shopper's browser can use the storefront through
WebMCP. The tools and the storefront's own buttons share the same native cart
commands and serialized current revisions. Supported browsers can discover:

- `veyndo_search_catalog`: bounded public product search in the current shop/channel.
- `veyndo_get_cart`: product IDs/names, quantities and totals; no bearer or buyer details.
- `veyndo_add_product`: add a selected product, creating a cart when necessary and preserving existing items. Concurrent additions share the native revision queue; cancellation stops subsequent writes.
- `veyndo_update_cart`: replace items, using native validation and recalculation.
- `veyndo_review_checkout`: open checkout for the buyer to review and decide.

There is **no automatic order, charge or refund tool**. Registration uses
`document.modelContext` only when available and is removed on teardown; old shop
contexts cannot save into a newly selected shop. Unsupported experimental APIs
leave ordinary shopping available. These tools are not exposed to other origins.
See [Chrome’s current imperative API](https://developer.chrome.com/docs/ai/webmcp/imperative-api).

The registered add action validates IDs and quantities before creating a cart.
Search and cart results mark merchant content as untrusted. Frontend tests
cover registration, empty and completed carts, concurrent changes,
cancellation, shop switching, private previews and ordinary shopping without the
experimental API. A [dated browser record](evidence/connected-commerce-2026-10-30.md#browser-agent-cart-entry)
shows all five tools called against a local shop.

## Agent proposals and app diagnostics

Shop design uses the versioned page model and the actual storefront
renderer. Each agent proposal shows added/removed/repositioned blocks, changed
theme fields and form/app counts, with desktop/mobile preview entry points. These
are structural differences, not a claim that visual quality, accessibility or
app behavior was automatically accepted. Test forms, links and app components in
the sandbox before selected publication.

**App Studio → Versions & releases** shows declared placements, required installed
settings, models, explicitly enabled agent tools and business-example counts.
Each opens its editor. The assistant can prepare concrete success,
denial, retry and rollback tests. Counts do not claim that a test ran or a required
secret was entered.

## Verification and external gates

The registered `agentic_commerce`, `checkout_handoff`, `b2b_ucp`, `catalog_management`
and `legal_privacy` suites exercise real Rust/HTTP/PostgreSQL paths. Frontend tests
cover channel rights, deterministic imports, current-revision commands, stale-shop
rejection, WebMCP lifecycle and real preview/editor handoffs. The private Shopware
Payments adapter can run with a local synthetic PSP: UCP transfer → native checkout
→ private provider → confirmed capture → partial refund and restart replay. This is
simulated money, never proof of real PSP settlement or live wallet acceptance.

Muse/Link partnerships, Google account admission, real PSP settlement, native
WebMCP availability in a specific browser and continuous authenticated supplier
synchronisation remain separate external capabilities. Do not label them connected
from a successful local import, protocol discovery or fixture.
