# Modular business models

A business model is a published, versioned definition of what a shop promises and how it charges for it. Each promise is one line: deliver goods, lend a device, reserve a time, grant access, meter usage, perform a service, divide a payment. Models combine, so the same kit can leave the warehouse as a sale or a loan while portal access and billing stay independent.

[![The same sensor kit sold and lent: one agreement per order, but different promises](assets/architecture/agreement.svg)](assets/architecture/agreement.svg)

| You want to | Section |
| --- | --- |
| know the built-in models | [Profiles](#profiles) |
| build an offer of your own | [Publish one offer from several models](#publish-one-offer-from-several-models-in-studio) |
| say what waits for what, what the buyer chooses and what ends together | [Relations between the parts](#relations-between-the-parts) |
| set up your shop and its portals | [Choose the models](#choose-the-models-your-shop-runs), [where a business shows](#where-a-published-business-shows) |
| know which version is sold, change a price or end a sale | [What a shop sells](#what-a-shop-sells) |
| hand over, take back, bill or pay out | [Work with the records](#work-with-the-records-of-your-business) |
| understand terms, billing periods and open steps | [Agreements and their terms](#agreements-and-their-terms) |
| use the API, the command line or an agent | [Publish over the API](#read-and-publish-models-over-the-api), [command line and MCP](#command-line-and-mcp) |
| test a model before it goes live | [Release from a sandbox](#release-a-model-from-a-sandbox) |

## Profiles

A profile is a model that ships with Veyndo. Twelve are declared in [`crates/host/profiles/`](../crates/host/profiles/), own-brand retail in [`profiles/dtc-retail/`](../profiles/dtc-retail/). Each names its lines, the capabilities it needs and its parameters. All of them run through the same planner.

| Name in Studio | ID | What it promises | How a line is charged |
| --- | --- | --- | --- |
| Own-brand retail | `dtc-retail` | Deliver goods | Once |
| Physical goods | `physical-goods` | Deliver goods | Once |
| Digital access & entitlements | `digital-access` | Grant access | Once |
| Booking & time-slot capacity | `booking-capacity` | Reserve a time | Once |
| Services & SLA | `services` | Perform a service | By milestone |
| Rental & handover | `rental` | Lend and take back | Once |
| Subscription cycles | `subscription` | Grant access | Monthly, in advance |
| Membership access | `membership-access` | Grant access | Yearly, in advance |
| Metered usage billing | `usage-billing` | Meter usage | By usage, in arrears |
| B2B contract | `b2b-contract` | Deliver goods under a framework agreement | Once, and by milestone |
| Negotiated deal / Quote | `negotiated-deal` | Agree a quote | Once |
| Multi-party marketplace | `marketplace` | Deliver goods and divide the payment | Once |
| Combined business model (device, installation, usage and access) | `combined-messdienst` | Lend a device, reserve the installation, meter usage, grant access to a portal | Once, by usage and monthly |

`combined-messdienst` shows how one contract holds four different lines. Your own combinations are built the same way.

## Publish one offer from several models in Studio

Open **Business Models → Combine business models**.

1. Select the models, for example rental, usage billing, booking and digital access.
2. For each service, access or rental line enter the **Product that sets the price (ID or number)**: the product that supplies the price. A physical line can use the product the shopper selects instead.
3. Set the **Capacity pool** on each line that takes a time. Each line books its own place in its pool, a vehicle and a technician as much as two rooms. State that two parts use one booking if a single reservation stands for both.
4. For a metered line enter the **Usage tariff** in the currency of the shop and choose the **Billing period**: closed by the shop daily, weekly, monthly, quarterly or yearly, or by you.
5. Under **How the parts belong together** state [the relations between the parts](#relations-between-the-parts), each as a sentence: one waits for the other, the buyer chooses, a part is added later, two share a booking or a payment, one ends with the other. Studio shows at once whether this shop carries it out and what follows from it. Select the [apps that belong to the model](#bind-an-app-to-a-model).
6. Give the offer a [name](#the-name-of-an-offer) in the languages of your shop. Enter a **Model ID** such as `fleet-contract` and a **Version** such as `1.0.0`, then choose **Generate and review**. Expand the four channel summaries to see the tasks and operations.
7. **Publish combined offer** makes the version available in this workspace. **Shop design** uses it to suggest sections.

![Form that combines a rental with a booked time: price products, capacity pools and how the parts belong together](assets/screens/compose-offer.jpg)

*A rental and a booked room become one offer. Each part has the product that sets its price and the pool it takes from.*

The products have to be active in the same workspace, and the capacity pools need a capacity, before anybody can order. A part that comes later by a condition needs no price product: it is free.

A published version never changes. Another price, tariff, interval or order of the parts needs a new version.

## Choose the models your shop runs

Publishing makes a model available. Activating it says that your shop works with it, and [which version it sells](#what-a-shop-sells). Open **Business Models → Active business models**, select one or more models and choose **Save active models**. The choice is part of the shop's revisioned commerce settings (`activeBusinessModels` in `GET` and `PUT /api/merchant/commerce`, each entry an `id` with an exact `version`). It applies to every member and to the whole shop, so a sales channel cannot override it. The server refuses a model that the shop has not published in that version. A new shop can start with built-in models: the request that creates it [names their IDs](shop-setup.md#what-a-new-shop-starts-with).

![The Business Models page with the active models of a workshop ticked and the matching areas in the navigation](assets/screens/business-models.jpg)

*The models of a workshop and **Physical goods** are active. The navigation on the left starts with the areas they need.*

The Studio sidebar then starts with the entries of your business and names the objects you work with:

| Commitment in an active model | Entries at the top of Studio |
| --- | --- |
| Goods are delivered | Products, orders, customers, import centre, sales channels |
| A device is lent or a time slot is reserved | **Lent & reserved**, **Staff tasks**, orders, customers |
| Usage is metered | **Usage & bills**, customers, payments |
| Access is granted | **Access & memberships**, **Staff tasks**, customers, payments |
| A service or an individual contract | **Contracts & services**, **Staff tasks** (a service), orders, customers |
| Several parties share a payment | **Partners & payouts**, orders, payments |

Several models combine. Each member sees only the entries their role opens, and every other area stays in its usual group. Without an active model the sidebar keeps its default order.

`GET /api/merchant/commerce/models/active` returns the active models with their offer lines to every member. `GET /api/merchant/commerce/overview` needs `orders.read` or `settings.read`. Records need `orders.read`; payouts and rated amounts also need `payments.read`. Lists a role may not read are empty and named in `withheld`. The overview holds the newest records of each kind and their exact number in `totals`.

## Where a published business shows

A published model reaches every place where your customers, partners and colleagues work, as soon as
[customers can buy it](#what-customers-see-of-an-offer). All of them read the same offer, prices, free times and rights, and each order becomes one
agreement of the published version. An offer appears under the [name you gave it](#the-name-of-an-offer)
in the language of the reader; one without a name appears under the ID of its model.

| Surface | What it shows | When it appears |
| --- | --- | --- |
| Shop, embedded offer | The offer with its price, free times and steps | A model is published |
| Page **Offers** for a time to book | Offers that book a time | An offer books one. The menu names it **Book a time** beside **Offers** when others need no time |
| Marketplace | Offers whose payment is divided among partners | An offer divides its payment |
| Customer account | The person's rentals with due date and deposit, bookings, access rights, usage and contracts | The person has such records, or an offer promises them |
| Company portal | The offers to buy for the unit and the records of the company's orders | The person belongs to a company |
| Partner portal | [When the company is needed](#when-a-partner-is-needed), its own share of each order and its payouts | The person may see the payouts of the company |
| Point of sale | The offers beside the products | A model is published |
| Staff tasks in Studio | What is to be handed over, taken back, let in or performed | An active model promises one of these |

![One offer with a course room, a tool case, partner delivery, a scissor lift for a day and metered power, each with its price; the course room is reserved from 09:00 to 17:00](assets/screens/combined-offer.jpg)

*One offer on the page **Offers**: a room for a day, goods, delivery by a partner, a rented lift and metered power, each with its price. The chosen time is held for the customer. [The same offer on a phone](assets/screens/combined-offer-phone.jpg).*

A customer reads an offer in the order of the decision: its name and what it is about, each time to choose with the parts it
is for, then **What’s included** with the price of every part, and the button last. A time says how many places are free, that
nothing is free then, or that it is reserved for the customer. A price by usage is a sentence such as “€39.00 a month, 200 Espresso included. After that, €0.19 per
Espresso.”; it names the interval only when the shop closes its bills by it, and “per bill” otherwise. A visitor who is not
signed in sees nothing about an account here. A step to ask for a quote appears only when the shop makes one for this offer.

The customer finds an order of this offer in the [customer account](assets/screens/customer-portal.jpg). The partner finds its share in the
[partner portal](assets/screens/partner-portal.jpg). An offer can also stand [in another website](assets/screens/embedded-offer.jpg).

Each of these surfaces except the embedded offer is also a page in **Shop design**. In the overview of your shop, choose
for example **Design “Partner portal”** and arrange it: its built-in controls stay on the page and can move, and every offer section fits.
On a page of your own, [**Insert offer sections**](assets/screens/offer-parts-designer.jpg) places your published offers
with their prices, free times and the records of the customer.
When you change a page after asking the AI for a design, both changes stay; if they concern
the same place, you decide.

### When a partner is needed

The partner portal starts with the booked times that are not over yet, the next one first: day and time, what the partner does
then, the offer and the number of the order. A partner is told as soon as the order exists, also when its share follows the
payment later, and until its work is done or the time is free again. It reads nothing about the customer, about other partners
or about the other parts of the order. The person needs the right to see the payouts of the company, as for the shares.

A model says who gets a share, not who does which step. Veyndo therefore takes the first of these that an order has: work done
for the customer, a booked time, a rental, a delivery. Studio names the partner at the same steps. The role `platform` is the
shop itself and is needed nowhere. An order without a booked time has no appointment. In an order with a room and a hired
lift the time of the room counts, not the hours the lift is out. Two times for the same work at the same hours are listed once.

## What a shop sells

The settings of the shop name the version of a model that is on sale (**Active business models**, `activeBusinessModels`). The storefront, the cart, the checkout, the offers in Studio and the agents of buyers follow them:

- A model that is no composition has one offer. Activating another version of the model publishes the next version of this offer, with the prices and terms the offer last had for that model version. Publishing a model version the settings do not name leaves the offer as it is.
- Each version of a composition has an offer of its own. The offers of the versions the settings do not name stay listed in Studio as **Replaced** and cannot be bought.
- A model the settings do not name is sold as its offer says. Publishing a higher version puts that one on sale; a lower version or a pre-release does not. Of a composition the highest version is shown.
- Removing a model from the settings does not end its sale. **End the sale** under **Offers** does.

![Published offers with their version, state and parts; the first version of the power tariff is marked as replaced](assets/screens/offer-versions.jpg)

*Version 2.0.0 of the power tariff is on sale. Version 1.0.0 is marked as replaced.*

An offer is published with its model. It names the product that prices each line, tax, currency, resource and access terms. A cart line names the offer and its version and is compared with it when it enters the cart and again when it is ordered. A line with another product, charge, subject, time, quantity or version is refused with a sentence the buyer can act on. An agent protocol such as UCP or ACP names products and quantities only: what the cart already holds as a part of an offer stays that part.

A composition is bought as a whole and on its own. What counts is the cart that a change results in, so the order in which articles and offers come makes no difference, and neither does the way they take: shop, company order, quick order, reorder, assisted order, point of sale, GraphQL, MCP, UCP or ACP. A change that would put something beside such an offer is refused with the same sentence everywhere, and the cart keeps what it held. The lines of the offer may arrive one after the other; an order needs all of them. Lines can be taken out and quantities lowered at any time, also after the offer has changed. For a choice that does not fit, the shop offers the buyer a second order: it gets a cart of its own, and the first one waits until the buyer returns to it. Both belong to the same buyer: a second order for a company is one for that company as well, a sign-in puts both in the account, and after a sign-out neither can be opened again.

| What happens | Effect |
| --- | --- |
| `POST /api/merchant/commerce/offers/revise`, `commerce.offers.revise` or **Change name, price or terms** in Studio | The next version with other price products, price, tax, currency, `accessTerms` (`days`, `maxUses`, `afterFullRefund`) or `translations`. `expectedVersion` names the version that is replaced. |
| `POST /api/merchant/commerce/offers/withdraw`, `commerce.offers.withdraw` or **End the sale** | The sale ends. **Sell again**, a `revise` without changes, puts the offer on sale as a new version. |
| A quote or an agreement on an earlier version | Stays as it is. A quote can be accepted until it lapses, also after the withdrawal. |
| A cart with an earlier version | Is refused until the buyer adds the offer again. |
| Ordering an earlier purchase again, by a [personal agent](chatgpt-plugin.md) or from a [saved list of a company](b2b-commerce.md) | The whole offer in the version on sale now, with its terms, also when only one of its lines was asked for. An offer that is no longer sold, whose parts have changed or that is booked for a time is refused with that reason, and the cart stays as it is. |

`GET /api/merchant/commerce/offers` and `commerce.offers.list` return the offers with their lines. A line names its product by ID and, in `productName`, by its name in the language of the request, else in the main language of the shop.

### What customers see of an offer

Customers see an offer only while they can buy it. The server decides this once, and the shop, its menu, the company portal, the partner portal and the point of sale follow the same answer. An offer can be bought when

- every part has a product that sets its price, and that product is active and visible in the channel and for the company of the reader,
- a part whose product the buyer chooses has at least one product to choose from,
- every time to book has a place in the list **To lend and to book**, or the model states its own times, and
- a choice between parts has at least one part that meets all of this.

A built-in model you tick under **Active business models** names no product of yours, so customers see nothing of it at first. Studio writes below the model what is still missing. To sell it, put an offer together with your own products. The model you ticked still sorts the navigation of Studio and keeps the sections of the customer account.

An offer of your own under **Offers** names the missing product or place in the same way, for example after you switched a product off. `GET /store-api/commerce/models` answers with `buyable` for every model, and with `digitalLines` (line IDs) for one that sells downloads: nothing of those lines is delivered. With `settings.read` it adds `missing`: the line, whether it `lacks` a `product` or a `place`, and the name of it. `GET /api/merchant/commerce/offers` returns both fields for each offer.

### A product that needs a time

An offer that lends or books takes its price from a product. That price is the price of a time, so nobody buys such a product without one. Its card in the collection and its product page lead to the offer, and a cart or an order that names the product by itself is refused with `409` and the sentence to choose the time in its offer. This holds for every way into a cart, the point of sale included.

The offers of the shop decide it:

- A product at whose price an offer lends or books, and which no offer delivers, is sold with a time only.
- If an offer delivers the same product as goods, it is also sold on its own.
- Every other product is sold as before, also one that prices an access right, a service or a usage tariff.

You have the last word. **Products → a product → Selling price & tax → In offers** names the offers that use its price, with the choice **Also sell it on its own, without an offer**. Tick it if you lend and sell the same thing at the same price. Untick it to keep any other product for its offer. If you lend and sell at different prices, use two products. In the API the choice is `extra.soldAlone` of the product (`true`, `false` or absent while the offers decide), `GET /api/merchant/commerce/offers` lists the `products` the offers use, and `GET /store-api/commerce/models` names in `inOffers` the products sold in an offer only.

### The name of an offer

An offer has a name and a short description in each content language of the shop. Write them when you compose a model or later under **Offers** in Studio; in the API and for agents they are `translations`: `{"de-DE": {"name": "Werkstatttag", "description": "Ein Tag an der Werkbank"}}`. A language that states nothing uses the text of the main language, and an empty description stays empty. A name in another language needs one in the main language as well. The texts of an offer are public and stay in its history, so keep data about people out of them. A text with an e-mail address and one that is only a telephone number are refused.

The texts belong to the offer, not to the model. A published model version and its digest stay as they are, whatever its offer is called. Another name is the next version of the offer, like another price: open carts ask the buyer to add the offer again. The next version of a composition keeps the name until you change it. The texts travel with the offer into a sandbox, a release, its manifest and a move to another installation.

The shop, the customer account, the company and the partner portal, Studio, the point of sale and the answers to agents show the name. An order line reads `Werkstatttag – Werkbank` and keeps that text, also on the invoice. Contracts, rentals, bookings, access rights and payouts take the name of the version that was sold, in the language of whoever reads the list and in the main language of the shop where that translation is missing. A new name of the offer changes none of them. An order whose version cannot be found keeps the name its buyer read, and an agreement without an order takes the name of the offer version it was made on.

A customer reads a rented thing and a booked time under the name of its product. The name of a pool is a key of your shop: it exists once and has no translation, so Studio shows it to your team and the shop shows it only where no product names the thing.

### What a line of the cart and the order says

A line of an offer carries in `offer` what the buyer agreed to, in the cart, the order and the order of a customer account:

| Field | Meaning |
| --- | --- |
| `name` | The name of the offer in the language of the cart |
| `time` | `startsAt` and `endsAt` in seconds since 1970, and `reserved` |
| `charge` | `once`, `recurring`, `usage` or `milestone` |
| `period` | How often a price comes back, such as `month` |
| `tariff` | The published tariff of a part that is billed by use |

Show `tariff` instead of a price of zero. An order keeps these fields as they were when it was placed. Orders of earlier releases have none of `charge`, `period` and `tariff`.

Send the time zone of the buyer with the order in the header `x-commerce-time-zone`, for example `Europe/Berlin`. The order keeps it in `cart.timeZone`, and the confirmation mail names booked times in it. An order without it names them in UTC and says so.

### Models without a version of their own

A built-in model without a version of its own counts as version 1. Its lines are sold at the price of the product whose number is the name of the line's resource; it can be neither changed nor withdrawn. A price in the model (`unitMinor`, `priceMinor` or `basePriceMinor`) has to equal what the products cost, otherwise the order is refused.

### When access starts and ends

An access right starts with the payment of its order. It is active at once only for a paid or free order and for a company that buys on invoice. An order is paid once what arrived covers its price without the withdrawn pieces. A part of the price starts nothing, and a partial refund after the whole payment takes nothing back. `paid` in a request does not change that. Whoever buys several units gets `maxUses` for each of them; `days` runs once and counts from the day the access starts. An access right the merchant grants with `validFrom` and `validUntil` keeps those dates.

The access starts once and by itself:

| What happens to the order | The waiting access |
|---|---|
| The payment is confirmed by a provider, by the merchant or as a deposit and its rest | Starts when nothing is owed any more. |
| The part before it is delivered or confirmed | Starts with the last parcel, if the order is paid or sold on invoice. |
| Goods of the part before it are withdrawn before they leave | They need not arrive or be paid. Without other goods the access starts as soon as the rest is paid. |
| The goods come back, or a part of the money, after the start | Stays active. Suspend or revoke it if it should end. |
| The order is cancelled, its payment ends without money, or it is withdrawn as a whole | Is revoked, like access that has started. Money that arrives later starts nothing. |
| Both sides agree to leave out the part before it (`cancelNodeKeys` of an amendment) | Waits no longer: a step both sides left out holds nothing back. The access starts with the acceptance, or with the payment if that is still missing. |
| Both sides agree to leave out the access itself | The promise is taken back. |
| The whole price is paid back, or lost in a dispute, and the order goes on | Is up to the offer. `afterFullRefund` in its `accessTerms`, in Studio **After a full refund, if the order goes on**, says `stays` or `ends`; the list of offers always shows which one holds. With `ends`, access that has started and access that waits are taken back with the last cent. A later payment does not bring it back. An offer that says nothing keeps the access. |

Each step publishes `entitlement.changed` with `change` (`grant`, `activate`, `revoke`), also when no person took it. An order keeps the `accessTerms` it was sold with, whatever the offer says later, and access the merchant granted by hand follows none of these rules.

A subscription renewal is an order of its own, and it gives the access it is paid for: each period has a right with the days and uses of the offer version that was bought. The right waits until the charge of that period succeeds, and is taken back when the charge fails for good. `days` is what you decide here. With 31 days for a monthly plan the periods join without a gap; without `days` the first payment already gives access without an end, also after the subscription is over.

### Holding a time

`POST /store-api/commerce/capacity/reserve` holds a window for the cart whose token the request carries, and `/release` frees one of the same cart. The order of that cart takes it over. A hold ends when its line leaves the cart, when the cart ends, and after 24 hours. The 24 hours are a limit of the kernel and not a setting of the shop. Until then Studio lists the time as **Held** with the moment it ends, afterwards as **Released**; only a time that was ordered or that you blocked yourself reads **Booked**. One cart holds up to 20 windows and 100 places, one visitor up to 60 and 300 over all carts. A visitor is the account or the address of the request; behind a proxy that `TRUSTED_PROXY_IPS` does not name, only the limit per cart applies.

A merchant reserves for an order or a cart, or blocks a time for the shop. A blocked time has no end of its own. The exceptions are blocks of an earlier release: those without an ID of the shop's choice, and those made while both releases serve. They cannot be told from a visitor's hold and end 24 hours after they were made. Check them after the upgrade.

Times lie between the years 1970 and 9999.

## Work with the records of your business

Each business view in Studio lists real records: rentals, reservations and resources, metered periods, access rights, payouts to partners and contracts. The number under a list is the exact total for the chosen filters, not the length of the page. Filter by business model, state or agreed end, or search by text. The search finds a record by its own words and by the number of its order, and by the name or e-mail address of the buyer if your role may read customers. An access right names the product it was bought with and, for the same roles, its holder. For rentals the filter **To watch** lists what is overdue, what the next booking needs and what was not collected.

![Studio of a hire business: what is lent and reserved, usage and bills, partners and payouts, and staff tasks in the sidebar, rentals with their due date, what to watch and next step in the list](assets/screens/rental-returns.jpg)

*A hire business under **Lent & reserved**. The mini excavator is overdue, and its next booking starts the next morning.*

Next to a record you find the steps you can take on it now, for example **Hand over**, **Take back** or **Release payout**. The server names these steps from the state of the record and the rights of your role. If you may only read, you see the record without steps. A step asks for confirmation, names the record, and runs with the revision you saw. When somebody else was faster, nothing is recorded and you can load the current record.

A share is released only while the server finds a connected payment provider that can pay partners. Without one, **Partners & payouts** [says that payouts are blocked](assets/screens/order-shares.jpg). The value `providerVerified` in a request has no effect. Releasing or refunding a share records it in the ledger; it does not start a transfer at the provider. A partner gets what refunds left of all shares it has in the order, with one payout. An order is divided once: the same division sent again changes nothing, another one is refused with `409`. If the model states the shares, the shop divides the order itself once it is paid in full, and refuses a division by hand. The obligation to pay out ends with the payouts; `agreements/settle` and an attestation refuse it while a share waits.

A share with the role `platform` is what the shop keeps. It is paid out to nobody: the list names your business and says **Stays with you** and offers no step, a release of it answers `409`, and a split is settled once everybody else is paid. A refund that comes after a payout does not undo it. The split then stands under **Paid out, refund to recover** (`to_recover`) and names at each share what the partner has to pay back (`owedBackMinor`), the amount the ledger holds against that partner. A split that an earlier release refunded says so without the amount. The money itself moves outside Veyndo; [two steps record it](#money-a-partner-owes-back).

The order page shows **Still to do**: each agreed step with its state, who does it, when it is due and what you can do next. Where a partner does a step for you, its name stands there. An offer that hands a thing over in a step of its own has two steps for it: **Hand over**, and **Take it back**, which waits until then. If the steps cannot be loaded, Studio says so instead of showing an empty list.

![An order with the list of what is still to do: delivery, room, loan, division of the amount and metered usage, with status, due date and next steps](assets/screens/order-obligations.jpg)

*An order with five open steps: goods, a room, a loan, the division of the amount and metered usage.*

A rental you add with a start and an end takes a place of its resource for that time, if the resource has a capacity. An access right is used only within its agreed time.

**Shop today** and your personal areas start with the figures of the active models: returns due within a day, usage not billed yet, active access rights, payouts due to partners and money partners owe back. Each figure opens the list it was counted from. A figure your role may not see is named and has no number. Records of models that are no longer active are named separately.

| Route | Answer |
| --- | --- |
| `GET /api/merchant/commerce/records/{kind}` | One page of `rentals`, `entitlements`, `reservations`, `pools`, `usage`, `splits` or `agreements` with `total`, `nextCursor` and the offered `actions` of each record. Filters: `model` (an ID, `active` or `unassigned`), `state` (several separated by commas), `order`, `query`, `after` and `limit` (30, at most 100). Rentals and reservations also take `endsFrom`, `endsBefore` and `due` (`overdue`, `today`, `tomorrow` or `week` in the time zone `zone`, UTC without one), rentals `risk` (`overdue`, `needed`, `not_collected`). `sort` and `direction` order the list. An unknown filter or state is refused. Also available to agents as `commerce.records.list`. |
| `GET /api/merchant/commerce/orders/{id}/obligations` | What the order still owes. |
| `GET /api/merchant/reports/business` | The figures of the active models. |

A record whose order names no business model belongs to the only active model that promises its kind. Orders of plain goods name `dtc-retail`; they count as such orders until you have `dtc-retail` active yourself. With several such models it is listed as `unassigned`, and the figures still count it.

### Money a partner owes back

A refund after a payout leaves the partner with money of the shop. Two steps settle it. Both need the right of a payout (`payments.manage`), and the server offers them only where somebody owes something.

**Record repayment.** At the split under **Partners & payouts**, or on the order page under **Partners after the payout**, enter what the partner paid back and, if you like, a reference such as the line of the bank statement. The amount is at most what is still owed. A part leaves the rest owed; once nothing is owed any more, the split is settled. The share names everything that came back and lists the ten latest amounts, each with its date, its reference and the person who recorded it.

**Pay out and set off.** When a share of the same partner in the same currency waits, you can deduct what the partner owes from it. The dialog first names the share, every order the deduction belongs to and what is left to pay. The oldest debt is settled first, and at most 50 at once. The books keep the full share as paid out and the set-off as money that came back; the share never becomes smaller. **Release payout** without a set-off stays possible and leaves the debt as it is.

If another refund lowers the share after the partner paid back, the partner owes that amount as well. If the shop gets the money of the buyer again after the partner had paid its part back, for example when a bill of metered use whose payment went back is paid again, the share waits once more and one payout pays the difference.

| Route | What it does |
| --- | --- |
| `POST /api/merchant/commerce/splits/recover` | Records a repayment: `orderId`, `partyId`, `revision`, `amountMinor`, an `id` of your choice and an optional `reference`. The same `id` again changes nothing; the same `id` with another content is refused. Also `commerce.splits.recover` for agents. |
| `POST /api/merchant/commerce/splits/release` | With `setOffMinor` it deducts that amount, at most what the partner owes and what the payout pays; anything above is refused and nothing is written. With `preview` it only answers what it would do. |

Refused with a sentence: more than is owed, a partner who owes nothing, the shop's own share, and a private sandbox, which moves no money. A split that an earlier release refunded without naming the amount offers no repayment, because Veyndo does not know how much is owed. **Shop today** counts the debts under **Money partners owe back** and opens every split a partner owes money of; one in which another partner still waits is listed under **Open** as well. The event `payout.recovered` reports each amount that came back. In `payout.released`, `setOffMinor` names the deduction and `releasedMinor` what the partner really gets, which is 0 when the whole share was set off.

## Agreements and their terms

Every order becomes one agreement of the published version, whichever channel it comes from. The agreement keeps its terms and lists what each side owes; a later version changes neither.

### What an agreement keeps

An agreement copies its terms at commit: model with version and digest, amount or tariff per position, price rule with name, version and digest, currency with minor digits, tax basis and due rules. This holds for a storefront order, an order from another channel, a bound model and an EIS commit. `GET /api/merchant/orders/{orderId}/projection` returns them in `agreed.terms`, and the due dates of the obligations in `agreed.dueDates`. PostgreSQL refuses to change either.

A period close names the subscription (or agreement) and the period, nothing else. An idempotency key belongs to the one period it closed; used for another period it is refused with 409 and that period stays open. A request that states a tariff, a currency or a price rule is refused. If a later model version costs more, agreements on the earlier version keep closing at their own tariff. Terms change only with an accepted amendment, and only for periods that begin after it. An agreement from before terms were kept stays readable and can be fulfilled; its next period close needs one accepted amendment that fixes the tariff.

A shop's Wasm price rule is stored and found by shop, name, version and digest. The rules that ship with the host serve every shop and keep their names. A rule whose code is missing makes the quote or period close fail with the digest it needs; no other rule takes its place. Tariffs that include tax are billed with the native rule `veyndo.order.valuation`; a model that pins its own Wasm rule publishes net tariffs. Wasm rules receive amounts, quantities, tax rate and currency, not the time. A storefront quote uses the rule its model pins, else the host's default for the model; a caller can state neither another rule nor a tax basis or tax split. A storefront order is always priced by the shop's own cart calculation.

### Tariffs for metered usage

In Studio you enter a tariff [in the form of the offer](assets/screens/usage-tariff.jpg), with amounts in the currency of the shop; the API takes them in the smallest currency unit. A usage line publishes its tariff in `tariffs`, keyed by the line ID. `unit` and `minorPerUnit` are required. `baseMinor` and `includedUnits` default to 0, `capMinor` is optional, `currency` defaults to the shop's base currency and `taxBasis` to `gross`. A tariff is part of the reviewed plan and of the model digest, so another unit price needs another model version. The storefront shows the tariff on the offer line, and a cart line that names another unit or allowance than the published one is refused.

`capMinor` is the most a period costs in the tariff's tax basis, also with a price rule of the shop that adds to an amount. When two lines of a plan price the same unit, each reading names its line as the meter (`source` over the merchant route, `meterKey` over EIS); a reading that names neither line stops the close. A period of a subscription can have several meters: the merchant route counts every source and unit on its own, and the close bills each by its line in one bill.

`handover/import` publishes an imported composition with its tariffs, so the receiving shop can sell and bind it at once.

### Billing periods and late obligations

`billingPeriods` states per usage line how often the shop bills by itself:

```json
{"id": "usage-billing", "version": "1.0.0", "tariffs": {"usage-meter": {"unit": "kWh", "minorPerUnit": 32}},
 "billingPeriods": {"usage-meter": "month"}}
```

The interval is `day`, `week`, `month`, `quarter` or `year`. Periods follow the calendar in UTC and have the keys
`2026-12-22`, `2026-W52`, `2026-12`, `2026-Q4` and `2026`. A period stays open for one day after its end, for readings
that arrive late. The interval is part of the reviewed plan and of the agreed terms (`billing`). An accepted
amendment can give an agreement its first interval, or change how long later periods stay open
(`billing.closeAfterSecs`); an agreed interval stays. Without an interval the merchant closes periods by hand.

An agreement with an interval takes readings and closes only for periods of that length that the shop still bills. The
key of another period is refused with 400 and the expected form, a period the shop is done with with 409. Periods from
before the interval was agreed stay with the merchant.

What a period without usage costs depends on the usage line. Its base fee is owed from the period in which the turn of
the line comes, so a line that `depends_on` the delivery costs nothing before it. The period in which the line ends is
the last one, also when it ends with [another part](#relations-between-the-parts). An order that is cancelled or
withdrawn as a whole, or a withdrawn part, owes no base fee for the period in which that happens. Measured usage is
always billed.

A bill of metered use is no part of the price of the order. Record what was paid for it, or paid back, under the period in
**Usage & bills** or with `POST /api/merchant/commerce/usage/payments` (`commerce.usage.payment.record`): order, period, amount in
minor units, direction and the number of the receipt. A receipt counts once; the payments of a period cannot exceed its bill, and a refund cannot exceed
the payments. If the model divides the money among partners, their share of a period is written once its bill is paid in
full and follows every refund.

A worker (`PROCESS_ROLE=memory-worker` or `all`) does what its time has come for:

- It closes each period of an agreement once it is over, in order, with the same operation as a person. The close, the
  posting and the plan for the next period are one transaction. Two workers never close the same period twice, and a
  worker that stops leaves the period open for the next one.
- It marks obligations that are due and still open as overdue, once each, and publishes `obligation.overdue`.
- Shops take turns with one bounded step each. A period that cannot be closed is tried again after 30 seconds, then at
  growing intervals of up to six hours. The shop's health page shows how many periods wait, since when, and the reason;
  [operations](observability.md#work-that-has-become-due) sees it for all shops.
- The history of the agreement names `shop:worker` as the actor, not a person. The list of metered periods says
  `closedBy` (`shop` or `member`), and the open steps of an order say `overdueAt`. Studio shows both. No principal can
  have the id `shop:worker`.

![Metered periods of three workshop units with usage in kWh, amount and state; one period is still open](assets/screens/billed-usage.jpg)

*Monthly periods of three workshop units. Members closed five of them by hand. Unit 12 reached the highest amount of €250.00 in October; its November is still open.*

### When an order is completed

An order is completed only when no obligation is open. The same holds for every other final state a shop or an app adds, except `cancelled`. The refusal is the same for the API, flows and agents: `409` with `openObligations:` and the names of the steps, and the pointer `/openObligations`. The order screen lists them under **Still open** (`workflow.openObligations`). A ready step that no payment, parcel or return settles carries `confirm`, and the screen offers **Confirm**: `word` settles it through `commerce.agreements.settle`, `rental` moves the rental on through `commerce.rentals.transition` and closes it without a damage claim. An order that is over takes no new rental, window or unpaid access, and a cancelled one gives out neither access nor goods (`409 terminalOrder`), also when a payment arrives late. The lists of rentals and access rights offer no such step. A step that was recorded before an earlier one, such as a parcel that left before the payment, settles as soon as the earlier step does. An authorized payment of the simulated provider is captured by completing the order.

Named steps are defined in [`kernel_steps.rs`](../components/orders/src/domain/kernel_steps.rs). Agreements that were committed before keep the obligations they have. An order whose payment, parcels or end were stored before they were recorded on its agreement gets them with its next change; until then its screen leaves out the steps that the stored order already shows as done. Every record needs an order or an agreement behind it; see [records on agreements only](#records-on-agreements-only).

### The kernel record behind each operation

Checkout commits one kernel agreement per order, with named obligations for every line. The table lists what later operations add in the same transaction. They accept the order ID as the reference.

| Operation | Kernel record |
| --- | --- |
| Reserve, release capacity | Allocation in the pool of the resource. Checkout commits it to the agreement of the order. |
| Take, return, count stock | Allocation of the order in the pool of the product. A count changes the capacity of the pool. |
| Grant, suspend, resume or revoke access | Attestation on `veyndo:access:grant` |
| Reserve, hand over, take back, close a rental | Attestations on the five steps of the rental line. The deposit is posted in its own unit `DEPOSIT_<currency>`. |
| Record and rate usage | Meter reading, and a period close with the total the agreement's own tariff gave. A repeated rating returns the first close. |
| Record split, release payout, refund split | Balanced ledger transaction between the escrow of the agreement and the accounts of the partners |
| Record what a partner paid back, or set it off | Balanced ledger transaction between the two accounts of the partner, a payout the other way round, on the agreement the debt belongs to, and an attestation `settlement.recovered` |
| Capture, void, refund a payment | Ledger transaction under the receipt of the provider, and an attestation on `veyndo:effect:psp.capture`. The step settles once the buyer owes nothing. A payment the merchant or the cash register confirms is booked the same way. A refund settles what is owed back up to its amount, the oldest withdrawal first; the step stays open with the rest until everything is paid back. |
| Open, win, lose a dispute | Ledger transaction for the money the bank took, gave back or keeps, documented on the payment step. Money a lost dispute gave the buyer covers a refund that was still owed. |
| Ship, deliver a parcel | Attestation per parcel. The step settles with the last parcel that has goods. Access, booked times, usage and work never travel, so an order without goods or hired things [has no delivery](checkout.md#what-is-delivered-and-when). An order of an earlier release may list them in a parcel. |
| Accept a withdrawal | Once per request, for one order. An unpaid order is cancelled where its lifecycle allows it; otherwise its open steps are released. A withdrawal covers the whole order or the named pieces. Goods still in the shop stay there: their parcel becomes `withdrawn` and can no longer be sent. Goods on their way are recorded as `veyndo:return:receive`, and money the shop keeps stays owed as `veyndo:return:refund`. When both are settled and nothing is left of the order, it is cancelled. Only goods come back; access that was listed in the same parcel does not. What waited for withdrawn goods waits no longer, and access starts as soon as the buyer owes nothing any more. While the buyer has something the order lent, the whole order cannot be withdrawn (`409 returnFirst`). From the acceptance on, a wholly withdrawn order takes no new promise, hands over nothing and has its access rights revoked. While a provider payment is still open, the answer is `409`: cancel the payment first. |
| Withdraw one part of an order (`commerce.parts.end`) | Named by the order and the part. The steps of the part settle with the fact `part.withdrawn`, those of a part that only ends with `part.ended`. Their access is revoked, unused times and loans are free again, and a reversal lowers what the buyer owes by the price of what was withdrawn. What ends with it follows [the relations of the model](#relations-between-the-parts); paid money that has to go back stays owed as `veyndo:return:refund`. |
| Record what was paid for metered use | Ledger transaction in an account of its own per period, under the number of the receipt |
| Cancel an order | Its access rights are revoked, open obligations are cancelled, the open receivable and its revenue are reversed, the deposit of a rental that was never handed over is released, and unused windows are free again. While the buyer has something the order lent, the answer is `409 returnFirst`. |
| `commerce.agreements.settle` | Attestation on the obligation named in `obligation` (key or type), otherwise on the first one that is ready |

A payment result the provider did not confirm books nothing until it is reconciled. If the kernel refuses a write, the change of the order or payment rolls back with it.

### Stock in the kernel

The product row still decides whether there is enough stock, under its lock and its revision. Each order that takes stock also gets an allocation in the kernel pool of the product, in the same transaction, and each count by a merchant changes the capacity of that pool. Only orders take goods and give them back: the routes for reservations, EIS and `capacity/release` refuse the pool of a product with `409`, and no list of resources shows it. The check below compares both. The kernel does not decide on stock yet: a release that serves beside this one writes the product row alone.

### Records on agreements only

A new shop writes access rights, rentals, reservations, readings and payouts only with an order or an agreement behind them; anything else answers `409`. A shop from an earlier release starts without this rule and switches it on under **Business Models → Records need an agreement** or over the API:

1. `GET /api/merchant/commerce/authority` (`commerce.authority.check`) lists what has no agreement yet, by kind with examples, orders whose goods the kernel holds differently, and the products whose stock it counts differently. A split is listed while a partner waits for a payout or owes money back.
2. `POST /api/merchant/commerce/authority/take-over` gives orders their agreements, windows and stock their allocations, and settles stock that differs. A call takes over at most 500 records of a kind; repeat it for more. What names neither an order nor an agreement stays on the list: bind an agreement with that reference, or end the record.
3. `PUT /api/merchant/commerce/authority` with `{"strict": true}` switches the rule on once the list is empty and the stock agrees; until then it answers `409`.

`VEYNDO_STRICT_KERNEL_ONLY=1` applies the rule to every shop of a server.

[`value-tables.json`](../value-tables.json) names every table that holds money, rights, stock or obligations with its kernel path and the files that write it. `scripts/value_tables.py` runs with the structure check and fails for a table or a writer without an entry.

## Who may act, and at which price

A shop names the people who act over EIS with `POST /api/merchant/commerce/eis/setup`:

| Caller | Principal | What the shop sets up |
| --- | --- | --- |
| Signed-in customer | the one whose `partyRef` is the account ID; checkout creates it as `principal:<account ID>` if there is none | an active mandate with role `buyer` for `request_quote`, `reserve_allocation`, `commit_agreement` and `submit_attestation` |
| Visitor | the shared principal `buyer` | a mandate for `request_quote` and `reserve_allocation` |
| Merchant user or key | the signed-in user, or a named principal with `settings.write` (write) or `orders.read` (read) | a mandate for the user |

A shop may choose the principal's ID itself; the account ID as `partyRef` is what connects it to the customer. The normal checkout books its agreement for that principal and needs no mandate.

A storefront quote takes its price from the offer's parameters, or from the model's if the offer states none: `priceMinor` (or `unitMinor`, `basePriceMinor`), `taxBps` (or `taxRateBps`, as the DTC blueprint declares it) and `currency`. **Without a rate a quote carries no tax**, so state it for every taxed offer. The currency falls back to the mandate's `budgetUnit`, then to `EUR`. The evaluator is the Wasm component the model pins under `pinnedPorts` by port, version and digest, otherwise the built-in linear one.

### Who the buyer is

The checkout names the buyer from what the server knows, never from text the client sent:

| Who buys | Buyer reference | Kernel principal |
| --- | --- | --- |
| A signed-in customer | the account ID | `principal:<account ID>` |
| An employee for their company | `company:<company ID>` | `principal:company:<company ID>` |
| A visitor | `cart:<cart ID>` of the cart whose token they send | `principal:cart:<cart ID>` |

The shop can bind such a reference to a principal of its own; the checkout then uses that one. A principal the shop has deactivated stays deactivated: the checkout answers 403 and asks the customer to contact the shop.

Who reaches an agreement through `/store-api/commerce/eis/*` and the MCP tools:

- **A customer**: the agreements their principal is a party of, and the agreements of the orders of their account, also of orders placed before this rule.
- **A visitor**: with the cart token in `sw-context-token` the agreement of the order that cart became. On it they may use `inspect_action_space`, `read_ledger_statement` and `submit_attestation`, the last one with a mandate of the shop for the principal `buyer`. An order of an account or a company needs that session.
- **An employee**: the orders bought for their company that they placed themselves, or that their unit placed if they hold `companyOrders`, and agreements bound directly for the company if they hold `buy`. They commit a quote for the company only with the permission `buy`, and only where their unit leaves nothing for the company cart to check (budget, approval, purchase order, restricted catalogue or methods, currency). Otherwise the answer is 403 and points to the company cart. The unit is checked in the transaction that binds the company, with its rules held until the end, so a limit that takes effect meanwhile counts. The same rule covers a change of an agreement: an accepted change counts with the amount it adds, and new terms or a change the employee proposes need a unit without any limit, because nobody can state their sum beforehand.

The company is the party of such an agreement, and the shop still knows who acted: `GET /api/merchant/commerce/agreements/{id}` and `/api/merchant/orders/{id}/projection` list under `acts` every commitment, change and confirmation with the account ID of the employee (`personRef`). An idempotency key counts per employee: two of them who send the same key make two requests.

What the shop owes its partners is finance data. Without `payments.read` the statement of the ledger (`read_ledger_statement`), the projection of an order and the agreement leave out the accounts of the kinds `escrow`, `payable` and `settled` with every posting on them, and name them in `withheld`. The accounts of the order itself, such as its receivable and its revenue, need only `orders.read`.

`GET /store-api/commerce/eis/action-space?orderId=<order>` finds the agreement of an order. `discover_offers` and the action space show a storefront caller the offers on sale; a merchant also sees drafts and withdrawn ones.

### Who settles an obligation

A model states for each obligation who owes it (`debtorParty`), what it is (`typeUri`) and what settles it (`triggerKind`). A customer can attest an obligation on the storefront only if they owe it, `triggerKind` is `manual` or `attestation`, and the second part of `typeUri` is not `ledger`, `effect` or `allocation`. The debtor `buyer` is the principal the agreement was quoted for; a further party answers only for obligations that name its principal. Postings, external effects and capacity stay with the shop, and the action space leaves them out for customers. In the [DTC blueprint](../profiles/dtc-retail/blueprint.json) that covers the receivable (`veyndo:ledger:receivable`), the payment (`veyndo:effect:psp.capture`) and the reserved stock.

`triggerKind` is one of `manual`, `attestation`, `on_commit`, `auto`, `effect` and `outbox`; an omitted one means `manual`. The compiler, a blueprint and an amendment refuse any other value and name the known ones.

**For model authors:** the kernel reads the declared type and trigger, not the name or the payload. A payment or deposit owed by the buyer under another type, for example `veyndo:deposit` with `triggerKind` `manual`, counts as a matter of the customer's word. Declare every payment, deposit and posting in the `ledger` or `effect` family and always set `triggerKind`. The compiler does not check the family yet.

### Payment effects and their confirmation

An effect with the adapter `effect.psp` (`capture`, `authorize`, `void`, `refund`) names a payment of the shop. It becomes a command of the [payment ledger](payments.md), whose worker calls the configured provider. Only what the payment records say about that command confirms the effect: the worker does it once the command has ended, under the reference the provider returned. A dispatch or a request that states a reference of its own confirms nothing.

`POST /api/merchant/commerce/ops/psp/webhook` and `POST /store-api/commerce/ops/psp/webhook` take a signed notice about one effect and make the shop look at its records earlier. The notice names `effectId`, and `externalRef` for a result that took place. It is accepted only if the payment records know exactly this result, otherwise the answer is 409, and 404 for an effect the shop does not have. A payment without a kernel effect is reported to the webhook of its provider. An agreement without an order has no payment records; what the merchant confirms there is recorded as their word, without a posting and without a provider reference.

### How long a hold or a quote lasts

A caller may ask to hold capacity for at most 24 hours and for a quote of at most 30 days (`crates/kernel/src/validity.rs`). A longer or non-positive `ttlSeconds` is refused with 400, not shortened.

### References, not people

Kernel tables and their history hold references: account, company, cart and order IDs, amounts and states. A principal, party, holder, quote selection, amendment ID, attestation type or proof digest that contains whitespace, an e-mail address or a phone number is refused with 400. An e-mail address or phone number is refused in every other text too: resources, pools, units, periods, idempotency keys, mandates, effects, offers and models. So is evidence with a field such as `name`, `email` or `street`, and an e-mail address or phone number anywhere in evidence or a payload. A model that another shop exported passes the same check when it is imported. A single name inside a free text cannot be recognised. These texts take words, so write no person's name into them: names and payloads of models and obligations, offer parameters, resources, pools and units, the reason and content of an amendment, the role of a mandate, and the payload of an effect. Store the data in the shop and pass its ID. Erasing a customer therefore changes nothing in the kernel, and balances and obligations stay verifiable ([customer erasure](european-operation.md#erase-a-customer)).

Agreements of earlier releases can name their buyer in words. After the start and then once a day the server goes through them, 200 per step, and puts the reference of the recorded buyer in place of the words: the company, the account or the cart, and the order when none is recorded. Quote, agreement, accounts and history change in one transaction, amounts and states do not, and `?verify=replay` still matches. The history admits no other change. A principal that a merchant registered under a name is not changed.

## Read and publish models over the API

Read `GET /store-api/commerce/models` first. Send a merchant token with `settings.read`: without it the answer leaves out `shareBps`, what a partner earns, and names only the partner. Use the returned profile versions in `POST /api/merchant/commerce/models/compile` or `commerce.models.compile` with `settings.write`. For example, when both sources are at version 1.0.0, preview with the following body.

```json
{
  "rootId": "fleet-contract",
  "versionReq": "=1.0.0",
  "definitions": [],
  "composeProfiles": [
    { "id": "rental", "version": "1.0.0", "products": {"asset-loan": "rental-sku"}, "resources": [{ "lineId": "asset-loan", "resourceKey": "vehicle-pool" }] },
    { "id": "usage-billing", "version": "1.0.0", "products": {"usage-meter": "meter-sku"},
      "tariffs": {"usage-meter": {"unit": "kWh", "baseMinor": 500, "includedUnits": 100, "minorPerUnit": 3, "capMinor": 20000}} }
  ],
  "previewOnly": true
}
```

Check `offerPlan.lines` and `surfaces`. Submit the same body with `previewOnly` set to false and `reviewedDigest` copied from the preview. The server recomputes the digest. A changed plan requires another review. The digest binds content and does not authenticate a human reviewer. Store the returned model `digest` alongside the exact model version when binding an agreement. Each line is a separate promise, even where providers are shared. The highest matching stable version is selected for new model discovery. Older agreements retain their original terms.

Checkout loads the model lock the order names. A composed cart contains exactly the lines of one published offer; a partial bundle, a different price product or an unrelated item needs a separate cart. Prices come from the normal catalogue checkout, usage from the close of its [billing period](#billing-periods-and-late-obligations), and renewals of a paid plan from [subscriptions](subscriptions.md).

### Relations between the parts

`relations` says how the parts of a composition belong together. Each entry names two parts, a kind and what the kind needs.
The relations are stored with the model, and the reviewed digest covers them. [ADR-005](adr/0005-relations-between-parts.md) gives the reasons.

| Kind | What it does | What you state beside `from` and `to` |
| --- | --- | --- |
| `depends_on` | Every line of `to` waits until every line of `from` is fulfilled | – |
| `parallel` | Neither waits for the other, also not over other parts | – |
| `alternative` | The buyer takes exactly one of them. The other one never enters the agreement and costs nothing. Three parts of one choice need all three pairs | – |
| `conditional` | `to` is not promised with the order. It is added once `from` has seen the fact, once per order and free of charge | `condition`: `started`, `returned`, `damaged` or `fulfilled` |
| `shared_resource` | Both use the same booking: one reservation, one start and one end | `resourceKey`, the pool both name |
| `shared_settlement` | The parts are paid as one amount, and partners get a share of what was really paid | `settlementGroup`, and once `shares` with `partyId`, `role` and `shareBps` (1/10000) |
| `compensates_with` | What becomes of `to` when `from` ends | `compensationPolicy`: `terminate`, `cascade` or `keep` |
| `temporal_coupling` | `to` starts when `from` has started or is fulfilled, access also a stated time later; or access ends a stated time before the agreed return of `from` | `temporalAnchor` (`after_start`, `after_completion`, `before_end`) and `offsetSecs` |

![Studio form with five relations between the parts of an offer, each as a sentence above its fields and marked as carried out by this shop](assets/screens/offer-relations.jpg)

*Each relation reads as a sentence. The rental and the booking share one booking, the customer takes one of two sets, the metered usage starts with the rental, the booking ends with it, and a service is added after damage.*

Only these facts count:

- A loan has **started** when the thing was handed over, and **ended** when it is back. Its return reports it as damaged or not. A part with access and no loan starts with its access.
- A part has **ended** when what it lent is back or when it was withdrawn. Days that run out, uses that are used up and access that is taken back by hand end no other part.
- `terminate` and `cascade` differ in the money. The return of a machine ends the access and the hours of a part with either of them, and no money moves. When a part is withdrawn, its price goes back, together with that of every part tied to it by `cascade`, and of every part that ends with it and has not begun. What has begun and ends by `terminate` stays paid, so `terminate` is for access and metered use.
- A withdrawn part counts as done for the parts that wait for it.

**Access that ends before the return** needs a booking that leaves time for it. A booking in which it would be over before it begins
is refused before anybody pays: in the cart, by an agent, at the register and once more when the order is placed. The answer is a `409` whose sentence
names the time the booking has to be longer than, and whose pointer `/offer/bookLonger/<minutes>` names it as a number. The parts are taken
as agreed for this: a loan begins and ends with its booking, a booked time such as a briefing is given from its start on, and everything else
begins with the payment or with what it waits for. Access that starts with the handover or after a briefing at the start of the loan therefore
needs a loan longer than the stated time. Access that waits for neither begins with the payment and can be used until its end, also when the
loan is short, so it is refused only once that end has passed.
The model itself may be published with any such time. If the access waits for the return that it is to end before, no booking works and the refusal says so.

**A choice** shows in the shop, at the point of sale and in Studio before the price; lists show the smallest price as *from …*. The
order needs one part of each choice. The agreement of such an order holds the parts the buyer took and names the offer it was sold as.

![Offer page of a garden day: the choice between two sets of clothing with their prices, then the price of the offer with its parts](assets/screens/offer-choice.jpg)

*The full protective clothing is chosen. The price of €199.00 includes it and leaves the other set out. [The same offer on a phone](assets/screens/offer-choice-phone.jpg).*

**Shares** follow the money. They are written once the price is paid in full, computed from the amount paid, and every refund,
withdrawal and lost dispute lowers them in proportion. Nobody divides such an order by hand, and no share is paid out while a
promised refund is still open. The shop keeps what the shares leave.

**One part less.** In the list of what an order still owes, **Take out of the order** withdraws one part of a composition. A preview first
shows which parts end with it and which stay, whether their price goes back, the refund, what each partner has less then, and whether goods
have to come back; confirming does exactly that. A partner who was paid already owes its part of the refund back.
The shares of the partners follow the refund once it is booked. A time the part had booked is free at once, also while the part
still waited for another one.
The same is `POST /api/merchant/commerce/agreements/end-part` (`commerce.parts.end`) with `orderId`, `part`, `revision` and `preview`. Only
whole parts can be withdrawn, and a part whose thing the buyer still has cannot (`409 returnFirst`). When nothing is left, the order ends as with a withdrawal of the whole.

![Preview before a part of an order ends: the wood chipper, the briefing and the engine hours are withdrawn, each with its price](assets/screens/end-part-preview.jpg)

*The briefing and the engine hours belong to the wood chipper, so they are withdrawn with it. The shop owes the customer €120.00.*

`POST /api/merchant/commerce/models/relations/validate` judges relations before a model exists: for each one whether this shop
carries it out (`carriedOut`), if not, why (`reasons` with `code`, `from`, `to` and a sentence), and what follows without being
stated (`implied`). Compiling, previewing, publishing and importing decide with the same rule and refuse with `400` and
all reasons at once:

| Codes | What is wrong |
| --- | --- |
| `unknown_part`, `missing_field`, `foreign_field`, `too_many` | A part that is not in the composition, a field the kind needs or does not have, more than 256 relations |
| `circle`, `parallel_waits`, `second_policy` | The statements contradict each other, also over other parts; the sentence names the parts in between |
| `choice_incomplete`, `choice_only` | A pair of a choice is missing, or something else joins two parts of which only one is bought |
| `unknown_condition`, `no_such_fact`, `later_kind`, `later_priced`, `later_only` | The fact is none of the four or `from` never records it; what comes later is not a free service or free access, or another relation names it |
| `not_booked`, `one_loan`, `one_window` | A part books no time of that pool, two parts lend the same thing, or two parts of one booking are to start apart |
| `second_group`, `invalid_shares`, `outside_group`, `split_twice` | An order is paid as one amount: one group, shares of at most 10000 together, every paid part in it, and no second division |
| `needs_cascade`, `cannot_keep`, `chain_open`, `ends_before_start`, `same_product` | An end that cannot be carried out: goods without their money, a part that stays although it never starts, an open chain, a part that waits for the return that ends it, two parts sold as one product |
| `no_start`, `no_agreed_end`, `offset_negative`, `offset_too_long`, `offset_access_only`, `second_moment` | A time that nothing records, a negative one, one of more than 36500 days, one for something other than access, or two for the same moment |
| `renews`, `renews_kind`, `renews_alone` | A part [renews by a subscription plan](#an-offer-that-renews), and a period cannot repeat this relation, this kind of part, or a paid part without a plan |
| `choice_inside` | An offer that leaves its buyer a choice is one side of another choice or comes later |

**An offer inside another one** keeps what it says about its own parts. They carry the name of the offer in front of their own there: the
`rental` of `digger-hire` is `digger-hire:rental`, in the agreement, in the preview and in what the buyer chooses. Both offers are judged
together, with every product, pool and price of the whole, so a refusal can name a part of the inner offer. The outer offer states its
relations with the inner one as a whole:

- What waits for the inner offer waits for everything that was bought with it. A part that a fact adds to it later holds nothing up.
- An inner offer ends part by part. Its last part takes along what the outer offer ties to the whole. To withdraw it at once, end it by its
  own name, `digger-hire`.
- What a fact adds to the inner offer comes as long as something of that offer is left.
- An inner offer can come later as a whole. It is then free with all its parts, and its own order holds between them.
- The buyer makes the choice of an inner offer with the order. Such an offer is therefore neither one side of another choice nor comes later;
  compose its parts instead.
- An order is paid as one amount, so the shares of an inner offer need every paid part in their group. A part with a price beside it is refused
  (`outside_group`) until the outer offer states that both are paid together, in the group of the inner one: `settlementGroup` is then
  `digger-hire:<its group>`. Its partners then have their share of that part too.

#### An offer that renews

A product of an offer can have a [subscription plan](subscriptions.md). Each period is then an order of its own that charges and
promises the parts of the first order again. What a relation means there decides whether the offer can renew:

| Relation | In a period of the plan |
| --- | --- |
| `depends_on`, `parallel` | Holds between the parts of that period, if all of them promise goods, access or a service. |
| `alternative` | The choice of the first order holds. Every period charges and promises the part that was chosen, never the other one. |
| `shared_settlement` | The partners get their shares of what was paid for that period, as the version that was sold states them. A refund of a period lowers the shares of that period only. |
| `conditional` | Refused. Nothing says whether a part that a fact added comes again with every period. |
| `shared_resource` | Refused. A period books no time. |
| `compensates_with` | Refused. A part that ended would be charged again with the next period. |
| `temporal_coupling` | Refused. Nothing says whether the time counts again from the start of every period. |

An order renews as a whole. In an offer with one of the last six kinds every part with a price therefore needs a plan
(`renews_alone`), and every part promises goods, access or a service (`renews_kind`). Whoever buys needs the same interval for all of
them, as in every [subscription](subscriptions.md). The rule is judged when the model is published, imported or released, with the plans
its products have in the shop that receives it. An import or a release with an offer that cannot renew there is refused as a whole with
`400`. The answer names the offer in its sentence and in `pointer` (`/release/renews/<offer>@<version>`), and the parts and relations
in `reasons`. A plan can be put on a product later, so the sale asks again: an offer that cannot renew
with it is refused with `409` until the plan is gone.

An offer that states only `depends_on` and `parallel`, or nothing, renews with any kind of part. If one of its parts lends,
books time or bills use, a period follows the lines of the order instead of the parts. The order of the parts then does not
hold there, and **Take out of the order** is refused for that period (`409`).

A part that ends in one period ends there only: its money goes back from that period, and the next period charges it
again. The preview of **Take out of the order** says so (`renews: true`) as long as the subscription goes on. Cancel the subscription
if nothing more is to be charged.

A model that was published before a rule existed stays readable, its offer stays on sale and its agreements keep their terms.
A new version is judged by the rules of today, and so is handing the model over to another shop: a bundle leaves such a model
out together with every model that contains it, and names them in `omittedDefinitions`.
Publish an offer that states more than `depends_on` and `parallel`, or `afterFullRefund`, only when all servers run this
release. A server of an earlier release refuses to sell an offer with a choice, a later part, one booking for several parts or
`afterFullRefund`. It sells one with shares or a stated end, but writes no shares when the price is paid and ends nothing; a server
of this release makes up for both with the next payment or step of that order. If a relation counts the start of a loan, the
earlier server also answers the whole list of offers of that shop with an error.

A [yearly simulation](customer-scenarios.md) plays such an offer too: its assumptions name how many of a hundred buyers
take each part of a choice, and a later part comes with the fact it waits for.

A page of the storefront that asks for a quote of an offer with a choice points to its own page, where the buyer can choose.
A model with relations can leave as a [shared capability](shared-capabilities.md) or in a [business package](business-package.md#what-may-leave).
It never says who is paid: whoever takes it over names a partner of its own for each share.

### Models inside models

A definition can embed other versioned models (`subModels`) with typed parameters. Send it in `definitions` to `POST /api/merchant/commerce/models/compile`, with `commerce.models.compile` over MCP or with `veyndo model compile`. The server checks the versions, refuses a circle, computes a SHA-256 `digest` and publishes the model with its offer.

When you link another sub-model or replace a provider, open obligations stay on the version they were agreed on. A provider that open obligations need cannot be retired (`409`).

## One plan for every channel

Before a model is reviewed, published, imported, designed for or shown as tasks, the server resolves it into one plan. The [resolver](../crates/host/src/resolved_plan.rs) reads the capabilities the model requires and compares them with what this shop has: the capabilities that the native modules declare in [`components.json`](../components.json), and the actions of the installed apps. The plan names the provider of each requirement, the bound apps and every operation a channel may offer.

All of these answers carry the same `planDigest` for one published model:

| Answer | Route or tool |
| --- | --- |
| Review and publish | `POST /api/merchant/commerce/models/compile`, `commerce.models.compile` |
| Tasks in Studio and for agents | `GET /api/merchant/commerce/tasks/{profile}/{channel}`, `commerce.tasks.plan` |
| Tasks in the storefront | `GET /store-api/commerce/tasks/{profile}` |
| Design directions | `POST /api/merchant/commerce/design/plan` and `design/publish` |
| Handover (an [older format](shared-capabilities.md#two-older-formats-for-moving-a-business)) | `POST /api/merchant/commerce/handover/export` and `handover/import` |

### Bind an app to a model

An installed app takes part in a model only after you bind it. Choose it under **Apps that belong to this model** when you combine a model in Studio, or send `"bindApps": [{ "app": "erp_handoff", "version": "^0.2" }]` with the model. Without a version, the server fixes the range that is compatible with the installed one. A similar name binds nothing. A combined model keeps the bound apps of its parts.

Every task names operations this shop can run on that channel: a native operation or an action of a bound app. A shopper is never offered a merchant's operation. `missingBindings` lists what the model describes and this shop cannot call yet, for example an app whose service the operator has not connected. Studio lists these operations as not offered.

### When a plan stops

If something the model needs is missing, no channel gets a plan. Every route above answers `409`, and `errors[0].reasons` names each cause with `code`, `capabilityId` and `message`:

| Code | Meaning | What to do |
| --- | --- | --- |
| `missing_capability` | No active module or app provides it. An app that is switched off counts as missing. | Install or activate the app, or remove the requirement |
| `version_conflict` | It exists in another version. | Update the app or change the version range |
| `preferred_provider_unavailable` | The chosen provider does not offer it in this version. | Choose another provider or update it |
| `dependency_cycle`, `ring_violation` | Capabilities depend on each other in a way that cannot run. | Correct the contracts of the app |
| `invalid_version_req`, `invalid_model`, `invalid_task_spec` | The definition itself is wrong. | Correct the model |

A shopper sees only `code` and `capabilityId`. Nothing is stored or published while a plan is stopped. Switching the app on again brings back the same plan with the same digest.

[How digests are computed](model-digests.md) explains the rule and why a published version cannot change.

## Release a model from a sandbox

A private sandbox starts with the published models, offers and capacity pools of the live shop. Publish a new version there, choose it under **Active business models**, and change the pages and flows that belong to it. **Staging & releases** then lists each of these as a change with its name.

- For a new version, the comparison states how many agreements are open on the version it replaces. These agreements stay on their version and keep their terms. The number is counted in the kernel when you open the comparison.
- A change that cannot go live alone names what it needs. Settings that sell version 2 need the model and its offer, and a model always goes live together with its offer. A model can also need an app or a product the live shop does not have yet. **Select these too** adds them.
- The server checks this again. A release whose settings name a version that is neither live nor part of the release is refused with `409` and changes nothing. The same holds for an app, an operation, a price product or a price rule that is neither live nor part of the release, for a model without its offer, for an offer that sells another version than the settings of the live shop name, and for an app version with which a model on sale would no longer work.
- After the release the storefront, the checkout and the agents of buyers (EIS and MCP) sell the new version. They are not offered the replaced one any more; a quote made before the release stays valid until it expires. A cart that still holds the replaced one is refused with the request to add the offer again.

![Comparison of a sandbox with the live shop: a new price per engine hour, and two open agreements that keep the old version](assets/screens/release-comparison.jpg)

*The price per engine hour rises from €9.50 to €11.00. Two open agreements stay on version 1.0.0 and keep their terms.*

A released offer takes over the state it has in the sandbox: an offer you withdrew there ends its sale in the live shop too. [What a shop sells](#what-a-shop-sells) states which version is on sale.

One release publishes at most 2,000 changes. Every unit of a release goes live together or not at all, and 2,000 changed products took 26 seconds in a development build on a laptop. Release a larger catalogue in parts and keep a model with its offers, settings, pages and flows in one release.

A price rule you registered is a change of its own. A model that is priced by one names it as needed, and one release publishes both.

A whole business can come from another installation as [signed files](business-package.md). It arrives in a sandbox and goes live with the same release. So does [a new version of it](business-package.md#a-new-version).

### When the live shop changed meanwhile

A release takes only what the sandbox changed. What somebody changed in the live shop since the sandbox was made stays, also in the same product or page. Where both changed the same place, the change shows both values and the live one stays until you choose. A price, a tax or a term is never put together from two sides. If the live shop changes between your look and the release, the answer is `409`, nothing is published, and you compare again.

A product number that belongs to another product of the live shop is named in the comparison, and the release is refused until one of the two has another number.

### Take a release back

**Take back** under **Release history** returns the shop to what it was before a release, in one step. It first shows what would happen:

- What the release changed comes back. What you changed since then stays, and a place that was changed twice waits for you.
- What the release added is switched off, not deleted. What has no switch stays as it is.
- The version of a model that was sold before is sold again, with its offer under the next number. A cart with the other version is asked to add the offer again. The review names every model that is on sale in another version afterwards or no longer on sale.
- Orders, payments, stock, bookings and agreements stay. The review counts the open carts, the runs of a flow and the open agreements this concerns.
- An app goes back with its records. If its earlier version does not know a value somebody entered since, the review counts these values, and you choose between losing them and keeping the app. An app that another active app needs is not switched off, and switching an app on again needs the rights the app uses.

![Preview of taking a release back: a text that waits for a choice, the version of a model that comes back, an offer and a promotion that are switched off](assets/screens/release-take-back.jpg)

*The model `compactor-hire` is sold in version 1.0.0 again, and one open agreement stays on version 2.0.0. The description of the safety helmet was changed again since the release, so it waits. One open cart has to add the offer again.*

You approve exactly what is shown. If the shop changes before that, the answer is `409`, and you look again. **Leave this as it is** keeps a single part. If something stands against the way back, the review offers the same button for the part it comes from, also when the sentence speaks of a model or of an interface between apps: the app a model on sale needs, or the offer that no longer fits the settings. `blocked.unit` names that part, and is empty where leaving a part out does not help. Taking back is a release of its own, so it can be taken back too. The sandbox keeps its changes; correct them there and release them again.

![Release history with a release that was taken back and, above it, the release that takes it back](assets/screens/release-taken-back.jpg)

*The history says who took the release back and when. The new entry on top can be taken back as well.*

It needs `environments.manage` and the right to write every unit that changes. A release of an earlier version of Veyndo without [recorded contents](model-digests.md#release-manifests) cannot be taken back. The routes are `POST /api/releases/{id}/take-back/review` and `POST /api/releases/{id}/take-back`, the command is [`veyndo sandbox take-back`](cli.md#review-and-release). An agent can read the review with `merchant.release.review_take_back` and leaves the approval to a person.

A release can be opened later under **Release history** in the same view: which parts the shop consisted of, what was new, changed or removed, which software ran and what the models on sale needed. [Release manifests](model-digests.md#release-manifests) describes the record and a script that checks it independently. The command line shows the same with [`veyndo sandbox`](cli.md#review-and-release).

## Command line and MCP

The commands call the same public API and MCP contracts through `veyndo-sdk`:

```bash
# Sign in without putting a password into the shell history
veyndo --server http://127.0.0.1:8787 login --email owner@shop.example --password-stdin < .pwd

# The tasks of a model on one channel
veyndo model plan combined-messdienst storefront
veyndo model plan marketplace admin

# The tools you may use for a goal
veyndo model discover entitlement

# Compile and publish a definition from a file
veyndo model compile ./my-combined-model.json

# Show what the shop runs and whether the release evidence is verified, unverified or blocked
veyndo model release-status
```

An agent calls `commerce.tools.discover`, for example with `{"q": "metering"}`, and receives only the tools that match its goal and that its role and delegation admit. [`modular-app.ts`](../sdks/typescript/examples/modular-app.ts) is a complete external integration.

`GET /api/merchant/commerce/release/status` returns the number of templates, operations and modules and the state of the release checks: `Unverified` while evidence is missing, `Verified` only with complete evidence for the running commit, and `409` with `Blocked` when evidence was changed or belongs to another commit.

### Handing a model over (`handover/export` & `handover/import`)

This is one of [two older transfer formats](shared-capabilities.md#two-older-formats-for-moving-a-business). It moves models with their real terms to another installation or team and gets no new features. To offer a model to the other shops of the same installation, [share it](shared-capabilities.md).

- `POST /api/merchant/commerce/handover/export` requires explicit human operator approval (`operatorApproved: true`) and produces a portable bundle of the published models with their definitions, tariffs and digests. The format has no field for orders, customers, credentials or tokens; `containsSecrets: false`, `syntheticDataStripped: true` and `temporaryTokensRevoked: true` state exactly that and are not the result of a search. Nobody looks at the values of a model: a name, an address or a key that stands in a text or a parameter travels along, so read the file before you pass it on. Only published content leaves the shop: a profile that differs from the published model answers `409`.
- `POST /api/merchant/commerce/handover/import` refuses a bundle that states `containsSecrets: true`, recomputes every digest and resolves the model against the target shop before importing definitions into it, so a second engineering team can own and evolve the model independently. A bound app has to be installed and active there. Other combined offers in the bundle are published as well if they have a plan in the target shop; the rest is stored and can be published later. The import answers `409` for a stopped plan, and for other content under a version that already exists.

## How it is built

```mermaid
flowchart TB
    L5["Experiences — Storefront, embedded elements, Veyndo Studio, CLI, SDKs, MCP"]
    L4["Business models — Versioned definitions, sub-models, parameters, agreements"]
    L3["Capabilities — Components (pricing, inventory, orders, payments, checkout, catalog, b2b, ...)"]
    L2["Primitives — Offer line, capacity pool and window, usage meter, access right, rental, settlement split"]
    L1["Neutral kernel — crates/kernel, crates/host, crates/port-contracts"]

    L5 --> L4 --> L3 --> L2 --> L1
```

| Layer | Owner in the repository | What it guarantees |
| --- | --- | --- |
| Kernel and compiler | [`crates/kernel`](../crates/kernel/), [`crates/host`](../crates/host/), [`crates/modules`](../crates/modules/), [`crates/port-contracts`](../crates/port-contracts/) | Deterministic version resolution, no circles, one digest per model, declared capabilities and rights |
| Primitives | `inventory`, `pricing`, `orders` and `payments` in [`components/`](../components/) | PostgreSQL tables with forced row security per shop |
| Capabilities | [`components.json`](../components.json) | Owned data, forward migrations, typed ports |
| Business models | [`composition.rs`](../crates/host/src/composition.rs), [`agreement.rs`](../crates/host/src/agreement.rs), [`modular_commerce.rs`](../src/modular_commerce.rs) | Agreements pinned to a version; a later version or a retired model leaves open obligations valid |
| Experiences | [`frontend/src/kit/storefront/`](../frontend/src/kit/storefront/), [`components/orders/ui/admin/modular/`](../components/orders/ui/admin/modular/), [`sdks/`](../sdks/) | Built from the plan; no model call at checkout or in daily work |

The primitives keep these promises under concurrency:

| Primitive | What holds |
| --- | --- |
| Capacity | A row lock on the pool; more places than the pool has are never booked |
| Usage | One external event ID counts once per subscription; a closed period keeps its result |
| Access rights and rentals | Every step names the revision it saw; the return of a rental frees its time |
| Splits and payouts | A share is released once and only while a connected provider can pay out; the shop's own share never is; a partial refund is divided to the cent, and one after a payout names what the partner owes back; what came back is recorded once and never exceeds the debt |
| Mixed cart | Goods, access, reservation, rental and agreement are stored in one transaction or not at all |
| Reconciliation | `POST /api/merchant/commerce/reconcile` (`commerce.reconcile`) compares rentals, access rights and open settlements with the ledger |

### Read the rental path in the code

1. The [rental profile](../crates/host/profiles/rental.json) declares `allocationMode: time_window` and `fulfilmentMode: loan_and_return`.
2. The [server](../src/modular_commerce.rs) returns capabilities and parameters through `GET /store-api/commerce/models`.
3. [ModularStorefrontPage](../frontend/src/storefront/shell/ModularStorefrontPage.tsx) and the offer sections of the site builder read the selected model through the same [shared readers](../frontend/src/shared/commerce/README.md). For a loan they include the start and end of the selected slot. Otherwise the physical commitment is delivery. A line whose declared product or pool is missing is shown as unavailable; no other product or pool takes its place.
4. The cart builder translates the declared offer lines. A composed offer uses a version-specific offer ID and requires a reservation for each distinct time-bound resource.

### What each surface does by itself

| Surface | What it does | What stays with a person |
| --- | --- | --- |
| Storefront | Renders offers, time slots, access rights and usage with reusable parts, on the business-model page and as sections of a designed page. `GET /store-api/account/commerce` returns a signed-in customer their own records only. | Which sections a page combines |
| Studio | Shows the promises of a model, the records behind them and the tasks per channel | The rest of the workspace a team needs |
| Embed | Exposes the storefront parts as custom elements ([hosted components](hosted-component-api.md)) | The page around them |
| Glass | Builds a complete page per shop and surface in three directions (`editorial`, `utilitarian`, `expressive`). A version goes live only with a measured build and a signed browser audit of its digest, see [Glass experiences](glass-experiences.md). | Whether a design suits the brand. The checks cover layout, axe rules and keyboard use. |

The [task compiler](../crates/host/src/action_space.rs) builds the tasks from the [resolved plan](#one-plan-for-every-channel). The module of a native capability declares its tasks and operations, a bound app its actions. A capability that nobody declares stops the plan; it never becomes a guessed task.

## What is checked and what is not

- The compiler test builds all 8,191 non-empty combinations of the thirteen profiles. [Explore them](https://veyndo.github.io/veyndo/?models=1712#prototype) in the browser: the example combines rental, subscription, usage billing, a negotiated deal and a marketplace. Business parameters that contradict each other are refused by name.
- The lifecycle test takes 66 pairs and 220 triples of the twelve base profiles through binding, protected retirement and settlement inside the host. It does not run every larger combination, and it calls no provider.
- The [PostgreSQL contract suite](../scripts/testing/eis_contract_suite.py) checks all thirteen profiles, one by one and as one offer, and settles a four-line contract after a new version is published. Settlement in this test records manual attestations; it moves no money, ships nothing and reads no meter.
- The [agreed terms suite](../scripts/agreed_terms.py) buys version 1 of a plan, publishes version 2 at another unit price, restarts the server and closes the next periods of both. It also runs two shops with an equally named price rule in one process.
- The [relations suite](../scripts/composed_relations.py) publishes, sells, hands over, takes back and refunds one composition per kind of relation over HTTP and compares every record with the kernel. The [composed business suite](../scripts/composed_business.py) plays one hire business with all eight kinds in one model from the first statement to the last share, also on two servers at once. Two browser journeys (`composed-hire`, `composed-hire-spanish`) do the same in Studio and the shop.
- `app_capability_contracts` and `modular_commerce_surfaces_and_release` compare the plan digest on all routes in two shops.

Not proven here: a payment, payout or refund of a composed model with a real provider, and business models described by people outside the project. Further reading: [component contracts](module-contracts.md), [architecture](architecture.md), [kernel authority](kernel-authority.md), [SDKs](sdks.md), [API style](api-style.md).
