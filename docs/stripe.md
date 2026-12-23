# Stripe payments

Veyndo integrates Stripe through the provider-neutral [payment provider API](payment-provider-api.md).
Veyndo acts as the Stripe Connect platform. Each merchant connects their own Stripe account, and
every charge is a **direct charge on that connected account**, with an optional platform application
fee. The core keeps the authoritative payment ledger: attempts, captures, refunds, receipt claims,
stock and order events. Stripe code, Stripe keys and Stripe webhooks live only in the Stripe
provider service. Checkout has no Stripe switch statement, and the frontend never sees a Stripe
secret.

This guide covers operators (setup) and merchants (daily use). The last sections list what is
verified and what still needs your own Stripe account.

## Where the service runs and why

The Stripe provider is the Rust crate `veyndo-provider-stripe` in
[`extensions/apps/stripe`](../extensions/apps/stripe). It is **hosted by the existing connector binary**
(`src/bin/connectors.rs`, image `extensions/services/connectors/Dockerfile`) under the path prefix
`/payments/stripe`. It is not an independent process.

We chose this over an independent service for these reasons:

- **Storage and tenant isolation already exist.** The connector service runs as a dedicated non-owner
  PostgreSQL role with forced row security, encrypted per-tenant storage and the single-use OAuth state
  table. The Stripe service stores account bindings, attempt-to-PaymentIntent mappings, performed
  captures and refunds, saved-method handles and webhook events in five `connector_stripe_*` tables
  under the same policy (`extensions/services/connectors/migrations/0004-stripe-payments.sql`).
  An independent service would need a second database role, schema and startup check.
- **The provider boundary is unchanged.** The core calls the service through `PAYMENT_SERVICES`
  (`POST {url}/v1/onboarding`, `{url}/v1/payments/execute`) with its own bearer credential per
  environment. That credential is separate from the connector gateway token, so the payment RPC is
  not reachable through the app gateway and app actions cannot reach it either.
- **The runtime stays Rust-only.** The connector image already has no Python interpreter.
- **Separation is kept where it matters.** The crate depends only on `veyndo-connector-runtime`
  (checked by `scripts/testing/workspace_boundaries.py`), never on the payments ledger or checkout.
  The buyer frame runs on the connector's public origin, which is separate from the shop origin.

## Operator setup

### 1. Stripe platform account

1. Enable Connect on the Veyndo platform account (Dashboard → Connect).
2. For OAuth onboarding of existing Standard accounts, register the redirect URI
   `https://<connector-public-host>/payments/stripe/connect/oauth` and note the client id (`ca_…`).
3. Create two webhook endpoints per mode (test and live):
   - **Account endpoint** (events on your platform account):
     `https://<connector-public-host>/payments/stripe/webhooks/<environment>`
   - **Connect endpoint** ("Listen to events on Connected accounts"): the same URL.

   Subscribe to `payment_intent.*`, `charge.*` (including `charge.refund.updated` and
   `charge.dispute.*`), `refund.*`, `review.*`, `account.updated`, `account.application.deauthorized`,
   `capability.updated`, `payout.*`, `setup_intent.*`, `mandate.updated`, `payment_method.detached`
   and `terminal.reader.action_succeeded` / `terminal.reader.action_failed`.
   `<environment>` is `sandbox` for test mode and `live` for live mode.

### 2. `STRIPE_PAYMENTS` (connector service secret)

Store the following JSON as the secret `STRIPE_PAYMENTS` of the **connector** service. The values below
are placeholders. Never commit real keys.

```json
{
  "app": "stripe",
  "environments": {
    "sandbox": {
      "serviceToken": "REPLACE_WITH_THE_SANDBOX_PAYMENT_SERVICES_TOKEN",
      "secretKey": "sk_test_REPLACE",
      "publishableKey": "pk_test_REPLACE",
      "webhookSecrets": ["whsec_ACCOUNT_ENDPOINT", "whsec_CONNECT_ENDPOINT"],
      "onboarding": "express",
      "connectClientId": "ca_REPLACE_ONLY_FOR_OAUTH",
      "coreUrl": "https://commerce.example.com",
      "publicUrl": "https://pay.example.com/payments/stripe",
      "applicationFee": {"basisPoints": 0, "fixedMinor": {}},
      "refundApplicationFee": false,
      "cardFeatures": [],
      "statementDescriptorSuffix": "SHOP"
    },
    "live": { "…": "the same fields with live keys and a different serviceToken" }
  }
}
```

| Field | Meaning |
| --- | --- |
| `serviceToken` | Exactly the `token` of the matching `PAYMENT_SERVICES` entry. The core sends it as the bearer credential, and the service uses it as the HMAC key of forwarded notifications and to derive buyer-session keys. Each environment needs its own token. |
| `secretKey`, `publishableKey` | Keys of the mode: `sk_test_`/`rk_test_` and `pk_test_` for `sandbox`, `sk_live_`/`rk_live_` and `pk_live_` for `live`. A key of the other mode is refused at startup. |
| `webhookSecrets` | Signing secrets of the account and Connect endpoints (1–4 entries; keep the old one during a rotation). |
| `onboarding` | `express` (default): Veyndo creates an Express account and opens an Account Link. `standard`: the same with a Standard account. `oauth`: the merchant authorizes an existing Standard account. |
| `coreUrl` | Commerce origin that receives signed notifications (`/store-api/payment-providers/stripe/webhooks`). |
| `publicUrl` | Public HTTPS address of the connector, ending in `/payments/stripe`. It **must be a different origin** from the commerce and shop origins; the embedded checkout requires that. |
| `applicationFee` | Optional platform fee per direct charge: `basisPoints` (0–10000) plus `fixedMinor` per currency in the core's minor units. The fee is rounded down to a unit Stripe accepts and is always below the charged amount. |
| `refundApplicationFee` | Refund the proportional application fee together with a refund. |
| `cardFeatures` | Card features your platform is enabled for: `multicapture`, `incremental`, `extended`. Request only what Stripe enabled for you (IC+ pricing); otherwise Stripe refuses the PaymentIntent. |
| `statementDescriptorSuffix` | Optional card statement suffix (at most 22 plain characters). |
| `apiBase` | Only for `contract-fixture`: a loopback fixture URL. Refused for sandbox and live. |

When `STRIPE_PAYMENTS` is missing or invalid, every Stripe route answers `503` with
`PAYMENT_PROVIDER_CONFIGURATION_REQUIRED`. The other connector apps keep working, and the reason is
written to the service log at startup.

### 3. `PAYMENT_SERVICES` (commerce secret)

```json
{
  "stripe": {
    "1.1.0": {
      "defaultEnvironment": "sandbox",
      "sandbox": {"url": "https://pay.example.com/payments/stripe", "token": "SAME_AS_sandbox.serviceToken", "environment": "sandbox", "approvalOrigins": ["https://pay.example.com"]},
      "live": {"url": "https://pay.example.com/payments/stripe", "token": "SAME_AS_live.serviceToken", "environment": "live", "approvalOrigins": ["https://pay.example.com"]}
    }
  }
}
```

The key is the version of the installed package. Shops that installed 1.0.0 keep it with its methods until they
install 1.1.0; keep an entry for each version while shops or open payments use it, with the same values.

`approvalOrigins` only needs the connector's public origin. Onboarding links, the buyer frame and
approval links all start there and redirect server-side to Stripe (`connect.stripe.com`,
`hooks.stripe.com`, bank pages).

### 4. Database role

The connector login needs SELECT/INSERT/UPDATE/DELETE on the five new tables, in addition to the
existing grants ([Rust services](rust-services.md#deployment)):

```sql
GRANT SELECT, INSERT, UPDATE, DELETE ON connector_stripe_accounts, connector_stripe_intents,
  connector_stripe_operations, connector_stripe_instruments, connector_stripe_events TO veyndo_connectors;
```

The commerce setup (`BOOTSTRAP_MODE=migrate`) applies `connectors/0004-stripe-payments` as a forward
migration. The previous release never reads these tables.

### 5. Routes on the connector

| Route | Caller | Authentication |
| --- | --- | --- |
| `POST /payments/stripe/v1/onboarding`, `/v1/payments/execute`, `/v1/payments/account`, `/v1/terminal` | Core | Bearer `serviceToken` of the named environment, `x-tenant` equal to the body tenant, provider `stripe` |
| `POST /payments/stripe/webhooks/{environment}` | Stripe | `Stripe-Signature` (HMAC-SHA256, 300 s tolerance, any configured secret) |
| `GET /payments/stripe/checkout`, `/checkout.js`, `POST /session`, `/confirm` | Buyer frame | Short-lived session token (600 s) bound to tenant, attempt, nonce and parent origin; `Origin` must be the public origin |
| `GET /payments/stripe/go/{token}` | Buyer | Stable per-attempt approval link (signed) |
| `GET /payments/stripe/connect/{token}`, `/connect/oauth`, `/connect/return` | Merchant | Signed seven-day link, single-use OAuth state |

## Merchant guide

### Connect your Stripe account

1. **Apps → Stripe → Install.** The package installs inactive; installing it cannot collect money.
2. **App Studio → Payments** (or the app's account panel): choose the sales channel and environment
   (test or live) and select **Connect**. Veyndo creates the connected account, or starts OAuth for an
   existing account, and opens Stripe's hosted onboarding.
3. Complete onboarding at Stripe, return to Studio and **refresh the status**. The account is ready
   when Stripe enables charges and has no outstanding requirement that blocks payments. The panel shows
   counts of open requirements and their deadline, never personal data.
4. **Settings → Payment methods:** activate the Stripe methods Stripe enabled for your account.

Disconnecting marks the binding disconnected and hides the methods at checkout. For OAuth accounts it
also revokes Veyndo's access. Express and Standard accounts stay with you at Stripe. Earlier payments
stay refundable through their original account.

### Payment methods

| Method id | Stripe types | Currencies (examples) | Capture | Notes |
| --- | --- | --- | --- | --- |
| `checkout` | `automatic_payment_methods` | all card currencies | automatic | Shows every method enabled in your Stripe Dashboard that fits currency, country and amount |
| `card` | card (Apple Pay, Google Pay, Link as wallets) | EUR, USD, GBP, CHF, Nordic, PLN, CZK, HUF, JPY, AUD, CAD, KWD, … | automatic or authorize | Multicapture, incremental and extended authorization when enabled; 3DS/SCA handled by Stripe.js |
| `link` | link, card | major currencies | automatic or authorize | |
| `sepa_debit` | sepa_debit | EUR | automatic | Settles after days (`pending` until Stripe confirms); recurring through saved mandates |
| `ideal`, `bancontact`, `eps`, `p24`, `blik` | the bank method | EUR / PLN | automatic | Redirect to the bank |
| `klarna`, `affirm`, `afterpay_clearpay` | the BNPL method | per provider | authorize | Capture at shipment |
| `bank_transfer` | customer_balance | EUR, GBP, USD, JPY, MXN | automatic | The order shows IBAN, BIC and reference; settles when Stripe matches the transfer |
| `terminal` | card_present | EUR, GBP, USD, CHF, Nordic, CZK, AUD, NZD, SGD, MYR | automatic | Only at a register with a paired reader |

Apple Pay and Google Pay appear automatically. When it creates a checkout session, the service
registers the shop's domain and its own public domain as payment method domains on the connected
account.

### Checkout

The shop shows Stripe's Payment Element inside the secure payment frame. The buyer's choice becomes a
ConfirmationToken. The service confirms the PaymentIntent **on the server**. 3DS runs inside the
frame. Bank and BNPL redirects leave the shop through the approval link the order already holds, and
return to the shop's payment page. A browser message never marks an order paid. Only a verified Stripe
state does, observed through a signed notification or reconciliation.

### After the order

- **Capture** (authorized payments): full or partial. With multicapture, several partial captures
  followed by a final capture.
- **Void** releases an open authorization. **Cancel** closes an unpaid PaymentIntent.
- **Refund**: full or partial, per capture. Pending bank refunds stay pending until Stripe confirms them.
  Refunds made in the Stripe Dashboard appear in Veyndo after the next reconciliation.
- **Transaction details** show the Stripe fee and the platform fee and net amount for automatic
  captures in the invoice currency.
- **Disputes**: Veyndo shows status, reason, the withdrawn amount and the evidence deadline. You can
  submit or stage evidence, or accept the dispute (see the contract notes below).

## Ledger mapping

| Stripe PaymentIntent | Core receipt |
| --- | --- |
| `requires_payment_method`, `requires_confirmation`, `requires_action` | `ready` with the approval link (`pending` with instructions for bank transfers) |
| `processing` | `pending` (capture answers `capturePending: true`) |
| `requires_capture` | `authorized` (authorization id = PaymentIntent id); after a partial multicapture `partially_captured` with the capture collection |
| `succeeded`, automatic capture | `captured` with the charge id, the full amount and completed refunds |
| `succeeded`, manual capture | `captured`/`partially_captured` with the exact capture collection and `captureClosed: true` |
| `canceled` | `voided` after an authorization, `cancelled` otherwise; a partially captured authorization reports its captures as closed |

Every financial receipt also carries Radar's verdict on the latest charge as the core's
[risk signals](risk.md#payment-provider-receipt-signals): `outcome.risk_score` (Radar for Fraud
Teams) as `score`, the risk level and Radar reason as reasons, a `manual_review` outcome as
`review`, a Radar block as `decline`, the charge ID as reference and the card fingerprint as the
instrument key. Nothing about the cardholder is copied. The core uses them only in shops that
enabled [fraud and risk](risk.md).

Amounts convert exactly between the core's minor units and scale and Stripe's unit per currency.
Zero-decimal currencies such as JPY, three-decimal currencies such as KWD (last digit 0), and the
two-decimal whole-unit currencies ISK and UGX are handled. A value finer than Stripe accepts is
refused, never rounded. Every receipt echoes the attempt identity. A PaymentIntent of another
attempt, tenant, amount or currency is refused instead of reported.

Idempotency: every Stripe API mutation (all but the OAuth token exchange and reader removal) sends `Idempotency-Key = veyndo-<sha256(operation, tenant,
environment, attempt, core request key)>`. A create is keyed by the attempt, so one attempt never
gets two PaymentIntents. Before calling Stripe, the service reserves captures and refunds under the
core request key. After a lost reply, the same key finds the original object. Timeouts, 5xx, 409 lock
timeouts and 429 are reported as uncertain (502). The core then asks with `reconcile` and `input.effect`
([contract](payment-provider-api.md#answer-for-an-operation-nobody-heard-about)): refunds and captures are found by
their request key, a charge without the buyer by its attempt in the PaymentIntents of that time.

## Webhooks

For each delivery the service:

1. Verifies `Stripe-Signature` against the environment's secrets (300 s tolerance). It refuses forged,
   tampered and stale deliveries with `400`, and events whose `livemode` does not match the environment.
2. Attributes the event. PaymentIntent, charge, refund, dispute, review and Terminal events resolve
   through the service's own intent records. The event's connected account must equal the attempt's
   account; otherwise the event is ignored.
3. Records the event once per tenant, environment and event id. A replay answers `{"duplicate":true}`.
4. Forwards a signed notification (`x-payment-timestamp`, `x-payment-signature` over
   `timestamp + '.' + body` with the service token) to the core. Dispute events add `"topic":"dispute"`.
   The core then only queues a reconciliation.
5. If the core is unreachable, answers `503`, so Stripe retries the delivery for up to three days.

`account.updated` and `account.application.deauthorized` update the account binding. `mandate.updated`
(inactive) and `payment_method.detached` revoke saved-method handles. `payout.*` and
`setup_intent.*` are recorded. The core has no notification for them yet, and payouts are read on
demand.

## Agent payments and merchant operations

The package declares `disputes` and `payouts` on every method, `delegated_credential` on `card` and
`checkout`, and the method `terminal`, which only a register offers. The core calls the service for them
([disputes](disputes.md), [payouts and fees](payments.md), [agent payments](agent-payments.md),
[register](pos.md)):

- **Shared Payment Tokens** (`input.delegatedCredential`, kind `shared_payment_token`): the service
  checks digest, seller, account, currency, amount and expiry, then confirms with
  `payment_method_data[shared_payment_granted_token]` (no `setup_future_usage`). It stores only
  `credentialId` and `tokenDigest` and echoes `{credentialId, tokenDigest, consumed, providerRef}`.
  A credential that does not cover the payment, or that Stripe declines, answers with
  `status: cancelled`, `confirmed: true`, `consumed: false` and the contract's `refusal`; the
  PaymentIntent of a declined one is cancelled, so nothing charges it later.
- **Disputes**: `dispute_sync`, `dispute_evidence` (text fields map to Stripe's text evidence; texts for
  Stripe's file-only fields are kept as labelled sections in `uncategorized_text`) and `dispute_accept`
  (close).
- **Balances, payouts and fees**: `POST /v1/payments/account` with `balances`, `payouts` and `payout`
  (balance transactions with the attempt resolved from the service's own records).
- **Saved methods and off-session payments**: save with `setup_future_usage`, reuse with `off_session`.
  An SCA-required decline answers `ready` with `authenticationRequired` and the approval link; other
  declines answer `failed` with `declineCode` and `retryable`. Recurring schedules stay in the core;
  Stripe Billing is not used.
- **Terminal**: `POST /v1/terminal` (`register_reader`, `list_readers`, `remove_reader`,
  `connection_token`) and the execute operations `terminal_collect` and `terminal_cancel`. A reader stands
  at a Terminal location of the connected account. The register sends only the pairing code and the name, so
  the service uses the account's only location; an account with none or with several needs the location named in the
  call. Card-present receipts add `cardPresent {brand, last4, entryMode}`. Interac cards are not offered.
- **Incremental authorization**: the execute operation `increment_authorization` is implemented. The
  core has no operation that raises an attempt's amount yet.

## Verification

| Check | What it covers |
| --- | --- |
| `cargo test -p veyndo-provider-stripe` | Mappings, amounts, fees, signatures (wrong secret, tampered body, replay window), tokens, routing, RPC authentication, dispute/payout/terminal shapes, delegated credentials |
| `stripe_payments` suite (`scripts/stripe_payments.py`) | Real core, real connector binary and PostgreSQL against the deterministic Stripe fixture `scripts/testing/stripe_fixture.py`: onboarding, frame, server confirmation, webhooks (forged, stale, replayed, foreign account), capture, refunds with lost replies, manual and multicapture, void, negative RPC controls, disputes, payouts, Terminal, Shared Payment Tokens, disconnect |
| Opt-in test mode | `STRIPE_TEST_SECRET_KEY=sk_test_… cargo test -p veyndo-provider-stripe -- --ignored test_mode` (optional `STRIPE_TEST_CONNECTED_ACCOUNT=acct_…`): authorize, partial capture, refund and idempotent replay against real Stripe test mode, mapped through the same receipt code. It prints no key. |

The fixture reproduces Stripe's documented response shapes. It does not prove Stripe's real behavior.
Before you advertise live support, run these with your own Stripe account:

- the opt-in test-mode check above;
- one complete checkout in test mode through the browser frame, including a 3DS card
  (`4000 0027 6000 3184`) and a redirect method;
- a webhook endpoint test with the Stripe CLI (`stripe listen --forward-to
  https://<connector>/payments/stripe/webhooks/sandbox`);
- Apple Pay on a registered domain, and the eligibility of multicapture or incremental authorization
  for your platform;
- the same in live mode with a small amount.
