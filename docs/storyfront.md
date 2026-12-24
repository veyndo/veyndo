# Storyfront: cinematic storefronts on the same checkout

Storyfront is a separate frontend that presents products as a cinematic,
scene-based experience. It uses Veyndo as its catalog and checkout: the bag of
the experience becomes a native cart at checkout, and the buyer finishes in the same
checkout as in the standard storefront. The Storyfront source is private and
runs as its own service.

| Your situation | What to do |
| --- | --- |
| You have a shop on an installation with hosted Experiences | Create an experience from Studio, first path below |
| Your shop was created through Experience onboarding | Nothing to install, second path below |
| You operate Storyfront as an independent companion | Add the app and follow the rest of this guide, third path below |

## Choose the integration path

**Creating an experience from Studio:** open **Storyfronts**, choose a public storefront
channel and select **Create an experience**. Studio opens the Experience service of the
installation with the shop, channel and language only; no token is in the link. You need
app and channel management and settings write rights. Without a configured Experience
address the page says so. [The steps in detail](channel-management.md#connect-storyfront-to-the-shop-you-already-have).

**Experience-created shops:** onboarding mounts the frontend and installs the
Storyfront integration automatically. Apps, Storyfronts and **Sales channels →
Domains & experiences** expose the owned connection and its existing editor.
Use [channel management](channel-management.md) and
[the generic Experience contract](experience-integration.md); do not recreate that
shop through the companion setup below. Native versus retained editor/rendering
is a deployment choice, not something inferred from the installed app.

**Independent companion installations:** the workspace's **Add Storyfront
integration** button uses the same permissions review as the Apps library.
Confirm the reviewed package before installation; canceling grants nothing. If the
app is installed but its workspace is unavailable, the operator still needs to
configure the independently deployed service. Installation alone does not
create a managed Experience. The remainder of this guide documents
the separately configured catalog publication and one-use checkout-transfer path.

Storyfront (Ambient-C) can use VEYNDO as its catalog and checkout backend.
The connector is an independently deployed app, not storefront-specific business
logic inside the Rust core. It creates a valid merchant manifest, copies product
images, and connects the cinematic bag to the same cart and order operations used
by the native storefront and agents.

```mermaid
flowchart LR
  A[Merchant: Generate / refresh] --> B[Storyfront app service]
  B --> C[Rust tenant catalog + variants]
  B --> D[Storyfront manifest + merchant media]
  D --> E[Storyfront experience + existing AI composer]
  E --> F[Product IDs + quantities]
  F --> G[Rust authoritative cart]
  G --> H[Single-use checkout handoff]
  H --> I[Review shipping, tax, address and payment]
  I --> J[Persisted order + stock + existing event outbox]
```

## Responsibilities and contracts

| Component | Owned behavior |
|---|---|
| `extensions/apps/storyfront/manifest.json` | Versioned merchant capabilities, iframe slot, `generate` and `status` actions |
| `extensions/apps/storyfront/ui.html` | English, German, French and Spanish merchant interface using the generic guest SDK |
| Ambient-C `packages/manifest/src/rust-commerce.ts` | Catalog-to-manifest mapping, SKU identity mapping, variant relationships, image references and supplied product facts |
| Ambient-C `scripts/connect-rust-commerce.ts` | Tenant catalog/variant reads, bounded image copying and manifest compilation |
| Ambient-C `scripts/rust-commerce-app.ts` | Independent authenticated service, tenant-scoped durable job status and serialized import execution |
| Ambient-C `packages/runtime-api/src/rust-commerce-publication.ts` | Existing hostname registry admission and catalog publication; respects closed/restricted merchant status |
| Ambient-C `apps/storefront/src/pages/api/v1/commerce.json.ts` | Same-origin intent admission, own-manifest product check, mapping to authoritative commerce SKU |
| Ambient-C `packages/runtime-api/src/rust-commerce.ts` | Operator-controlled destinations, bounded HTTP requests and checkout transfer |
| Core `components/checkout/src/http/handoff.rs`, `store/handoffs.rs` | Generic single-use cart transfer, expiry, tenant scope and token rotation |
| Core `frontend/src/storefront/shell/Storefront.tsx` | Consume transfer and open the existing one-page checkout review |

The shopper sends only `{ "items": [{ "id": "mug-terracotta-500", "quantity": 1 }] }`
to the Storyfront endpoint. The merchant scope and destination come from server
configuration. Prices, URLs, tokens, arbitrary tenant IDs and customer identity are
not accepted in that intent. Source SKUs incompatible with Storyfront identifiers
get stable hashed manifest IDs; `commerce-sku` preserves the exact purchase identity.

The local bag remains purchase intent until checkout. The connector creates a fresh
Rust cart and writes the requested items, using its revision and context token.
It refuses silent quantity normalization. Rust calculates the actual totals and
returns a checkout transfer ticket. This ticket expires after ten minutes, is stored
only as a digest, and can be consumed exactly once. Consumption rotates the cart's
context token. A ticket is carried in the URL fragment and is removed on arrival.
The browser receives no merchant credential or original cart token from Storyfront.

For a registered embedded shop, the handoff also issues a distinct recovery key.
Storyfront saves that key before it opens the checkout window. Core binds the key
to the original cart, shop, channel and exact parent origin, stores only its digest
and expires it after 24 hours. The key cannot be used as a cart token or transfer
ticket.

If the window closes before Storyfront receives the order notification,
`POST /store-api/checkout/handoff/recover` finds the original cart. An open cart
can receive a replacement transfer on an explicit reopen. Core revokes the old
frame's token under the same lock used to place an order. If the order already
exists, Core returns its original proof. Storyfront verifies the payment state
before it removes the purchased quantities. If recovery is unavailable or the key
has expired, the existing bag is preserved and checkout does not automatically
start another purchase.

Checking the current status does not lock the cart. While a purchase is in
progress, the response can still show the last committed open state. Check again
to see the order once it commits. An explicit reopen locks the cart and
revalidates the recovery key after acquiring that lock.

Core has to serve this contract before a Storyfront build relies on it. Local HTTP/PostgreSQL and browser tests cover the lost notification and
concurrent reopen. Hosted provider acceptance is tracked separately.
For the shared quote, purchase and refund path, see
[Native and embedded checkout](checkout-component.md#how-native-and-embedded-checkout-share-one-order).

## Accept a hosted release

1. Record the Core and Experience revisions that are serving, and open a
   synthetic product in the public Experience. Verify that the native checkout
   form loads in a clean browser profile. This checks the frame, the handoff and
   the initial cart read.
2. Build the exact Core revision, complete the existing database snapshot and
   run its migration job. Verify the commit on the completed job run before
   promoting that same image to Core. Check the old
   Experience against the new Core before promoting the companion Experience
   revision.
3. Use a configured Sandbox seller and buyer. Place one test order and match
   its amount, currency, capture and receipt across Storyfront, Core and
   Payments. Check that the bag survives pending payment and cancellation, then
   clears on verified completion. Reload the Experience with the browser
   notification suppressed and check that it finds the original order.
4. Refund that same test capture in Studio. Match the refund and the terminal
   payment state with the provider. Repeated status checks should only read the
   existing order. Measure the form handoff and status read separately from
   provider approval and refund timing.
5. If the Experience gate fails, restore its previous image first. Preserve the
   Core order and payment ledger and reconcile pending attempts before rolling
   back Core.

The [current status](status.md#hosted-pilot-earlier-release)
distinguishes the deployed public browser check, local contract tests and
provider evidence.

## Run a connected shop

Use the companion Ambient-C branch containing the connector. Configure server-side
variables in its own ignored environment file, never in browser build variables:

```dotenv
AMBIENT_DATA_ROOT=/absolute/isolated/storyfront-data
AMBIENT_MERCHANT_STORE=fs:/absolute/isolated/storyfront-store
AMBIENT_POSTGRES_URL=postgres://USER:PASSWORD@HOST:5432/ISOLATED_STORYFRONT_DB
AMBIENT_TENANCY=hostname
AMBIENT_COMPOSER=llm
AMBIENT_RUST_COMMERCE_CONNECTIONS={"my-storyfront":{"origin":"https://commerce.example","tenant":"my-shop","locale":"en-GB"}}
AMBIENT_RUST_STOREFRONT_ORIGINS={"my-storyfront":"https://storyfront.example"}
AMBIENT_RUST_STOREFRONT_NAMES={"my-storyfront":"My Shop"}
AMBIENT_RUST_APP_TOKEN=GENERATE_A_RANDOM_SECRET_AT_LEAST_24_CHARACTERS
AMBIENT_RUST_APP_PACKAGE=/absolute/veyndo/extensions/apps/storyfront
AMBIENT_RUST_APP_DB=/absolute/isolated/storyfront-jobs.sqlite
AMBIENT_RUST_APP_PORT=8796
```

Migrate that Storyfront database using its normal migration script. Start the app
service with `bun scripts/rust-commerce-app.ts` and its storefront with the normal
hostname build/runtime. Put an HTTPS reverse proxy in front of each service for
remote access. Local development permits loopback HTTP. Configure the existing
Storyfront OpenRouter provider separately for AI composition; catalog generation
itself makes no model, media-generation, embedding or warm-job requests.

Configure the Rust operator's server environment:

```dotenv
APP_SERVICES={"storyfront":{"url":"https://storyfront-app.example","uiUrl":"https://storyfront-app.example/","token":"THE_SAME_PRIVATE_SERVICE_SECRET"}}
```

Preserve other configured app services when adding this entry. Install **Storyfront**
from **Apps**, then choose **Generate / refresh shop**. Polling shows the
actual job status and the generated product/image counts. **Open shop** leads to the
operator-configured storefront. The same capabilities are available through the
authenticated HTTP/MCP app gateway. A viewer cannot schedule generation.
The operator admits each tenant-to-Storyfront pair in configuration; shoppers and
model output cannot register destinations. The app supports one Storyfront
per configured shop. It is not a public unauthenticated provisioning service.

An operator can also import with:

```sh
bun scripts/connect-rust-commerce.ts my-storyfront 'My Shop'
```

## What is real, and what remains a prototype

A connected checkout persists an actual order in the Rust database, updates stock,
and uses the same idempotency and event paths as the native storefront. Payment
behavior depends on the shop's configured payment method. The default demo payment is
simulated; real providers need their own configuration ([payments](payments.md)). The
connector does not turn a simulated payment into a real settlement.

Catalog publication generates the catalog-based Storyfront, not a reviewed AI story
release. Storyfront's existing LLM composer can answer questions from the imported
facts. Paid composition uses its existing provider and approval rules. Refresh is a
new catalog snapshot; price, tax, shipping, payment eligibility and stock are checked
again at checkout. The companion import has no continuous inventory/webhook sync,
curated story-release preservation or automatic reconciliation of removed items in
old browser bags.

The importer follows root and variant cursor pages, caps the snapshot at 250 SKUs and refuses
incomplete catalogs instead of silently truncating them. It imports the native English, German,
French and Spanish titles and descriptions; existing AI scenes are not translated.
It maps EUR prices from the shop's retail context. Sold-out variants are omitted
from refreshed recommendation snapshots; checkout checks current stock again. Bundles and app-specific
product configuration are refused by this checkout intent contract rather than
inventing prices or dropping customization. Guest checkout uses the existing Rust
checkout form, embedded in a native Storyfront dialog on registered shop domains.
Core sends an exact-origin shopper receipt; Storyfront verifies the completed cart,
order ID and purchased SKU quantities against Core before subtracting those quantities
from its original bag. Receipt IDs prevent duplicate subtraction; an unverified receipt
is retained for retry, and abandoning checkout retains the bag. Cross-origin customer
account SSO and provider-specific external redirect/3DS return flows are not verified. This is not a production SaaS scaling claim.

## Verification

`python3 scripts/checkout_handoff.py` uses real PostgreSQL and verifies empty/stale
cart rejection, tenant separation, revocation on reissue, expiry, one winner under
concurrent consume, old-token revocation, actual merchant-visible ordering and
idempotent replay. CI runs it with the other database suites.

The companion connector tests compile an imported manifest, retain variant facts
and SKU mappings, reject foreign media/duplicates, and exercise destination
validation, bounded responses and authoritative cart transfers. Browser verification
covers Storyfront bag to the existing Rust checkout; the `checkout_handoff`
suite runs the database checks.

## What the recorded runs show

A local import of a demo catalog published ten available SKUs with 33 images, and a browser
bought one of them through the native checkout as a simulated order. The one recorded AI
question proved the provider wiring and catalog access, but its answer was incomplete and
stayed in English; it does not show satisfactory answer quality or a finished AI story release.
The hosted journeys with embedded checkout and current stock belong to an earlier release:
[embedded checkout](evidence/storyfront-checkout-2026-10-21.md) and
[current stock](evidence/storyfront-stock-hosted-2026-11-11.md).

## Native checkout continuity

The frontend route `/checkout?embed=1` renders the same checkout and
immutable order receipt. It permits framing only by the exact HTTPS origin registered
for the requested tenant and sales channel in `hosted_frontends`. Ordinary checkout
retains its configured frame policy. Receipts carry only the shopper cart capability,
cart ID and order ID, never merchant credentials or customer details.

```mermaid
sequenceDiagram
    participant Bag as Original Storyfront bag
    participant Bridge as Private Storyfront API
    participant Core as VEYNDO checkout
    Bag->>Bridge: Product IDs and quantities
    Bridge->>Core: Existing one-use handoff
    Core-->>Bag: Native checkout in a registered-origin frame
    Core->>Core: Lock, price and save localized order snapshot
    Core-->>Bag: Exact-origin completion receipt
    Bag->>Bridge: Receipt and original purchased quantities
    Bridge->>Core: Verify completed cart and order
    Core-->>Bridge: Authoritative completed snapshot
    Bridge-->>Bag: Verified completion
    Bag->>Bag: Subtract purchased quantities once
```

`components/checkout/src/store/product_snapshot.rs` reuses catalog translation inheritance inside the purchase
transaction. The saved cart locale selects the order labels, including variant parent
inheritance; later product translations do not rewrite an existing order.
`src/checkout_page.rs` owns frame admission; `components/checkout/ui/storefront/checkout/embedded-checkout.ts` owns receipt transport.
The private upstream owns the original bag, its idempotent subtraction, dialog and
completion verification. No private Storyfront source is shipped in this repository.

Database regression checks cover foreign origins, tenant/channel mismatch, parent
translations on variants and unchanged saved labels after a later translation edit.
Browser acceptance and deployment evidence are tracked separately from these checks.
Real provider popups, redirects and 3DS are a separate acceptance requirement; a
simulated order does not prove real payment capture.
