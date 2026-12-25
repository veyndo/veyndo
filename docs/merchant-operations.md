# Customer accounts, orders and merchant operations

The storefront, merchant HTTP API and MCP use the same persisted operations.
All examples use synthetic data.

## Registration through checkout

```mermaid
flowchart LR
    A[Register / sign in] --> B[Customer identity and address book]
    B --> C[Billing and shipping selection]
    C --> D[Authoritative cart quote]
    D --> E[Atomic order / stock reservation]
    E --> F[Immutable customer and address snapshots]
    E --> G[Payment provider / manual payment]
    F --> H[Customer history and merchant details]
    E --> I[Outbox event → flows and app inboxes]
```

A registered customer has a shop-owned ID and customer number, email, first/last
name, salutation/title, company, VAT IDs, phone, birthday, preferred payment
method, language/sales-channel provenance, login timestamps, address defaults
and derived order count/amount/last-order date. Price groups and account status
are merchant-owned. Standard read fields are exposed in the customer detail;
`profile` holds the contact record.

Addresses include recipient, first/last name, company/department, VAT ID,
street/house number, postal code (`zipcode` accepted as input alias), city,
ISO country, region/state, two additional lines, title/salutation and telephone.
Addresses use ISO country codes and native method/channel identifiers.

| Store API | Behavior |
|---|---|
| `POST /store-api/account/register` | Structured contacts; optional distinct `billingAddress`/`shippingAddress` created in the same transaction |
| `POST /store-api/account/login` | Argon2 verification, context-token rotation, independent customer session and saved address/payment defaults |
| `GET/PUT /store-api/account/profile` | Own contact/preferences; cannot change group, account status or email identity |
| `GET/POST /store-api/account/addresses` | Own address book, capped at 100 addresses; separate default billing/shipping IDs |
| `PUT/DELETE /store-api/account/addresses/{id}` | Revision-checked edits/deletion; composite foreign keys preserve customer/tenant ownership |
| `PUT /store-api/checkout/context` | Contact, billing/shipping addresses or owning address IDs; method/country eligibility and cart revision checks; [one address](checkout.md#what-is-delivered-and-when) counts when nothing travels |
| `POST /store-api/checkout/order` | Idempotent stock-locked order; copied customer and addresses, prices/taxes, delivery and payment records |
| `GET /store-api/account/orders` | Own cursor-paginated orders; explicit shopper projection excludes context tokens, checkout credentials and internal automation/notes |
| `GET /store-api/account/orders/{id}` | Same customer/tenant ownership predicate, immutable addresses, current payment/delivery, translated workflow state labels and issued document metadata |
| `GET /store-api/account/orders/{order}/receipts/{id}/pdf` | Owned-order plus tenant/order/receipt binding; same immutable PDF renderer as Studio |
| `POST /store-api/account/password` / `logout` | Password changes revoke previous sessions; logout revokes its session and invalidates the supplied open authenticated cart |

Customer requests use `x-tenant` and `x-customer-token`. Cart requests additionally
use the capability `sw-context-token`; address-ID selection needs both the owning
customer session and its authenticated cart. **Entering an email grants no
customer identity.** Account orders, PDFs and downloads require the immutable
customer ID recorded at purchase.
Matching email alone does not assign either new or historical guest orders.
Legacy pre-snapshot records remain unassigned to accounts; there is no automatic
claim/backfill from an unverified contact email. Qualified CRM staff still see
them, and paid guest files retain exact original cart-token admission.
Completed cart capabilities remain valid for their
payment handoff; logout invalidates open carts, not existing provider operations.

Review identity follows the same principle: a purchase badge needs the original
cart or recorded account ID, never typed contact email. Cart/account review
namespaces stay separate; customer review-count rules consume actual account
submissions; no badge is derived from an email address.

The storefront collects email and billing address for every checkout, with a
separate delivery address when wanted. Financial/manual methods require those
fields server-side. The explicit simulated demo method retains compatibility
with minimal historical headless fixtures. Registrations without addresses are
allowed; the buyer supplies them before the visible storefront checkout.

### Use the signed-in browser with the SDK

Install [SDK 0.4.14](https://github.com/veyndo/sdk/releases/tag/v0.4.14).
In a page served by the shop, use its origin and shop ID. The Account and
Checkout clients reuse the buyer session established by the shop's login.

```js
import { createAccountClient } from '@veyndo/sdk/account';
import { createCheckoutClient } from '@veyndo/sdk/checkout';

const options = { baseUrl: window.location.origin, shop, credentials: 'same-origin' };
const account = createAccountClient(options);
const checkout = createCheckoutClient(options);
const { addresses } = await account.profile.get();
const { payments } = await checkout.options();
```

The browser sends the HttpOnly cookie. The SDK reads the current shop's
CSRF proof cookie for each request. For server-side integrations, pass a
buyer token explicitly. The examples below show that form.

For a frontend you host yourself, [use the SDK from your backend](https://github.com/veyndo/sdk/blob/main/docs/integration-recipes.md#sign-in-buyers-from-your-backend).
The backend can register and sign in buyers, replace a password and revoke the
session. After sign-in, use the returned cart token for subsequent checkout calls.

#### Register and sign in with the SDK

Use the same account client to register, sign in and sign out in your shop.
Registration starts the buyer session. For an existing buyer, send the
token of the open cart so the buyer keeps its contents when signing in.

```js
// Registration form.
await account.session.register({ name, email, password });

// Sign-in form for an existing buyer.
const signedInCart = await account.session.signIn(
  { email, password }, { cartToken: openCart.token },
);
const cartAccess = { cartToken: signedInCart.token };

// Sign-out action. Pass the token only if there is still an open cart.
await account.session.signOut(cartAccess);
```

Use the new cart token returned from sign-in for subsequent checkout calls.
Sign-out clears the shop session. When it also detaches an open cart, open a
fresh cart for the next guest.

#### Change a buyer password with the SDK

In the signed-in shop browser, pass the current and new password from the
account settings form.

```js
await account.session.changePassword({ oldPassword, newPassword });
const currentBuyer = await account.profile.get();
```

Core replaces the current HttpOnly session and revokes the buyer's previous
sessions. The SDK reads the new CSRF proof on the next request. The same
Account and Checkout clients can continue the purchase.

### Edit the buyer profile with the SDK

Install [SDK 0.4.14](https://github.com/veyndo/sdk/releases/tag/v0.4.14) to
read the buyer's account and save editable contact fields.

```js
import { createAccountClient } from '@veyndo/sdk/account';

const account = createAccountClient({ baseUrl: shopOrigin, shop });
const buyer = { customerToken };
const current = await account.profile.get(buyer);
const { address, ...contact } = current.profile;
await account.profile.save({
  ...contact,
  name: contact.name ?? 'Example Buyer',
  phoneNumber: '+4930123456',
}, buyer);
```

The save replaces the contact record. Send the editable values the buyer wants
to keep. Account identity, email and customer group come from the buyer session
and Core. Use the address book methods below to change delivery and billing
addresses. In a browser on the shop origin, configure `credentials: 'same-origin'`
to use the existing session cookie.

### Manage buyer addresses with the SDK

Install [SDK 0.4.14](https://github.com/veyndo/sdk/releases/tag/v0.4.14) to
read and update the signed-in buyer's address book. In a browser on the shop
origin, configure `credentials: 'same-origin'` to use the session cookie.

```js
import { createAccountClient } from '@veyndo/sdk/account';

const account = createAccountClient({ baseUrl: shopOrigin, shop });
const buyer = { customerToken };
const saved = await account.addresses.create({
  address: { name: 'Example Buyer', street: 'Example Road 4',
    postalCode: '10115', city: 'Berlin', country: 'DE' },
  defaultShipping: true,
}, buyer);
const book = await account.addresses.list(buyer);
console.log(saved.id, book.defaultShippingAddressId);
```

Use `saved.id` as `shippingAddressId` in
[Checkout selection](checkout-component.md#choose-shipping-and-payment-from-the-sdk).
The address book returns up to 100 entries, their individual revisions and the
default billing and shipping IDs. For `addresses.update` and `addresses.remove`,
send the address revision from the list. On HTTP 409, reload the address book
before asking the buyer to confirm the change again. The completed order keeps
its own copy of the shipping and billing addresses.

### Read order history with the SDK

Install the [SDK 0.4.14 archive](https://github.com/veyndo/sdk/releases/tag/v0.4.14).
The account client reads the signed-in buyer's orders. Use the same shop and
buyer context for each page and for order details.

```js
import { createAccountClient } from '@veyndo/sdk/account';

const account = createAccountClient({ baseUrl: shopOrigin, shop });
const buyer = { customerToken };
const page = await account.orders.list({}, buyer);
const first = page.elements[0];
if (first) {
  const order = await account.orders.detail(first.id, buyer);
  console.log(order.orderNumber, order.cart.price?.totalMinor, order.receipts);
  const invoice = order.receipts.find(receipt => receipt.kind === 'invoice');
  if (invoice) {
    const pdf = await account.orders.receiptPdf(order.id, invoice.id, buyer);
    console.log(invoice.number, pdf.byteLength);
  }
}
if (page.nextCursor) {
  const next = await account.orders.list({ after: page.nextCursor }, buyer);
  console.log(next.elements.length);
}
```

Core returns up to 100 orders per page. Each detail contains the stored
addresses and cart snapshot, current payment and delivery state and
customer-visible receipts. `orders.receiptPdf` returns a `Uint8Array` that you
can write to a file in Node or use to create a browser download. It uses
the same buyer session and applies `maxResponseBytes` (1 MiB by default).
In a browser on the shop origin, use `credentials: 'same-origin'` to use
the existing session cookie.

### Download purchased files with the SDK

The same account client lists files from the buyer's eligible orders. Use the
shop content locale to resolve the display title.

```js
import { createAccountClient } from '@veyndo/sdk/account';

const account = createAccountClient({
  baseUrl: shopOrigin, shop, locale: 'de-DE', maxResponseBytes: 8 * 1024 * 1024,
});
const buyer = { customerToken };
const { elements } = await account.downloads.list(buyer);
// Fetch the selected file when the buyer clicks Download.
const selected = elements[0];
if (selected) {
  const { bytes, mime } = await account.downloads.file(selected.orderId, selected.id, buyer);
  console.log(selected.name, selected.filename, mime, bytes.byteLength);
}
```

Core checks the purchase and payment again on each download. The order pins
the purchased file, so existing buyers keep access when it is withdrawn from
sale. A full refund or an accepted withdrawal of the article revokes access. The SDK returns bytes and MIME type for
a download and uses a 1 MiB response limit by default. Configure the account
client for files up to 20 MiB.

## Merchant API and MCP

The CRM supports bounded customer search, detail, contact/group/status changes,
address books and own associated order history. Address routes are
`/api/merchant/customers/{email}/addresses` and `…/addresses/{id}`. MCP exposes the same code as
`merchant.customer.addresses`, `merchant.customer.address.save` and
`merchant.customer.address.delete`; `id` is the customer's email, `addressId`
is needed for updating/deleting and `revision` fences existing address writes.

Orders have a bounded chronological cursor list, immutable customer/billing/
shipping/quote snapshots, standard totals/line-item/address/transaction read
fields, editable operational state, tracking per delivery, append-only notes,
flow effects and generated documents. An order has one payment and an immutable quote in
one currency; [multiple currencies](currencies.md)
are selected by shop/channel context and retained by orders, payments and invoices.
The payment can be [captured and refunded in parts](payments.md#capture-and-refund). An order also shows
**Still to do**, step by step for each side, from its
[agreement](modular-business-models.md#agreements-and-their-terms).

Order detail returns `workflow.actions` with translated labels, eligibility and
reasons. The UI executes an eligible action once and updates directly from the
server. `requestKey`/`Idempotency-Key` makes repeated identical commands return
the same result; reusing a key for another command or a stale revision fails.
Provider work has a durable job ID and the UI checks that job rather than
submitting another payment command.

### Withdrawals, returns and refunds

Accept a withdrawal under **Settings → Legal & privacy → Consumer requests**, with the order it belongs to
and, if the buyer keeps a part, the pieces they send back. Over the API and MCP
(`merchant.legal.review`) these are `orderReference` and `positions: [{"id", "quantity"}]`; without them the
withdrawal covers everything that is left. Several partial withdrawals add up, and no piece
can be withdrawn twice. What happens to the goods depends on where they are:

- Goods still in the shop stay there and are in stock again. Their parcel becomes `withdrawn`,
  and no transition sends it. A parcel with other goods leaves without the withdrawn pieces. A parcel that lists
  no goods, as in the orders of a marketplace, holds the ordered lines no other parcel lists.
- Goods that left have to come back. The order shows them as a return with the action
  **Goods are back** (`kind: "return"`, `state: "received"`, `returnId`). Someone has to look at them
  first, so they are not put on sale by themselves: say with `restock` which pieces the stock gets.
- A digital article is in no parcel. Its download is locked as soon as its withdrawal is accepted.
- Access, bookings and loans are withdrawn with the whole order only; naming one of them is refused with 409.
  With the whole order, its access rights are revoked, booked windows are free again, and nothing is handed over
  any more. A loan that is out has to come back first (`returnFirst`).

A withdrawal is accepted once. Repeating it with the same pieces changes nothing; other pieces are refused with 409
and need a request of their own. While a provider can still collect money for the order, the acceptance is refused as
well: collect the payment in full, release the rest of its authorization or cancel it first. Withdrawing everything
from the order that started a subscription [ends the subscription](subscriptions.md) in the same step; a later renewal
does not inherit the withdrawal of single pieces.

The refund stays owed until it is paid. A refund through the payment provider, one made in the
provider's dashboard and a lost dispute all count towards it. If you paid the buyer back
yourself, or the marketplace that collected the money did, record the amount on the order
(`kind: "payment"`, `state: "refunded"`, `amountMinor`); no provider is called. A part of the amount leaves the rest open. The order is cancelled as soon as
nothing is left of it, its goods are back and its money was returned; an order that keeps
other goods goes on and can be completed. Each accepted withdrawal and each
return emits `order.return_changed`.

### Goods that come back without a withdrawal

A buyer brings back what does not fit, or a parcel returns to its sender. Record it at the order with
**Goods came back**, whether the order was shipped, handed over at the register or completed long ago:

1. Enter for each article how many pieces are back. The order offers the pieces that left the shop and
   were not returned yet, so no piece comes back twice.
2. Enter how many of them go back into the stock. Leave out damaged ones.
3. Choose the refund: none, for an exchange; to be paid out later, which shows the amount as owed; or just
   paid out, which also records the money. The page shows what is still to be paid before you record it:
   money that went back for this order earlier counts towards the price of the pieces.

With a refund the step is an accepted withdrawal of exactly these pieces, with the same price and the same
effect on the agreement. Without one the contract stands, and a withdrawal can still follow. A completed
order stays completed. What a payment provider collected is paid back there, and its receipt records it. **Just
paid out** is offered for money the shop took itself and for money a sales channel collected, whose refunds send
no receipt here. Goods that are still on their way to the buyer come back together with their price.

Over the API and MCP (`merchant.order.transition`) this is the action `goods_back` of the order:

```json
{
  "id": "<order>",
  "revision": 7,
  "kind": "return",
  "state": "received",
  "positions": [{ "id": "<product>", "quantity": 2 }],
  "restock": [{ "id": "<product>", "quantity": 1 }],
  "refund": "paid",
  "requestKey": "<stable key>"
}
```

`refund` is `none`, `owed` or `paid`. `preview: true` answers with the order as it would be and changes nothing.
In the last entry of `returns`, `refundMinor` is what the buyer gets back for the pieces in all; with `owed` the
refund step in `workflow.openObligations` says under `owed.amountMinor` how much of it is still to be paid.
Without `restock` the order asks later which of the pieces the stock gets (`state: "restocked"`, `returnId`,
`restock`), once per return. The stock takes back at most what the order took from it. An order without goods of
the stock does not offer the step, and a rented thing [comes back through its
rental](modular-business-models.md). The step needs `orders.write` and `customers.pii`, and the history of the
order names the person, the pieces and how many the stock has again.

`GET/PUT /api/merchant/order-state-machine` exposes the shop-owned translated
state graph. Merchant/app definitions can add states and transitions; validation
rejects cycles through terminal states, unreachable states, duplicate edges,
removed persisted states and executable effects. Business guards still require
confirmed payment/delivery before completing an order; a custom edge cannot
bypass payment/refund/return constraints. The definition can be cloned and
selectively released as `order-workflow`. `sourceApp` records provenance and
requires an active installed app when saved; deactivation does not automatically
undo a merchant's persisted workflow.

A committed transition produces one outbox event: `order.state_changed`,
`payment.state_changed` or `delivery.state_changed`, plus the legacy
`order.updated`. Provider updates emit `payment.updated`. Flow conditions use
an immutable event snapshot, so rapid subsequent transitions do not change the
meaning of an earlier event. Note flows append a visible order activity exactly
once. AI-proposal flows still produce reviewed proposals rather than auto-applying
LLM changes. A flow has conditions, true/false
branches, consecutive domain/app actions, durable delays and stop nodes;
[automation.md](automation.md) lists the exact action contracts.
The [playground](playground.md) exercises both branches and generated invoices.

## Central settings, apps and documents

Settings groups company details, countries, taxes, shipping and payments, with
links to automation/channels, team and model connections. Company/document
issuer data is one revision-bound record at `/api/settings/master-data`.
The legacy receipts-settings route points at the same record. Each issued
invoice/delivery note/cancellation document snapshots issuer and order data,
uses a transactional number range and an idempotency key. Invoices print billing
addresses; delivery notes print shipping addresses. Re-downloading an existing
PDF never re-renders it from mutable customer/company data. The snapshot also keeps the
rules it prints by (`print`), so words and amounts stay the same after an update. A
document without that mark prints by the earlier rules: every amount as a number, no
booked times and always a shipping line. A cancellation prints by the rules of its invoice.

Documents support English/German/French/Spanish labels. The paginated PDF writer
uses WinAnsi Helvetica: full Unicode is preserved in snapshots but characters
outside that font's supported encoding cannot be faithfully printed. Legally
complete invoices, jurisdiction-specific mandatory data, e-invoices, payments
or tax compliance are not certified by these tests.

Apps have their own category catalog and per-package workspace/data/version
pages. `manifest.category` optionally declares `commerce`, `payment`, `api`,
`ai`, `design` or `operations`; older packages remain valid and the UI infers a
category for built-in payment/Storyfront apps. Payment operations belong to
order details; app installation is separate from a global payment ledger.

## Rights and files

Fine scopes cover catalog, customers, orders, companies, documents, payments,
channels, automation, environments, settings, team, apps and knowledge. Explicit member scopes replace role defaults;
request-time checks re-evaluate active membership and integration-key scope.
Delegation cannot grant rights the actor lacks, including role-default resets
and invitations after an inviter's authority is revoked. Owners keep ownership
invariants. Per-shop API/MCP keys are shown once and persisted hashed. Current personal
administrators may explicitly create a key without expiry; current membership,
scopes and revocation still apply. See [key setup](app-studio-workspace.md#api-access-that-is-understandable-and-explicit).
Sessions and invitations can be revoked individually.

Product attachments/private digital downloads are immutable uploaded bytes
with MIME/magic checks and digest-fenced publication. Paid owning orders pin
published download IDs; a later publication withdrawal does not alter the
purchase. Full refunds revoke access; partial refunds retain all
files (there is no per-line refund allocation). An accepted withdrawal of an article locks its file. Mixed carts only deliver
physical positions; all-digital carts have no delivery or shipping cost.
Four-language rich descriptions render typed text/headings/lists/images/video
without arbitrary HTML/script execution. Binary assets can be privately staged
and selectively released by digest. Uploads are bounded at 8 MiB; this is not an
antivirus or production object-storage pipeline.

## Payments: tested contract, explicit production boundary

The PayPal wallet Orders v2 adapter supports configured Sandbox or Live
create/approval/capture/reconcile/refund, webhook verification, durable pending
refund lookup and amount/tenant/idempotency checks. Provider attribution must be explicitly configured per shop as server-only `bnCode`.
The public adapter contains no vendor-code fallback and the schema has no SQL
default for it. Attempt snapshots keep their original attribution for reconciliation.
Local fixtures use synthetic attribution and verify it on wire requests; they do
not prove partner attribution or a real-money transaction. Live mode requires a
public HTTPS commerce origin and private credentials. The separate Shopware Payments service lives in the private
`veyndo/shopware-payments` repository.

The hosted service completed actual PayPal Sandbox wallet purchases and refunds
through the native shop and original Storyfront. The versioned method catalogue
contains 17 methods and the complete simulator workflow passed. PayPal Live,
saved-method reuse, provider invoice approval and other provider-specific paths
retain separate acceptance requirements. See [checkout](checkout.md) and the
[payment acceptance guide](shopware-payments-acceptance.md).

## Verification

`customer_accounts.py` exercises the actual PostgreSQL/HTTP registration,
concurrent address CAS, cross-owner/shop isolation, login/default restoration,
owned checkout snapshots/history, billing PDFs, guest identity separation,
required manual-payment contact, MCP and logout path. `merchant_operations.py`
covers fine rights, immutable uploads/downloads, PDF idempotency, cancellation,
workflow/flow/app events and selective staging. `payments.py` uses a local provider
wire fixture; `services.py` runs a separate real app process with durable inbox.
These are meaningful behavioral tests, not a claim of 100% line coverage or
complete upstream feature/API equivalence.

## Storefront account experience

The responsive account dialog separates sign-in and registration and keeps profile,
address book, purchases, downloads and password management in dedicated views.
Sign-in creates an open cart context when necessary and rotates it after credential
verification. Expired account sessions remove private data and reopen sign-in.
A password change revokes previous account sessions. Contact/address changes never
rewrite an existing purchase or an issued invoice.

```mermaid
flowchart LR
  Login[Sign in / register] --> Session[Tenant-scoped customer session]
  Session --> Profile[Profile and address defaults]
  Session --> Orders[Owned purchases]
  Orders --> Detail[Order snapshot + current fulfillment]
  Detail --> Receipts[Issued immutable PDFs]
  Detail --> Tracking[Validated HTTPS tracking link]
  Session --> Downloads[Paid digital entitlements]
  Studio[Studio / MCP delivery transition] --> Detail
```

Receipt creation remains a merchant operation; shoppers download documents already
issued by the shop. An invoice names for each part of an offer the booked time and the price rule in the
words of the order page, and a delivery note the time; a part billed by use says so instead of a zero amount.
An order of which nothing travels has no shipping costs on its invoice.
Tracking links are supplied by merchants as `trackingUrl` alongside
`trackingCode` in delivery transitions, through the existing revision/idempotency/event
path. URLs must be HTTPS without embedded credentials, backslashes or control lines;
no carrier is guessed from a tracking number. The storefront defensively checks them
again and opens links with `noopener noreferrer`. Tracking does not poll carriers.
Downloads remain server-authorized paid entitlements, including the explicitly simulated
payment fixture; the interface does not unlock files based on its own displayed status.
Guest purchases are not attached to registered accounts merely by matching email.

Real HTTP regressions include anonymous, other-customer and foreign-shop order/receipt
access; mismatched order/receipt IDs; immutable PDF equality; unsafe tracking rejection
without a revision mutation; and the latest delivery state returned to the customer.
Selected extracted Lean policies still cover only their documented production decisions,
not these complete async/SQL/UI paths. Shoppers cannot change their email address or recover
a forgotten password themselves.

## Guest buyers in the merchant customer directory

The existing CRM API (`GET /api/merchant/customers` and `GET /api/merchant/customers/{email}`)
includes guest buyers from committed order snapshots. No separate contact ledger or login
account is fabricated. Previously placed guest orders appear immediately, without backfill.
The directory groups contacts by email within the merchant tenant; a registered account
wins the directory entry when that email already exists. Merchant order history includes
both its authenticated purchases and matching guest purchases, subject to `orders.read`.
This grouping is a merchant search convention, not proof that both buyers are one person.

Guest details display the most recent purchase contact and billing/shipping snapshots,
a guest badge and native order links. Their historical addresses are read-only; they have
no default address book, account revision, account app identity or rollback. Registered
customers retain existing profile/address/history editing. A new account with the same
email does **not** inherit earlier guest orders, downloads, addresses or financial documents.
Checkout does not silently enroll buyers or issue credentials. Contactless synthetic demo
orders cannot supply an identifiable directory contact and remain in order management.

The shared MCP operations `merchant.customers` / `merchant.customer` use these same
permission-aware handlers. `components/studio/src/store/customer_directory.sql` owns the paged projection;
`components/studio/src/store/customer_directory.rs` owns guest contact filtering. The schema baseline indexes guest
email/latest-order lookup. Account ownership stays in `components/customers`.
The `customer_accounts` real PostgreSQL suite checks search, pagination, deduplication,
existing guest purchases, account enrollment after purchase and foreign-tenant denial.
