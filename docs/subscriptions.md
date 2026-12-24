# Subscriptions and recurring billing

Veyndo sells subscriptions with any payment provider that can save a payment method
and charge it later (`vault` and `recurring`). **The core drives the schedule; the
provider only charges.** Plans, billing periods, trials, dunning, pause and
cancellation live in the `payments` component; each renewal is an ordinary Veyndo
order whose payment is charged off-session through the saved method.

Usage that is metered and billed per period belongs to a business model and its agreement, not
to a plan: see [billing periods](modular-business-models.md#billing-periods-and-late-obligations).

## Decision: core-driven schedules, not Stripe Billing

A PSP-side billing engine (Stripe Billing, Adyen subscriptions, …) would own the
schedule, the invoice and the dunning, and each provider would do it differently. The
order, tax, stock and document flows of Veyndo would then follow the provider's
invoices. Instead the core owns the schedule and creates a native order per cycle, and
the provider contract needs only one capability every card/wallet PSP has: a
merchant-initiated charge of a saved method. The same subscriptions work with every
provider, orders and invoices stay native, and switching providers does not migrate
subscriptions between billing engines. A provider may still use its own objects
internally (a Stripe PaymentIntent with `off_session=true`); Stripe Billing is not used.

## Set up a plan

A plan makes a product a subscription. Price and tax stay on the product.

1. Open **Payments → Subscriptions → Plans → New plan**.
2. Enter the product ID, the interval (day, week, month, year) and how many intervals
   one period has (1–36).
3. Optional **Trial days** (0–365) postpone the first renewal; see below.
4. **Retry after days** is the dunning schedule (default `1, 3, 5, 7`, at most 8 steps of
   1–31 days). **After the last failed retry** chooses `cancelled` (default) or `unpaid`.
5. Save. The plan is revisioned; a concurrent edit gets a conflict.

`GET /api/payments/subscription-plans` and `PUT /api/payments/subscription-plans/{productId}`
(`{revision, plan}`, `payments.manage`) do the same through the API.

## How customers subscribe

At checkout, a signed-in customer selects a method that supports recurring payments,
ticks **Save this payment method for my next purchase** and then **Also allow the shop to charge this method
for my subscription renewals**. Both start unchecked. The checkout is refused when:

* a plan product is bought without that off-session consent or with a method that
  cannot charge off-session;
* plan products are mixed with one-off products, or with plans of another interval.

Plan products bought with manual or simulated payment are not subscriptions.

When the signup payment is captured and the provider confirmed the saved method, the
core records the consent (`payment_consents`, scope `off_session`, text version
`save-payment-off-session@1`), the saved method and the subscription with its paid
first cycle, and emits `subscription.created`. The signup order is cycle 1.

### The plan the buyer agreed to holds

The checkout judges the plans of the ordered products and records the one the buyer agrees to with the payment, in the
transaction of the order. Several plan products in one order are one subscription. It follows the plan of the first product of
the order, with its trial days and retries. A capture can come much later. Until then a merchant can give the
product a plan, change it, or take it away. That counts for the next order, not for this one:

| Between the order and the capture | What the captured payment starts |
| --- | --- |
| A monthly plan becomes weekly, or gets trial days | A monthly subscription without a trial |
| The plan is switched off | A monthly subscription |
| A product without a plan gets one | No subscription. The payment method is saved with the consent. |

The record is `funding.agreedPlan` in the context of the payment: `{productId, plan}`, or `null` when no ordered product had a
plan. It moves with an open payment when the shop
[moves to another installation](managed-hosting.md#what-was-begun-goes-on-once), and it is not sent to the provider. A payment that
an earlier release took has no such field, and an earlier release that still serves during an upgrade does not read it. Then the
subscription starts from the plan the product has at the capture.

## Renewals

When a period ends, the worker opens the next cycle exactly once
(`payment_subscription_cycles` is unique per subscription and sequence):

1. It places a renewal order: a copy of the signup order (same lines, prices, taxes,
   shipping costs and addresses) with a new ID and number, a pending payment and
   `subscription: {id, sequence}`. The order has an agreement like every other one. Access that the
   signup sold is promised again, with the same days and uses, and starts when this period is paid
   ([when access starts and ends](modular-business-models.md#when-access-starts-and-ends)). A completed copy of the
   signup cart backs the order, as for every order. Stock is reserved like at checkout.
   An offer with a choice or with shares renews with the part that was chosen and divides the money of
   each period; [which offers can renew](modular-business-models.md#an-offer-that-renews) follows from what holds between their parts.
2. It creates the renewal payment from the signup payment's terms (provider account,
   method, intent) with a funding choice that names the saved method and
   `offSession: true` plus `mit: {reason: "recurring", initialAttemptId, subscriptionId,
   sequence}`, and queues the provider `create`.
3. The cycle follows the payment ledger:

| Ledger outcome | Cycle | Subscription | Event |
| --- | --- | --- | --- |
| Captured or authorized | `paid` | `active`, period advances | `subscription.renewed` |
| Provider asks for authentication (SCA) | `action_required` with the provider link | `action_required` | `subscription.action_required` |
| Declined (`declineCode`) | `retrying`, next retry by the plan schedule | `past_due` | `subscription.payment_failed` |
| Declined, schedule spent | `failed` | `cancelled` or `unpaid` | `subscription.cancelled` / `subscription.payment_failed` |

Only the ledger marks a cycle paid; a pending or uncertain charge keeps the cycle open
and is never treated as declined. A retry places a new renewal order for the same
cycle; the declined order is cancelled and its stock released by the ordinary ledger
path. If the saved method was removed or its consent revoked, the cycle fails without a
charge.

**SCA.** When the bank requires the customer for a merchant-initiated charge, the
provider answers `ready` with `authenticationRequired: true` and an approval page. The
customer sees **Confirm the payment with your bank** in their account, and the
`subscription.action_required` event carries `actionUrl` so a Flow can email it. After
the customer authenticates, the provider's webhook reconciles the same payment; when it
is captured the cycle is paid and the subscription active again.

**Periods.** Months and years keep the signup day and clamp to the month's end
(31 January → 28 February → 31 March). The plan is frozen into the subscription at
signup (`plan` with `anchorDay`). It is the plan the buyer
[agreed to in the checkout](#the-plan-the-buyer-agreed-to-holds); later plan edits apply to new orders only.

**Trials.** With trial days the subscription starts `trialing` and the first renewal is
charged when the trial ends. The signup checkout itself is still charged as usual, so a
free trial is modelled by a free or reduced first product, or a coupon. A setup-only
payment (saving a method without charging) is not part of the provider contract.

**Proration: none, explicitly.** A subscription never changes plan or quantity in the
middle of a period, and cancellation never refunds automatically. A merchant who wants
to refund part of a period uses the ordinary refund on the cycle's order.

## Pause, resume and cancel

| Who | Where | Commands |
| --- | --- | --- |
| Customer | Account overview → **Subscriptions** | Pause, Resume, Cancel at the end of this period |
| Merchant (`payments.manage`) | **Payments → Subscriptions** | Pause, Resume, Cancel at period end, Cancel now |

A paused subscription is not renewed; resuming makes it active again (its next charge is
due if the period already ended). Cancellation at period end keeps it active until then
and charges nothing further; cancelling now voids open cycles. An accepted
[withdrawal](merchant-operations.md#withdrawals-returns-and-refunds) of the whole signup order cancels the
subscription at once; the withdrawal of single pieces or of one part of an offer changes no renewal. A payment already
submitted to the provider still reconciles in the ledger. Commands carry the
subscription's revision; a stale revision gets a conflict.

| Route | Right |
| --- | --- |
| `GET /api/payments/subscriptions` | `payments.read` (includes the customer email) |
| `POST /api/payments/subscriptions/{id}/{pause\|resume\|cancel}` | `payments.manage`, `{approve: true, revision?, atPeriodEnd?}` |
| `GET /store-api/account/subscriptions` | The signed-in owning customer |
| `POST /store-api/account/subscriptions/{id}/{pause\|resume\|cancel}` | The same customer; cancel is at period end |

Removing the saved method in the account revokes its consents; the next renewal of a
subscription that uses it fails without a charge.

## Events

`subscription.created`, `.renewed`, `.payment_failed`, `.action_required`, `.paused`,
`.resumed` and `.cancelled` carry subscription, customer, status, sequence, renewal
order, exact amount, currency, period end, decline code and the SCA link. All are Flow
Builder triggers.

## Tests

The `payment_merchant` suite covers: plan validation and revisions; refused mixed or
unconsented carts; signup with consent, saved method (`usage: off_session`) and
subscription; a plan that comes, changes or goes between the order and the capture, also for a payment
without a recorded plan; the plan of the first product in an order of several; a renewal that charges
off-session with the MIT reason, initial attempt and sequence; the SCA path with the action link and completion after authentication;
two declines on a two-step schedule ending in cancellation; access that each paid period
gives, that a declined one takes back and that a lost dispute ends; customer pause, resume and
cancel at period end without a further charge; and the merchant list. Unit and property
tests cover period arithmetic with month-end clamping, the dunning schedule, cycle
outcomes and command transitions. Real issuer behaviour for MIT exemptions is PSP
acceptance, not shown by these local tests.
