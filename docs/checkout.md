# Checkout and the payment boundary

Customers edit contact, structured billing/shipping addresses, delivery and
payment in one page. Existing customer accounts and saved default addresses
continue to work. The summary uses actual product media and authoritative tax,
promotions, delivery and total from the Rust cart calculator.

**Review order** saves the selection and displays the server quote. **Place order**
is a separate explicit action. A cart change invalidates the review; unsaved
address edits survive quantity/coupon updates. Native form validation, visible
errors, pending-state locks and small-screen layout cover the browser path. No
conversion rate has been measured.

A cart can also hold the offer of a [business model](modular-business-models.md#what-a-shop-sells):
goods, access, a reserved time and a rental are then ordered together or not at all.
Basket, checkout, confirmation, order page and [order mail](email-delivery.md) say for each part what was agreed
beside its price: the booked time, how often a price is due, and the price rule of a part that is
billed by use, such as "€0.42 per kWh". Such a part shows "by usage" instead of a zero amount. Work of the shop
in such an offer is done in the time the other parts are booked for, and its line names that time too.

### What is delivered, and when

The server decides whether anything of a cart travels and states it as `requiresShipping` in the cart, the order
and the answers to agents. Goods and hired things travel. Booked times, access, metered use and work do not.

- **Nothing travels:** the cart has no `deliveries`, offers no shipping method and charges no shipping. The checkout
  asks only for the billing address and the payment. That address then decides alone over country, tax, total and
  payment methods, in the cart as in the order. It does so without a delivery address too; such an order has none.
  Where the buyer saved or chose a delivery address before, the server puts the billing address in its place. The
  address book keeps both. A cart that took the delivery address over at the sign-in uses it again as soon as goods
  are added, unless the buyer has saved the checkout since.
  Without a billing address, or with one in a country the shop does not sell to, the selection stays as it was sent:
  a country alone is a choice.
- **Something is hired or belongs to a booked time:** it is needed when that time begins. Its delivery states
  `deliveryDate` with `basis: "booked-start"`, the exact moment in `startsAt` and the day of it. The cart states the
  day in UTC, the order in the time zone the client sent as `X-Commerce-Time-Zone`.
  Where the shipping method or a product needs longer than that, nobody is promised the booked start: the delivery
  states the counted days instead, without `startsAt`, and the step for the goods is due with the last of them. The
  method can still be chosen. What the buyer collects is ready when the time begins.
- **All other goods:** `basis: "calendar-days"`, counted from the day of the order.

Pages name the price the cart will charge. The product list and the product page price goods by the place the cart goes to,
and a download by the billing address as long as nothing in the cart travels. An offer can sell the same product in the other
kind of purchase. For a buyer whose two addresses are taxed differently the server states that price as well, as
`withoutDelivery` (goods in an offer of which nothing travels) or `withDelivery` (a download in one with goods), each with
`price`, `tax_rate` and `calculated_price`. The offer page takes the one that fits the parts of the purchase and the cart it
joins; an offer of several parts is ordered on its own, so goods in the open cart do not change its price. A product sold in an
offer only has the same price wherever the shop names it: on cards, on its page, in a comparison, in recommendations and in the
sections of the page builder. As long as the offer leaves a choice in which nothing travels, that purchase is the one priced.
No request can ask for a price: the cart and the order are priced by their own lines.

Goods of one order that are needed at different times are separate deliveries with one shipping method. The delivery note of
each lists the lines it was packed for.

An order placed with an earlier release states times and price rules in the same way, from the lines its deliveries kept. Where
an order names its offers in the deliveries only, a line is completed when exactly one position has its product and quantity;
any other line stays as it was stored. Shipping costs that were charged are always shown, also where nothing travels.

| You want | Section |
| --- | --- |
| PayPal in the checkout that already exists | [Add a one-page PayPal checkout](#add-a-one-page-paypal-checkout-to-your-frontend) |
| Your own checkout page | [Add a one-page PayPal checkout](#add-a-one-page-paypal-checkout-to-your-frontend), second part, and the [API contract](#api-contract) |
| Address suggestions | [Optional Google address suggestions](#optional-google-address-suggestions) |
| The legal acknowledgement step | [Legal acknowledgement](#legal-acknowledgement) |

## Add a one-page PayPal checkout to your frontend

**Use the checkout that already exists.** In Veyndo Studio, connect a PayPal
Sandbox seller through Shopware Payments and make PayPal available to your
sales channel. On your storefront, put items into the Veyndo cart and open
`/checkout` on the shop origin in the same browser session. The existing
page takes care of contact, delivery, totals, PayPal approval and the order
receipt. A separate site that already has its own cart UI can use the registered
origin and single-use cart handoff used by
[Storyfront](checkout-component.md#how-native-and-embedded-checkout-share-one-order).
The handoff preserves the cart rather than making the customer start over.

**Build the page yourself.** Start with the
[external storefront example](checkout-component.md#external-reference-storefront)
and the [JavaScript and TypeScript SDK](https://github.com/veyndo/sdk).
Your page owns the layout and calls your server. Your server requests the
current quote, shows that exact total, sends confirmation after the buyer's
approval and recovers the same receipt if the response gets lost. Keep the
service credentials on the server. The example runs a simulated payment.
The composed PayPal Sandbox purchase through the separate Checkout service
still needs hosted acceptance. The built-in storefront and embedded Storyfront
already have [recorded PayPal Sandbox wallet and refund tests](shopware-payments-acceptance.md#actual-paypal-sandbox-purchases-and-refunds-4-november-2026).

## API contract

`POST /store-api/checkout/order` can bind its review using both
`x-commerce-cart-revision` and `x-commerce-total-minor` (integer cents). The Veyndo
storefront always sends the pair with the cart token and stable cart-specific
idempotency key. Partial, malformed, negative, stale or changed reviews fail
before order/inventory writes. Already committed replay returns the original
order, even when its old quote headers are replayed. Both headers absent preserves
legacy headless clients; it is not a core-wide mandatory review claim.

Method candidate lists allow changing destination in one page. Their `countries`
restrictions are UI hints; the server independently validates actual availability.
Tenant/channel/cart ownership, stock, contact and authoritative pricing remain
server controlled. The exact pure review predicate is Lean-checked; surrounding
SQL, pricing, UI and provider networking are not proved by that theorem.

## Native PayPal flow

Configured accounts use Orders v2 Sandbox or Live with private server-only
credentials and explicit `bnCode`. No vendor attribution is chosen by a public
fallback. Live requires a valid HTTPS commerce origin. Return/cancel URLs retain
shop and sales channel, never the cart token. The original browser's cart token
is still needed; arbitrary cross-device recovery is not implemented.

The browser hands off to the provider. A return asks for reconciliation; neither
an `approved` URL parameter nor a browser button can mark payment complete.
Only verified remote APPROVED state queues a durable capture. Worker leases,
idempotency, remote reconciliation and exact amount/currency/merchant receipt
checks protect the existing ledger. The customer sees verified completion or an
explicit uncertain state with recovery, without a technical capture button.
Polling is bounded and non-overlapping; terminal states stop it.

## Private Shopware Payments connector

The private repository is `veyndo/shopware-payments`. It owns the separate
payment service and its authorized provider configuration. The public core
keeps the generic commerce and payment contracts. The recorded wallet tests
use Veyndo's connected PayPal Sandbox seller. The
[provider acceptance matrix](shopware-payments-acceptance.md) distinguishes
those tests from production credentials and provider method coverage.

The payments baseline has no SQL attribution default; each attempt snapshot keeps
its original attribution for reconciliation and refunds.

## Payment terms

A payment method that the shop confirms itself (mode **manual**, for example
bank transfer or invoice) can state a term of 1 to 365 days under **Settings →
Payment method**. A company can have a term of its own under **B2B**: it replaces the
days of methods that have a term, 0 means due with the order, and empty means
the term of the shop. A payment that happens at once has no term.

Checkout shows the days at the method and the last day to pay beside the total.
The order keeps both in `cart.paymentTerms` (`netDays`, `dueDate`), and its
agreement makes the payment due at the end of that day (UTC). The invoice prints
the same days and date. The days count from the order, not from the date of the
invoice. A changed term holds for new orders only. An approval of a company
purchase covers the term it was requested with; another term needs a new approval.
If the payment is still open a day after the last day to pay, the worker marks it as
overdue once and publishes `obligation.overdue`; a [flow](automation.md#what-an-order-still-owes)
can react. The shop sends no reminder and cancels no order by itself.

## Verification

`frontend/tests/unit/checkout.test.tsx` checks quote review, preserved drafts,
validation, amount/revision transport, failed review, lost order-create reply, StrictMode return/recovery
and terminal polling. `scripts/checkout_review.py` exercises real PostgreSQL/HTTP
rejections, unchanged stock/orders, tenant ownership and committed replay.
`scripts/payments.py` uses a local wire provider for forged return, automatic
approval capture, lost reply, refunds, webhook verification and restart.

If an order-create reply is lost, the browser reads the same cart once and restores its committed order. Active or different carts and failed reads preserve the original error. It never repeats the purchase command as a recovery action.

These local regressions use synthetic providers. For tests against PayPal
Sandbox and current coverage of individual payment methods, see the
[provider acceptance matrix](shopware-payments-acceptance.md).

## Responsive storefront and order receipt

The standard storefront uses a light editorial palette, fluid type, flexible navigation,
and mobile catalog/product layouts. Checkout owns its form styles directly instead of
relying on loading account styles. A single persistent purchase dock works on desktop
and mobile; review and purchase remain separate explicit actions. Inputs use 16px text,
clear label spacing, visible focus and full-width narrow-screen layout.

After the server accepts an order, `#order-confirmed` displays the immutable order
snapshot, addresses, total, delivery and actual payment state. Finite CSS confetti
celebrates order creation, never asserts settlement. Reduced-motion preference disables
celebration. Reload recovery uses the tenant/channel-scoped completed cart token;
there is no public order-ID lookup. Starting another cart creates a fresh cart token.

## Optional Google address suggestions

Set `VITE_GOOGLE_MAPS_API_KEY` **at frontend build time**. This is a public browser
key: restrict HTTP referrers to the storefront domains, enable only Maps JavaScript
and Places API (New), and configure quotas. Never reuse a server credential.
See Google's [new autocomplete widget](https://developers.google.com/maps/documentation/javascript/place-autocomplete-new)
and [address-form example](https://developers.google.com/maps/documentation/javascript/examples/places-autocomplete-addressform).

The provider script loads only after the shopper activates the translated Google
address button. Only address components are requested; contact/apartment details are
preserved. House numbers, postal towns, ZIP suffixes and US state codes are mapped.
Unsupported destinations, provider failure and stale replies retain the manual editor;
all applied fields stay editable. No browser key means no provider UI or network call.
The tests answer in place of Google; no live lookup is part of them.

`frontend/tests/unit/checkout-experience.test.tsx` covers address mapping, explicit
activation, unsupported destinations, provider failure, stale replies and receipt data.

## Additional payment methods

See [payment provider contributions](payment-provider-api.md#proposing-another-payment-provider) for the
current native adapter boundary, invoice/receipt requirements and the deferred
Nano/XNO proposal. Declaring an app payment method alone cannot mark orders paid.

## Legal acknowledgement

The purchase button explicitly states the obligation to pay. Configurable strict checkout enforces current document acknowledgement server-side and requires separate immediate digital-supply acknowledgement for consumer downloads. Order documents and acceptance are immutable. [Enable and configure the European-operation controls](european-operation.md#strict-checkout-and-durable-documents); demo strict mode is off until reviewed configuration is supplied.
