# Build a payment provider

Payment apps declare their methods in the same versioned manifest edited in App Studio and produced by coding agents. The public core owns tenant/customer authorization, authoritative minor-unit invoices with explicit currency precision, immutable attempts, reservations, durable jobs, refund admission, verified receipts and order events. An isolated provider owns onboarding, provider-specific conversion, credentials and PSP calls. Shopware Payments implementations and partner attribution live exclusively in the private connector repository.

The strict provider wire/grammar is shared by the crate `veyndo-app-model` and native
Payments. Independent hosts can validate the same complete Manifest and declared
capabilities. Native account readiness, current rights, minor-unit financial ledger,
provider execution and receipt checks retain their existing owners.
[Component acceptance](evidence/app-complete-package-component-2026-11-06.md).

## Package and account lifecycle

Use `runtime: service`, `category: payment`, `permissions: [payments.provider]` and `paymentProvider: {apiVersion: "1", methods: [...]}`. Each method defines `id`, localized `name`, `currencies`, `countries`, `capabilities`, `intent` and `checkout`. Capabilities include capture, authorize, void, refund, multi_capture, details, instructions, vault, recurring, disputes, payouts, terminal and delegated_credential (at most 12 per method). `vault` admits the shared customer-owned saved-method contract described below; `recurring` admits off-session merchant-initiated charges of a saved method by the core [subscription executor](subscriptions.md); `disputes`, `payouts` and `terminal` admit the operations below. `checkout` is `redirect`, `embedded` or `terminal`; a `terminal` method must declare `terminal` (and only it may), and is offered only at POS registers. A declaration never replaces the provider implementation or actual acceptance. Reserved core identities cannot register as external providers.

[The neutral example](../extensions/apps/payment-provider/manifest.json) runs against the local synthetic service in `scripts/payment_providers.py`. It does not implement a PSP. The bundled [Stripe provider](stripe.md) (`extensions/apps/stripe`, hosted by the connector service) uses exactly this boundary: Connect onboarding, PaymentIntents, the Payment Element frame, signed webhook forwarding and the merchant operations below, with no core switch statement and no Stripe secret in the frontend.

1. Install the immutable package through `POST /api/apps`. Its methods enter Settings inactive; installing a package cannot start collecting money.
2. Configure a private versioned service on the operator's server. Tenant and model input cannot choose its URL or credential.
3. App Studio → Payments chooses the business country, sales channel and test/live environment. `POST /api/payment-providers/{app}/onboarding` accepts `operation: start|status|disconnect`, channel, optional environment, country, approve and a bounded requestKey. Mutations require `payments.manage` and approval. The provider must echo exact provider/version/tenant/channel/environment identity, opaque accountRef, ready, status and enabled method IDs. Returned URLs require an operator-approved HTTPS origin. No arbitrary provider payload, credentials or company identity is forwarded to the merchant/model.
4. Activate ready methods in Settings → Payment method. Checkout discovery hides disconnected/uninstalled methods. Readiness is rechecked transactionally at order creation. A channel-specific connection overrides the default, including an explicitly disconnected override. The account panel opens in the saved channel environment. Inspecting or disconnecting a different environment/account cannot replace the active binding; replacement requires an approved `start`.

`GET /api/payment-providers` lists installed contracts and this tenant's account bindings. Onboarding does not trust a browser-supplied merchant ID. A private service must establish that mapping from verified provider evidence.

## Operator configuration

Supply the following shape through a secret store as `PAYMENT_SERVICES`. Tokens below are placeholders; never commit real credentials:

```json
{
  "my_provider": {
    "1.0.0": {
      "defaultEnvironment": "sandbox",
      "sandbox": {
        "url": "https://payments.example.test",
        "token": "REPLACE_WITH_A_PRIVATE_SERVICE_CREDENTIAL",
        "environment": "sandbox",
        "approvalOrigins": ["https://payments.example.test", "https://approved-psp.example.test"]
      },
      "live": {
        "url": "https://payments.example.test",
        "token": "REPLACE_WITH_A_SEPARATE_PRIVATE_CREDENTIAL",
        "environment": "live",
        "approvalOrigins": ["https://payments.example.test", "https://approved-psp.example.test"]
      }
    }
  }
}
```

Retain old versions/environments until all attempts settle, expire, refund and finish their retention period. Existing flat version entries remain compatible. Changing a channel's current account does not rewrite previous attempts. HTTPS, exact environment, bounded bodies, a 15-second timeout, shared connections without redirects and tenant/provider concurrency limits apply. Explicit loopback HTTP is accepted only for `contract-fixture`. Private staging tenants cannot call external payment services.

## Provider RPC and receipt boundary

The core sends `POST /v1/onboarding` or `POST /v1/payments/execute` to the configured service with its bearer credential and derived `x-tenant`. Execute contains API/provider/adapter version, tenant, attemptId, orderId, immutable environment/accountRef/method/intent/capabilities/channel, amountMinor, currency, **currencyScale**, provider reference/capture ID, operation, stable requestKey, input, authoritative order snapshot and return/cancel URLs. Currency scale is stored on the attempt and repeated in its immutable provider context; `7123` with `KWD` and scale `3` means `7.123 KWD`, while `7123 JPY` with scale `0` means `7123 JPY`. Do not assume cents. Cart bearer tokens are removed. Operations are create, reconcile, capture, authorize, void, cancel, refund, checkout_session, inspect, instructions, vault_revoke, dispute_sync, dispute_evidence, dispute_accept, terminal_collect and terminal_cancel. Account-level calls use `POST /v1/payments/account` and `POST /v1/terminal` (below). Provider recovery must reuse request keys and inspect remote state after lost responses.

All financial replies echo the immutable identity and invoice plus a bounded provider reference. Provider-neutral states:

| State | Required evidence |
| --- | --- |
| ready / pending | Matching identity and reference; approved HTTPS URL if present |
| approved | `confirmed: true`; automatically queues the frozen intent |
| authorized | `confirmed: true`, exact authorizedAmountMinor, authorizationId and declared authorize capability |
| captured | `confirmed: true`, exact full settledAmountMinor and captureId, or the capture collection below |
| partially_captured | Confirmed authorized method with `multi_capture`, exact cumulative capture collection below the invoice total |
| voided / cancelled | Confirmed provider state; an existing authorization requires void evidence before releasing inventory |
| refunded | Confirmed exact `refund: {id, amountMinor, currency}` for the queued refund |
| refund_pending | Does not change the refund balance; retry the same operation and poll the original provider refund |

The core enforces global provider/environment/account receipt allocation, immutable capture IDs, serial bounded refund admission and once-only stock restoration. Unknown, mismatched or reused receipts cannot partially update the ledger. Lost or malformed results remain visible as uncertain jobs, and the core [asks about them](#answer-for-an-operation-nobody-heard-about). A late verified capture after release is marked `captured_late` for review. Browser messages, redirects and general app responses never mark an order paid.

## Answer for an operation nobody heard about

An operation that moves or releases money (`capture`, `refund`, `authorize`, `void`, `cancel`, `terminal_collect`
and a `create` without the buyer) is sent once. The HTTP status says what the core may do next:

| Answer to `payments/execute` | Meaning for the core |
| --- | --- |
| 2xx with a valid receipt | Booked |
| 4xx except 401, 403, 408 and 429 | Refused. The core asks once and then closes the operation as failed |
| 401, 403, 429 or no connection | Not accepted; the same operation is sent again with its key, at most eight times |
| 408, 5xx, a broken connection or an unreadable answer | Unknown. Nothing is sent again; the core asks |

The question is the operation `reconcile` with a request key of its own and the operation in `input.effect`:

```json
{"operation": "reconcile", "requestKey": "…",
 "input": {"effect": {"operation": "refund", "requestKey": "…", "amountMinor": 1250, "ageSeconds": 15}}}
```

`effect.requestKey` is the key the operation was sent with; `captureId` is present when it named one. Answer with
the usual receipt of the payment and, when you know it, with `effect`:

```json
{"effect": {"requestKey": "…", "state": "confirmed"}}
```

| `state` | Meaning |
| --- | --- |
| `confirmed` | It took place. The core books only the receipt: `captures`, `refunds` or the payment state, with the request key |
| `pending` | You still work on it |
| `failed` | It ended without effect |
| `none` | You do not know this request key. Say it only when your records are complete |

Leave `effect` out when you cannot tell. The core then reads the receipt: a refund that is missing in the complete
`refunds` list did not take place, unless a refund of the same amount without a request key could be it. A `create`
the service itself does not know is answered with `none`, a `reference` such as `unissued:<attemptId>` and the
echoed identity; the question carries the same delegated credential as the creation.

The core asks after 5, 15 and 60 seconds, then after 5 and 15 minutes, 1, 3 and every 6 hours. `none` counts from
60 seconds on, because an earlier request may still be on its way; the operation is then sent again with its key.
After 24 hours without a statement, or 14 days of `pending`, a person decides
([unclear operations](payments.md#operations-without-a-result)).

## Embedded checkout and subdomains

`GET /store-api/payments/{attempt}/session?parentOrigin=...` requires the owning cart context token. A parent must be the configured commerce origin or the tenant's owned shop/channel subdomain. The provider returns `uiUrl`, scoped sessionToken, matching nonce and expiresIn (maximum 600 seconds). UI and shop must have separate origins; the UI origin must be approved in operator configuration.

A provider can return `readySignal: true` and send `veyndo.payment.ready` after its controls render. The parent checks the same frame/origin/nonce and treats this only as presentation readiness. A 20-second loading timeout exposes a presentation-only reload; no new order or financial command is issued. Legacy providers use frame load. Explicit loopback HTTP UI is restricted to `contract-fixture` and approved origins.

The checkout iframe receives only the scoped token and nonce via an exact-origin message. Parent messages require the exact frame window, origin and nonce. `veyndo.payment.changed` requests server reconciliation; `veyndo.payment.redirect` may navigate only to the already server-approved URL. The private service independently validates the bound parent. An actual provider frontend can implement hosted card fields, wallets or additional fields without obtaining a commerce merchant token. Customer secrets remain with the provider.

## Admin, MCP, flows and events

Merchant HTTP and `merchant.payment` MCP enqueue the same jobs with `payments.manage`; read access uses `payments.read`. Order detail supports authorization capture/void and refunds. `merchant.payment.providers` and `merchant.payment.onboarding` share the account endpoints.

A private app action with handler `payment_command`, `payments.manage`, a payment contract and `flowAllowed: true` lets Flow Builder queue provider-bound commands. Input contains operation, requestKey, approve, optional amountMinor and either attemptId or the authoritative order event. Permission checks are repeated at execution. `payment_onboarding` is deliberately unavailable to flows. Visual/agent-generated payment apps include these shared declarations; actions cannot target another provider's attempts.

Core order/payment events contain the actual provider and environment. `payment.captured` is emitted only after verified ledger admission. Provider-specific webhook authentication belongs to the private service. It forwards a signed notification to `POST /store-api/payment-providers/{app}/webhooks` with x-tenant, x-payment-timestamp and HMAC-SHA256 x-payment-signature over `timestamp + '.' + raw JSON body`, using that version/environment's service credential. Matching notifications are deduplicated and only queue reconciliation; their payload is not settlement evidence.

The [matched Payments callback test](evidence/composed-release-rehearsal-2026-11-10.md#compare-signed-payment-callback-delivery)
exercises this contract with separately hosted Core and Payments. It
checks the original capture and inventory after replaying each approval.

## Evidence and limits

Real HTTP/PostgreSQL tests cover the neutral provider, existing native PayPal behavior, immutable upgrades, capture/refund/authorization/void, hostile onboarding identities/URLs, receipt reuse, signed callbacks, disconnected discovery, ownership and MCP/app actions. Frontend tests exercise agent/visual manifest round trips and forged iframe messages. An extracted Lean policy proves the exact stock-release decision; SQL, async execution, provider code, SDKs, browser behavior and the transport remain outside that proof.

[Shopware Payments acceptance](shopware-payments-acceptance.md) is tracked separately. Private Shopware Payments tests additionally execute its Rust service with the public core, PayPal-shaped local wire responses, source-derived onboarding, hosted subdomain sessions, signed callback delivery, pending refund recovery and private process restart. These are **local synthetic contract tests**, not successful real PSP transactions. Merchant eligibility, partner credentials, wallet domain registration and observed Sandbox/Live outcomes are separate requirements. The public core supports [multiple currencies](currencies.md), checks declared provider currency support, and exercises EUR/USD/JPY/KWD capture and refund with a local adapter fixture. Private provider support must be validated separately. Saved methods, renewals, multiple captures, disputes, payouts and terminals are optional: a provider offers only what its methods declare.

Installed payment apps expose the same account setup in Apps → app details. The account controls are shared with App Studio, including channel/environment selection, status refresh and confirmed disconnect. Only the visual editor changes a provider draft.

## Shared Shopware Payments service

The bundled `shopware_payments` package contains the public, language-neutral
provider contract for PayPal, Apple Pay, Google Pay, Venmo, Pay Later, invoice,
SEPA, Bancontact, EPS, BLIK, iDEAL, MyBank, Przelewy24, card, Swish, Afterpay and
Klarna. The implementation, upstream source and partner attribution remain in
the separate private Rust service. Klarna declares authorization before capture. Checkout shows authorization as an
approved reservation rather than a captured payment or an endless loading state.
Other methods retain their declared capture flow and their country/currency rules.

Operators can configure `simulation` alongside `sandbox` and `live` in the existing
`PAYMENT_SERVICES` version map. Set `defaultEnvironment` to a configured entry;
startup rejects an unconfigured default. Hosted simulation requires HTTPS and a
private RPC credential, just like hosted provider modes. HTTP remains limited to
loopback `contract-fixture` tests.

`GET /api/payment-providers` exposes configured environment names, their default,
owned channel IDs and existing account status under `payments.read`. It never
returns the service URL or token. The shared account panel uses this information,
including existing connections, without requiring unrelated automation access.
Account operations still require `payments.manage`; installing the package leaves
methods inactive until the merchant connects and enables them.

The immutable native order snapshot retains the resolved checkout language, so
the provider document follows the shop language instead of the browser default.

The private service's `SWP_MODE=simulation` uses the same authenticated RPC,
immutable invoice, hosted session, durable signed notification and native Core
ledger. Its page explicitly confirms or cancels a simulated payment without
collecting bank/card data. Approval and its notification are committed together;
server reconciliation alone establishes financial state. The mode rejects real
Sandbox/Live requests and performs no PSP network call. A service restart retains
simulated receipt and idempotency evidence in one fixed private table.

Local acceptance exercises all 17 methods with 12 concurrent callers, native
checkout/cancel/partial/full-refund paths, wrong tenant/nonce, replay, over-refund,
and service restart. The original provider-shaped fixture also retains USD/JPY,
SEPA mandate and historical version tests. These are simulation and contract
checks. Actual wallet SDKs, bank mandates and live provider access retain their
separate provider acceptance requirements.

## Provider-observed external refunds

A confirmed `captured` receipt can optionally include `refunds`, a bounded array of
completed refund records `{id, amountMinor, currency, requestKey?}`. Each record
belongs to the verified original invoice and provider order. Pending, failed and
denied refunds must not be included as refunded money. The native owner rejects
wrong currencies, nonpositive amounts, totals above the captured invoice, duplicate
IDs and changed historical receipt amounts. Repeated snapshots never reduce or
double-count previously admitted refunds.

`requestKey`, when present, must identify the original native refund job for this
same tenant, attempt and amount. This lets a refund first observed during
reconciliation later finish its native job without adding the amount a second
time. Unknown jobs and receipt ownership conflicts are rejected transactionally.
External refunds use the existing payment ledger, receipt claims, order state and
outbox; they do not create a new refund executor or grant any client authority.

## Partial and multiple captures

Methods can declare `multi_capture` together with `capture`, `authorize` and `void`.
The versioned payment setting `captureMode: capture|authorize` chooses the intent
for new attempts; absence inherits the provider declaration. The installed
contract is checked on settings save, publication, upgrade and checkout.

A confirmed settlement may include `captures`, at most 1000 unique records with
`id`, positive integer `amountMinor`, the original `currency`, and optional native
`requestKey`. `settledAmountMinor` equals the sum of this snapshot. Capture IDs
and amounts are immutable and cannot be shared between attempts. The merged
native total cannot exceed the original invoice. `captureClosed` closes the
remaining authorization. Partial/multiple settlement also requires the confirmed
original authorization ID and amount. Legacy single-capture receipts retain the
full-invoice rule.

`merchant.payment` and merchant HTTP accept optional `amountMinor` and
`finalCapture` for capture, and optional `captureId` for refund. Additional
captures require an explicit amount. More than one capture requires the refund's
capture ID. Provider refund entries carry that capture ID too. A returned
capture `requestKey` must name an owned native capture job with the exact amount;
one native job cannot acquire two capture IDs. Provider observations can complete
that original pending/uncertain job. Providers return `capturePending: true`
while a capture outcome is unresolved; the Core retains its reservation and
asks about the original identity. No new request identity is generated on a retry.
Internal capture/refund allocation maps never travel back to the provider RPC.

Voiding a partially captured authorization returns its confirmed capture snapshot
with `captureClosed: true`. It must not report whole-order cancellation or release
sold stock. Public customer commands cannot override amount/finalCapture/captureId;
for an authorization intent, customer approval requests authorization rather than
merchant capture. [Merchant workflow](payments.md#capture-and-refund).

## Read-only transaction inspection

A method may declare `details`. The native payment details operation issues
`inspect` through the original frozen service version/account. Its receipt keeps
the usual immutable invoice identity and adds a typed `details` object containing
reference/status/timestamps and bounded authorization/capture/refund entries.
Each entry has ID, status, exact minor amount, currency/scale, optional timestamps,
`finalCapture`, exact `fees` (`provider` or `platform`) and optional fee/net amounts.
Unknown fields and customer/card/bank data are rejected. This is an observation,
never a native settlement transition. No customer/order payload is sent for inspection.
See [transaction details](payments.md#transaction-details-and-history).

## Customer-owned saved instruments

A method declaring `vault` can receive native `funding` with stable customer and
consent identity, either explicit save consent or a previously admitted opaque
handle. The native Core requires the current owning customer session and freezes
the original account, method, environment and adapter version. It rechecks
revocation before dispatching a queued create.

After a verified successful financial observation, the provider may return
`vault: {reference, customerId, consentId, brand?, last4?}`. The reference must be
an opaque private-service handle, never the PSP token. Delayed evidence follows
ordinary signed reconciliation. Optional vault storage failure cannot roll back
the financial receipt. `vault_revoke` uses the same durable payment jobs and
returns the immutable receipt identity plus `vaultRevoked: true` and the matching
`vaultReference`; it cannot change the financial state.

HTTP/MCP/account controls, rollout and token ownership are described in
[saved payment methods](payments.md#saved-payment-methods).

## Delegated agent credentials

A method that charges an agent-supplied credential declares `delegated_credential`
and optionally `delegatedCredentials: ["shared_payment_token", "network_token",
"ap2_payment_mandate"]` (default: Shared Payment Tokens only). Core sends the
credential once, on the attempt's `create` (or `authorize`), as
`input.delegatedCredential` with `credentialId`, `kind`, `scheme`, `token`,
`tokenDigest` (`sha256:<hex>` of the token), `constraints` (`seller`,
`sellerAccountRef`, `maxAmountMinor`, `currency`, `expiresAt`, `singleUse`,
`checkoutSessionId`, `declared`), the verified `agent` and the AP2 `mandates`.
Before that Core has checked the merchant's agent rules, the limits against the
exact invoice, single use across all tenants and the method declaration. The
credential never appears in the `context` echo or on later operations.

A financial receipt for such an attempt must echo
`delegatedCredential: {credentialId, tokenDigest, consumed: true, providerRef?}`.
A missing or different echo, or `consumed: false` with a settled state, is
rejected like any mismatched receipt. A refusal answers the `create` with
`status: "cancelled"`, `confirmed: true` and
`delegatedCredential: {credentialId, tokenDigest, consumed: false, refusal}`,
where `refusal` is `credential_expired`, `credential_amount_exceeded`,
`credential_seller_mismatch`, `credential_already_used`,
`credential_currency_mismatch`, `credential_declined` or
`credential_unsupported`; Core cancels the attempt and releases stock. After a
confirmed outcome Core erases the token and keeps its digest as evidence.
The neutral fixture (`scripts/testing/delegated_provider.py`) implements this
contract. See [agent payments](agent-payments.md).

## Embedded payment loading

The provider frame stays visible with localized loading feedback. Until ready,
the parent repeats only the prebound token/nonce handshake to the fixed provider
origin. Source, origin and nonce checks remain in place. A timeout preserves the
order and offers retry plus the existing server-approved approval link in a new
tab. Returning, readiness messages and SDK callbacks trigger reconciliation; only
verified server evidence changes the financial state.

## Provider return routing

Some providers append their order and payer fields after a URL fragment. The
return view extracts only a bounded attempt reference from `#payment/ID` and
ignores appended fields. It still requires that browser's existing scoped cart
token. Returning or changing the return flag can only request server
reconciliation; neither provider URL fields nor the fragment establish payment.


## Safe operational diagnostics

A non-success private provider response may contain one exact public error code:
`PAYMENT_SAVED_METHODS_UNAVAILABLE`, `PAYMENT_METHOD_UNAVAILABLE` or
`PAYMENT_PROVIDER_CONFIGURATION_REQUIRED`. Core ignores every other provider
error body and retains its generic failure. No provider description is forwarded.
The same bounded response reader and current operator-pinned service apply.

Merchant transaction details add an optional `jobs[].diagnosticCode` for those
codes only. Reading still requires the current shop and `payments.read`; financial
actions retain their separate rights. Studio translates the code into the cause
and recovery step in English, German, French and Spanish. The operational hint
never changes captured money, order state, ownership or idempotency identity.
A provider timeout remains uncertain until the provider answered the core's question about it.

## Provider routes beyond execute

The Stripe provider service also implements the account and terminal paths: `POST /v1/payments/account` (`balances`, `payouts`, `payout`) and
`POST /v1/terminal` (`register_reader`, `list_readers`, `remove_reader`, `connection_token`), plus
the execute operations `dispute_sync`, `dispute_evidence`, `dispute_accept`, `terminal_collect`,
`terminal_cancel` and `increment_authorization`. The core calls them only for methods that declare the
capability, and has no command for `increment_authorization`. Every reply echoes the identity block. A provider
that lacks an operation answers `400`. Forwarded notifications may carry `"topic":"dispute"`.
See [Stripe payments](stripe.md#sibling-contracts-agent-payments-and-merchant-operations).

## Proposing another payment provider

Payment proposals are welcome, but adding a method name does not implement a
payment provider: a method name or an arbitrary service action cannot register
settlement or write payment state. A provider implements and verifies the contract
above. [Multi-currency](currencies.md) is resolved before payment preparation;
adapters receive minor units and explicit precision.

Before enabling a payment method, a contribution must define and exercise:

1. **An immutable invoice:** tenant, order, attempt, provider/version, environment,
   recipient, exact amount/unit and any exchange quote/expiry. Currency conversion
   must use exact integer units and an explicit merchant-approved policy.
2. **Server verification:** a trusted, operator-configured provider or node checks
   confirmation, recipient and amount. Browser input, redirects, model output and
   aggregate account balances cannot mark an order paid. Customer-supplied RPC
   URLs must not trigger arbitrary server requests.
3. **Exclusive attribution:** evidence must be assigned to one invoice, with
   atomic duplicate/replay rejection across orders and tenants. A public receipt
   proves a transfer; it does not by itself prove which order paid for it.
   Reconciliation must recover safely after a lost reply or worker restart.
4. **A defined lifecycle:** pending, confirmed, expired, cancelled, underpaid,
   overpaid, late payment, uncertain verification and refund handling. Inventory,
   order events and flows must consume the actual ledger transition exactly once
   locally. Refund destinations require their own verified policy.
5. **Bounded execution and privacy:** isolated provider credentials, timeout and
   retry limits, tenant authorization and safe customer-visible receipts. Public
   ledger data must not cause private order/customer information to be published.
6. **Tests on the real path:** local provider fixtures plus HTTP/PostgreSQL tests
   for confirmation, wrong recipient/amount, forged receipts, replay, foreign
   tenants, races, outages, restart and late payment. An authorized provider-side
   test is required before advertising live support. Pure critical decisions
   follow the [formal contract procedure](formal-verification.md).

A first-party Nano (XNO) method was proposed and deferred: account-level node
state does not identify an invoice payment, so an adapter would first have to bind
confirmed per-block evidence to one immutable invoice as required above. No such
adapter, wallet custody, node or exchange-rate service exists.

## Disputes

A method declaring `disputes` reports disputes for its attempts. Any `reconcile` or
`dispute_sync` reply may carry `disputes`, at most 20 records:

```json
{"id":"dp_123","status":"needs_response","reason":"fraudulent","amountMinor":1999,"currency":"EUR",
 "captureId":"CAP-1","fundsWithdrawnMinor":1999,"fundsReinstatedMinor":0,
 "evidenceDueBy":"2026-12-12T23:59:59Z","createdAt":"2026-11-29T10:00:00Z","networkReasonCode":"10.4",
 "fees":[{"category":"provider","amountMinor":1500,"currency":"EUR"}],"evidenceSubmittedAt":null}
```

States: `warning_needs_response`, `warning_under_review`, `warning_closed`,
`needs_response`, `under_review`, `won`, `lost`. Reasons: `fraudulent`, `duplicate`,
`product_not_received`, `product_unacceptable`, `subscription_canceled`,
`credit_not_processed`, `unrecognized`, `general` (anything else is stored as
`general`). Amounts are cumulative and exact; an inquiry withdraws nothing, `won`
reinstates every withdrawn unit, `amountMinor` cannot exceed the captured amount and
the currency is the payment's. Unknown fields are refused; customer data never appears.

A signed webhook notice with `"topic":"dispute"` queues `dispute_sync` instead of
`reconcile`. `dispute_evidence` receives `input: {disputeId, submit: true, evidence}`
(text fields and text documents, see [disputes](disputes.md#api)) and answers with
`dispute` (status `under_review`, `evidenceSubmittedAt` set). `dispute_accept` receives
`{disputeId}` and answers with `dispute` in `lost`. Both carry the usual receipt identity.

## Risk signals and risk providers

Any receipt may carry an optional `risk` object (`score`, `decision`, `reasons`,
`reference`, `instrumentFingerprint`) that takes part in the shop's risk decision; a
private service app can also answer `POST /v1/risk/assess` as a risk provider. See
[fraud and risk](risk.md#provider-contract).

## Payouts, balances and fees

A method declaring `payouts` makes its account answer `POST /v1/payments/account` with
`{apiVersion, provider, adapterVersion, tenant, channel, environment, accountRef,
operation, requestKey, input}`. Every reply echoes `apiVersion, provider,
adapterVersion, tenant, environment, accountRef`.

| Operation | Input | Reply |
| --- | --- | --- |
| `balances` | `{}` | `balances: [{currency, currencyScale, availableMinor, pendingMinor, reservedMinor}]`, at most 32 |
| `payouts` | `{limit 1–100, cursor, createdFrom, createdTo}` | `payouts: [Payout]`, `nextCursor` |
| `payout` | `{payoutId, limit, cursor}` | `payout`, `transactions: [Transaction]`, `nextCursor` |

`Payout = {id, amountMinor, currency, currencyScale, status (pending|in_transit|paid|failed|cancelled), createdAt, arrivalDate (YYYY-MM-DD), method (standard|instant), failureCode (exactly when failed), automatic}`.
`Transaction = {id, type (charge|refund|dispute|dispute_reversal|fee|adjustment|payout|other), amountMinor (signed gross), feeMinor ≥ 0, netMinor = amountMinor − feeMinor, currency (the payout's), createdAt, attemptId?, sourceRef?, fees: [{category (provider|platform|tax), amountMinor, currency}]}` with `Σ fees = feeMinor`.
Reads never change the ledger; see [payouts](payouts.md).

Shares of a divided payment are released to partners only while one connected account can pay out:
the account is `ready`, its package is active, and `status.payoutsEnabled` of its onboarding answer
is `true`. When the account does not say, a method that declares `payouts` counts instead. The core
checks this again in the transaction that releases the share.

## Off-session merchant-initiated charges

A method declaring `vault` and `recurring` receives renewal `create` operations whose
`funding` names the saved method:

```json
"funding":{"id":"instrument","instrumentId":"instrument","reference":"opaque vault reference","customerId":"…",
  "consentId":"…","consentVersion":"save-payment-off-session@1","consentScope":"off_session","offSession":true,
  "mit":{"reason":"recurring","initialAttemptId":"signup attempt","subscriptionId":"…","sequence":3}}
```

The provider sets its PSP's MIT flags itself (for example the network transaction
reference of the signup) and answers: `captured`/`authorized` as usual;
`ready` with `authenticationRequired: true` and an approved `approvalUrl` when the
issuer requires the customer (SCA); or `failed` with `confirmed: true` and
`declineCode` (`insufficient_funds`, `card_declined`, `expired_card`,
`authentication_required`, `processing_error`, `do_not_honor`, `other`) when declined
without funds. `failed` is admitted only for off-session `create`. Customer-present
signup with future use sends `funding.consentScope: "off_session"` and
`setupFutureUsage: "off_session"`; a `vault` result may add `usage`.

## Card terminals

A method with `checkout: "terminal"` and the `terminal` capability serves POS
registers. Reader management uses `POST /v1/terminal` (same identity envelope as
`/v1/payments/account`):

| Operation | Input | Reply |
| --- | --- | --- |
| `register_reader` | `{registrationCode ≤ 64, label ≤ 100, location?}` | `reader` |
| `list_readers` | `{}` | `readers` (≤ 100) |
| `remove_reader` | `{readerId}` | `removed: true, readerId` |

`Reader = {id, label, deviceType, status (online|offline), serialNumber?, location?}`.
The sale's attempt is created as usual (`create` answers `pending` without an approval
URL); `terminal_collect` with `{readerId}` presents it on the reader and answers
`pending`; the card read completes asynchronously and a webhook or `reconcile` reports
`approved`/`authorized`/`captured`, after which the core captures as for every method.
`terminal_cancel` with `{readerId}` withdraws the reader action. A receipt may add
`cardPresent: {brand?, last4?, entryMode}`; never a card number. See
[point of sale](pos.md#card-terminals).
