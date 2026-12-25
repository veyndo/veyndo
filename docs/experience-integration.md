# Bring your own frontend: identity and hosting

This page is for engineers who operate their own frontend service in front of
Veyndo, such as Storyfront. Your service keeps its own source and credentials.
Veyndo gives it four contracts:

| Contract | What your service can do | Section |
| --- | --- | --- |
| Identity exchange | Sign a verified merchant in and create a shop they own | [Identity and inference](#identity-and-inference) |
| Inherited inference | Use the operator's model without holding provider keys | [Identity and inference](#identity-and-inference) |
| Studio entry | Send a signed-in merchant into Studio without a password in the link | [Secure Studio entry](#secure-studio-entry) |
| Storefront binding | Mount your frontend on a shop address and hand carts to the native checkout | [Storefront binding](#storefront-binding) |

If you only want to call the shop from a storefront you host yourself, start
with the [hosted API](hosted-component-api.md) instead. No Storyfront source or
provider credentials belong in this public repository.

## Identity and inference

`POST /api/identity/exchange` accepts an HMAC-SHA256 assertion signed with the runtime-only `IDENTITY_BROKER_KEY` (at least 64 characters). `IDENTITY_BROKER_ISSUER` must match its `iss`. Claims include `aud=veyndo-identity`, `verified=true`, `sub`, `email`, `name`, `iat`, `exp`, a random 64-hex nonce, `workspaceId`, `workspaceName` and `demoCatalog`. Sign the exact path, a newline and the base64url JSON payload. Lifetime is at most 60 seconds; PostgreSQL consumes the nonce once across replicas and restarts. Only an active owner may reconnect an existing shop. Email changes require explicit recovery. An account with a second factor answers with its challenge first unless the claims carry an already verified personal session. Default fashion fixtures are copied only when requested. Two more claims are optional and count only while a shop is created: `locale` is the language the merchant signs up in and becomes the main language of the shop, and `businessModels` lists the IDs of the built-in models the shop starts with ([what a new shop starts with](shop-setup.md#what-a-new-shop-starts-with)). An unknown model answers `400` and creates nothing; the assertion is used up, so sign a new one.

Two more routes use the same assertion: `POST /api/identity/recovery` lists the active workspaces of a verified email together with its credential revision, and `POST /api/identity/session` opens the personal session of an existing account. Neither creates a shop.

This key delegates **verified-email identity authority**; its holder can link the corresponding merchant account. Store it only in the trusted service and Core runtime. It is not a browser API key. The deployment is opt-in and disabled without configuration; it does not weaken normal API authentication.

`POST /api/identity/inference` uses the same route-bound assertion and global provider configuration. Its `system`, `input`, bounded JSON `schema` and up to four raster data URLs are validated. Concurrency is bounded by existing model slots; durable allowance is 50 calls per verified email per UTC database day. Provider keys never leave Core. This is a prototype abuse boundary, not SaaS billing or a whole-platform anonymous shopper budget.

## Secure Studio entry

`POST /api/auth/handoff` requires a personal authenticated merchant session. `POST /api/auth/redeem` consumes its opaque 60-second ticket once and rechecks active membership. The Studio reads `login_ticket` then removes it from the URL before making network requests. Responses issue normal personal sessions. No password or bearer token is put into the link.

## Storefront binding

Authenticated `GET/PUT /api/settings/frontends` reads or binds `{alias, channel, experienceAlias?, appId?, revision?}` within the caller tenant; `DELETE /api/settings/frontends/{alias}` removes a binding. An active channel is required. Aliases and shop IDs share one advisory-lock namespace, preventing concurrent collisions. Reserved platform names cannot be allocated.

`HOSTED_FRONTEND_ORIGIN` is an operator-only HTTPS origin (loopback is permitted locally). `HOSTED_FRONTEND_KEY` authenticates Core-to-frontend requests. `SHOP_DOMAIN_SUFFIX` supplies wildcard shop addresses; the hosting layer separately routes the exact Experience host to the private service. Hostname resolution derives tenant and channel from PostgreSQL, rejects conflicting headers and never trusts an arbitrary browser tenant. Paused shops and disabled channels are unavailable.

### Discover and edit existing Experiences

Commerce Studio's **Storyfronts** page reads the existing tenant-bound mounts from
`GET /api/settings/frontends`. Experience onboarding associates `appId: "storyfront"`
with that mount and installs the public integration through the normal registry in
the same transaction. Merchants
do not reinstall a connector; Apps and Storyfronts show the same owned connections,
including multiple frontends on one shop. Listing itself has no install side effect.

Set `HOSTED_FRONTEND_EDITOR_URL=https://experience.veyndo.ai/design/{alias}` on
the core deployment to expose a passive `editorUrl` on each mount. The operator
template accepts a single alias path component and HTTPS (or local loopback);
credentials, query strings and fragments are rejected. No merchant token is
forwarded to the browser URL. The private deployment's existing `/design/{alias}`
route chooses its configured original native editor or retained legacy editor.
The editor continues to enforce its own canonical Experience ownership and login.
A mounted frontend means **connected**, not **published**, and listing it never
imports products, generates an experience, spends on models or changes publication.

The list is scoped by authenticated workspace and `settings.read`; the real
`identity_broker` PostgreSQL/HTTP suite checks own/foreign/anonymous access. UI
regressions cover mounts without an installed app, loading/failure/retry,
late responses after switching workspace, editor URL safety and localized actions.

Only public assets/pages, allowlisted `/experience-api/context` and `/experience-api/shops/...`, and the reserved public frontend namespace `/api/v1/...` reach a mounted frontend. The latter is delegated only on an operator-bound shop hostname, after the same identity, shop availability, sales-channel privacy/preview and resource-admission checks. Unmounted hostnames and the Studio origin retain the unknown-API denial. Registered Core routes retain their permission and handler; ambiguous/encoded paths are rejected. Private previews can read these endpoints but cannot POST checkout or other effects.

Core admin, Store API, MCP, UCP and private service routes stay separate. The proxy sends the server-derived tenant/channel, never caller-supplied frontend identity or merchant Authorization. Only explicitly configured opaque shopper cookies round-trip. The private frontend must independently check the gateway key, alias, tenant/channel, same-origin writes and requested shop, and restrict its own public endpoint allowlist. This connects a hosted renderer's public commerce/session/AI transport without making its private merchant service public.

### Checkout transfer from an external experience

The original renderer submits SKU/quantity intent to the existing Core cart and
single-use handoff APIs. `checkoutPath` points to
`/checkout?shop=<tenant>&channel=<channel>&language=<locale>#checkout/<ticket>` on the configured
shared Commerce origin. This dedicated Core HTML entry remains there during cart
consumption, payment and receipt; it must not canonicalize to the mounted shop's
renderer. The browser removes the ticket after consumption and persists only the
rotated cart token. Legacy `/?shop=...#checkout/...` links also enter this path.
Core remains the only owner of price, stock, addresses, tax and order creation.
The real `checkout_handoff` suite checks HTML delivery, expiry, replay, foreign
tenants, token revocation and one durable simulated order. A loaded checkout is
not evidence of a successful live provider payment.

## Source and evidence

| Modules | Responsibility |
|---|---|
| `components/identity/src/{store,http}/broker.rs`, `src/auth/broker.rs`, `src/auth/broker_inference.rs` | Signature admission, durable replay, owned provisioning, global structured inference |
| `components/identity/src/http/handoff.rs`, `frontend/src/admin/shell/useStudioAccess.ts` | One-use personal Studio login |
| `src/shop_domains.rs`, `src/shop_domains/frontends.rs` | Authoritative domain scope, guarded registration, public proxy |
| `components/catalog/src/store/product_edit.rs` | Validated stable import IDs, duplicate conflict and normal revision-bound product saves |
| `components/identity/migrations/0001-baseline.sql`, `components/shop/migrations/0001-baseline.sql` | Identity, nonce, handoff, hosted frontend and daily inference persistence |
| `hosted_frontends` in `components/shop/migrations/0001-baseline.sql`, `src/apps/hosted.rs` | Idempotent Experience integration ownership and dependency checks |
| `scripts/identity_broker.py` | Real HTTP/PostgreSQL signatures, foreign ownership, empty/fashion provisioning, handoff, mounts, paused shop and restart regressions |

Hermetic provider tests and these integration checks do not demonstrate Google/Apple production OAuth or actual email delivery. What runs in public is in [current status](status.md#hosted-pilot-earlier-release). These adapters are listed as unproved in the formal inventory; the extracted policies keep their checks.

## Merchant password enrollment and email-link recovery

`merchant_users.password_initialized` records whether a merchant chose a password;
broker-created accounts start uninitialized. Provisioning/import workers may use their server-only sessions, but a
Studio handoff cannot be created or redeemed until the merchant chooses a password.
`user_data` exposes `passwordSetupRequired` so the private integration can route its
workspace button to enrollment instead of attempting a handoff.

`POST /api/identity/credentials` accepts only the existing operator-configured broker's
route-bound HMAC assertion, verified email, subject, audience, expiry and one-use nonce.
The asserted identity must already link to that exact canonical email/account and an
active membership in the requested shop; the member's role stays as it is. It does not create users, link a new
identity, assign roles or trust browser-supplied email/shop claims.

- `set-password`: explicit enrollment/recovery; native Argon2 hashing and the
  12–128-byte password validator. Once a password exists, the claims must carry the current
  credential revision, so an older recovery link is refused. A canonical-account lock serializes credential changes.
  Password replacement marks enrollment complete and revokes old merchant sessions and
  unused Studio handoffs before issuing a new personal session.
- `verify-password`: verifies the existing hash and leaves it unchanged. No email-link
  handler should select password replacement implicitly for an existing-password login.

The private integration owns the 24-hour email ticket, scanner-safe GET, bounded
same-origin form POST, confirmation and localized errors. It consumes the ticket in a
transaction before invoking the broker and restores it if the handoff fails. This is
not a distributed transaction: a lost response can leave a chosen password committed in
Rust while the email ticket remains retryable. Retrying or using existing-password login
recovers that situation; a provider password is never logged or stored by Experience.

Legacy randomly generated broker passwords cannot be distinguished reliably from human
passwords by inspecting Argon2 hashes. Existing email links therefore offer explicit
password setup/recovery alongside existing-password verification; the migration never
silently resets an existing hash. Email-code/OAuth authentication remains supported by
the private Experience workspace. The broker is trusted account-recovery authority;
protect its key as carefully as platform credentials.

The identity component (`components/identity/src/`: `http/broker.rs`, `store/broker.rs`,
`store/sessions.rs`, `store/handoffs.rs`) owns this behavior. `scripts/identity_broker.py`
exercises real PostgreSQL/HTTP setup, ordinary password login, wrong-password refusal,
foreign identity/shop denial, signature/replay rejection, session/handoff invalidation
and preservation of chosen credentials across further broker exchanges. These SQL and
network adapters are **unproved**; there is no Lean guarantee for the whole account flow.

### Automatic Storyfront installation

Private Experience onboarding sets `appId: "storyfront"` on its authenticated
frontend mount, which installs the integration through the normal app installer.
Apps and Storyfronts expose the same owned connections and
editor; an installed integration package does not copy the private renderer into
the core. See [channel management](channel-management.md#storyfront-app-ownership-for-experience-shops)
for lifecycle, dependency protection and migration verification.

Returning from a shared hosted checkout receipt navigates to the canonical shop
subdomain, retaining its channel and content language. Local shops keep their SPA
navigation. The checkout itself stays on `/checkout` through payment and receipt.

## Ordinary SaaS shops with reviewed AI or imported products

The hosted [standard shop wizard](https://start.veyndo.ai/start) offers three starts:
**empty**, **fixed sample catalogue**, or **with AI products**. The third option has
two sources, both reviewed before native shop creation:

1. **Describe products** — supply a description and 1–12 products. The inherited
   model creates fictional proposals with sample EUR prices. Accept the preview,
   then edit product names, descriptions, prices, stocks and taxes.
2. **From a shop URL** — choose a maximum of 1–12 entries and enter public HTTPS
   shop/product URLs. The existing bounded capture pipeline reads supported
   structured product data and displays its original facts/media. Supply your own
   EUR prices, taxes and inventory, and approve reuse before accepting.

The count includes product groups/variants. Capture follows at most eight pages
from up to six entry URLs and may return fewer products when evidence is missing.
This is a reviewed initial catalogue, not a full crawler or automatic migration
of every source shop, customer, stock or order. Source USD prices and observed
foreign availability do not become operational EUR prices or local inventory.

Both ordinary and Experience onboarding share previews, owned snapshot/asset
approval, editable product cards, translation and the native product/media APIs.
**Ordinary SaaS creation does not initialize Storyfront or create an Experience.**
Products belong to the same Rust catalogue used by Studio, Store API, MCP and
checkout. Native product versioning, permissions and sandbox/release operations
continue to apply after import; there is no separate AI catalogue database.

After explicit creation, the existing leased worker provisions the owner shop,
imports approved products and queues the existing welcome access mail. Stable
native product IDs, cached translations and completed-import checkpoints make
retry resumable. Optional AI images are off by default and use Core media jobs
with persisted enqueue intent; configured provider credits apply. Import progress,
worker heartbeat and safe localized failure categories are shown in the wizard.
No API/provider credentials are exposed to browser requests.

The browser submits accepted merchant facts and owned snapshot/key references;
the server loads original source metadata from encrypted owner-held snapshots.
Requests remain bounded to twelve products and 200,000 bytes. A native creation
fingerprint rejects changed catalogue facts under an existing idempotency key.
Changing preview inputs invalidates acceptance; switching accounts clears private
approvals. Empty and fixed-sample shops do not require AI to create.

The private service has its own tests for the wizard, the job worker and the native
import: edited names and EUR prices are preserved, source counts are bounded, foreign
snapshots and changed requests are refused, and an interrupted import resumes. Videos of
a source shop stay external and opt-in. These tests do not certify a paid image provider or external email delivery.
