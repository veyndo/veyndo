# Fraud and risk

Veyndo assesses every payment before it captures the money. One provider-neutral
decision combines what your fraud services say, what your payment provider already
knows (for example Stripe Radar's score) and your own rules, including rules about
shopping agents. An order under review keeps its money uncaptured and its shipments on
hold until you decide; a declined order is cancelled, voided or refunded through the
same payment jobs a merchant uses.

| You want | Where | Section |
| --- | --- | --- |
| Turn risk assessment on and choose providers | Studio → **Payments → Risk**, policy card | [Policy](#policy) |
| Decide orders waiting for review | Studio → **Payments → Risk**, review queue | [Review queue](#review-queue) |
| Rules for agents, amounts and velocity | the rules in the policy | [Rules](#rules) |
| Build a fraud service integration | `POST /v1/risk/assess` | [Provider contract](#provider-contract) |
| React in Flows | `risk.*` events | [Events](#events) |

**Implementation state (1 December 2026):** implemented in the `payments` component and
exercised locally against contract fixtures (`scripts/risk.py`, suite `risk`). No real
fraud provider or PSP was called. See [what is not covered](#limits).

## How a payment is assessed

1. **Checkout.** When an order with a provider payment is placed and the shop's policy
   is enabled, Core stores a pending assessment with a snapshot of the signals: whether
   the buyer is logged in and how old the account is, billing and shipping country,
   whether the addresses differ, an opaque device or session reference the storefront
   sends in the `x-risk-session` header (for example a fraud provider's beacon ID), and
   the agent side of the purchase as the protocol adapters presented it (agent present,
   verified identity, delegated credential, AP2 mandate). Velocity keys are a verified
   agent ID, the customer ID or a SHA-256 digest of the email, never raw contact data.
   The order carries `payment.risk` with `hold: true`.
2. **Gate before capture or authorization.** When the payment provider reports the
   customer's approval (or an authorization Core must capture), Core does not queue the
   capture or authorization directly. It queues one `risk_assess` payment job instead
   and remembers the operation it held back.
3. **Decision.** The job calls every risk provider app in the policy, then combines:
   - each provider's verdict (score 0–100, decision, reasons, optional guarantee);
   - the payment provider's receipt signals, when the policy uses them;
   - the score thresholds (`review`, `decline`);
   - your Rule Builder rules over the signals, velocity counts and earlier chargebacks.

   **The strictest result wins.** A provider that cannot be reached, answers late or
   answers something Core cannot accept counts as the policy's safe default (`review`
   unless you choose `decline`); it never approves. A rule that cannot be evaluated
   counts the same way.
4. **Effect.**
   - *Approve:* the held capture or authorization is queued (with the same request key
     the ledger would have used, so at most one job exists) and fulfillment is released.
   - *Review:* the payment stays uncaptured, fulfillment stays on hold and the order
     appears in the review queue.
   - *Decline:* Core cancels an approved payment, voids an authorization or refunds a
     captured payment through the existing payment jobs.
5. **Money a provider settled on its own** (for example an agent's Shared Payment Token
   charged on `create`) is assessed right after the capture; a decline refunds it.

All of this runs in the payment worker's transaction with the ledger: the attempt is
locked before the assessment, the decision and its jobs, events and order projection
commit together, and the provider calls happen outside any transaction.

### Money on decline

| Payment state | Action | Amount |
| --- | --- | --- |
| `pending`, `ready`, `approved` | `cancel` | none; reserved stock is released |
| `authorized` | `void` | none; confirmed void before stock is released |
| `captured`, `partially_refunded`, `captured_late` | `refund` | captured − refunded − queued refunds − held by disputes |

The refund is admitted by the same serial admission as a merchant refund, including the
proved `refund_admissible` bound, so it can never exceed the captured money and never
pays out money a dispute holds. Multi-capture payments whose refund needs a capture ID
are left to the merchant (`refund_needs_merchant`). A refund does not cancel the order
or restore stock: decide that in the order as usual.

### Fulfillment hold

`payment.risk.hold` is `true` while the assessment is pending, under review or
declined. The native order workflow then refuses to ship a delivery (`riskReview`),
carrier bookings cannot reserve a parcel, and splitting waits. A merchant capture or
authorization of the payment is refused with 409 while the hold lasts.

## Policy

Studio → **Payments → Risk** (read: `payments.read`, change: `payments.manage`).
`GET`/`PUT /api/payments/risk/settings` with `{revision, policy}`:

| Field | Meaning |
| --- | --- |
| `enabled` | assess new payments |
| `providers` | up to four installed risk provider apps, consulted in order |
| `paymentSignals` | use the payment provider's receipt signals (default on) |
| `thresholds` | `{review, decline}` with 1 ≤ review ≤ decline ≤ 100 (default 65/90) |
| `failure` | `review` or `decline`; `approve` is refused |
| `velocityHours` | window of the velocity counts, 1–720 (default 24) |
| `rules` | at most 50 [rules](#rules) |

A save with a stale revision answers 409. A provider must be an installed, active
private payment service app (see [provider contract](#provider-contract)). Turning the
policy off affects new orders; payments that already have a pending assessment are then
approved with the reason `policy_disabled`.

## Rules

A rule is a native Rule Builder condition tree plus the decision it asks for and a
reason code. Rules are evaluated by the same evaluator as every other Rule Builder
condition (`veyndo_automation::rules::evaluate`); there is no second rule engine.
Allowed conditions: `andContainer`, `orContainer`, `xorContainer`, `notContainer`,
`alwaysValid`, `cartCartAmount`, `customerLoggedIn`, `customerIsGuest`,
`customerDifferentAddresses`, `customerBillingCountry`, `customerShippingCountry` and
`orderCustomField` with one of these risk signals:

| Signal | Type | Meaning |
| --- | --- | --- |
| `risk_agent_present` | bool | an agent protocol (ACP, UCP, MCP) placed the order |
| `risk_agent_verified` | bool | the agent's signature was verified (Visa TAP, Web Bot Auth) |
| `risk_credential_present` | bool | the agent pays with a delegated credential |
| `risk_mandate_present` | bool | a verified AP2 checkout mandate binds the purchase |
| `risk_agent_linked` | bool | a personal-agent link binds the agent to the customer (false until links exist) |
| `risk_device_present` | bool | the storefront sent a device or session reference |
| `risk_address_mismatch` | bool | billing and shipping country differ |
| `risk_score` | int | the highest score any source reported |
| `risk_provider_decision` | text | the strictest provider decision, or `none` |
| `risk_account_age_days` | int | age of the customer account; 0 for guests |
| `risk_velocity_agent` | int | earlier assessments of this agent in the window (unverified agents share one key) |
| `risk_velocity_instrument` | int | … of this card fingerprint (from receipt signals) |
| `risk_velocity_customer` | int | … of this customer or email digest |
| `risk_prior_chargebacks` | int | every earlier chargeback of this customer or card |

Amounts compare in major units of the payment currency, as Rule Builder does
(`7123` minor units of KWD are 7.123). Examples:

```json
{"id":"unverified_agent_over_limit","decision":"review","reason":"unverified_agent_over_limit",
 "condition":{"type":"andContainer","config":{"children":[
   {"type":"orderCustomField","config":{"renderedField":{"name":"risk_agent_present","type":"bool"},"operator":"=","renderedFieldValue":true}},
   {"type":"orderCustomField","config":{"renderedField":{"name":"risk_agent_verified","type":"bool"},"operator":"=","renderedFieldValue":false}},
   {"type":"cartCartAmount","config":{"operator":">","amount":100}}]}}}
```

```json
{"id":"mandate_missing","decision":"decline","reason":"mandate_missing",
 "condition":{"type":"andContainer","config":{"children":[
   {"type":"orderCustomField","config":{"renderedField":{"name":"risk_credential_present","type":"bool"},"operator":"=","renderedFieldValue":true}},
   {"type":"orderCustomField","config":{"renderedField":{"name":"risk_mandate_present","type":"bool"},"operator":"=","renderedFieldValue":false}}]}}}
```

Risk rules complement [agent payment rules](agent-payments.md#merchant-rules): those
refuse a purchase before it is placed (limits, allowed agents, required mandates); risk
rules judge a placed order together with providers and history and can hold it for a
person. The Studio editor builds AND rules from these signals; nested conditions can be
saved through the API.

## Review queue

`GET /api/payments/risk?filter=open|approve|review|decline|chargeback|chargeback_lost|chargeback_won|fraud_warning`
lists at most 200 assessments, open reviews first. `GET /api/payments/risk/{id}` shows
one with its reasons, every source's verdict, the signals with the velocity counts the
decision used, the guarantee, the dispute outcome and the claim.

`POST /api/payments/risk/{id}/review` with `{decision: "approve"|"decline", revision}`
(`payments.manage`) decides an open review once; a stale revision or a decided review
answers 409, another shop's assessment 404. Approve releases the held capture and
fulfillment; decline runs the [money action](#money-on-decline). The provider apps that
judged the order receive the merchant's decision as feedback.

## Chargeback loop

When a payment provider reports a dispute of an assessed payment, the assessment learns
its outcome (`fraud_warning`, `chargeback`, `chargeback_won`, `chargeback_lost`) in the
dispute's transaction:

- every risk provider app that judged the order receives a `feedback` call;
- `risk_prior_chargebacks` counts it for the customer and card from now on, so a rule
  can hold or decline the next order;
- if a provider **guaranteed** the order (approved it with a guarantee) and the dispute
  is a fraud chargeback (`fraudulent` or `unrecognized`), Core files one `claim` with that
  provider and stores the claim's ID, state and amount.

The dispute itself, its held money and evidence stay with [disputes](disputes.md).

## Events

Emitted in the transaction that stores the change; all are Flow Builder triggers:

| Event | When |
| --- | --- |
| `risk.assessed` | an automatic decision was stored |
| `risk.review_required` | the decision is review |
| `risk.approved` / `risk.declined` | the merchant approved or declined; `risk.declined` also follows an automatic decline |
| `risk.chargeback` | a dispute outcome reached the risk history |
| `risk.claim_submitted` | a guarantee claim was accepted by the provider |

The payload carries assessment, attempt and order IDs, decision, review state, payment
action, score, reasons, whether a guarantee exists, the dispute outcome and the exact
amount with currency scale; no customer data. Contracts: `contracts/events/risk.*.v1.json`.

## Provider contract

### Risk provider apps

A risk provider is an installed private service app: `runtime: service`,
`category: payment`, permission `payments.provider`, configured by the operator in
`PAYMENT_SERVICES` exactly like a payment provider (same transport, bearer credential,
`x-tenant`, 15-second timeout, 64 KiB bodies, loopback HTTP only for
`contract-fixture`). It uses the payment's environment when the app has one configured,
otherwise its `defaultEnvironment`. A payment provider app may answer risk calls too.
Fraud-service-specific code belongs to that app's own crate or repository, never to Core.

Core sends `POST /v1/risk/assess`:

```json
{"apiVersion":"1","provider":"shield","adapterVersion":"1.0.0","tenant":"shop","environment":"sandbox",
 "operation":"assess","requestKey":"<job>:shield","assessmentId":"r1","attemptId":"a1","orderId":"o1",
 "amountMinor":5990,"currency":"EUR","currencyScale":2,
 "payment":{"provider":"stripe","method":"card","intent":"capture","state":"approved","environment":"sandbox"},
 "signals":{"loggedIn":false,"accountAgeDays":null,"billingCountry":"DE","shippingCountry":"DE",
            "differentAddresses":false,"deviceSession":"beacon-123",
            "agent":{"present":true,"verified":true,"agentId":"visa_tap:k1","scheme":"visa_tap","protocol":"acp",
                     "mandate":false,"credential":true,"credentialKind":"shared_payment_token","linked":false}},
 "input":{},"order":{...order without its cart token...}}
```

`assess` answer:

```json
{"apiVersion":"1","provider":"shield","tenant":"shop","assessmentId":"r1",
 "score":12,"decision":"approve","reasons":["trusted_device"],"reference":"case-123",
 "guarantee":{"guaranteed":true,"amountMinor":5990,"currency":"EUR","reference":"g-1"}}
```

`provider`, `tenant` and `assessmentId` must echo exactly. A score (integer 0–100) or a
decision (`approve`, `review`, `decline`) is required; reasons are at most 20 codes
(`[a-z0-9_.-]{1,64}`); references are bounded printable strings. A guarantee is accepted
only with the provider's own `approve`, in the payment currency and at most the payment
amount. Anything else makes the source *failed* (safe default).

`feedback` carries `input: {outcome, dispute?, reference, guarantee}` with outcome
`merchant_approve`, `merchant_decline`, `fraud_warning`, `chargeback`, `chargeback_won`
or `chargeback_lost`; answer the identity echo. `claim` carries the dispute
(`{id, status, reason, amountMinor, currency, currencyScale}`); answer
`claim: {id, status: submitted|approved|denied, amountMinor}` with an amount within the
payment. Feedback and claims are durable payment jobs: a lost answer is retried with the
same `requestKey` and ends `uncertain` after eight attempts.

### Payment provider receipt signals

Any receipt a payment provider returns may carry

```json
"risk":{"score":42,"decision":"review","reasons":["elevated_risk_level"],"reference":"ch_...","instrumentFingerprint":"fp_..."}
```

(all optional; same bounds as above). Core stores it on the pending assessment as the
source `payment:<provider>`; `instrumentFingerprint` becomes the card velocity key
(digested together with the provider). Malformed signals never block the payment
receipt; they count as a failed source. Mapping for Stripe: Radar's
`outcome.risk_score` → `score`, `outcome.risk_level` `elevated`/`highest` → reason,
`payment_method_details.card.fingerprint` → `instrumentFingerprint`; that mapping
belongs to the Stripe service.

## Data

Owner: [`components/payments`](../components/payments/): pure decisions in
`domain/risk.rs`, SQL in `store/risk.rs`, gate/decision/review/chargeback loop in
`service/risk.rs`; tables `payment_risk_policies` and `payment_risk_assessments`
(forward migration `payments/0011-risk`, forced tenant RLS, unique per attempt, composite
tenant foreign key to the attempt). Risk work uses the existing `payment_jobs`
(operations `risk_assess`, `risk_feedback`, `risk_claim`); there is no second queue.

## Limits

- Exercised against local contract fixtures only (`scripts/testing/risk_fixture.py`,
  the merchant payment fixture). Real fraud services (Signifyd, Riskified, Forter-style
  guarantees) and Stripe Radar need their own provider apps and sandbox acceptance.
- The decision logic has unit tests with negative controls; it is not part of the Lean
  proof. The refund amount uses the proved refund bound.
- Pre-authorization means *before Core asks the provider to capture or authorize*. A
  provider that authorizes or captures on its own (for example an agent credential
  charged on `create`) is assessed afterwards and refunded or voided on decline.
- Digital downloads are not held by the risk hold yet; shipping, carrier booking and
  merchant capture are.
- `risk_agent_linked` stays false until personal-agent links are part of the purchase.

## Verification

```sh
cargo test -p veyndo-payments --lib risk
python3 scripts/verify_integration.py --container veyndo-roadmap-postgres-1 --only risk
```
