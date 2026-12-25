# Settings, customers and orders you enter yourself

Studio groups the settings in the order you normally need them. Your team can also add
customers there and place orders for them. Settings and orders use the same Rust owners
and the same checkout as everywhere else. Interface copy ships in EN/DE/FR/ES. Content
translations continue to use one selected language and main-language inheritance.

## Find the right setting

| Group | Recommended order | What it controls |
| --- | --- | --- |
| Shop foundations | Company details → Legal & privacy → Move the shop | Company identity, structured address, document issuer, logo, order number prefix, translated legal content and consent/compliance policy. **Move the shop** takes a shop to another installation ([how it works](managed-hosting.md#moving-a-running-shop-to-another-installation)). |
| Markets & pricing | Languages → Countries → Currencies → Tax management | Main/enabled content languages, delivery destinations/subdivisions, currency strategy and explicit destination tax rules. |
| Checkout & fulfillment | Shipping method → Payment method | Translated methods, country/rule availability, delivery costs and configured payment contracts. |
| Customers & business | Customer groups → Company purchasing | Gross/net pricing groups and, unless the installation runs without the B2B module, the B2B feature policy. |
| Connected workspaces | Sales channels, Apps, Rules & flows, Team & access, AI connections | Existing dedicated workspaces, visible only with their own read/manage permission. |

Use **Find a setting** to filter navigation. Unsaved changes stay subject to the
existing discard guard; international panels share their revisioned aggregate.
A content-language picker is omitted where there is no translatable content.
Price-generation jobs require catalogue rights in addition to settings admission.

![Currency settings with euro, pound, dollar and franc, their exchange rates and pricing strategies](assets/screens/shop-currencies.jpg)

*The groups of settings on the left, below the search. Currencies is open.*

On phones, [one grouped selector](assets/screens/settings-phone.jpg) replaces the list of
settings. The links to the connected workspaces and the chosen form follow below it.

## Add a customer

1. Open **Customers → Add customer**.
2. Enter the contact, customer group and complete billing address.
3. Keep **Use billing address for shipping** or enter a separate delivery address.
4. Save. The native customer detail opens with both default-address assignments.
5. Use the existing address book, linked order list and version history for later edits.

Creation requires `customers.write` and `customers.pii`. Profile and addresses are
committed together through the existing contact/address owners. Duplicate email
and changed repeated inputs fail visibly rather than creating duplicate records.
A stable request key admits an identical retry once. Customer-created/address events
join the existing PostgreSQL outbox. This creates a **CRM profile, without issuing
a customer password, login session or storefront access**. Existing account identity
and historical purchase ownership are never reassigned from matching email alone.

![A customer in Studio with contact details, birthday, customer group and the start of the address book](assets/screens/customer-detail.jpg)

*Contact details and customer group. The address book, the orders and the version history follow further down.*

## Create an order on behalf of a customer

1. Open **Orders → Create order**.
2. Choose a public, active storefront/headless sales channel, order language and currency.
3. Search an existing customer. The native bounded picker resolves names, email and
   customer number; its address defaults are loaded. With customer-write rights,
   create a customer here and return to the same selected product list.
4. Search products/SKUs, choose actual variant rows and quantities. Enter or change
   billing/shipping addresses, a configured delivery/payment method and coupon codes.
5. Select **Review order**. The native quote shows localized item names, delivery,
   tax and exact currency total. This has not yet placed an order or consumed stock.
6. Confirm the customer's authorization and obtained current legal acknowledgements.
   Digital immediate delivery needs its separate explicit acknowledgement.
7. Select **Create order**. Open the normal order detail, linked customer, immutable
   documents, delivery/payment workflow and event history.

![Review of an order the shop writes for a customer: both addresses, two items, total and two confirmations](assets/screens/order-for-customer.jpg)

*The review of step 5 and the confirmations of step 6.*

![One order in Studio with its status, the next steps, what is still open, the items and the payment](assets/screens/order-detail.jpg)

*The created order with its status, the possible next steps and what is still open.*

```mermaid
sequenceDiagram
    actor Merchant
    participant Studio
    participant CRM as Native CRM/address book
    participant Checkout as Rust cart/checkout
    participant PG as PostgreSQL
    participant Flow as Outbox/Flows/apps
    Merchant->>Studio: Choose customer, products, addresses and methods
    Studio->>CRM: Search and load default addresses
    Studio->>Checkout: Review native order draft
    Checkout->>PG: Persist actor-private cart
    Checkout-->>Studio: Localized quote, revision and exact total
    Merchant->>Studio: Review and explicitly approve
    Studio->>Checkout: Complete with same revision/total/request key
    Checkout->>PG: Lock settings → channel → customer → cart/products
    Checkout->>PG: Native order, inventory and immutable customer snapshot
    Checkout->>Flow: order.placed through the existing outbox
    Checkout-->>Studio: Existing order detail
```

The draft is an actor-private **native cart**, not another order ledger. API and MCP
use `merchant.order.context`, `.review`, `.complete` and the same domain operations.
Required scopes are `orders.write`, `customers.read`, `customers.pii`, `catalog.read`;
reading the resulting order additionally needs `orders.read`. Creating a customer
inside it additionally requires `customers.write`. Safe creation choices do not
require broader settings/channel-management permission.

Manual orders allow configured **manual** and **simulated** payments.
Manual payments remain pending; simulated payments are demonstration transactions.
They do not charge a real provider or mark an invoice paid. Buyer-completed payment
links, arbitrary custom lines and manual per-line price/tax overrides are not
available. Coupon discounts and native quantity/group/currency pricing are supported.

The final payment-mode guard runs again under native locks before any provider path;
its small Boolean property is extracted and checked in Lean. SQL, authentication,
provider protocols and whole UI correctness remain outside that proof.

## Isolation, history and sandbox boundaries

- A private draft token is insufficient for normal cart/checkout, account logout
  or purchased downloads. Internal admission, current rights and the creating
  merchant are checked. Actual account-bound purchase access remains valid.
- Customer edits/checkout share settings → channel → customer → cart lock order.
  Admin orders for one customer acquire the customer write lock up front; two
  parallel orders cannot deadlock while upgrading a shared read lock.
- Final checkout rechecks active/public channel policy, selected products, customer
  facts, native prices and the reviewed revision/total. Repeated completion returns
  the same order; later customer eligibility changes do not create another purchase.
- CRM profile/address history keeps its existing CAS/restore policy. Financial and
  operational orders remain history-readable and change through workflow commands;
  they are never rolled back or released as configuration.
- In a private sandbox, synthetic customer/order records stay in that tenant. The
  configuration release mechanism does not copy customers, orders or inventory
  movements into the live shop. No real payment service is called by this adapter.

## What the settings do not offer

| Area | Not available |
| --- | --- |
| Time and calendar | A configurable shop time zone and a business calendar |
| Manual orders | Payment links that the customer completes, custom lines and price overrides per line |
| Customers | Inviting a customer who has only a CRM profile to an account |
| Documents | A template editor for invoices and delivery notes; the [order number prefix](company-settings.md#order-numbers) is configurable |

Email templates are part of the [email app](email-delivery.md).

## Verification

`scripts/admin_creation.py` is registered with the existing integration runner. It
uses isolated synthetic shops and real Rust/HTTP/PostgreSQL operations: customer
creation/defaults/replay, native quote/order/stock/customer binding, compound role
admission and MCP schemas, wrong actor/foreign tenant/stolen tokens, parallel orders,
customer edits, deactivated-customer replay, private channels and purchased downloads.
The unit/UI suite covers explicit quote review, guarded cancellation and separate
customer forms. Existing checkout, CRM/history, account and POS suites remain required.
No paid inference, real payments or real customer email is used in these fixtures.

## What the pictures show

The pictures show a fictional shop with simulated payments. They do not certify every
Admin dialog or a live payment provider. The HTTP suites separately exercise
current rights, negative ownership, concurrency and replay behavior.

On a phone the fields stand below each other, for example in
[the customer detail](assets/screens/customer-detail-phone.jpg) and
[the order review](assets/screens/order-for-customer-phone.jpg). The dialog
[New company](assets/screens/company-new.jpg) links an existing customer to a buying
company; it also [fits on a phone](assets/screens/company-new-phone.jpg).
