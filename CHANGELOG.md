# Changelog

## An agent's card no longer decides where goods go · 25 December 2026

- An agent that completed an ACP session with the address of a card had the goods sent there. `payment_data.billing_address` now sets the
  address of the invoice only; goods go to the address the session showed.

For API clients: goods to be shipped in a session without a delivery address are refused with `400` on `complete`, also when the card
has an address. Send the address with an update first. See [ACP checkout sessions](docs/agent-payments.md#acp-checkout-sessions).

## What a partner earns is not public · 25 December 2026

- `GET /store-api/commerce/models` answers every visitor. It also contained the share of each partner of an offer. The share `shareBps` is
  now part of the answer only for team members with the right `settings.read`; everybody else reads which partner takes part.

## A new shop in the language of its owner · 25 December 2026

- A new shop starts in the language its owner signs up in. Until now every shop started in English, so a German merchant could not save
  the first product. The demo products, categories, delivery, payment and tax names read in that language and in the other three. See
  [what a new shop starts with](docs/shop-setup.md#what-a-new-shop-starts-with).
- The first product of a shop with another main language than English can be created in Studio. The editor used to send an empty English
  name, which the server refuses. What you type before the editor knows the languages of the shop is kept.

For API clients: `POST /api/auth/register`, `POST /api/workspaces` and the claims of `POST /api/identity/exchange` take the optional
fields `locale` and `businessModels`, a list of built-in model IDs that are active from the start. An unknown ID answers `400` and is
named. While an update runs, a server of the previous release still refuses the new fields in `POST /api/auth/register`; the other two
requests ignore them there.

## Money partners owe back, apps and pages in a business package, choices through a year · 24 December 2026

- **Record repayment** settles what a partner owes after a refund, whole or in parts. **Pay out and set off** deducts it from the next payout
  of the same partner in the same currency, after a preview of the share, the deduction and what is left to pay. No money is moved: the
  transfer happens at your bank or provider. See
  [money a partner owes back](docs/modular-business-models.md#money-a-partner-owes-back).
- The contract of an app travels with a [business package](docs/business-package.md) and with an offer to other shops. The receiving shop
  sees and approves every field, and the ports of the app answer after the release.
- Pages made with Glass travel in a business package as the sources they are built from. The shop that takes them over
  [builds, measures and publishes them itself](docs/business-package.md#build-a-page-that-arrived).
- What is locked on the live page stays when another page goes online or an earlier one comes back. Studio names the areas, and somebody
  who may change the settings of the shop can [let them give way](docs/glass-experiences.md#regions-that-survive-a-new-build).
- A page is built and measured in the live shop only. In a private sandbox the request is refused with the reason; before, such a run
  failed after a long wait.
- A later version of a business asks for every permission, price and contract statement of a part the shop did not take before.
- A simulated year plays an offer with [a choice or a later part](docs/customer-scenarios.md#choices-and-later-parts). Its assumptions ask how
  many of 100 buyers take each part, and its result shows customers, orders and refusals for each part.
- An offer with relations between its parts can be a part of another offer. Both are judged, sold, ended and shared together.
- An offer with a choice or with shares for partners [renews by a subscription plan](docs/modular-business-models.md#an-offer-that-renews).
  Every period charges what was chosen at the first purchase and divides its own money. The preview of **End this part** says when the next
  period charges the part again. The order of the parts holds in every period of an offer of goods, access and services; an offer that
  lends, books time or bills use and states only the order renews by its lines.
- An import or a release refuses a new offer that cannot renew by the plans its products have in the receiving shop, and names the offer
  and its version.
- A subscription starts from [the plan its buyer agreed to](docs/subscriptions.md#the-plan-the-buyer-agreed-to-holds) in the checkout. A
  plan that is added, changed or switched off before the payment is captured counts for the next order. An order of several plan products
  follows the plan of its first product.
- A partner whose share is zero is told so when somebody asks for a payout. It used to say that the share stays with the shop.
- A request that contains a zero character is refused with `400`. It used to end as an internal error.
- `preview` of an order step has to be `true` or `false`. Any other value is refused; it used to be read as `false` and carried the step out.

For API clients: new route `POST /api/merchant/commerce/splits/recover` with the tool `commerce.splits.recover`. `splits/release` takes
`setOffMinor` and `preview` and answers `shareMinor`, `setOffMinor`, `releasedMinor` and `setOff`. New event `payout.recovered`;
`payout.released` has the optional field `setOffMinor`, and its `releasedMinor` is what the partner really gets. The filter `to_recover` of the
splits finds every split a partner owes money of. `flowCatalogVersion` is 4. Taking over an offered app needs `contractDigest` with
the approval. New route `/api/business-packages/pages`. A business package with an app contract has format 2; an installation of an earlier
state refuses it, and a package with Glass pages, without writing anything. `agreements/end-part` answers `renews`. Relations are refused
with the new codes `choice_inside`, `renews`, `renews_kind` and `renews_alone`. Migration
`components/payments/migrations/0050-partner-repayments.sql`. The suite `simulated_year_choices` is new; `modular_commerce_p03`,
`business_package`, `business_package_screens`, `capability_reuse`, `composed_relations` and `kernel_order_lifecycle` have new stories.
`glass/promote` and `glass/rollback` take `allowLockedOverride` and answer `regionOverride` when locked areas gave way; the run records it as
`onlineOverride`. They refuse with `409` at `/glass/locked/<areas>` and with `403` at `/glass/lockRight/<areas>`. In a private sandbox
`glass/runs`, `glass/runs/{id}/resume`, `glass/custom`, `studio-edit`, `upgrade-sdk` and `audit` answer `409` at `/glass/live/`, and
`glass/handover/import` lists its pages under `refusedExperiences`. A release or an import that is refused because of the plans of the shop
points at `/release/renews/<offer>@<version>`.

## Goods that come back, and models that travel whole · 24 December 2026

- **Goods came back** records at the order which pieces came back without a withdrawal, how many of them the stock gets, and what happens to
  their price: nothing, owed or paid back. It also works for a finished sale at the register. A preview names the amount. If nobody said
  what the stock gets, the order asks once later. See
  [goods that come back](docs/merchant-operations.md#goods-that-come-back-without-a-withdrawal).
- A sale that was paid at the register offers and accepts no step about parcels or shipping, and its obligations no longer list the
  shipment. One that was never handed over offers the hand-over as one step.
- The share a model leaves to the shop is paid out to nobody; asking for it answers `409`. A refund after a payout gives the share the state
  `to_recover` and names in `owedBackMinor` what the partner owes back.
- **End this part** also shows which parts stay, and what each partner has less or owes back once the refund is made (`stays`, `partners`).
- A model whose parts belong together can leave the shop, in a business package or as a shared capability. No partner is named in it:
  whoever takes it over names a partner of their own for each share.
- An app that arrives by release, in a new sandbox or by taking a release back brings its contract, so its ports answer at once. Apps that
  need each other can arrive and change together.
- When a release cannot be taken back because of a model, an offer or a port, Studio offers to leave the app or the offer in its way as it is.
- A booking that is too short for its access is refused before payment, in the shop, at the register and to agents, and the answer says how
  long it has to be.
- A request about a business package that cannot be read is answered with the place that is wrong and what is wrong there.
- An offer embedded in another website says in the language of that page why the shop refuses it.
- Two people who save the same product at once no longer wait for each other at the marks of the listing or the product feeds.
- A change of the settings, a comparison of a sandbox and a release get their turn in a shop that sells without a pause: purchases that
  come later let them go first for up to two seconds.
- An edit of a product and two purchases of it can no longer wait for each other in a circle. One of them used to end as an internal error.
- A change that waits too long for another one of the same offer, agreement or account is answered with `503` and may be sent again. It
  used to end as an internal error.

For API clients: `merchant.order.transition` has the return fields `positions`, `restock`, `refund` and `preview`, the return state `restocked`
and the delivery action `hand_over`; the order workflow names `atRegister`, and `order.return_changed` has the optional field `restocked`.
Migrations `components/catalog/migrations/0049-marks-per-change.sql` and `components/payments/migrations/0049-refunds-to-recover.sql`. Suites
`composed_package` and `released_apps`; `pos`, `product_locks`, `composed_relations` and `release_take_back` have new stories.

## All eight relations between the parts of an offer · 23 December 2026

- A model states how its parts belong together, and the shop carries it out: waiting, side by side, a choice of the buyer, a
  part that comes later by itself, one booking for several parts, shares for partners, what ends with what, and stated times.
  See [relations between the parts](docs/modular-business-models.md#relations-between-the-parts) and
  [ADR-005](docs/adr/0005-relations-between-parts.md).
- One rule judges relations when a model is checked, compiled, previewed, published or imported. It names every reason at once,
  each with a code. `POST /api/merchant/commerce/models/relations/validate` answers before a model exists. A published model from before
  that breaks one of these rules stays on sale; its next version is judged.
- Buyer and cashier choose one part of a choice before they see the price. Lists show the smallest price as *from …*.
- **End this part** withdraws one part of an order. A preview shows what ends with it and why, the price of each part, the refund and
  whether goods have to come back. The shares of the partners follow the refund. Route
  `POST /api/merchant/commerce/agreements/end-part`, operation `commerce.parts.end`.
- Partners get their share of what was really paid, also of a paid bill for metered use. A payout waits while a promised refund is open.
- Each paid period of a subscription gives the access it was paid for. The access is taken back when its charge fails for good.
- An offer states whether access outlives a full refund (`afterFullRefund`: `stays` or `ends`). Without a statement it stays, as before.
- The report of a damage also records that the thing is back.
- No migration. The suites `composed_relations` and `composed_business` play the relations over HTTP and in the browser.

## One step back, and a new version of a business · 23 December 2026

- **Take back** returns the shop to what it was before a release, in one step after a preview. What was changed since stays, and what
  the release added is switched off, not deleted. Orders, payments, stock, bookings and agreements stay. Taking back is a release too.
  In Studio, with `veyndo sandbox take-back`, or with `POST /api/releases/{id}/take-back`; an agent can only read the preview. See
  [take a release back](docs/modular-business-models.md#take-a-release-back).
- A release goes into a live shop that somebody changed meanwhile. Changes at different places stand together; the same place, and every
  price, tax and term changed on both sides, waits for a choice. A product number that is in use is named instead of ending in an error.
- A shop takes over a later version of a business it got as signed files. What only the publisher changed arrives, what the shop changed
  stays, and a changed price, tax or term always waits. See [a new version](docs/business-package.md#a-new-version).
- No migration. Suites `release_merge`, `release_take_back`, `business_upgrade` and `business_upgrade_screens`.

## Repairs and names in words · 23 December 2026

- Purchases, edits, imports, price runs, releases and cancellations of the same products wait for each other in one order. None of them ends
  in an error because of another ([lock order](docs/product-management.md)).
- An order proves the content of every product it holds before it is stored, also of an access right that takes no stock.
- Veyndo can be installed without company buying and get it later. The setup then applies the migrations that waited.
- A personal agent and a saved company list order an offer again in the version on sale, with the part the buyer once chose, or say why
  that is not possible.
- The check of a catalogue import names sales channels the shop does not have.
- The build runner of App Studio reports that it still works. When it stops, its job goes to the next runner two minutes after the last
  report; a runner of an earlier version keeps a job for 15 minutes as before.
- The operator's activity says what a created shop, changed AI settings and each step of a move were about.
- Studio names people, products, resources and partners in words, and writes numbers, units and times in the language of the interface.
  The catalogue of a business unit shows name and number of every chosen product.
- Histories and order activities name the person behind each step, also in a sandbox. A divided payment counts as open only while a partner
  waits for a share; the share of the shop itself is shown as staying with it.
- The list of past releases calls each product, category, rule, flow, promotion and channel what the shop calls it today. A price that
  waits for a choice is written with its currency.
- The handover of a model states what its format leaves out. Values in texts and parameters are not examined.

## A business as signed files · 23 December 2026

- A shop packs its models, offers, prices, apps, flows, rules, promotions and pages as readable JSON files, one per part. The
  files live in a Git repository and leave no customer, order, stock or credential. In *Staging & releases → Business as
  files*, with `veyndo package export`, or over MCP with `merchant.package.preview` and `merchant.package.export`. See
  [business packages](docs/business-package.md).
- The publisher signs the folder on their own machine with `veyndo --sign-package`. The server never sees the private key.
- Another installation reviews every permission, price, text and address and states the values of its own shop. Then the
  business arrives in a private sandbox, flows switched off and products without stock, and is released like any change.
- The shop keeps where the business came from. Exported unchanged, it gives exactly the files that came.
- Routes under `/api/business-packages`. Migration `components/studio/migrations/0043-business-origins.sql`. The suites
  `business_package` and `business_package_screens` prove the way between two installations.

## Limits of agents and company units are counted once · 23 December 2026

- What a customer allows a personal agent and what a purchasing unit may spend are mandates of the kernel with a period.
  The check, the cart, the account and Studio read the same count, also when several purchases run at once.
- An order that is cancelled, runs out of time to pay or is withdrawn as a whole gives its amount back once.
- When an agent buys for a unit, both limits hold; the refusal names the one that is too low.

Breaking for API clients:

- Only a person approves the purchase of a colleague. An agent can ask for it.

See [limits for purchases](docs/kernel-authority.md#limits-for-purchases). Migrations
`components/core/migrations/0046-purchase-limits.sql`, `components/b2b/migrations/0046-unit-budgets.sql` and
`components/customers/migrations/0046-agent-link-limits.sql`; suite `spending_limits`.

## Offers have names, and a cart is checked as a whole · 23 December 2026

- An offer has a name and a short description in each content language of the shop. They belong to the version of the offer:
  another name is the next version, and orders, contracts, rentals and access rights keep the name the buyer read. See
  [the name of an offer](docs/modular-business-models.md#the-name-of-an-offer).
- The cart that results from a change is checked on every way into it: shop, company order, quick order, register, GraphQL,
  MCP, UCP and ACP. For an offer that is ordered on its own the shop starts a second order; the first cart waits.
- Two parts of a model that run in parallel can no longer wait for each other, not even through a third part.
- `POST /api/merchant/commerce/models/relations/validate` says for each relation whether the shop carries it out, and Studio shows it.

Breaking for API clients:

- A line beside an offer of several models answers `409` when it is added, not only when the cart is ordered.

## The upgrade gives way to the shop that sells · 23 December 2026

- The setup job waits at most two seconds for a lock, lets the requests pass and tries again.
  `BOOTSTRAP_LOCK_SECONDS` limits the time it may lose. Then it ends with one sentence that names what stood in front, and
  the next run goes on from there. See [forward migrations](docs/rust-services.md#forward-migrations).
- Each migration grants its new tables in its own transaction, so the release that still serves reaches them at once.
- The suite `schema_upgrade_load` upgrades a database while the previous release sells.
- Migrations of tables that grow with the shops run in short steps and build their indexes beside the writers. With 82,000 orders
  the job took 44 seconds and no request waited longer than 1.3 seconds; before, it did not get through
  within the five minutes it was given for locks, and requests waited up to ten seconds. The suite `schema_upgrade_large` checks it with 40,000 orders.

## Repairs and a clearer interface · 23 December 2026

- Reorder proposals between two shops work when the server demands a database scope for every query.
- Catalogue imports of several shops no longer wait for each other. An import that cannot succeed ends as `failed` with
  its reason (`components/studio/migrations/0042-import-attempts.sql`).
- A sale that is paid at the register is handed over at once and completed unless it still owes something else.
- The figure for payouts due to partners leaves out the share of the shop.
- A mandate can name the start of an experiment and the publication of its result.
- Stripe package 1.1.0 covers card payments at the register, disputes, payouts and agent payments.
- Every server answers `GET /v1/openapi.json`. `veyndo app new`, `app validate --offline` and `agent eval` need no server.
- Studio names fields, values and people in words where it showed raw names. Lists, forms, the flow diagram, the register and
  the storefront header were laid out again for desk and phone. The suites `studio_layout` and `storefront_appearance`
  measure them.
- A shopper who chose no language sees the shop in the first enabled language of the browser.

Breaking for API clients:

- `PUT /api/platform/shops/{id}/quotas` needs a `reason`.

## The handbook shows the present product · 23 December 2026

- README, architecture, status, release notes and the guides describe this state of the code. New drawings show the way
  from an idea to a running business and one kit sold or lent ([architecture](docs/architecture.md)).
- `scripts/handbook_pictures.py` takes the pictures of the guides from the running application in fictional shops. See
  [retake the pictures](docs/documentation-site.md#retake-the-pictures).

## A running shop moves to another installation · 23 December 2026

- An owner takes a shop with its orders, open payments, deposits, bookings, partner payouts and usage to another
  installation, in *Settings → Move the shop* or with `veyndo move …`. The operator of the target takes it in under
  *Platform → Moving shops*. See
  [how a shop moves](docs/managed-hosting.md#moving-a-running-shop-to-another-installation).
- The shop is frozen while it moves: writing requests get 503 with `Retry-After`, reading goes on. The status of a shop has
  the new values `leaving`, `moving`, `moved` and `arriving`.
- The archive is sealed for the key of the target. The target compares every row, balance and obligation and rebuilds the
  history of the kernel before the shop can open. One changed byte or one missing row stops it by name.
- Provider accounts, secrets, keys and people are connected again. Until then the target asks the provider nothing, and a
  due subscription charges nobody.
- An event keeps its first number in `outbox.first_id`, so a receiver recognises it after a move.
- Every table of the database has a class in `move-tables.json`. `scripts/structure.py` fails for a table without one.
- Migration `components/core/migrations/0038-shop-moves.sql` adds two tables, functions and a trigger on each table of a shop.
- The suites `shop_move` and `shop_move_screens` prove the way with two installations, on the command line and in the browser.

## An offer runs through a year · 23 December 2026

- *Shop knowledge → Customer simulator → A year* plays an offer that lends one thing through up to 366 days of a private
  sandbox, on the normal orders, capacity, agreements and bills and without an AI model. Calculated figures open the
  bookings they were counted from; assumptions stand apart. Two variants can be compared. Routes under
  `/api/agent/scenario-years`. See [an offer through a year](docs/customer-scenarios.md#run-an-offer-through-a-year).
- `POST /api/agent/scenario-clock` sets the clock of a private sandbox forward. The clock of a live shop cannot be set
  ([decision](docs/adr/0004-economic-time.md)).
- Record lists, the records of a buyer and quotes return `now`, the time of the shop in epoch seconds.
- Migrations `components/core/migrations/0039-economic-time.sql` and
  `components/intelligence/migrations/0039-simulated-bookings.sql`.

## The published business in every portal · 23 December 2026

- The customer account, the company portal, the partner portal, the counter and the staff view show the published offers
  with places, prices and records. `GET /store-api/account/commerce?company=<ID>` returns the records of a company and,
  for employees with the right **Partner payouts** (`payouts`), its own share of each order. See
  [companies as partners](docs/b2b-commerce.md#companies-as-partners).

## Lists from a sentence, mandates in Studio and payment terms · 23 December 2026

- A member describes a list in a sentence in the AI workspace or builds it by hand, for example the rentals that are due
  back today and at risk. It is stored as typed data, opens without a model call, has a place in the member's navigation
  and can be shared with a role. New routes under `/api/studio/views`. See [saved views](docs/saved-views.md).
- A view names every part it lost with the reason: a withdrawn right, an inactive business model, a removed app, a value
  that no longer exists, no connected AI. The rest is shown.
- Lists and orders offer only the steps the member may take. `GET /api/merchant/orders/{id}` returns no `workflow.actions`
  and no way to confirm an obligation without `orders.write` and `customers.pii`.
- **Mandates & budgets** in Studio shows and changes who may bind how much, for what, until when and who approves. New routes
  `GET` and `PUT /api/merchant/commerce/mandates`. Nobody widens a mandate their own rights rest on. See
  [mandates, budgets and approvals](docs/kernel-authority.md).
- A payment method that the shop confirms itself can state a [payment term](docs/checkout.md#payment-terms) of 1 to 365 days
  (`netDays`), a company its own (`paymentNetDays`). The order, its agreement and the invoice state the last day to pay.
  Set these two fields once every process runs this release: an earlier one refuses settings with a field it does not know.
- Record lists filter by business model in less than 100 ms for 50,000 records of one kind.
- `GET /api/merchant/commerce/usage/units` lists every unit the open periods counted, page by page.
- A period of a subscription takes readings of several meters and bills each by its line in one bill.
- The terms an accepted change puts in force are part of the history of the agreement.

Breaking for API clients:

- The workflow of an order or a quote leaves out a step of an app whose permission the member lacks. It was listed as
  disabled with the reason `lifecyclePermission`.
- `POST /api/merchant/commerce/eis/setup` with `settings.write` alone cannot give the caller, or the person who made the
  calling key, a mandate or widen one. A caller with `team.manage` can.
- `POST /api/merchant/commerce/metering/record` answers `409` when the agreement has no usage line for the unit.
- An unknown `after` cursor of a record list answers `400`.
- `POST /api/merchant/commerce/capacity/release` answers `409` for a window an order holds. It ends when the rental is
  returned or the order is cancelled.

## Business models are released from a sandbox · 22 December 2026

Breaking for API clients:

- `GET /store-api/commerce/models` returns the version of a model that is on sale, which the settings name in
  `activeBusinessModels`. `latestVersion` is the highest version the shop published.
- An order of a version the shop replaced is refused with 409. The buyer adds the offer again.
- `POST /api/environments/{id}/release` publishes at most 2,000 changes, up from 50, all or none.

New:

- Published models, their offers and capacity pools are changes of a sandbox like pages, apps and flows. The comparison
  states how many agreements stay open on the version a change replaces and which changes belong together
  ([details](docs/modular-business-models.md#release-a-model-from-a-sandbox)).
- A release whose settings sell a version that is neither live nor part of it is refused with 409 and changes nothing.
  The same holds for an app, an operation, a price product or a price rule a released model needs.
- Every release records what the live shop consists of, with a digest for each part
  ([release manifests](docs/model-digests.md#release-manifests)). `POST /api/releases` records it at any time,
  `GET /api/releases/{id}` reads it, and `scripts/release_manifest.py` checks it against the database.
- `veyndo sandbox diff`, `contents` and `record` show the same on the command line.
- A manifest states of a named input of the kind `mail`, `webhook` or `text` only whether it has a value
  ([named inputs](docs/model-digests.md#named-inputs)).
- Migrations `components/studio/migrations/0033-release-manifests.sql` and
  `components/core/migrations/0033-agreements-by-model.sql` add two tables and an index.

## Shops share checked capabilities · 23 December 2026

- A shop offers a version of an app, a flow or a business model to the other shops of its installation. The owner sees
  every field that leaves, decides each held value and needs five reviews of exactly this version and a licence
  ([guide](docs/shared-capabilities.md)). Routes under `/api/shared-capabilities`, page *Developers → Shared*.
- `GET /api/apps/system-index?need=` answers with `shared`, the matching offers of other shops. The planner has the
  verdict `reuse`, and App Studio names such an offer instead of building it again.
- Taking an offer over creates a version in a private environment. Tests, reviews and the release stay with the shop
  that takes it. No model writes code.
- An owner can withdraw an offer. Shops that use it keep it and see a notice.
- A version has one running offer: another card for it needs the withdrawal of the first. An id of an app or a model
  belongs to one shop: an offer that would follow the work of another shop is refused.
- The release check and the security review know the keys and webhook secrets this platform issues.
- The model handover and the glass handover are described as older formats. They keep working and get no new features.
- Migration `components/apps/migrations/0034-shared-capabilities.sql` adds three tables.

## What is due happens by itself, and flows know what is owed · 22 December 2026

- A worker closes the billing periods of agreements whose model states `billingPeriods`, and marks late obligations as
  overdue. Shop health, `/api/platform/backlogs` and `veyndo_due_work_*` show what waits. See
  [billing periods and late obligations](docs/modular-business-models.md#billing-periods-and-late-obligations).
  Such an agreement takes readings only for periods of its interval that are still billed. `records/usage` returns
  `closedBy`, `orders/{id}/obligations` returns `overdueAt`.
- Eight new events: `agreement.committed`, `obligation.satisfied`, `obligation.overdue`, `usage.period_closed`,
  `rental.handed_over`, `rental.returned`, `entitlement.changed` and `payout.released`. `flowCatalogVersion` is 3.
- Rules in flows ask about [the agreement behind an order](docs/automation.md#what-an-order-still-owes).
- `POST /api/merchant/commerce/models/compile` takes `relations` between the parts of a composition.
- Rules and flows keep [values of one shop as named inputs](docs/automation.md#values-of-one-shop-named-inputs).
  Breaking for clients that compare a saved definition with what they sent: `automation.save` and
  `PUT /api/automation/{rules,flows}/{id}` store names in place of such values and return the stored definition.
- `GET /api/automation/catalog` no longer returns `kernelLifecycleEvents` and `kernelBridge`; it returns `fieldKinds` and `inputKinds`.

## Goals with limits, a budget and one honest result · 22 December 2026

- A merchant states a goal in **Shop knowledge → Experiments** or in a sentence in the AI workspace: a measure,
  limits, a budget with an amount per step, and a deadline. New operations `knowledge.goals`,
  `knowledge.goal.create` and `knowledge.goal.close`. The budget is a kernel mandate of its own; a start or a
  publication it does not cover does not begin.
- A broken limit stops the run and everybody sees the control layout. `knowledge.experiment.publish` keeps the layout
  it replaces, and a limit that breaks during the watch period restores it unless a person changed the layout since.
- `knowledge.experiment.report` answers exactly one `result`: `improved`, `takenBack` or `notProvable`, with visitors per
  group, interval, limits and assumptions. Measurements of a private sandbox are marked and never published.
- `knowledge.experiment.suggest` names one counted signal with its base and period, uses earlier results of the shop
  and proposes nothing when nothing fits.
- `knowledge.goal.create` accepts an `id`; the same goal under the same id is stated once.
- A layout the shop fixes reaches every consenting visitor, also one who saw another layout before.
- Breaking for API clients: `POST /api/merchant/commerce/optimization/evaluate` is gone. `automation.apply` needs a goal.
  A person with a kernel mandate starts experiments only when it names `start_experiment`.
- Parallel paid orders of one product no longer wait for each other in a circle at the checkout.

See [goals and experiments](docs/knowledge-workspace.md#goals-and-experiments).

## A shop sells what it published · 22 December 2026

Breaking for API clients. These rules now hold, see
[what a shop sells](docs/modular-business-models.md#what-a-shop-sells):

- A cart line with an `offer` is compared with the published offer in the cart and at the order. Offer, version, product,
  charge, subject, time, quantity and access terms have to match; a line that differs is refused with a reason. `offerId`
  names an offer of the shop (`offer:<model>` or `offer:<composition>@<version>`) or a built-in model.
- A field with a price in a line item, a model or a quote request that nobody reads is refused, such as `unit_minor`.
- Offers have versions. `commerce.offers.list`, `revise` and `withdraw`, the routes under
  `/api/merchant/commerce/offers` and **Offers** in Studio put the next version on sale or end the sale. Quotes and
  agreements keep the version they were made on.
- `paid` in a request no longer starts an access right. The right waits for the payment of its order or agreement.
  [When it starts and ends](docs/modular-business-models.md#what-a-shop-sells): a cancelled or expired order revokes its
  access, money that arrives later starts nothing, and `entitlement.changed` tells each start and end, also without a
  person (`change`: `activate` or `revoke`). Days of a sold right count from its start; dates a merchant stated stay.
- `POST /store-api/commerce/capacity/reserve` and `release` need `sw-context-token`. A hold belongs to that cart, ends with it
  or after 24 hours, and a cart or visitor holds a limited number.
- New shops write records of value only with an order or agreement behind them. Existing shops switch the rule on after a
  check: `GET` and `PUT /api/merchant/commerce/authority`, `POST /api/merchant/commerce/authority/take-over`.
- Orders and counts also book their stock in the kernel. The product row stays the one that decides. Only orders take goods
  and give them back; the routes for reservations and EIS refuse the pool of a product.
- An access right counts the uses of every unit bought. UCP and ACP updates keep the offers a cart holds.
- A reservation outside the years 1970 to 9999 answers `400`.
- Commerce routes answer `500` for an internal error and `409` for a conflict.
- `veyndo-kernel` starts on an address other than the loopback only with `KERNEL_ACCESS_TOKEN`.

## Returns, refunds, unclear payments and erasure · 22 December 2026

Breaking for API clients. These rules now hold:

- An accepted withdrawal stops the parcels of the withdrawn goods; goods on their way become a return that is
  confirmed with `kind: "return"`. `PUT /api/merchant/legal/requests/{id}` and `merchant.legal.review` take
  `positions` and `goodsReceived`, so a withdrawal can cover single pieces. The parcel states `withdrawn` and `returned`
  and the event `order.return_changed` are new. An order nothing is left of ends as cancelled once its goods are back and
  its money was returned, whoever collected it
  ([withdrawals, returns and refunds](docs/merchant-operations.md#withdrawals-returns-and-refunds)). The withdrawal of a
  whole signup order ends its subscription, the downloads of a withdrawn article are locked, and a wholly withdrawn order
  hands over no loan, takes no new promise and has its access rights revoked. A withdrawal waits while a
  provider can still collect money for the order, and accepting it again for other pieces is a 409.
- An order ends as a whole only after what it lent is back (`409 returnFirst`). The deposit of a rental that never left
  is released with it. Access that waited for withdrawn goods starts once the buyer owes nothing, and an order without
  goods is completed without a parcel.
- A refund settles its part of what is owed and leaves the rest open with its amount. Refunds from Veyndo, from the
  provider's dashboard, by hand (`kind: "payment"`, `state: "refunded"`, `amountMinor`) and a lost dispute lead to the
  same books.
- A payment operation without an answer is never sent again while it is unclear. The payment worker asks the provider
  about it with growing pauses and ends it as confirmed or failed, or hands it to a person: **Payments → Unclear**,
  `GET /api/payments/unclear`, `POST /api/payments/unclear/{id}` and the event `payment.clarification_required`.
  Payment providers receive the new operation `reconcile`
  ([provider contract](docs/payment-provider-api.md)).
- A kernel effect of `effect.psp` is confirmed only by what the shop's payment records say. The notice to
  `/api/merchant/commerce/ops/psp/webhook` and `/store-api/commerce/ops/psp/webhook` names `effectId` and, for a result that
  took place, the `externalRef` those records know; anything else is a 409. The adapter `payout.webhook` is removed.
- A guest can be erased: with a link from the mail to their address (`POST /store-api/account/erasure`) or by the shop
  (`DELETE /api/merchant/customers/{email}` with `{"guest": true}`). Agreements of earlier releases that name their
  buyer in words get the reference instead, in small steps after the start
  ([erase a guest](docs/european-operation.md#erase-a-guest)).
- An agreement an employee binds for their company names the employee by account ID (`acts`), an idempotency key counts
  per employee, and the rules of the purchasing unit are checked in the transaction that binds.
- What the shop owes its partners needs `payments.read` in every view of the books. Without it the accounts are left out
  and named in `withheld`.
- A version of an app that changes or drops a workflow step is a new major version. Orders and quote requests that are
  already running finish with the steps they started with.

## App Studio writes rules, and five reviews release a version · 22 December 2026

Breaking for API clients:

- A version made in App Studio goes live only after five separate reviews of exactly its digest: architecture,
  security, behaviour, interface and economics. `POST /api/environments/{id}/release` and `POST /api/apps` answer
  409 and name the open ones. Start and read them with `POST` and `GET /api/developer/builds/{id}/reviews`.
- `POST /api/developer/generate` answers a description of a new app with `outcome`: `build`, `exists` with the
  entry of the system index, or `not_possible` with a reason. Only `build` stores a version.
- A changed definition of an app developed in App Studio is saved as a version before it is installed in the live shop.
- A version that an agent or integration key hands in keeps every example of the newest version of the app;
  otherwise `POST /api/developer/import` and the merge of a proposal answer 409.
- Price rule names that begin with `app.` belong to installed apps. The evaluator routes refuse them, and
  `glass/handover/import` lists them as `priceRulesOfApps` instead of registering them.

New:

- `POST /api/developer/briefs` starts a build from a description for planners and agents.
- App Studio writes checkout rules from a description: first the contract with frozen examples, then a TypeScript
  program that is built in a locked container without network.
- An app can bring its own price rules (`priceRules`, permission `commerce.prices`). They are registered for the
  installing shop only and retired with the app.
- The page *System* shows native modules with their contract, a contract test and a coding task.
- Building programs and reviewing app views need the runner `scripts/glass_qa_runner.py` and `GLASS_QA_SIGNING_KEY`.

## One entrance for every need · 22 December 2026

- A need stated in the workspace chat ends with one reasoned answer: use, combine, install, build or
  refuse. It names the parts of the shop it rests on, what the run cost and the next step. The server
  checks it against what exists for the asking person ([details](docs/durable-agent-runs.md#one-entrance-for-every-need)).
- `POST /api/agent/runs/{id}/develop` approves proposed development. It runs inside the same saved run,
  with pause, continue, shop stop and the daily AI limit, and ends with a version for review.
- `POST /api/intelligence/autonomy.revert` accepts `taskId` and takes a released result of a run back. The
  earlier version returns with its records, or the version stays when the earlier one cannot take them over.
- Rejected builds are kept with their cost. With refused and cancelled runs they reach the next plan of the shop.
- Migration `components/intelligence/migrations/0028-failed-builds.sql` adds one table. After the
  update each shop projects its knowledge once more.

## Agreements carry their own terms · 22 December 2026

Breaking for API clients. These rules now hold:

- Closing a billing period names the agreement and the period only. `POST /api/merchant/commerce/metering/rate`
  and `commerce.metering.rate` accept `subscriptionId` and `periodKey`; the EIS verb `close_billing_period`
  accepts `agreementId`, `periodKey` and `approvalDigest`. A request that states a tariff, currency, price rule
  or ledger account is refused.
- A tariff is published with the model: `tariffs` per usage line in `composeProfiles`, or `payload.tariff` of an
  obligation in a blueprint. Usage without an agreement that prices its unit cannot be closed.
- An agreement stores model, price rule with digest, positions, tariff, currency, tax basis and due dates at
  commit. Another model version does not change them. Agreements from before stay readable and need one accepted
  amendment that fixes the tariff before their next period close.
- Wasm price rules belong to the shop that registered them and are found by name, version and digest. The names
  of the host's native rules are reserved, and other code under a stored name and version is refused.
- A storefront quote is priced by the rule its model pins, else by the host's default for the model. A request that
  names another rule, a tax basis or a tax split is refused.
- An idempotency key closes one period. Each reading is billed with the tariff of the line its meter names when
  several lines price the same unit, and `capMinor` limits a period whatever the price rule adds.
- `handover/import` publishes imported compositions with their tariffs.

## Steps of an order follow its records · 22 December 2026

Breaking for API clients:

- `POST /api/merchant/commerce/agreements/settle`, `commerce.agreements.settle` and a merchant's
  `submit_attestation` no longer settle the payment, parcel, access right, rental or booking of an order. They
  answer 409; record the payment or delivery on the order with
  `POST /api/merchant/orders/{id}/transition` or `merchant.order.transition`, which settles the step and posts the
  money. Steps without a record of their own, such as a service, still settle by hand.
- An order whose agreement has open obligations is not reported as settled.

Orders of earlier releases: their agreements recorded neither the reserved stock nor the booked
receivable. The next change of such an order records both once, against the entry that opened its
books, so it can be delivered and completed.

Offers whose model pins a price rule that ships with Veyndo, such as the retail model, are listed and
quoted on the storefront again.

## Mandates, approvals and amendments · 22 December 2026

Breaking for API clients. These rules now hold, see
[mandates, budgets and approvals](docs/kernel-authority.md):

- A mandate's `budgetCeilingMinor` covers everything its holder binds: committed agreements,
  proposed and accepted changes with money, effects and closed billing periods. The amount is
  recorded in the transaction of the action, once per idempotency key. Saving a mandate keeps the
  sum. A mandate with `delegatedFrom` counts against its origin as well and ends with it.
- An action above `approvalThresholdMinor` is refused with an `approval` object that names it.
  Another person approves exactly that action with `approve_mandate_action` and the named
  `approvalDigest`; the approval works once and expires. Approving needs a mandate that permits it.
- `accept_amendment` needs the `proposalDigest` and applies the stored change. Only the other party
  accepts. Customers can propose changes of obligations and accept changes of the seller. A change
  the kernel cannot read completely is refused.
- A repeated `approve_mandate_action` with the same key returns its approval and grants no second one.
  If the approver loses the right before the action runs, another person can approve it.
- A merchant credential proposes, accepts and approves only as itself.
- `POST /api/merchant/commerce/metering/rate` closes a period within the mandate of the person who
  asks, if they hold one, and takes an `approvalDigest`.
- One idempotency key closes one billing period. The same key for another period is a conflict.
- A repeated `submit_attestation` returns its confirmed effect. The same key from another person is a conflict.
- A payload of an obligation or effect that names money in another `…Minor` field states an
  `amountMinor` that covers it.
- Under a mandate with a ceiling or threshold, an `outboxEffect` states `amountMinor` and `currency`.
## Simulated businesses · 22 December 2026

- `POST /api/agent/scenario-businesses` and the tool `merchant.scenario.business` run a rental, a
  marketplace or a supply business in a private sandbox. Every role acts through the normal
  interfaces with an identity of its own and only the rights of that role; the report names each step,
  its requests, the orders with their obligations and whether the ledger balances
  ([customer scenarios](docs/customer-scenarios.md)).
- `GET /api/agent/scenarios` also returns the `kind` of a run and the businesses the caller may start.
- Simulated records stay out of releases.

## Record lists for business models · 22 December 2026

- `GET /api/merchant/commerce/records/{kind}` and the operation `commerce.records.list` page through
  rentals, access rights, reservations, resources, metered periods, splits and agreements with exact
  totals, and name the steps the caller may take on each record.
- `GET /api/merchant/commerce/orders/{id}/obligations` shows what an order still owes;
  `GET /api/merchant/reports/business` gives the dashboard figures of the active models.
- For API clients: the server alone decides whether a payout provider is verified. `providerVerified`
  in a split is ignored, and a release needs a connected provider account that can pay out. A private
  sandbox moves no money and records payouts without one.
- For API clients: creating a rental, access right or reservation again with the same `id` answers 409.

## Access rules of the commerce kernel API · 22 December 2026

Breaking for API clients. These rules now hold:

- **Merchant EIS routes and MCP:** `principalId`, `role` and `x-principal-id` name someone else only
  with `settings.write` for a write and `orders.read` for a read. A call in the role `buyer` follows
  the buyer rules below. A Glass run for a named principal or agreement needs `orders.read`.
- **Signed-in customers** on `/store-api/commerce/eis/*` and over MCP act as their own principal and
  see and change only agreements they are a party of or whose order is theirs. A server acts for a
  customer with a merchant credential, under the same two permissions. A linked shopping agent never
  commits or attests; it buys through `checkout.complete`.
- **Employees** act as their company on its agreements, within the purchase rights of their unit.
- **Visitors** may discover offers, request quotes and hold capacity as the shared principal `buyer`,
  and reach the agreement of an order with the cart token it was placed with. Naming a principal,
  another agreement and every other verb are refused with 401.
- **Who the buyer is:** the checkout names the signed-in account, the company or the cart the token
  proves; the `session` text of a cart names nobody. A principal the shop has deactivated stays
  deactivated, and its owner's checkout is refused with 403.
- **`read_ledger_statement`** needs an `agreementId` from a buyer and shows their accounts, balances
  and entries of that agreement. **`commit_agreement`** accepts `quoteId`, `allocationIds` and
  `approvalDigest`. **`submit_attestation`** covers obligations the caller owes, as the principal the
  agreement was quoted for or by name, that the model leaves to a person (`triggerKind` `manual` or
  `attestation`), never a `ledger`, `effect` or `allocation` type and no `outboxEffect`. **`GET
  /store-api/commerce/eis/action-space`** accepts `orderId`.
- **Quotes:** unit price, tax rate, currency and evaluator come from the published offer and its
  model. A request may leave them out; a contradicting value is refused, as is an offer without one
  published price. Buyers and visitors see offers on sale only.
- **Durations:** `ttlSeconds` is at most 24 hours for a hold and 30 days for a quote; a longer one is
  refused.
- **References, not people:** the kernel refuses names and contact data in references, evidence and
  payloads with 400, and a model with an unknown `triggerKind`.
- **`GET /store-api/commerce/entitlements/{holder}`** needs the customer session of the holder or of
  the order, the cart token (`sw-context-token`) for a cart or order ID, or a merchant credential
  with `orders.read`, which looks up by holder.
- **Public capacity and Glass routes:** `GET /store-api/commerce/capacity/{resourceKey}` returns
  time and quantity of a taken window without IDs; `POST …/capacity/reserve` refuses `id` and
  `orderId`; `GET /store-api/commerce/glass/active` serves `storefront` and `embed` only.

What to set up, through `POST /api/merchant/commerce/eis/setup`
([details](docs/modular-business-models.md#who-may-act-and-at-which-price)):

- Each customer who quotes, holds or commits over EIS needs a principal with `partyRef` = account ID
  and an active mandate in the role `buyer`; a company needs one for `company:<company ID>`. The
  mandate of the shared principal `buyer` covers visitors only. The normal checkout needs neither.
- An offer or its model states the price as `priceMinor`, the rate as `taxBps` or `taxRateBps`, and
  the `currency`. **Without a rate a quote carries no tax.**
- A Wasm evaluator prices storefront quotes only if the model pins it under `pinnedPorts`; otherwise
  the built-in linear one applies. Rebuild storefront experiences made before this release.
- A quote issued before this release does not name its price rule and cannot be committed. The answer is
  `409`; the buyer requests a new quote.

## Customer erasure · 22 December 2026

- `DELETE /api/merchant/customers/{email}` removes the person behind an account at its revision and
  emits `customer.erased`. It also covers product reviews, company quotes and approvals, running
  flows and what payment providers reported about the payer. Orders, agreements and balances keep the
  account ID ([what it covers and what stays](docs/european-operation.md#erase-a-customer)).
- A sign-in or a new cart that arrives while the account is erased is answered with 401.

## V4 foundation · 21 December 2026

- [PR #565](https://github.com/veyndo/veyndo/pull/565) introduced model-based fulfilment, agreement parity reporting and digest-bound Glass audits.
- [PR #566](https://github.com/veyndo/veyndo/pull/566) repaired integration suites and added an order state index. See the [P0 test record](docs/evidence/architecture-v4/p0-foundation.md) for what was rerun locally and the [release status](docs/status.md) for remaining checks.
- The [prototype tour](https://veyndo.github.io/veyndo/#prototype) compares the sale and rental paths with Chromium captures of the modular React storefront.

## Nightly repair, third round

- Personal agent limits in the shopper account accept decimal amounts again: typing "75.50" no
  longer drops the decimal point and saves 7,550.00. Saving limits sends only the five spending
  controls instead of the whole link.
- The server's worker threads get an 8 MiB stack. The scripted checkout attacks over MCP drive
  cart, legal and checkout operations within one request and overflowed the default 2 MiB stack,
  which aborted the whole process.
- The Python SDK no longer breaks on import when a tool input has a property called `field`
  (custom-type search filters); such properties are generated as `field_`.
- The SQL check skips the `pg_stat_statements` views when the extension is not installed; the
  operations console checks for the extension before reading them.
- The operator's SQL statement view no longer fails with 500 under the non-owner production role:
  it reads the preload setting through `pg_settings` instead of `current_setting`, which that role
  may not examine.
- The category drag journey uses a taller window so the tree rows are not under the status bar.
- The fresh-install schema reference includes the wave 4 tables (API v1 idempotency keys, custom
  types and fields, OAuth clients, webhook subscriptions, bulk exports, operations telemetry); the
  merge had regenerated it from a binary built before the merge.
- Workspace boundaries know the webhook provider crate and the reviewed new dependencies (regex in
  the app platform, chrono in core, futures-util in studio).
- Suites: the schema upgrade waits until the previous release has processed its outbox and flow jobs
  before comparing the order; the knowledge diagnostics check adds unfolded index deltas the way
  readers do. Unit tests cover webhooks, OAuth clients, custom types, bulk exports, agent links,
  personal agents, agent payments, the feed editor and the risk policy form, so new screens meet
  the per-component coverage floors. Wave 4 frontend files are formatted.

## Nightly repair, second round

- GraphQL batch loaders (cart line products, merchant categories) keep the request's database
  scope; under separately authenticated SQL roles they no longer answer "Workspace not found".
- An invalid `GRAPHQL_*` setting stops startup before the process reserves fleet database
  connections, so a misconfigured process no longer holds a reservation until it expires.
- Suites: the agent evaluation benchmark serves its twins from its own fresh demo database, so apps
  installed by earlier suites no longer change the offered tools; the furniture configurator flow
  exists before the first configuration change; the platform AI settings tests hold with
  `INFERENCE_ALLOW_LOOPBACK=true`; a unit test covers the feeds workspace; a failing component
  mirror prints its failing tests.

## Nightly repair after Batches Q and S

- Agent gateway: only storefront cart tools move a `cartToken` argument into the cart header; POS
  register and merchant order completion tools keep their own `cartToken` argument again.
- `merchant.scenario.probe` over MCP boxes the probe run, and the shared native dispatcher boxes
  checkout completion and the personal-agent purchase, so neither overflows the worker stack.
- onX partner events also reach partners under separately authenticated SQL roles: forward
  migration `apps/0012-onx-system-lane` lets the system-scope outbox lane read partners and queue
  deliveries (the restrictive signed-scope guard is unchanged).
- The planner's bounded app context lists apps that declare a model contract (ontology, tools)
  before action-only apps of equal relevance.
- Personal agents in Studio show a loading state instead of an empty registry.
- Suites: anonymous stock reads right after a write and the query plan guard send
  `Cache-Control: no-cache`; the fresh-install schema reference no longer depends on a
  cluster-wide `veyndo_runtime` role; the capacity suite counts the lease its stopped replica
  releases; expectations follow the Batch Q/S catalogues (flow catalogue v2, 23 workspaces,
  Poppy agent-identity extension).

## GraphQL for storefronts and merchants

- `POST`/`GET /graphql` (served as `/store-api/graphql`) for catalogue pages with listing facets,
  product detail with variants, navigation, currencies, cart, checkout selection, idempotent order
  placement and the customer account; `/api/graphql` for merchant products with prices and stock,
  categories, orders and customers ([GraphQL](docs/reference/graphql.md)).
- Fields call the Store API handlers and native operations they name, with the same credentials,
  scopes, tenant and channel admission, rate limits, revisions and idempotency keys; failures carry
  the REST Problem as GraphQL `extensions` (`code`, `pointer`, `currentRevision`).
- Depth, complexity and per-request delegation limits; list relations load in one batched read.
  Anonymous catalogue queries use the public response cache.
- Committed SDL in `contracts/graphql/`, the `graphql` integration suite and a typed TypeScript
  example (`sdks/typescript/examples/graphql.ts`).
- Operator settings `GRAPHQL`, `GRAPHQL_INTROSPECTION` and `GRAPHQL_MAX_DEPTH|COMPLEXITY|CALLS`
  (validated at startup, limits only lower) and `process.graphql` counters in the platform
  infrastructure view ([GraphQL guide](docs/graphql.md)).
## onX order exchange

- Serve onX (Order Network eXchange) 1.0.0 at `POST /onx/mcp` ([onX](docs/onx.md)): the twelve
  onX tools with the published input schemas; `create-sales-order`, `fulfill-order`,
  `cancel-order`, `create-return` and the order, fulfilment, return and inventory reads call the
  existing intake, delivery transition, split, workflow and Returns workspace operations.
- Exact mapping between onX decimal money and native minor units, addresses, lines and statuses;
  per-line tax through the `veyndo:taxRate`/`veyndo:taxAmount` custom fields; fields Veyndo cannot
  act on are reported in `unsupportedFields` and kept with a captured order.
- Studio **Developer → API & integrations → onX partners**: connect a partner with its own scoped
  integration key, subscribe to order events, pause, revoke, and read or redeliver its event log.
  Partners fetch and acknowledge events with `x-veyndo-get-events` and `x-veyndo-ack-events`
  (onX 1.0.0 defines no events); the existing `apps` outbox lane queues them once per partner.
- Forward migration `apps/0011-onx-partners`; the `onx` suite.
## Personal agents, ChatGPT plugin readiness and Web Bot Auth

- Let shoppers link a personal assistant to their account with OAuth 2.1 and PKCE: each
  permission (catalog, cart, purchase, order history, profile) granted separately, limits per
  order and per day/week/month, approval modes `always`, `over_limit` and `never`, approvals,
  revocation and profile deletion in the storefront account ([personal agents](docs/personal-agents.md)).
- Studio **Personal agents**: a per-shop switch (off by default), the registry of accepted
  assistants with an optional required verified identity, and every shopper link.
- MCP tools `catalog.lookup`, `checkout.continue` (`continue_url`), `account.orders`,
  `account.reorder` and `account.profile`; cart tools accept `cartToken`; personal data is
  removed from tool results without the profile scope ([ChatGPT plugin](docs/chatgpt-plugin.md)).
- Verify Web Bot Auth signatures (draft-ietf-webbotauth-httpsig-protocol-01) with registered,
  operator or key-directory keys (`WEB_BOT_AUTH_DIRECTORIES`); unknown keys stay unverified.
  Poppy announces signatures and account linking in the `veyndo.ai/agent-identity` extension.
- Operator metrics `veyndo_agent_*_total`; OAuth endpoints are rate limited with the store
  surface; forward migration `customers/0011-agent-links`; suite `agent_gateway`.
## Fraud and risk before capture

- Assess every payment of a shop that enables it before Core captures or authorizes: risk
  provider apps (`POST /v1/risk/assess`), payment provider receipt signals (Stripe Radar's
  score, level and card fingerprint) and merchant Rule Builder rules over agent, velocity
  and chargeback signals, strictest wins, a failed source never approves
  ([fraud and risk](docs/risk.md)).
- Hold the capture and fulfillment of orders under review; cancel, void or refund declined
  ones through the existing payment jobs and the shared refund admission.
- Studio **Payments → Risk**: review queue, assessment detail with sources and signals,
  approve/decline, the risk policy and its rules.
- Feed dispute outcomes back to the providers and into the rules; file one guarantee claim
  for a guaranteed order charged back for fraud.
- `risk.*` events and Flow triggers; operator gauges at `/api/platform/risk`; forward
  migration `payments/0011-risk`; the `risk` suite against contract fixtures.
## Product feeds to Google, Meta and OpenAI shopping surfaces

- Publish a sales channel's products to Google Merchant Center, Meta Commerce Manager and OpenAI's
  Agentic Commerce product feed ([product feeds](docs/product-feeds.md)): one feed per surface and
  target country, currency and language, with inclusion rules, field mapping, shipping and seller
  facts, per-product inclusion and search/checkout switches, and per-item validation.
- Keep feeds current from committed product changes (statement triggers, forward migration
  `catalog/0011-product-feeds`); full and delta exports with tombstones at
  `GET /api/merchant/feeds/{id}/export`; a signed, rotatable public file URL per feed (TSV, CSV
  or JSONL).
- New bundled apps `google_merchant` (Merchant API product inputs, service-account auth, item
  issues), `meta_catalog` (Catalog Batch API, batch status) and `openai_feed` (JSONL, pull only),
  hosted by the connector service; pushes run as durable connector jobs.
- Optional reviewed enrichment: the shop's model proposes a Google product category, brand,
  colour, material, gender or age group with evidence; nothing is published before approval.
- Studio **Catalog → Feeds & shopping surfaces**; operator view `GET /api/platform/feeds` with
  Prometheus gauges; emergency stop `PRODUCT_FEEDS_PUBLISH=off`; suite `product_feeds` with
  recorded fixtures.

## Storefront listing projection: facets, sorts and typo-tolerant search

- Serve storefront list, category and search reads from a maintained projection (one row per root
  product and content-language chain) with the same pages, cursors and language fallback as before
  ([storefront listing](docs/storefront-listing.md)); forward migrations
  `catalog/0007-storefront-listing` and `orders/0007-product-sales`.
- Add optional `sort` (relevance, price, newest, bestseller, name), facet `filters`, price bounds,
  availability and `facets` (property, option, price and availability counts with an exact total)
  to `POST /store-api/product`; relevance search adds stemmed matches and a typo-tolerant fallback.
- Keep the projection current from committed writes through statement triggers and the memory
  worker; rebuild a shop in bounded batches when its languages or currencies change.
- `veyndo-load` gains the `search-facets` and `category-facets` workloads and the `listing` profile.

## Merchant payments: disputes, payouts, subscriptions, card terminals

- Record provider disputes with deadlines, reasons and fees; hold withdrawn money out of
  the refundable balance; prefill evidence from the order, its shipments and frozen legal
  texts; submit or accept through provider jobs; emit `payment.dispute.*`
  ([disputes](docs/disputes.md)).
- Read payouts, balances per currency and exact fee breakdowns from any provider with the
  `payouts` capability; export a payout as an accounting CSV ([payouts](docs/payouts.md)).
- Record off-session consent for saved methods; run subscriptions in the core (plans per
  product, renewal orders, off-session MIT charges, SCA hand-off, dunning, pause and
  cancel, customer self-service); emit `subscription.*` ([subscriptions](docs/subscriptions.md)).
- Add a provider-neutral card-terminal contract to POS: pair readers, collect and cancel
  on a reader, capture and refund through the ledger ([point of sale](docs/pos.md#card-terminals)).
- Studio **Payments** area (payouts, disputes, subscriptions and plans); forward migration
  `payments/0004-merchant-payments`; the `payment_merchant` suite against a contract fixture.

## Stripe payments

- Add the Stripe payment provider (`extensions/apps/stripe`, bundled app `stripe`), hosted by the
  connector service under `/payments/stripe`. It uses Connect onboarding (Express, Standard or OAuth),
  direct charges with an optional platform fee, and PaymentIntents with the Payment Element in the
  embedded checkout frame, confirmed on the server through ConfirmationTokens.
- Map captures (including multicapture), voids, refunds, transaction details and bank transfer
  instructions to the provider-neutral receipts, with exact amounts per currency scale and stable
  idempotency keys.
- Verify Stripe webhooks, deduplicate them and forward them as signed core notifications; record
  account, payout and mandate events.
- Implement the Stripe side of the agent-payment (Shared Payment Tokens) and merchant contracts
  (disputes, payouts, off-session saved methods, Terminal).
- Add the forward migration `connectors/0004-stripe-payments`, the `stripe_payments` suite against a
  deterministic Stripe fixture and an opt-in test-mode check. See [Stripe payments](docs/stripe.md).

## Component architecture (release candidate)

- Split the commerce server into 22 components declared in `components.json`, each
  with its tables, `types/`, `domain/`, `store/`, `service/`, `http/` and `ports.rs`;
  the server composes them and keeps the MCP, UCP and capability adapters.
- Refuse dependency cycles and mutual component pairs; replace most direct accesses to
  another component's tables with owner store functions and 47 port traits (61
  remaining accesses, each with a written reason).
- Keep SQL in `store/` modules only; check 1,267 queries at compile time from the
  committed `.sqlx` cache.
- Read stored JSON and request bodies through typed views and DTOs instead of untyped
  field access.
- Replace the 110 incremental migrations by one schema baseline per component plus a
  shared foundation; prove a fresh installation equals the last incremental release.
- Move every Studio and storefront screen into its component's `ui/` folder; type every
  request path from the route catalogue; enforce the component dependency direction in
  the UI.
- Add property tests, store isolation under forced row security, port contract tests,
  generated HTTP and MCP contract cases, mutation testing of `domain/`, coverage floors
  per component and browser journeys.
- Prove the per-order stock bound and the order and payment state machines over request
  sequences (72 proved rules, 197 properties); list every commerce `domain/` function as
  bound to a proved rule or unproved with a reason; compare Rust and Lean on 228,195 cases.
- Generate standalone mirrors of the 19 components with a crate and check that each builds
  and tests alone.
- Remove the upgrade path: legacy migrations and checksum compatibility, the hosted-app
  backfill, the connector `--import-legacy` flag and `scripts/migrate_connector_state.py`.
  Setup refuses a database created by an earlier release; data of a deployed earlier
  release is not carried over.
- Open before acceptance: one complete suite run on the merged build, the two-replica
  regression, the benchmark comparison and the production image check.
  See [the architecture today](docs/architecture.md).

## Sovereign AI mode

- Add one operator switch, and the deployment variable `SOVEREIGN_AI=true`,
  that admits only self-hosted models: OpenAI, Claude and image generation are
  refused, and the text, embedding and reranker endpoints must be loopback, a
  private network, a cluster-internal name or listed in `SOVEREIGN_MODEL_HOSTS`.
- Refuse saving the switch while a model endpoint is external.
- Show the mode and the host of every model route in **Shop knowledge → AI
  guardrails**.

## Proof coverage you can read

- Add the generated handbook page "What is proved, what is reviewed and what is
  neither": every proved rule with its properties and callers, the share of
  unproved source files and the money path by area.
- Check the page against the proof manifest in the required quick check.

## Poppy discovery file

- Publish `/.well-known/poppy.json` (Personal Agent Protocol 1.0) on every
  configured shop domain, naming the shop's MCP endpoint for guest shopping.
- Show the published address in **Sales channels → AI channels & imports**.
  Sign-in through agents and the UCP entry are not published yet.

## Reorder from other Veyndo shops

- Save supplier links (product, supplier shop, reorder point, quantity) and a
  ceiling per reorder in the shop settings.
- Fetch a signed offer from the supplier shop's public checkout for products at
  their reorder point; approve within the ceiling and open the supplier's
  checkout through a single-use link. Nothing is ordered automatically.

## Signed offers for buying agents

- Issue the cart quote with an Ed25519 signature (`GET
  /store-api/checkout/cart/offer`, MCP tool `cart.offer`) that an agent verifies
  offline with the shop's public key.
- Answer whether an offer is authentic, expired and still confirmed by checkout
  (`POST /store-api/checkout/offer/verify`, MCP tool `offer.verify`).
- Show signing status, key identifier and agent paths in **Sales channels → AI
  channels & imports**. Add `scripts/demo/signed_offer.py`.

## Experiments that run themselves

- Suggest a layout experiment from the shop's live payments of the last 30 days,
  with its basis and warnings. Nothing is saved until you register it.
- Let an approved experiment finish at its horizon and save its final readout
  after the settlement period without further clicks. Optionally adopt a proved
  layout automatically; without proof the shop stays as it is.

## Complete the attack test, shop twin and autopilot

- Save every attack test, show the last one again in the simulator and beside
  the release review with whether the configuration changed since.
- Set test stock for all items without stock in a private sandbox with one
  action; add the attack test as the fifth twin step.
- Take automatic price changes back per product or all at once. A worker guard
  restores today's reductions by itself when the daily limit is exceeded. A
  price changed by hand afterwards is never overwritten.

## Autopilot levels and a daily limit for price reductions

- Add an optional daily limit to automatic prices: reduction times current
  stock, summed over the products the autopilot changed today. A change that
  would exceed it is refused and the price stays unchanged.
- Show the level per area, the limits and today's use above the price
  boundaries in Studio, over HTTP and the MCP tool `knowledge.autonomy.status`.

## Shop twin readiness in the customer simulator

- Show for the selected private sandbox whether catalog, test stock, simulated
  checkout and saved customer tests are ready, with a link to the owning
  workspace for each open step. HTTP and the MCP tool
  `merchant.scenario.readiness` return the same read-only figures.
- Add the guide "Test a twin of your existing shop".

## Attack test in the customer simulator

- Run nine scripted cart and checkout attacks against a private sandbox from
  **Shop knowledge → Customer simulator**, over HTTP or the MCP tool
  `merchant.scenario.probe`. No model is used and the live shop is not touched.
- Add one roadmap source, `docs/roadmap.json`, that renders the handbook roadmap,
  the README line and the website data. The quick check rejects drift.

## Make the "Agents buy" chapter task-first

- Open shopping agents, connectors, Storyfront, own frontends, checkout and the payment test record with what the reader wants to do and where to go.
- Turn cart transfer, product import and model setup into numbered steps; keep limits and dated evidence unchanged below them.
- Add shopper and merchant "Try it" steps to the shop-by-intent guide.

## Lead the handbook with one story

- Open the handbook with "one shop for people and agents" and three entries: agents buy, work and build.
- Add a start page and a replayable agent purchase over MCP against the public demo shop.
- Reorder the reading paths by intent and give guides short, task-based titles.

## Connect to the hosted component API

- Serve a JSON API profile on the API hostname and support API-only Core deployments.
- Document scoped Store API, merchant API, MCP and UCP usage from the SDK.

## Remove the shop count limit per account

- Create additional shops in Studio and the hosted setup wizard without a
  fixed account limit. Resume drafts paused under the former limit.

## Design product and category layouts in Studio

- Scroll the Canvas overview and storefront editor with their native controls.
- Arrange native commerce sections and add content to product and category
  layouts. Save and publish them through the existing sandbox review.
- Group seller accounts, product offers and incoming orders under Marketplaces.
  Show B2B areas when enabled and permitted.

## Resume shop creation after reaching the shop limit

- Studio and hosted setup share a limit of 50 owned shops per account.
- Hosted setup explains the shop limit separately from product and image
  validation and keeps the existing creation job available to resume.

## Render Studio working views with A2UI

- Studio uses the pinned SDK adapter to arrange its native controls.
  The same admission and reviewed controls also support the OpenUI fallback.

## Share the A2UI workspace adapter

- SDK 0.4.15 projects admitted workspace views to standard A2UI v1.0.
  Unsupported clients receive structured panel references.
- Connected Shop uses the shared adapter for its official A2UI renderer.

## Compare layouts in Connected Shop

- The external SDK example can render the same guide and reviewed checkout
  with OpenUI or standard A2UI v1.0.
- The documented browser test covers a variant change, a simulated order
  and recovery of the original receipt after a lost response.

## Share the inventory write batch

- Checkout, POS and Marketplace reuse one checked ID and quantity batch for
  the allocation ledger and the stock decrement.
- Keep ordered locks, transaction order and cancellation unchanged. The
  inventory write adapter no longer takes a stored cart.

## Share the paid external order contract

- Extract the strict order snapshot, address normalization and minor-unit
  reconciliation into Commerce. Preserve the exchange schema and error messages.
- Keep provider verification with the adapter and order admission, replay, stock
  booking and event creation in Core.

## Share customer contact and address contracts

- Move native Contact and Address inputs, normalization and bounded syntax
  validation into the transport-free Commerce crate. Preserve wire defaults,
  aliases and native validation errors.
- Keep account sessions, immutable order ownership, PII projection, geographic
  and payment eligibility and transactions in the original host.
- Add a Core-free Rust example, wire and hostile-field cases, and a package
  README. Native account, manual-order, CRM, isolation and checkout tests pass.

## Keep App presentation and agent answers connected

- Supply final answers with the same server-selected view references as the
  host. Untrusted record text cannot create an attached view or establish that
  a browser rendered it.
- Pair App-frame foreground and background colours. Negotiate the host theme
  and forward changes without reloading records or widening tool access.
- Verify both live Product Guide filters and editable chat handoff. A public
  request for private merchant notes returns neither records nor a private view.
- Record the exact eight-service post-deployment comparison and retain the
  separate open task for automatic admission before promotion.

## Discover App filters through the shared component contract

- Import Apps 0.29.1 with model 0.14.0. Generic list tools describe actual
  indexed fields, scalar types, labels and choices for MCP, SDK and agents.
- Preserve authored schemas, package digests and storage admission. No database
  index, table or permission is added by tool discovery.
- Verify the public and merchant read limit through the same native owner,
  excluding private notes from public tools and results. Update the Product
  Guide example with separate collection names and an SDK discovery example.
- Point current Studio, storefront and contributor entry links at the Veyndo
  organisation through the shared brand definition.

## Preserve interactive results at the agent read limit

- Finish bounded agent reads with their collected evidence and App views,
  reserving a tool-free answer after at most three read rounds.
- Mark admitted interactive App tools for model discovery and expose the
  remaining read rounds without expanding permissions or write authority.
- Test a continuously reading model through actual HTTP/PostgreSQL, retaining
  private table results and unchanged products alongside durable recovery tests.

## Current native stock in original Storyfront

- Refresh exact tenant and channel availability outside published design caches,
  reusing original sold-out controls and native variant admission.
- Include current stock in the HTML cache identity and coalesce bounded reads
  for one second. Core remains the stock and order authority.
- Validate public restock, embedded simulated order, return, empty bag after
  reload, native stock consumption, order Flow and manual invoice creation.
- Extend immutable release candidates to all seven build-backed components,
  preserving other artifacts, contract edges and reviewed schema inputs.


## Shared product contracts and hosted component versions

- Move the native Product snapshot and Tier DTO into the transport-free
  Commerce crate, preserving legacy wire fields and private rule fact redaction.
- Move Item and persisted Cart data into the same crate with explicit typed
  host contexts. Core retains session credentials and transaction admission.
- Pin the existing Checkout and Knowledge deployments to exact builds.
  Add a composition lock and checks for eight hosted artifacts, their source
  commits and migration inputs.
- Prepare immutable Core candidate manifests from successful builds, checking
  the accepted composition and unchanged peer artifacts and schema inputs.
- Generate the public component release catalog from verified public tags
  and the hosted composition lock.
- Verify Product Advisor creation, private records, two selected releases
  and restoration of its original design in a real local browser.

## Agent integration contracts

- Publish the typed Flow draft validation result from the shared operation
  registry in MCP, OpenAPI, TypeScript and WIT.
- Point the public B2B UCP capability at the current negotiation guide.

## Embedding model changes across workers

- Record a per-shop model revision so a worker on an older configuration
  cannot reset the current generation or publish a late result.
- Verify the rollout with PostgreSQL and Qdrant while two Core processes
  overlap. Product changes remain searchable during reindexing.

## Short waits for the independent Checkout

- Let a small number of requests wait briefly for a free relay slot. Keep
  the separate limits for Commerce callbacks and the safe retry response
  when admission refuses a request before it reaches Checkout.
- Release the cluster lease before handing the local relay slot to a
  queued request during normal operation.
- Allow a longer, configurable queue wait for confirmation and distinguish
  expired waits, full local queues and cluster quotas in instance diagnostics.

## Shared Automation rule library

- Link the released Automation rule source into Core. Keep native rule APIs,
  checkout, Flow ownership and policy checks on the existing paths.
- Verify the pinned crate, catalog and kernel source in the workspace checks.
- Block Automation image publication when its rule source differs from Core or
  the shared HTTP and MCP cases fail.

## Invoice and confirmation after payment

- Add a disabled Flow example that creates the order invoice before queuing the
  confirmation email. The independent Checkout test exercises that definition
  through capture, the app worker, the connector and a refund.

## App cards during Studio replies

- Show interactive private app cards during saved chat runs. Poll only for
  card references and use the current MCP permissions to read their data.
- Keep the card and its selected filter when the final answer arrives. A
  proposed change still requires the normal Studio review and approval.

## App cards during shopper replies

- Stream the app card after its authorized public read, while the assistant
  prepares the reply. Keep the same card and its filter when the text arrives.
- Keep the normal JSON response for existing clients and enforce the shop's
  inference limit throughout the stream.

## Private browser route to independent Checkout

- Let enabled test shops use the independent Checkout service through the
  existing shop origin. Keep the service address and buyer grants on the server.
- Bound relay concurrency separately so Commerce callbacks can finish while
  browsers wait for confirmation.

## PayPal Sandbox through independent Checkout

- Let enabled test shops route new PayPal Sandbox purchases through Checkout
  and reuse the native payment attempt, reconciliation and refund paths.
- Verify the payment account environment inside the Commerce transaction and
  exercise lost-response recovery and refunds with local provider fixtures.

## App-owned MCP views in conversations

- Carry a verified app filter into the next editable message in Studio and the
  storefront. The user decides when to send it.
- Let shoppers select a variant from an app-linked product, review the native
  cart quote, and explicitly add it. Surface a stored catalogue proposal beside
  the merchant's app results for explicit approval.
- Let installed apps attach read-only tables and cards to merchant and shopper
  responses. The same resource works through MCP Apps discovery and reads.
- Filter those results in either conversation using choices declared by the
  installed app. Keep the original product and other filters in each follow-up.
- Keep resource reads and pagination scoped to the active app revision and
  current actor. Provide a Product Guide package with public and private views.

## Assistant answer formatting

- Render tables, lists and emphasis in the storefront assistant and Studio.
  Product links and checkout actions remain in their native controls.
- Document the one-page PayPal checkout and the separate SDK reference.

## Orders and shipping in agentic workspaces

- Show current shipping policy alongside native order work in Studio and
  provide a read-only example for independent Commerce and Knowledge hosts.
- Compare shortlisted catalog products in the storefront assistant and open
  their native product pages for variant selection and purchase.

## Commerce host ports for Checkout

- Core supplies scoped quote, simulated confirmation and receipt operations for
  an independent Checkout client. Native and embedded purchases share the
  same Commerce transaction.
- Split preparation, lock and replay admission, pricing, and commit into Rust
  stages. Receipt recovery reads the original purchase without a cart token.

## Native and embedded checkout compatibility, 9 November 2026

- Verify equivalent native and transferred carts in one shop. Both reject
  a changed total and replay the original order with one stock decrement
  and one order event per purchase.
- Record simulated public purchases, cart clearance and the shared payment
  and recovery contract in the component handbook.

## Shared Flow draft validation

- Check the same draft in Studio, over HTTP or from an MCP client before saving.
  The check uses current shop rights, dependencies and revisions. A dedicated
  endpoint and MCP tool keep validation safe if a client reaches an older Core.

## App worker queue diagnostics, 9 November 2026

- Report due Flow and app delivery ages in private worker logs. The read uses
  existing database indexes and leaves checkout independent.

## App worker handoff, 8 November 2026

- Allow Core to hand Flow execution, app scheduling and app deliveries to a
  separate worker while it continues to accept orders and record events.
- On shutdown, app tasks stop taking new work and get up to 15 seconds to
  finish current operations. Durable job state supports restart and rollback.

## Portable Flow directives, 8 November 2026

- Resolve validated Flow steps as typed Rust directives for conditions,
  actions, delays and stops. Core uses the same targets to validate and run
  the graph, and borrows them when continuing from a saved cursor.
- Test a delayed order Flow across a separate app worker restart while the
  HTTP shop continues to serve traffic and replays the original order.

## Flow job storage, 8 November 2026

- Claim a ready Flow and load its checkpoint together. Scope progress,
  deferral and completion to that execution attempt.
- Return a deferred job to the queue without also attempting to finish it.
  Retain saved step receipts and current permission checks on resume.

## Embedded checkout recovery, 8 November 2026

- Reopen the exact Veyndo order from its embedded checkout receipt. A resumed
  order stays bound to its cart and preserves the regular storefront cart.
- Recover a hosted checkout even if its window closes before sending the order
  notification. An explicit reopen uses the original order or transfers the same
  open cart with a fresh ticket.


## Service workspace composition, 6 November 2026

- Released SDK 0.3.0 with separately authenticated service discovery, trusted read
  view bindings and a bounded versioned agent layout contract.
- Native reviewed Products/Orders/Customers OpenUI workspaces consume the same
  layout admission. Current domain/PII/criteria and intake rights remain enforced.
- Context and discovery changes cancel reads and discard late results; failed
  services retain explicit availability without disabling healthy independent views.
- Added executable two-service example, hostile-input/race/wire tests and updated
  the component plan to prioritize cross-service delivery, checkout and knowledge.


## Independent App job supervision, 6 November 2026

Apps 0.29.0 / Data service 0.5.0 supplies bounded job history/detail and approved
cancel/retry/resolve/archive through HTTP, MCP and the unchanged SDK, without Core.
Native Veyndo uses the same current-package/current-rights result redaction and
queued-event selector. The explicit schema-5 nonowner profile cannot enqueue or
forge worker input/results. Personal live authority, exact approval, original
leases/CAS and atomic events remain enforced. Actual worker execution, producer
provisioning and callback evidence retain their separate owners.
[Setup and SDK](docs/app-job-supervision-service.md),
[acceptance](docs/evidence/app-job-supervision-component-2026-11-06.md).

## Documentation delivery timeout, 6 November 2026

The GitHub Pages deployment action now waits up to twenty minutes for file
synchronization, inside a bounded twenty-five-minute job. Two observed deployments
were canceled by its default ten-minute action timeout while still reporting
`syncing_files` without a provider error. Build/link checks and deployment
permissions are unchanged.

## Independent App package installation, 6 November 2026

Apps 0.28.0 / Data service 0.4.0 lets developers review and install a private data
App, configure its encrypted settings and use its records without Core, through
HTTP, MCP and the existing SDK. It uses the complete shared compiler, original
atomic installer and extracted native model installer. The explicit schema-4
profile adds immutable versions and protected usage accounting in fixed shared
tables. Current personal live administrator authority, exact digest/permission/
revision approval and original per-App row/byte budgets remain enforced.
Native Veyndo delegates model installation with its actual compatibility policy
on the original transaction. Native resource resolvers, jobs, restore and release
hosting remain open. [Setup and example](docs/app-package-installation-service.md),
[acceptance](docs/evidence/app-package-installer-component-2026-11-06.md).

## Independent encrypted App settings, 6 November 2026

Apps 0.27.0 / Data service 0.3.0 adds an explicitly enabled settings profile.
HTTP, MCP and the existing JavaScript SDK use the same declared partial-update,
encrypted CAS/package binding and secret-safe projection as native Veyndo. The
fixed identity owner must confirm a personal live administrator with current
apps.read, apps.manage and team.manage; machine keys and delegated agents cannot
supply these claims. A separate operator encryption key and explicit schema-3
migration grant only settings storage. Native package installation, private
stage restrictions and current verified administrator admission retain their
owners. [Setup and example](docs/app-settings-service.md).


## Managed App Data writes, 6 November 2026

Apps 0.26.0 / Data service 0.2.0 adds explicit portable record writes and retained
history to the independent host. Current merchant/action rights, confirmation,
package digest, record CAS, typed fields, states, immutable identity and minimized
atomic outbox share one transaction. The deliberate schema-2 upgrade grants only
managed changes; package/model/schema mutation and native policy fallbacks remain
unavailable. Veyndo consumes the same original lifecycle/history hooks with its
full native admission. [Guide](docs/app-data-writes.md),
[acceptance](docs/evidence/app-data-managed-writes-component-2026-11-06.md).

## Independent App Data reader, 6 November 2026

Apps 0.25.1 adds a standalone read-only Rust HTTP/OpenAPI/MCP host with existing
SDK/Fetch examples, fixed reader schema and current merchant/action admission.
One restricted PostgreSQL login and signed forced RLS isolate shops; the serving
process has neither schema-install nor data-write authority. Veyndo shares actual
page/filter preparation, declared-field projection and original role-bound scope
tickets with this component. Existing runtime introspection moves to the same
feature-scoped authority library. Core retains task context, pools, provisioning
and complete installer/privacy/write policies. [Guide](docs/app-data-service.md),
[acceptance](docs/evidence/app-data-reader-component-2026-11-06.md).

## Independent App Runtime service, 6 November 2026

Apps 0.24.0 adds a standalone Rust HTTP/OpenAPI/stateless MCP server over the
existing bounded WIT engine. Typed synthetic input and explicit no-effect results,
fixed fresh OAuth introspection, source/input fingerprints and disconnect-safe
global/tenant/subject limits keep the operation independently usable. Fetch and
the existing SDK use the same operation without Core or PostgreSQL. Model 0.13.0
exposes original frozen-value bounds while preserving full native contextual
validation. Independent process tests, non-root container and affected native
flows retain distinct evidence. [Guide](docs/app-runtime-service.md),
[acceptance](docs/evidence/app-runtime-service-component-2026-11-06.md).

## Schema recovery component, 6 November 2026

Apps 0.23.0 extracts actual bounded field migration and recovery capture into the
independent storage crate. Required native field/language validation stays on the
original installer transaction; tenant/package fences and final reference admission
remain attached. Original old-field projection, row/byte limits and atomic event
are retained. Exhausted record revisions return a conflict after validation.
Independent PostgreSQL and native API regressions cover scoped snapshots, rollback,
limits, disabled languages and exhausted revisions.
[Evidence](docs/evidence/app-schema-recovery-component-2026-11-06.md).

## Package state component, 6 November 2026

Apps 0.22.0 owns original activation/deactivation ordering, lifecycle fences,
active-dependant query and revision CAS. Required native hooks keep actual current
configuration/actor/trust/commerce/lifecycle and connected frontend admission.
Data, version, credential and job lifecycles remain separate; original error and
same-state revision semantics remain. Real PostgreSQL tests exercise both orders
of shared install/deactivation contention, writer exclusion, host denial, CAS,
rollback and revision exhaustion. [Evidence](docs/evidence/app-activation-component-2026-11-06.md).

## App record history component, 6 November 2026

Apps 0.21.0 owns original immutable record capture, retained historical read
scopes/actor/source, bounded listing and restore orchestration. Required host
current rights and actual normal writer preserve entity/field projection, review,
package/reference/lifecycle/CAS and atomic history/outbox. Restoration creates a
new revision; original 20-revision/16 MiB scoped retention remains. Independent
PostgreSQL checks exercise actual retention, stale/denied/concurrent restores and
history/audit failure rollback. [Evidence](docs/evidence/app-record-history-component-2026-11-06.md).

## Private Studio draft component, 6 November 2026

Apps 0.20.0 owns the original mutable private autosave/list/delete workflow.
Strict shared Manifest decoding and raw submitted fields, 64 KiB budget, actor
advisory/row CAS fences, 20-draft quota and mandatory same-connection environment
ownership remain connected. Core retains current actor/developer/signed-scope
admission and caller commit/rollback. Drafts do not install, publish or alter
immutable versions. Independent PostgreSQL regressions cover actor/tenant scope,
concurrent create/update/quota, rollback/reconnect and byte/revision boundaries.
[Evidence](docs/evidence/app-private-drafts-component-2026-11-06.md).

## Agentic service UI and checkout architecture, 6 November 2026

Recorded the checked operation/view/SDK foundations and missing output semantics,
cross-service UI host and common generation contracts. Added a component-wide UI
coverage matrix, standalone/embedded/agent-host delivery and planned OpenUI/A2UI/
MCP Apps adapters. Checkout is an explicit independent Rust service/API/MCP/SDK/UI
target with one transactional commerce commit owner and full standalone/native/
Storyfront return/cart/refund acceptance. These are designs and open implementation
tasks. [UI direction](docs/agentic-component-ui.md), [Checkout](docs/checkout-component.md).

## App Studio version component, 6 November 2026

Apps 0.19.0 owns immutable development snapshots and original serialized-byte
digests, bounded active/archive history, recoverable project archival and the
actual row-locked private-stage workflow. Required native environment/compiler/
current-actor/installer admission retains the original transaction and authority.
Installed packages/data remain independent of Studio archival; failures roll back
install and stage state together. Independent PostgreSQL cases cover concurrency,
immutable archived versions and admission/install/state failures. [Evidence](docs/evidence/app-studio-versions-component-2026-11-06.md).

## Encrypted app configuration component, 6 November 2026

Apps 0.18.0 owns existing encrypted settings/transport metadata, internal resolution
and rotation through mandatory host crypto. Native keys, current administrator
admission, consent, declared kinds, sandbox exclusion and safe projection retain
their owners. Original AEAD binding, scoped locks, CAS/current-package checks,
webhook read fencing and atomic outbox are shared. Exhausted revisions reject
instead of overflowing. Independent PostgreSQL and executable ephemeral-key example
cover real AEAD, concurrency and rollback. [Evidence](docs/evidence/app-encrypted-configuration-component-2026-11-06.md).

## Durable app job workflows, 6 November 2026

Apps 0.17.0 owns bounded scoped job history/detail and the original merchant
cancel/retry/resolve/archive transaction. Core reuses that implementation through
a mandatory current-action/right/input retry hook; identity/package admission and
response redaction remain native. CAS, explicit outcome review, cancellation leases,
retry actor/package reset and atomic outbox preserve their original behavior.
Independent PostgreSQL cases cover concurrency, foreign cursors and rollback; a
standalone example runs then rolls back. [Evidence](docs/evidence/app-job-workflows-component-2026-11-06.md).

## Complete standard app compiler, 6 November 2026

Apps 0.16.0/model 0.12.0 owns all 19 standard validation stages in their original
native order. Core calls that same full compiler with mandatory original native
policies; whole-domain before/after host callbacks and unused serving wrappers are
removed. Native errors, verified policy owners, current identity/consent, source
preparation, locks and effects remain attached. The independent example compiles
all 34 native packages; regressions cover every domain, first-error/callback order
and denied policies. APP-01 is complete; independent identity/service work remains.
[Implementation and acceptance](docs/evidence/app-complete-compiler-component-2026-11-06.md).


## Complete portable app package contracts, 6 November 2026

Apps 0.15.0/model 0.11.0 shares the complete strict Manifest, original package
fingerprint/signing message, passive artwork and payment-provider grammar plus
publisher/dependency graph rules. Core aliases that exact wire model; native
operator Ed25519 verification, reserved namespaces/service pins, current identity,
scoped locks and actual financial effects remain attached. Thirty-four complete
package fixtures retain their fingerprints; the standalone example checks actual
Ed25519 with synthetic keys and rejection of tampering/revocation.
[Implementation and acceptance](docs/evidence/app-complete-package-component-2026-11-06.md).


## Shared native app lifecycle compiler, 6 November 2026

Apps 0.14.0/model 0.10.0 shares exact native order/quote graph and accepted snapshot
contracts, bounded compilation, locale/fact narrowing and label-only projection.
Native adapters retain complete package digests, base-domain validation, current
identity/permissions, locks and the direct verified final transition check. Existing
orders and RFQs keep their accepted policy across upgrades and selected release.
An independent Rust example compiles both graphs without Core or PostgreSQL.
[Implementation and acceptance](docs/evidence/app-native-lifecycle-component-2026-11-06.md).


## Shared executable app business contracts, 6 November 2026

Apps 0.13.0/model 0.9.0 shares configuration/library/argument and typed-hook/frozen
business contracts. Runtime 0.2.0 consumes those pure types for the same WIT
projection, actual guest comparison and bounded contribution execution used by
native installation and checkout. Canonical host policies, compiler order,
source/current-package/library fences and release remain attached. Independent
preflight validates and executes seven configuration and five commerce cases.
[Implementation and acceptance](docs/evidence/app-business-contracts-2026-11-06.md).

## Independent app Wasm and WIT runtime, 5 November 2026

Apps 0.12.0 supplies `veyndo-app-runtime` 0.1.0 with the actual bounded executor,
required resource admission and explicit namespace configuration. Native adapters
keep the direct verified resource predicate, original preparation/cache, current
package authority, snapshots and checkout/release consumers. Independent guest and
quote examples, SDK/WIT byte parity and native composition checks cover the move.
[Implementation and acceptance](docs/evidence/app-wasm-runtime-component-2026-11-05.md).

## Shared native app editors and behavior, 5 November 2026

Apps 0.11.0/model 0.8.0 shares strict localized view/control/geometry types,
context bindings, bounded UI behavior and static type checks. The Core adapter
uses the same compiler with existing field policies and the direct verified
public-read predicate. Rendering, execution, current grants, data and release
retain their existing owners. Independent Rust editor example and rejection
cases accompany unchanged native package digests.
[Implementation and acceptance](docs/evidence/app-native-views-component-2026-11-05.md).

## Shared app placement and route contracts, 5 November 2026

Apps 0.10.0/model 0.7.0 shares strict Surface/ApiRoute wire types and the original
placement/action/path/scope/method grammar through required native-view, known-team-
scope and read-only effect policies. Native current grants, pinned UI/dispatch and
complete view compilation retain their owners. Error pointers and legacy package
serialization remain unchanged; native regressions check forged readOnly metadata.
[Implementation and acceptance](docs/evidence/app-surface-contracts-2026-11-05.md).

## Shared object and intelligence graph contracts, 5 November 2026

Apps 0.9.0/model 0.6.0 shares private native object-binding declarations, strict
AI tool/entity metadata and bounded namespaced graph mapping/projection. Native
package, app-list and native-object consumers reuse those rules. Current actor/PII
rights, immutable references, MCP/agent admission, scoped SQL and verified release
retain their original owners; no duplicate graph or commerce store is introduced.
[Implementation and acceptance](docs/evidence/app-object-graph-contracts-2026-11-05.md).

## Shared app event and trigger contracts, 5 November 2026

Apps 0.8.0/model 0.5.0 shares strict event delivery/filter types, declared
subscription and privacy projections, clock-injected UTC schedule parsing and
private webhook declarations. Native consumers reuse these rules; current
package authority, pinned network egress, signatures, leased processing/replay
and transactional ticks remain connected. Independent model CI now uses its own
lockfile and rejects tracked build artifacts.
[Implementation and acceptance](docs/evidence/app-event-contracts-2026-11-05.md).

## Shared app settings and schema evolution, 5 November 2026

Apps 0.7.0/model 0.4.0 extracts strict setting declarations, bounded updates and
secret-safe projections plus explicit schema evolution planning and exact
conversions. Native settings and upgrade review/install reuse those same rules;
current authority, encrypted storage, recovery snapshots and actual checked
transactional writes retain their original owners. Existing shared tables remain
unchanged. [Implementation and acceptance](docs/evidence/app-evolution-settings-2026-11-05.md).

## Shared common app package compiler, 5 November 2026

Apps 0.6.0/model 0.3.0 shares the original common package limits, capabilities,
models/configuration, action schema/privacy/Flow/job/payment/asset contracts,
strict legacy Slot wire type and event names. Required native domain validators
and scope/reference/Wasm-kind policies remain attached in their original order.
Independent model and integrated native/Marketplace/local payment-provider tests
pass; the native package unit case now validates all 34 bundles, and their
fingerprints remain unchanged. Component CI removes the
redundant model-lib command while --tests retains unit and integration coverage.
[Evidence and remaining host boundary](docs/evidence/app-package-compiler-2026-11-05.md).

## Restored component documentation and hosting source links, 5 November 2026

Northflank now links exactly the three authorized organization repositories.
Existing Core build, Experience and Payments source mappings use their transferred
addresses. The tested organization-aware website proxy is deployed; current
component docs, their actual assets and streamed video ranges work on veyndo.ai.
[Acceptance and remaining rollout scope](docs/evidence/component-hosting-2026-11-05.md).

## Shared atomic app installation, 5 November 2026

Apps 0.5.0 extracts the existing installer behind required native host hooks.
Tenant/package locks, quota, immutable versions and package/version/outbox writes
now use one component implementation. Native compiler/trust, commerce admission,
checked schema migration, models, defaults and schedules remain attached to the
same transaction. Independent rollback/concurrency and native Studio, preview,
release, schema, distribution and composed Marketplace fixtures pass.
[Evidence](docs/evidence/app-installation-component-2026-11-05.md).

## Shared app authority and package fence, 5 November 2026

Apps 0.4.0 shares Action DTOs, current-authority admission, compound permissions,
callback scope mappings and key-scope consent planning. Native authentication,
verified callback policy, credential issuance/revocation and package trust retain
their owners. Canonical fingerprinting and the original scoped active-package
lock/read now live in the component; typed digest comparison remains native.
Independent model/PostgreSQL and integrated consent/callback/surface/job tests
pass; all 34 public package fingerprints are unchanged. The slow-service fixture
now uses explicit release coordination instead of a timing assumption.
[Evidence and remaining host work](docs/evidence/app-admission-component-2026-11-05.md).

## Independent app model contracts, 5 November 2026

Apps 0.3.0 introduces the pure `veyndo-app-model` crate. Core now reuses its exact
entity/field types, declaration grammar, bounded action schemas, typed field and
language validation, publication declarations and record workflows. Required host
policy ports retain native money/content/relation checks and the verified reference
guard; native errors preserve their kind and escaped JSON pointer. Fourteen
independent model tests, 74 native app units and affected integrated suites pass.
All 34 existing public app package fingerprints are unchanged.
[Evidence and remaining standalone authority](docs/evidence/app-model-component-2026-11-05.md).

## Shared app record operations, 5 November 2026

Apps 0.2.0 extracts record CAS, exact import replay, write/event sequencing and
bounded page/filter/publication queries. Core uses that shared owner through
native lifecycle/history hooks without splitting its transaction or bypassing
current package, model, reference and language admission. Publication field names
and channel values are bound parameters. Independent PostgreSQL and native
storage/jobs/schema/extensions/isolation/visual-workspace/marketplace fixtures
pass. The visual workspace test now expects unsafe local reference URLs to fail
before model invocation, matching the existing server protection.
[Evidence and remaining host extraction](docs/evidence/app-record-operations-2026-11-05.md).

## Shared app persistence component, 5 November 2026

Extracted the native app record and job SQL to `veyndo/apps` as the independently
buildable Rust package `veyndo-app-storage`. Core now uses its exact pinned source
in the original scoped transactions. Current rights, package checks, record CAS,
validation, history and signed database scope retain their owners. Standalone
PostgreSQL tests and native storage, job, isolation and marketplace fixtures pass,
including atomic outbox failure, concurrent replay, expired leases and native
order/stock/Flow/document effects. MKT-03a is checked; a standalone authenticated
app host and its production schema/restore acceptance remain open.
[Evidence](docs/evidence/app-storage-component-2026-11-05.md).

## Versioned component host API, 5 November 2026

SDK 0.2.0 adds generated host input DTOs and a server client for record, channel,
paid-order and durable-job exchanges. Marketplace HTTP/MCP now expose record
actions and synchronization through an explicit native idempotency key. Fixed
per-tenant host paths support independent commerce hosts. The native job callback
reuses current compound permissions, package admission and the original queue
and outbox. Independent and actual PostgreSQL fixtures cover replay, conflict,
revocation, isolation and the existing order/stock/document effects.
[Contract and evidence](docs/evidence/marketplace-host-2026-11-05.md).

## Independent Marketplace component, 5 November 2026

Extracted the original provider, Studio and test history into `veyndo/marketplaces`.
The gateway builds without Core source, shares authorized HTTP/MCP dispatch and
supplies a tested JavaScript SDK example. Veyndo consumes an exact source snapshot
with drift and owner checks. Cargo enforces that the provider package cannot import
Core or SQL storage. Standalone tests and the native PostgreSQL fixture verify
listing synchronization, paid order replay, stock, documents and Flow effects.
[Ownership and evidence](docs/evidence/marketplace-component-2026-11-05.md).

## AI Commerce Components foundation, 5 November 2026

Moved the complete product to `veyndo/veyndo` and the private Experience and
Shopware Payments repositories into the same organization without changing their
visibility. Added the [complete extraction task list](docs/commerce-components.md),
including transactional commerce domains, marketplaces, additional channels,
standalone API/MCP/SDK use and assembled-product acceptance. The independent
[JavaScript/TypeScript SDK](https://github.com/veyndo/sdk) exports the current
native input contracts, guest bridge and bounded HTTP/stateless MCP client.
Wire/type tests and Node 22/24 CI pass. Component extraction remains in progress.

## Clear Canvas editing context, 5 November 2026

Shop design distinguishes page design from product and category data. Native data
views keep their own save and return controls; unrelated page tools stay hidden.
Embedded product navigation responds to available space. Shop properties can be
resized with the same control as App Studio. Selected element fields appear first
and reset their scroll position when selection changes. Read-only media controls
respect catalogue write access. Designer colors follow the active Studio theme. [Illustrated workflow](docs/visual-workspace-canvas.md) and
[public acceptance](docs/evidence/canvas-editing-2026-11-05.md).

## Clear payment activation diagnostics, 4 November 2026

The shared payment history and command feedback now explain missing provider
activation in all four Studio languages. Core forwards only exact public
diagnostic codes; provider text stays private and financial state is unchanged.
Targeted actual Core/private/PostgreSQL and responsive component checks cover
missing grants, zero capture, foreign-shop denial and the existing saved-method
lifecycle. [Provider diagnostics](docs/payment-provider-api.md#safe-operational-diagnostics).

## Native PayPal SDK and invoice follow-up, 4 November 2026

The native direct SDK purchase completed with automatic return, basket zero after
reload and exact partial/full refunds. Private invoice disclosures, checkout risk
correlation, safe provider rejection handling and consumer wallet save fields
were completed. Targeted local invoice PDFs, Email Delivery/Flow, recovery, vault
reuse/revocation and restricted access tests pass. The actual hosted save attempt
identified a missing PayPal app feature; provider vault and invoice acceptance
remain tracked separately. [Current evidence](docs/shopware-payments-acceptance.md).

## Actual PayPal Sandbox browser acceptance, 4 November 2026

Native and original Storyfront purchases now have actual PayPal Sandbox capture,
return, empty-basket and partial/full-refund evidence. Studio shows provider
transactions and capture fees. The private 1.6.4 runtime, migrations and restricted
access are deployed. [Observed journeys and screenshots](docs/shopware-payments-acceptance.md#actual-paypal-sandbox-purchases-and-refunds-4-november-2026).

## Provider return navigation, 4 November 2026

Provider-added fragment fields no longer become part of the payment attempt ID.
The return view selects only a bounded reference with an existing local cart token
and asks the server to reconcile. Provider token/payer/return flags never prove
payment. Merchant summaries show no remaining authorization for an expired or
uncompleted payment.

## Stable embedded payment loading and account selection, 4 November 2026

The provider document stays visible while loading and receives repeated scoped
handshakes until ready. A loading failure offers the existing approved provider
approval link without creating another order. Saved channel payment environments
are selected on opening the account panel. Status and disconnect commands can
update only the matching active account and environment; an explicit approved
start is required to replace that configuration.

## Private app package import, 4 November 2026

The Apps library now imports bounded JSON manifests through the existing server
review and consent flow. Upgrades show version, digest, permissions and migration
readiness. Current app management rights apply, and changing a manifest invalidates
previous approval. No provider credentials or private service source are bundled.

## Saved customer payment methods, 3 November 2026

Explicit unchecked consent, account-bound reuse and customer revocation now share
the native checkout, HTTP/MCP registry and durable payment worker. Provider tokens
remain authenticated and encrypted in the private Rust service. Fixed shared
storage, current sessions, immutable account/environment/consent, redacted UI and
minimized Flow events preserve existing boundaries. Local actual-service tests
cover second purchase, guest/foreign denial, idempotent revocation, delayed
confirmation and restart without duplicate capture. Hosted rollout and actual
provider acceptance remain pending; automatic recurring debits remain separate.
See [saved payment methods](docs/payments.md#saved-payment-methods).

## Invoice PDFs and email, 3 November 2026

Validated invoice instructions now freeze in native invoice PDFs and emit one
scoped availability event without marking an invoice paid. Email Delivery 1.3.0
adds editable localized recipient templates, an explicit automatic-send opt-in,
HTTP/MCP actions and existing graphical Flow integration. App consent and current
compound rights guard disclosure; Flow definitions omit bank data. Actual local
Rust/Core/PostgreSQL acceptance covers pending conflicts, immutable PDF content,
one encrypted automatic mail, Flow mail, recovery and exact refunds. Hosted rollout
and external account acceptance remain separate.

## Invoice checkout 1.5.0, 3 November 2026

Feature branch: deferred private invoice-source creation, immutable recipient instructions, durable pending review, stable native references, same-key and verified-webhook recovery, and conservative cancellation. Typed customer/compound merchant HTTP/MCP reads and a four-language responsive checkout display reuse the existing payment ledger and worker. Local Rust/Core/PostgreSQL and 17-method simulation acceptance; hosted migration/rollout and external account tests remain separate. See [the invoice guide](docs/payments.md#invoice-payment-and-recipient-details).

## Payment transaction details, 3 November 2026

- Added owned read-only provider transactions and exact fees/net amounts with contract 1.4.0.
- Shared order/payment disclosure, current `payments.read`, HTTP/MCP and durable payment-only history.
- Excluded full order/customer/card/bank data, retained frozen identities and native snapshot consistency.
- Restored exact refund entry for historical orders without the new capture summary.
- Local Rust/Core/PG, 17-method simulation and targeted UI checks; external provider tests deferred.

## 3 November 2026: partial and multiple payment capture

- Original invoices now retain distinct confirmed capture balances, optional
  final capture, per-capture refunds and safe void of the unused authorization.
- Shop/channel capture timing uses the existing revisioned settings. Orders and
  payment management share exact amount input, balance displays and observed jobs.
- HTTP, MCP, app/Flow commands and generated TS/OpenAPI/WIT input contracts share
  the same admission. Pending captures reserve balance; verified recovery binds
  the original job after a lost response. Customer commands cannot choose amounts.
- Shopware Payments contract 1.3.0 preserves historical adapter versions. Local
  native and adversarial provider checks pass; external account tests are deferred.
- The generated Rust/Lean conformance dispatcher is split by existing policy
  domains to preserve source size limits as capture budget proofs are added.

## 3 November 2026: external payment refund reconciliation

- Provider-observed completed refunds now update the original native payment and
  order through existing receipt admission. Duplicate callbacks, changed receipt
  amounts, unknown native jobs and failed holds cannot double-count refunded money.
- This is implemented and tested with native services and local provider fixtures.
  External provider account acceptance and full Shopware feature parity remain open.

## 3 November 2026: persistent contextual assistant

- Ask Veyndo is a scoped right sidebar across Studio, with one shared conversation,
  compact source tools and preserved native editor drafts when collapsed.
- Current view and selected entity/app accompany each turn. Versioned planner v5
  can suggest registered native destinations with explicit opening and current
  permission/tenant-reference validation.
- OpenUI presents typed native working-view compositions. Native directories,
  record editors, catalogue review, approval and publication keep their owners.
- Follow-up public acceptance found a product answer carrying an order view. A
  single explicit view discriminator and native navigation/view consistency now
  reject that mismatch; saved mismatched views cannot open from the client.
- Targeted UI, actual HTTP/provider and invalid-target tests accompany the change;
  the daily full-suite schedule remains unchanged.


## 3 November 2026: configurable merchant reports

- Share native reports between Shop today and each personal workspace area, with period, grouping, currency, timezone and channel filters.
- Add and arrange charts, tables and purchase-journey cards; save private revisioned preferences and export authorized aggregates as CSV.
- Aggregate exact native order money and refund totals, rank products and channels, and reuse current consent eligible traffic and conversion observations.
- Expose the same bounded Rust operation through HTTP and MCP with current rights, tenant isolation, stale response fences and four interface languages.
- Accept the public native simulated EUR 169.00 purchase against its reports, saved independent views, actual CSV export and private stage separation.

## 3 November 2026: native 3D product models and variant materials

- Upload bounded self-contained GLB 2 assets through native product media; preview inactive products through current merchant permissions.
- Bind product SKUs to separate geometry or actual embedded material variants; rotate and zoom in the standard storefront gallery.
- Preserve native revisions, multilingual metadata, parent asset ownership, tenant/channel admission, history and selected sandbox publication.
- Keep GLB files out of image-only catalogue, POS, cart and order thumbnails; load the self-hosted viewer only on demand.

## 3 November 2026: consistent Studio actions and account setup

- Keep component button styling independent of lazy stylesheet order; restore visible list filters and controls through a low-specificity Studio reset.
- Promote Shop creation and New app to clear primary actions; group account and security controls, suggest editable shop identifiers and preserve native validation and error recovery.
- Default invitations to the active Viewer role after asynchronous loading; require an explicit selection if it is unavailable.
- Reuse the same integration-key manager from Team and Developer, including current grants, expiry, agent budgets and confirmed revocation.

## 3 November 2026: reliable native editing from the Canvas

- Make Canvas editing visible above each preview, with blue actions and an unscaled view picker shared by Shop design and App Studio. Preserve native callbacks and disabled admission.
- Load catalogue base and responsive styles with the reusable product and category editors, so direct Shop design entry works before opening the catalogue.
- Give the shared Canvas commerce wrapper its own stylesheet instead of depending on App Studio navigation history.
- Keep the compact product section selector authoritative on narrow screens when lazy catalogue styles load later; preserve native revisions, permissions and private save behavior.

## 3 November 2026: hosted payment setup and public Storyfront acceptance

- Allow shop and channel settings up to 1 MiB so the full 17-method payment catalogue can be saved. Preserve the 64 KiB default for other routes and return a structured JSON error for oversized settings.
- Provision the private Rust payment service in simulation with a separate database and restricted non-owner runtime login.
- Accept the actual public original Storyfront card purchase, nested provider form, confirmed EUR 59.90 payment, return, empty original bag after reload, one-cent partial refund and exact remainder through native Studio; publish observed evidence and screenshots.

## 2 November 2026: current films, gallery and status

Refresh the four English silent product films with actual 2 November Studio captures, shared Canvas and current Shop knowledge/App Studio. Publish captions, editable sources and encoding metadata. Replace two incomplete loading-state screenshots, align status and app-system documentation, and separate archived films from the current gallery. The actual homepage and bilingual Team hub use the same source media.

## 2 November 2026 · Current interface media

- Refresh the feature guide and shared workspace guides with actual current Studio, storefront, app, knowledge, settings, permissions, register and operator screenshots.
- Replace twelve earlier GIF embeddings with ten current edited UI sequences and two accurate still views; publish their static frames and capture manifest.
- Preserve exact historical worked examples as dated source links and update image captions, media indexes and current status together.

## 2 November 2026 · Repository entry

- Present the platform as Veyndo Commerce with direct shop, film, app tutorial and documentation links.
- Use the current product films in the first tour and a shallow clone for that introductory path.
- Align contribution guidance with targeted checks and the daily full verification workflow; route questions to Discussions.

## 2 November 2026 · Shared payment service

- Replace the Shopware Payments placeholder with its 17-method versioned provider contract.
- Add an explicit hosted simulation environment to native account, API and MCP admission while retaining HTTPS and immutable financial bindings.
- Show configured environments and existing connections in the shared account panel without automation rights.
- Keep provider execution in its private Rust service; test concurrent methods, cancellation, refunds and restart recovery through the existing ledger.

## 2 November 2026 · Shared visual canvas

- Keep expanded coding-agent task exports inside the native right dock, including long schema tokens and phone layouts.

- Share bounded pan/zoom scene navigation across shop pages and app placements;
  reuse native renderers, product/category editors and existing undo/draft owners.
- Collapse palettes/properties around the preview, add direct duplicate/move/delete
  actions and preserve the visible drop boundary when dropping on canvas chrome.
- Keep the App Studio agent in a right dock with selected view/block/language,
  screenshot/URL evidence, coding-agent task export and candidate preview before adoption.
- Validate selected context before inference, use native vision transport and retain
  redacted reference provenance in immutable versions. Extend canonical MCP inputs
  and regenerate TS/WIT/OpenAPI contracts without adding a storage or execution owner.
- Connect element behavior to the existing graphical logic and Flow tools; retain
  current rights, private preview, version save and selected sandbox publication.

## 2 November 2026 · Merchant assistant layout

- Align welcome, source tools, working context and message input in one column
  shared with the contextual assistant drawer. Keep narrow and short views scrollable.
- Remove empty product sidebars and the duplicate CSV control. Retain direct file
  intake, scoped dialogs, current permissions and reviewed catalogue changes.
- Replace visible stock/visitor prompt instructions with concise EN/DE/FR/ES
  action labels; the native requests retain their full original boundaries.
- Add actual desktop, drawer and mobile screenshots to the workspace guide.

## 2 November 2026 · Payment form recovery

- Embedded payment forms expose loading, exact-origin/nonce readiness, a 20-second
  timeout and a presentation-only reload in EN/DE/FR/ES. Legacy providers keep
  their existing frame-load behavior. Readiness never authorizes payment.
- Explicitly approved loopback provider frames work only in `contract-fixture`;
  Sandbox and Live retain HTTPS and the operator origin allowlist.
- Document the private Shopware Payments connector's current acceptance and the
  remaining account, deployment, browser and original-feature parity work.


## Shared multilingual image captions (2 November 2026)

- Add one caption editor to product media, site-builder image/hero properties and
  native App Studio image controls. Keep accessibility alt text separate and render
  captions through the existing storefront/app/rich-content renderers.
- Add `merchant.media.caption` through canonical HTTP/MCP dispatch and generated
  input contracts. Central inference prepares a reviewable proposal; no model call
  saves or publishes content. Fence stale proposals after editor context changes.
- Preserve product/page history, enabled language validation, explicit empty values
  and selective sandbox publication. Decode bounded owned/public images, deny
  private-network image URLs and label context-only proposals explicitly.
- Document local provider-fixture, native storage and UI evidence alongside a
  concrete Canvas direction for the shop and app workspaces.

## Guided personal shop setup (2 November 2026, source and local acceptance)

- Add an optional welcome and six explicit review areas for basics, products,
  design, checkout, legal information and a test, with EN/DE/FR/ES controls.
- Save company details inline through existing native settings. Open existing
  catalogue, design, sandbox, legal and order tools; use the existing assistant
  with bounded current setup context.
- Save personal progress alongside the existing workspace with revision checks,
  row security and history. Detect changed setup progress in a second tab before
  merging, retain another tab's reviewed areas and recover by reloading; preserve
  unrelated fresh workspace layout. Pause/reopen through the sidebar and return
  through an active live shop banner.
- Document 17 targeted UI tests, four native model/context tests, real storage/API
  checks and an actual local browser save/progression/pause/reopen. Completion
  records review; public deployment and real provider/purchase acceptance remain
  separate.

## Native product preview in the design overview (30 October 2026)

- Compare a selected channel product alongside home/content pages. Share the native
  gallery and price/variant presentation, inherited home design and responsive preview.
- Read through the private editor scope and selected language. Discard late results
  after scope changes; retry failed reads without shopper sessions or cart writes.
- Keep purchase/app actions inactive in the preview and retain normal live behavior.
  Avoid displaying missing delivery bounds when no delivery choice is returned.
- Update the guide, status, checklist and local screenshots; hosted delivery remains
  separate from local component acceptance.

## Reloadable customer tests and hosted preview acceptance (30 October 2026)

- Saved customer tests retain the current result in the Studio URL after creation
  and selection. Reload opens that result without resetting edited inputs when
  the parent reads back the URL. Late responses from previous sandboxes stay fenced.
- Customer-test selectors in the lab and publication review share localized dates
  and short run IDs, making repeated briefs distinguishable.
- Document the hosted native release-preview purchase, return and empty basket
  from 30 October, with current public screenshots.

## Native shop preview in publication review (30 October 2026)

- Open the current native sandbox storefront beside a saved customer test, using its selected profile’s channel and language. Recheck report access and configuration freshness before loading.
- Switch between desktop and mobile widths, follow real product links, close/reload the preview and keep the normal selective-publication path. Discard pending previews after closing or switching profiles, reports or request scope.
- Keep saved API observations distinct from the current rendering. No historical screenshot, automated layout verdict or customer impersonation is implied. Update the guide, checklist and screenshots with actual native browser evidence.

## Proposal-linked customer tests and configuration freshness (30 October 2026, development)

- Open customer tests from an applied private agent proposal, retaining its channel and an actor-checked source revision/digest through the native worker. Changed or inaccessible sources stop subsequent actions.
- Compare the existing publishable configuration at test start, finish and result review. Show current, changed-during-run, stale and legacy-unverified evidence without treating test orders or inventory changes as configuration edits.
- Show saved private customer tests and configuration freshness beside native release diffs, with channel-preserving return to the test. Clear stale selections/results immediately across sandbox or actor scope changes and keep failed reads/navigation retryable.
- Extend native acceptance through selected publication of the tested proposal: retain orders/stock and unrelated changes, reject stale/replayed requests and revoked rights, and record exactly one release/event.
- Add the dedicated 13-area connected-commerce checklist, native source-admission/regression cases and generated operation contracts.
- Add a bounded home/content page overview using the shared shop renderer, inherited appearance and unsaved drafts. Returning to the current page retains dirty state, selection, undo and the agent prompt.
- Add the missing WebMCP first-product operation through the shared native cart command, preserving concurrent additions and cancellation. Retain ordinary shopping without browser support and suppress tools in private previews.

## Current product films and public screenshots (30 October 2026)

- Refresh four English, silent product films with current product editing, App Studio, contextual AI and saved customer scenario views. Provide captions, editable projects and source provenance.
- Update README and the film guide, show current screenshots and consolidate the recommendation release evidence in the status page.

## Ordered product recommendations and native storefront cards (30 October 2026)

- Retain selected product names, images and order across catalogue searches; add accessible movement/removal controls, cursor pagination, retry and the native 20-product selection limit.
- Use the selected enabled content language for merchant search/detail requests, and allow read-only searching with disabled write controls.
- Replace manual cross-selling ID links with existing product cards hydrated through the native detail owner, current cart identity, prices and channel/company admission. Bound reads to four concurrent requests and clear old-context results immediately.
- Document actual native save/reload, storefront links and deactivate/reactivate checks, plus desktop/mobile captures.

## Product specifications and safe property editing (30 October 2026)

- Group visible localized product details, shared technical properties and unit-labelled weight/dimensions, with an effective product-page preview and responsive row layout.
- Resolve specification language keys independently of plain product text and share native field-level fallback with the storefront. Retain explicit empty values and inherited fields.
- Create map rows explicitly and rename on blur without overwriting duplicate names. Enforce native byte/count limits before accepting a row, and retain existing native aggregate saves and stock omission.
- Update the product guide, module responsibilities and scoped native browser evidence.

## Product SEO editing and storefront metadata (30 October 2026)

- Add a translated single-language SEO workspace with multiline description, encoded product-path preview, automatic product-text defaults and per-field inheritance controls.
- Share regional/main-language SEO resolution with storefront URLs and metadata; preserve explicit blanks and clear stale tags when navigating between products.
- Explain invalid URL characters and native UTF-8 field limits before saving, retaining the existing native revisioned aggregate and untouched-stock omission.
- Validate 41 affected tests and an actual native save/reload/product-page journey, plus desktop and narrow-screen rendering.

## Product content editing and translation preservation (30 October 2026)

- Product basics and full content use a compact workspace with optional identifiers and shipping flags in one disclosure. All controls and guidance support EN/DE/FR/ES.
- The shared rich editor exposes Preview next to visual and Markdown modes, preserves unapplied source buffers and hides editing controls during preview.
- Own rich translations preserve displayed legacy content, resolve regional keys independently from plain text, and identify short-description starting points. Explicit empty rich content stays empty on the product page.
- Scoped tests and native browser/API checks cover preservation, read-only rendering, regional/fifth languages, stock-safe aggregate saving and desktop/mobile layout.

## Product category and channel assignments (30 October 2026)

- Replace flat category checkboxes with searchable translated paths, retained
  selections, selected-only filtering and bounded result batches. Keep hidden
  selections when searching; reuse the native aggregate save and stock-safe CAS.
- Separate sales channels from categories. Resolve their names through the actual
  enabled content locale/main-language fallback, and show inactive/private state
  and explicit per-channel catalogue exclusion. Preserve explicit empty selection.
- Allow read-only category searches while assignment mutations remain disabled.
  Keep current server-side admission, revision history, events and publication.

## Product gallery and variant usability (29 October 2026)

- Add gallery drag reordering with a visible destination, stable selection,
  translated position feedback and the existing keyboard/touch movement buttons.
  Retain multilingual metadata, current write access and revisioned product saves.
- Compact the upload area when images exist. Replace decorative text symbols with
  shared icons and make the first-image cover rule explicit.
- Show existing variants before the optional creation form; add loading and empty
  states, clearer option examples and separated number, price, stock and edit action.
  Preserve bounded generation, existing-combination detection and partial-failure retry.

## Product price and availability workflow (29 October 2026)

- Group selling price, tax rate and native tax-class selection together, followed
  by stock and delivery. Move comparison prices, purchasing quantities, reference
  units, currency prices and rule-based tiers into named expandable sections;
  existing configured values open immediately.
- Keep revisioned aggregate saves, current rights, stock omission and existing
  currency/price owners. Accept fractional cents-step input for the lowest
  30-day comparison price. Ship guidance in EN/DE/FR/ES.

## Daily full verification (29 October 2026)

- Run complete frontend, Rust, formal, differential, native database and coverage
  checks daily at 02:17 UTC or on manual dispatch, instead of repeating them for
  every PR update and main push. Preserve every full-run coverage floor.
- Keep the required `verify` check as short source/ownership/localization and
  governance checks on ordinary changes. Explicitly label quick results and
  reject partial scheduled/manual runs; never reuse stale coverage as current.
- Publish and validate documentation from main or manual dispatch without a
  duplicate PR build. Retain artifact-specific image smoke checks when publishing.

## Product editing workspace (29 October 2026)

- Reorganized product editing around a compact identity and save bar, one shared
  content-language selector and grouped product/app sections. Narrow screens use
  a compact section selector; keyboard navigation keeps manual activation.
- Aligned name and product number, removed nested review/attachment card styling,
  added a clear empty review state and moved history into the current editing panel.
- Creation defaults no longer mark an untouched draft as edited or overwrite input
  typed while shop settings load.
- Kept native revisions, stock-safe saves, inherited content, unsaved-edit guards
  and installed app permissions on the existing paths.

## Embedded app table controls — 29 October 2026

- Keep shared grid tools at the inline end when a native app omits search. The right-aligned column chooser then opens within its narrow table card instead of clipping its labels outside the embedded view. Data, permissions and saved layout contracts remain unchanged.

## Stage app review with strict database scope — 29 October 2026

- Check selected-stage ownership through the existing system metadata owner inside the rollback-only installation review. Preserve current app/developer rights, exact parent identity and exclusion of foreign or actor-private stages.
- Reproduce the public `Environment unavailable` failure with actual separate restricted logins. Cover first installation, existing-stage data, unchanged package/outbox state and denied contexts; repeat the same app-schema suite through transaction poolers.
- Isolate the app-generation provider fixture in its own disposable database so durable work intentionally retained by earlier suites cannot call its model. Preserve real worker execution, all protocol assertions and owned cleanup.

## Typed first-app field constraints — 29 October 2026

- Replace the open-ended field-validation object in guided new-app generation with typed native length, number and item constraints. Keep required flags and status choices in their existing fields; retain native rejection of malformed model output.
- Register immutable `app-brief@2`, preserving the previous prompt. Verify actual OpenAI/Ollama protocol requests, native draft validation and private upload/save through the existing registered app generation suite.

## Isolated recovery and Apple redirect correction — 29 October 2026

- Record actual PostgreSQL dump/restore, exact content comparison of 150 tables and a preserved original database. Recheck restored shops, apps, orders, tenant denial and strict signed-scope runtime connections.
- Exercise simulated provider capture/refund, actual local SMTP through the existing Rust connector and order Flow, native invoice and separate idempotent cancellation. Keep local wire fixtures, external settlement and hosted snapshot recovery distinct.
- Save the two current Veyndo domains and callback URLs in the existing Apple Service ID after explicit approval, retaining old domains. Both public entries now pass Apple redirect admission; authenticated account sign-in is not inferred.

## Actual WooCommerce migration and native rich content — 29 October 2026

- Preserve authored product HTML as a plain summary plus editable native rich document using the migration app’s existing bounded page parser. Reject executable/unsupported content; retain generic native validation and language ownership.
- Include source-owned rich product content in current-field reconciliation. Keep immutable prior imports and explicit changed-snapshot review.
- Add the disposable actual WooCommerce source recipe and record eight-area import, process interruption/recovery, stable replay, selected catalogue release and simulated browser purchase/return/empty basket.

## Contextual design and real reference acceptance — 29 October 2026

- Default the shop agent to the selected section while preserving an explicit whole-page choice until selection changes. Verify the same target in prepared coding-agent tasks.
- Preserve exact native content for style-only reference proposals instead of requiring model duplication. Register the app-owned immutable `site-design@1` prompt and its ordinary inference evidence; extend prompt governance to app-owned manifests.
- Record actual shop/app drag operations, movement, deletion, undo and a real image-derived three-variant proposal through desktop/mobile review and private revision save. Keep public release separate.

## Private browser customer acceptance — 29 October 2026

- Accept the same saved English/German customer profiles before and after a native private stock repair using the actual local model. Record separate rendered product, German simulated checkout, localized confirmation, return and empty-basket screenshots.
- Keep sandbox and channel-preview journeys out of Google Analytics configuration discovery in the existing app-owned bridge. Retain native server admission and ordinary live consent. Verify cancellation, restart/recovery, foreign scopes and emergency stop in the registered native scenario suite.

## App upgrade preflight — 29 October 2026

- Add rollback-only native installation checks to package consent and App Studio, showing record counts, explicit migration requirements and blocking diagnostics without returning record contents.
- Check stored data, deferred constraints, saved examples and existing package dependencies through the actual installer. Preserve complete digest consent and repeat admission when installing.
- Protect active Flow actions and saved argument fields on all installation transports and selected releases. Restore previous presentation only as a new immutable version; retain operational data and settings.
- Recheck saved Flow actors against current primary/additional rights, require explicit migrations for changed field validation and protect enabled provider methods from removal or country/currency narrowing, including channel overrides.

## Description-led native apps — 29 October 2026

- Add a merchant description entry with an editable consultation example and shared contextual agent. Prepare a first private sandbox when needed; fence account and environment changes.
- Compile bounded private data, settings and placements into the existing native views, context bindings and save handlers. Keep full native validation, explicit package consent and selected release. Existing-app edits retain their current contract.
- Share canonical SDK asset actions between the visual compiler and generated builds, default new tools to MCP off, and preserve explicitly narrowed surface action lists.
- Return structured binding locations with translated guidance and precise repair context. Record real local model, upload, private record, central setting, package release and interface restoration evidence separately from hosted delivery.

## Composed native Studio workspaces — 29 October 2026

- Extend reviewed agent views with a bounded selection of native records, details and product intake. Open real server-paged directories and original editors directly from the assistant; retain full-page navigation.
- Pin component layouts through the existing actor-private, revisioned workspace preferences. Reload current data under current rights; exclude personal searches, records, credentials and executable content from saved layouts.
- Fence stale shop/sandbox rights immediately. Preserve unsaved native editor drafts across Back, Close and Escape, and keep nested confirmation controls inside the active dialog.
- Version the central merchant prompt as `merchant-planner@4`. Cover composition admission, malformed/injected output, role revocation, private persistence and native navigation through existing Rust, frontend and HTTP suites. Record actual local model and browser journeys separately from hosted rollout.

## Isolated native CI partitions — 29 October 2026

- Split the registered native integration checks across independent core, signed-scope and transaction-pooler runners. Preserve every nested restricted-role repetition and each existing coverage floor.
- Validate same-source raw measurement bundles before the official LLVM and Python coverage collectors combine them. Missing, modified, foreign-run and incompatible-toolchain inputs reject the final check.
- Retain sequential local runs and existing subprocess cleanup checks. Accepted Linux run `40840531599` shortens the native critical chain from 37m13s to 31m18s, with all required jobs and unchanged coverage floors passing. This is one observed comparison across separate runners.

## 29 October 2026

- Move original Shopware execution and native plugin translation to `experiment/shopware-compatibility`; remove the compatibility app, binary, runtime recipes and original-runtime checks from the main platform. Preserve generic pinned app documents, operational-record isolation, inward migration and native PHP comparison fixtures. Add the connected architecture/app/AI overview and update the main product scope.

## Original Shopware environments — 25 October 2026

- Add an optional app-owned Rust controller and localized workspace for original Shopware extension inventory, reviewed lifecycle changes and durable native jobs. API and MCP retain current roles, package consent and approved UI digests.
- Package an isolated original Shopware 6.7.14.2 runtime with its Composer lock, separate MariaDB/files, workers and an unprivileged ingress. Plugin PHP and its migrations remain outside the Veyndo core.
- Persist per-environment mutation locks and receipts through shared app storage. Keep unfinished operations fenced after a controller restart, and exclude operational entities from sandbox cloning and selected publication.
- Add real original-runtime plugin/App Script fixtures, guest checkout, stock/cart checks and a disposable-container suite to native CI. The operational-record release exclusion extends the existing extracted Lean policy.
- Reject shared cell/core hostnames even on different ports to prevent original Shopware login cookie collisions. Verify unchanged FroshTools 3.15.3 installation/activation through Veyndo and its original cache interface and theme compilation in Chrome.
- Repair embedded external app UI by serving pinned code in a response-enforced opaque sandbox, retaining the Studio script policy and per-action grants.
- Add the setup guide and actual Studio screenshot. Automatic commerce synchronization, arbitrary extension certification and public service deployment are not claimed.

## AI commerce film and Safari media compatibility — 24 October 2026

- Add a 1:56 English, silent film explaining contextual AI, catalogue and design assistance, visual/coding-agent apps, flows, fictional customer scenarios and native commerce. Publish captions, source provenance and an editable project with the video guide and README.
- Re-encode current product films and the earlier knowledge recording to H.264 High Level 4.1 with fast-start MP4. Retain the original capture dates and update file manifests.
- Coordinate with the Experience player repair: native Safari controls receive a source immediately, and failed starts retain a retry control.


## Concurrent isolated pooler verification — 24 October 2026

- Run the unchanged authenticated two-pooler suite beside the main native integration registry, with its own database, restricted logins, Qdrant service and logs. Join its required result at its original registry position.
- Keep all existing suites, assertions, coverage profiles and required final checks. Reject failed or unjoined background work and stop its process group on foreground failure; retain separate reports in native and combined artifacts.
- Add real subprocess controls for overlap, failure, cleanup and isolation. Record durations inside the repeated signed-runtime suites to expose the remaining expensive paths.

## Independent main verification queues — 24 October 2026

- Start admission, documentation and frontend checks for each main push independently of an earlier native test run. Serialize only the long native job, preserving its running database tests.
- Keep PR cancellation, scheduled/manual workflow serialization, conservative scope selection, full test coverage and the final required verification unchanged. Documentation-only commits do not enter or replace the pending native queue.

## Skip unrelated documentation image builds — 24 October 2026

- Classify complete Git changes before preview and migration container builds. Public documentation changes keep handbook publication and required checks while leaving runtime images and tags unchanged.
- Keep packaged Markdown, licenses, frontend, dependencies, runtime/configuration changes and unknown inputs on the existing build and smoke-test path. Missing history and explicit manual runs also build.
- Allow a tested preview image to advance past newer documentation-only commits; keep newer runtime changes, rewritten history and missing comparisons fenced out.
- Test image admission changes in PRs without publication, add manual rebuilds, and retain actual packaged signup/sandbox/restart and non-root migration checks. Cover real Git renames, mixed multi-commit changes and the Docker COPY boundary in the registered scope regression.

## Parallel frontend verification — 23 October 2026

- Run complete frontend checks independently of Rust, Lean and real database/provider integration after cheap source admission. Preserve the existing conservative docs/frontend/full scopes and required `verify` check.
- Reject failed, cancelled, missing or unexpectedly skipped required jobs. Download each job's exact immutable coverage artifact and validate its source, workflow run and report contents before enforcing the unchanged combined policy.
- Keep native unit/integration profiles and disposable databases together; build local frontend assets for their HTTP fixtures. Retain full coverage HTML, integration logs, formal evidence and all restricted-role/pooler regressions.
- Add registered negative controls for final job outcomes and coverage transfers, including safe reuse of a successful job when retrying a failed job in the same run.

## Bounded marketplace order localization — 23 October 2026

- Resolve imported order names in one tenant-scoped query and index the already locked products by ID. Orders with 1, 20 and 24 lines now require one translation read each, compared with 1, 20 and 24 before the change.
- Preserve requested/short/main-language precedence, variant inheritance, blank-name fallback and frozen order snapshots. Keep the existing 24-line limit, current app permissions, stock locks and exact external payment amounts.
- Extend the registered marketplace integration suite with fifth-language and foreign-shop fixtures, replay after catalogue edits, atomic failure on the last line and concurrent orders competing for the final unit. Provider code and tests remain inside the marketplace app.

## Overflow-safe shared discount allocation — 23 October 2026

- Fix signed basket-sum overflow in the shared integer discount allocator. Carry the rounding remainder between lines using bounded wide integers, preserving the existing cumulative half-up result and line-order tie breaks without multiplying an entire basket by its discount.
- Keep promotions and app adjustments on the same calculation. Reject overflowing app price increases before modifying the quote.
- Add extreme-value and 4,096-line conservation tests, an independent small-basket rounding oracle and persisted checkout allocation assertions. Preserve the existing extracted discount-cap proof; the allocation loop itself remains tested Rust.

## Modular provider regression tests — 23 October 2026

- Split the large connected app and mail suites into documented protocol fixtures, process lifetime and scenario modules. Preserve suite registration, scenario order and every existing test assertion.
- Let the Rust connector regression reuse the mail server fixture directly. Keep the archived comparison connector explicit and separate from production services.
- Verify the affected native mail, connector and connected app paths before and after extraction; update test ownership, the source inventory and the existing module audit.
- Narrow the forced role-demotion test barrier so background foreign-key checks can use a one-connection pooler. Match the exact blocking backend, retain all three HTTP denials and verify that denied invitations remain absent or unredeemed. Release a failed test's lock before joining its request.

## Modular public-site styles — 23 October 2026

- Split the 1,037-line shared stylesheet into nine documented modules, each below 320 lines. Keep the original rules and cascade unchanged.
- Publish one flattened asset at the existing marketing and handbook URLs, preserving cache paths and avoiding additional browser stylesheet requests. Validate ownership, module registration and exact published bundle contents in the existing website checks.
- Record the successful complete Linux CI and the healthy 23 October Core rollout, preserving the distinct dates and scope of earlier public purchase acceptance.

## Sequential formal guarantees and domain boundaries — 23 October 2026

- Extend Lean coverage from 61 policies / 131 properties to 63 / 149. Bind private agent continuation and planning-only request admission to the existing native guards; prove sequential stock, refund and budget bounds plus discount stability.
- Split the 320-line policy facade and 515-line proof file into seven corresponding domain owners. Preserve all 61 previous typed policy bodies and public Rust names. Enforce complete registered proofs, closed imports/reexports and a 320-line handwritten proof limit.
- Add independent wide-integer Rust boundary/sequence tests, ten extraction/proof-layout negative controls and 17 Cargo dependency/ownership controls. Keep existing native PostgreSQL/HTTP regression paths and full required CI.
- Synchronize the delayed-flow revocation regression with its committed continuation cursor before advancing the timer. Require the exact access-denial result and unchanged order; report persisted job diagnostics on failure instead of racing initial queue admission.
- Refresh formal coverage, source responsibilities, test guidance and the current-status entry with [dated evidence](docs/evidence/formal-modularity-2026-10-23.md), separating local source checks from hosted acceptance.

## New connected product films — 23 October 2026

- Add three silent English product films explaining the AI-first concept, connected merchant/customer workflows and extensible app platform, using actual dated UI captures and architecture illustrations.
- Include 1080p MP4s, readable burned-in subtitles, VTT/SRT files, posters, exact encoded metadata/hashes and editable pinned composition projects. Verify complete media decode, actual frame inspection and runtime/layout/contrast checks.
- Place the new players and downloads first in the documentation video guide and refresh README/media provenance links; preserve the earlier 13 October recordings as dated material. No runtime, provider acceptance or latency claim changes.

## Catalogue-based fictional customer drafts — 22 October 2026

- Preview three editable customer profiles from a bounded native channel catalogue: exact-budget refusal, product-information review and a second available destination/language.
- Keep the merchant brief, saved runs and explicit start separate from profile adoption. Sample only visible channel products with positive projections, native currency conversion and enabled-language fallback; no customer data or extra inference.
- Reuse the existing private scenario HTTP/MCP contract and durable shopper tasks. Retain current rights, tenant/channel isolation, cancellation, replay and simulated checkout owners.
- Separate protected channel configuration reads from shopper-language admission: a German Studio can prepare a French-only channel, while actual native shopper requests still require an enabled language.
- Accept the public configured-model journey with a one-cent-under-budget refusal and two native private purchases for Germany/Austria. Preserve reload/reuse, French stored names, mobile screenshots and exact runtime provenance in the published guide.

## Current documentation entry points — 22 October 2026

- Align the README, feature/app/knowledge/workspace guides and machine-readable index with the publicly accepted customer simulator, catalogue preparation, app diagnostics and visual shopping.
- Use the 22 October public comparison as the README's current screenshot; retain older capture dates and link their provenance. Place customer scenarios beside shop knowledge in the handbook navigation.
- Route current-status links to the single public status page and label the older release record as historical. Preserve remaining implementation and provider acceptance boundaries.

## Connected catalogue, apps and visual shopping — 22 October 2026

- Add one paged catalogue-preparation view with explicit language coverage and durable image-job state, native repair links, actionable app-reference diagnostics and shared private simulator entry points.
- Turn catalogue-grounded recommendations into native product cards with images, prices, availability and reversible selection controls. Detail navigation preserves the edited shortlist and retains native variants, app configuration and checkout.
- Bind saved advice to the current buyer/shop/channel/language/country/currency context and discard late provider results and errors after context changes. Add localized responsive controls and regression coverage.

## Private customer scenarios — 22 October 2026

- Use localized language/country names and the shared searchable destination picker for fictional profiles. Retain exact native codes and the channel's allowed destinations.

- Add one to six editable fictional customer profiles on existing durable tasks, with two concurrent native shopper journeys, exact budgets, observed catalogue, locale/country and simulated checkout. Reuse shared HTTP/MCP capability rights, model accounting and private sandbox isolation.
- Save each action, prompt provenance and private order result; support explicit resume, cancellation, lost-response recovery and before/after comparison. Add compact localized Studio controls and entry points from shop design, installed sandbox apps and migration targets.
- Fence native cart, selection, legal and checkout commits against cancellation, revoked authority and lease expiry after database lock waits. Remove nested pool acquisition from checkout selection while preserving revision checks.
- Verify native private purchase/repair, two concurrent customers on a minimal pool, cold restart, revoked roles, injection denial and stop/lease races. Correct UI polling and late-response selection races. Document API coverage separately from visual browser testing and conversion estimates.

## Merchant catalogue handoff and privacy continuation — 2026-10-22

- Attach or drop an actual product CSV directly into the merchant composer; carry a description or HTTPS URL into the existing private intake. Keep current rights, scope cleanup, editable preview, explicit save and native image/translation/inventory owners.
- Show source/review/private progress, hand saved products to their real editor and open the exact sandbox publication review. Display localized product names in release selection, with main-language inheritance and technical details available separately.
- Retain the current privacy choice after purchase through a capability-bound reference to one shared server receipt. Preserve expiry, denials and revocation across subsequent carts; erase related preferences and observations on withdrawal. Never carry terms, basket contents or company approval forward.
- Add migration 108 on the existing scoped receipt table; old runtimes fail closed on references. Verify actual native purchases, same-buyer company continuation, foreign/session-only denial, expiry, repeated purchase and concurrent withdrawal. Ignore late browser reads/writes from prior carts.
- Deploy the runtime from PR #193 after full CI, a fresh snapshot and successful migration 108. Public Chrome acceptance covers CSV/edit/private-save/image/selected publication, description/URL handoff and simulated order `RAC-65c8482b` with an empty cart and retained privacy choice after return/reload. Retain screenshots and exact source/image provenance. Apple callback Save and actual sign-in remain open.
- Correct two test defects exposed by full CI: give the decided privacy fixture its required expiry and await enabled app-review controls. Keep production admission unchanged; all 789 frontend tests pass.

## Current-status documentation — 2026-10-21

- Condense the current status into one public capability/evidence table and an explicit remaining-work list. Preserve dated deployment notes in a linked history instead of leaving contradictory old open items in the main status.
- Record the measured full-CI breakdown and mobile configured-order proof without reducing verification coverage or treating local checks as public acceptance.
- Record a fresh private-browser Storyfront first-load purchase on unchanged public code: no retry, simulated order `RAC-9a338bb0`, receipt return and empty original bag after reload. Preserve earlier extension-controlled loading failures as separate evidence.
- Repeat the complete embedded purchase on the final public runtime `7f0d4266`: first-open checkout, simulated lamp order `RAC-4a94c770` for EUR 59.90, German confirmation and an empty original bag after return/reload. Preserve the preceding explicit out-of-stock rejection of the exhausted cup fixture. [Final-release screenshots](docs/evidence/storyfront-checkout-2026-10-21.md#final-combined-release-first-load-purchase-and-empty-cart-reload).

## Configured B2B approval and reopened order details — 2026-10-21

- Display accepted app material, dimensions and surcharge in the existing company approval inbox and customer/company order detail. Reuse the native frozen snapshot renderer without fetching current app labels or recalculating historical prices.
- Complete the local saved-list → updated configuration price → independent account approval → simulated purchase → empty cart journey. Preserve the original order's older material and surcharge after package/material changes. Add rendered regressions and [browser evidence](docs/evidence/furniture-browser-2026-10-21.md#saved-list-reorder-and-separate-approval-local-browser-21-october); keep local and hosted acceptance distinct.
- Complete the public configured desk purchase and saved-list reorder on `ef093e7a`: EUR 427 then EUR 447 after a native material update, separate approvals, denied buyer self-approval and empty carts after return/reload. Record browser purchases, native API approval and preserved original frozen values separately from the pending public inbox presentation check. [Public screenshots](docs/evidence/furniture-browser-2026-10-21.md#public-configured-company-purchase-and-saved-list-reorder).
- Complete the subsequent two-account public browser acceptance on merged main `7f0d4266`: frozen configuration visible before independent approval, simulated order `RAC-34c09fc1`, empty cart after return/reload, reopened buyer details and unchanged original company order. The same release passed full CI, a fresh snapshot, migration and healthy startup. [Final public browser evidence](docs/evidence/furniture-browser-2026-10-21.md#public-two-account-browser-acceptance-after-the-combined-release).

## Public recorded-rule comparison — 2026-10-21

- Compare a revision-bound saved rule with an unsaved visual draft on up to 50 recorded `order.placed` Flow cases. Reuse the native interpreter and frozen references; never create orders, execute actions, call providers or substitute current data.
- Share one Rust handler across Studio, HTTP, MCP and authorized read agents, with generated input contracts, current compound data/PII rights, tenant isolation, bounded snapshots/references and explicit unavailable cases.
- Show reviewed comparison counts and saved/draft outcomes in EN/DE/FR/ES. Clear stale results when the draft, rule, revision or shop changes. Keep full historical checkout repricing and revenue claims outside this condition-only comparison.
- Deliver `6a71d072` / `jubilant-plane-2874` and compare an existing EUR 49.90 public test order: the saved EUR 100 threshold is false and the unsaved EUR 1 threshold true. Verify cleared stale results, empty history, retained saved revision and unchanged order count. [Usage and browser evidence](docs/rule-history-comparison.md).
- Keep the shared language card in normal page flow below 600 px so it cannot cover editor controls. Deliver `ef093e7a` / `brave-produce-7557`, complete the 390 × 844 public browser comparison and preserve its screenshot.
- Repeat the original Storyfront iframe purchase on `ef093e7a`: simulated order `RAC-14a61722`, German item label, EUR 24.90, receipt return and empty original bag after reload. Retain the initial controlled-browser loading failures separately from the successful recovery journey. [Exact observations and screenshots](docs/evidence/storyfront-checkout-2026-10-21.md#regression-after-reusable-work-and-rule-comparison).

## Public reusable-work Flow acceptance — 2026-10-21

- Add an inactive Flow draft from completed native work, with explicit event-field mappings and per-Flow/workspace daily review limits. Preparation reuses actual reviewed operations without another model call; personal approval and the existing durable worker still own every write.
- Keep original task inputs actor-private. Configuration/history store only a source-task reference; current original scopes, workspace, actor, native revision and app checks apply again. Source tasks cannot be published to another workspace.
- Connect the original Flow Builder and personal workspace with EN/DE/FR/ES controls, protected-source reload and scope-change cleanup. Verify native outbox execution, replay, foreign/source-right denial, stop, absent event fields and competing workers.
- Deliver `650529c7` / `aromatic-voyage-2152` and complete the public inactive-draft → real product event → fresh review → personal approval → one native category journey. Retain completion after reload and verify absence from the parent live shop; deactivate the test Flow and restore the trigger text. Keep screenshots and exact scope in the [public evidence](docs/evidence/flow-native-work-2026-10-21.md#reusing-completed-work-public-acceptance).

## Unreleased — shared progress in direct Flow review

- Connect catalogue preparation to native saved products, explicit language progress,
  durable image failures and direct text/media repair; reconcile image creation
  after a language refresh without repeating provider work.
- Add actionable app connection hints for missing views/models/actions, API/agent
  references and commerce decision examples, linked to the existing editors.


- Connect the direct Flow-history proposal to the existing native task progress, explicit resume/cancel and translation editor. A completed proposal job no longer hides pending approved work; reload observes the original execution without a second approval.
- Reuse one shared task hook across Flow history and the personal workspace. Preserve current controls, task identity, tenant scope, revision fences and immediate legacy proposals; changing environments remounts the Flow editor.
- Cover the actual rendered Flow history, permission withdrawal, explicit continuation and legacy approval; actual PostgreSQL checks confirm queued/completed history and parent-shop isolation.

## Public Flow-to-workspace acceptance — 2026-10-21

- Deliver `09b1aa35` / `giving-insect-7440` and complete the original configured-provider Flow proposal through the selected private workspace. Observe one native category at revision one, restored completion after browser reload and no category in the parent live shop. Retain screenshots and exact scope in the public evidence page.
- Separate execution state from permission labels: accepted/completed proposals no longer show a misleading read-only warning, and accepted work cannot offer a second approval button. Real read-only proposals remain blocked.
- Make the site-builder onboarding test await the actual package-review response before clicking its enabled installation button; retain the complete consent assertion.

## Unreleased — retain approved workspace tasks after reload

- Load and approve personal-workspace tasks in the currently selected sandbox. Personal layouts continue to use the parent shop; switching environments discards late proposal responses.
- Keep queued, running and interrupted approved work in the original actor's task list. A read-only execution marker reconnects the shared progress card after reload, without another approval or a second worker.
- Preserve tenant, actor and current-scope filtering. Actual PostgreSQL tests cover queued/completed, cancelled and interrupted work after a killed worker, plus another actor's empty task list.

## Unreleased — actual execution progress in the personal workspace

- Keep approved native work pending until the existing worker confirms completion. The workspace reuses the assistant's progress card for saved steps, interruptions, explicit continuation/cancellation and translation review.
- Stop polling at terminal states, show status failures with an explicit refresh, prevent repeated approval and discard late responses after changing task, shop or private request context. Immediate legacy approvals keep their existing behavior.

## Unreleased — review and execute work prepared by Flows

- Save direct and graphical Flow AI proposals as actor-owned ready tasks, so the existing work area can open, review and approve their native steps. Personal approval supplies the execution credential; preparation never queues writes automatically.
- Recheck current Flow rights, private workspace admission and shop emergency stop before inference and before saving its result. Preserve the original permission ceiling and reject late results after withdrawal. Use the actual event kind for non-order events.
- Verify the real product-event/outbox/Flow/task/approval path, one private category write, repeated approval, unchanged live data, graphical pipelines and stop/revocation during inference with isolated PostgreSQL and a synthetic model.
- Bind prepared tasks to their originating Flow job and reject late model results transactionally after lease expiry or recovery. Test direct proposals and graphical steps with two actual Rust workers; an uncertain job cannot create an executable task later.

## Public provider recovery and checkout repetition — 2026-10-21

- Record Experience `cbb4d283` / `alert-light-1076`, the original typed-Date reconciliation repair and an observed three-receipt recovery cycle with no technical failures. External results remain pending.
- Repeat the actual embedded simulated purchase as `RAC-386cdc4c`, receipt return and persistent empty Storyfront bag after reload. Include screenshots and retain the separate initial iframe retry limitation.

## Public original Storyfront purchase acceptance — 2026-10-21

- Record the original scrollable Purchase scene, pointer add-to-bag, embedded simulated order `RAC-3bce945b`, receipt return and empty original bag after full reload on public Experience `56ae7b8` and Core `fb8d54e0`. Include actual screenshots and retain the separate first-load retry limitation.
- Replace the stale PR #182 verification-in-progress notice with the successful full required run and merged state.

## Unreleased — continuation after purchase and Studio reload

- Restore accepted app configuration inputs after reloading even before a product is added to the cart. The existing cart response exposes only app/product-scoped input fields; native fees, rules and order snapshots remain authoritative. Another cart receives no saved inputs.
- Preserve app configuration fields while a fresh cart replaces a completed purchase and native prices refresh. A changed buyer, country, currency or company still resets those inputs. Label individual translation application as an action rather than an already-completed state in EN/DE/FR/ES.
- Route app product configuration through the same serialized native cart owner as add/quantity actions. A completed purchase creates a fresh cart before the next configuration; conflicts are shown without silent retries, and abandoned shop scopes cannot adopt late results.
- Remember the selected Studio sandbox separately for each live shop and browser tab. Reload revalidates its current rights; failed access stays closed with an explicit return-to-live action instead of silently switching the destination.

## Unreleased — truthful saved-work progress

- Render published page headings, rich text and SEO in the selected shop content language, independently of the language of interface controls. Keep the configured shop-main-language fallback and scope page/product refreshes to the same content language.

- Publish selected native settings and channels before dependent app records in the same transaction. Newly enabled languages and new page channels can accompany their translated pages in one release. Missing dependencies, stale digests and repeated releases remain rejected atomically; Studio explains missing page languages/channels in all four interface languages.
- Keep translation-review navigation in its current private Studio session. Require the form-receiver package only when the selected page contains a form; ordinary landing pages and design assistance use the site-builder package alone.
- Distinguish accepted background work from completed changes in Studio. Show native execution interruptions separately from model failures, retain saved step progress and explicit continuation, and suppress late approval notices after a shop or conversation switch.

## Unreleased — connected material library and completed reorder

- Add native AI-context/graph metadata to furniture pattern `1.0.1`, keeping material names, EUR-cent surcharge and exact package/record provenance consistent across authorized API/MCP/public lists. Preserve reviewed material writes and private order-read rights.
- Retain the immutable `1.0.0` package inside its plugin and test upgrade without losing records. Keep the executable purchasing workflow with the app; the registered host test only invokes it.
- Complete a second purchase from saved inputs after material/rule changes, require new independent approval, reject replayed stock/order effects and preserve the original accepted order. Public B2B/browser acceptance remains a separate delivery step.
- Reuse the existing transaction and locked commerce settings when saving roles, avoiding a nested database acquisition while retaining current delegation, language validation and revision checks. Keep role, core-extension, material and UCP purchasing journeys in the required one-backend pooler suite.

## Unreleased — managed app proposal correction

- Product category-only changes retain native revisions, metadata, translations, prices, stock and channel selection; reviewed agent work validates product shapes before approval.

- Describe the complete native page-block format, including stable identifiers,
  translated content and product selection; return exact field paths for invalid
  blocks without echoing their content. Preserve the existing admission rules and
  verify correction through the actual collection task before approval.
- Give merchant planning the current authorized app field contracts and shared,
  app-owned page content format. Unknown fields identify their model and names.
- Correct an invalid proposal once through the existing durable model checkpoint;
  preserve original evidence, current rights, full native validation and personal
  approval. Reuse completed calls on explicit continuation after a provider failure.


## Unreleased — strict provider selection schema

- Omit unsupported `uniqueItems` only from the OpenAI strict wire schema and reject duplicate selections when restoring the model result; preserve the original domain schema and product/tenant validation.
- Make the existing real HTTP provider fixture reject that keyword for Responses and Chat Completions, covering the actual merchant planner final request rather than only a synthetic schema.
- Record the 21 October collection rollout separately from the still-open configured-model acceptance. The saved public task stopped before approval with HTTP 400; this repair must be verified on that task after deployment.

## Unreleased — connected collection preparation

- Freeze explicit product selections in existing durable translation jobs; reject empty, duplicate, malformed and unavailable IDs instead of silently expanding scope.
- Connect scoped translation preparation to reviewed private native/app work, with durable child links, worker yielding, explicit failed-task continuation and current-authority/cancellation fences.
- Expose actual translation-job links in work progress and exact product scope in translation proposals; preserve separate draft review and selected publication.
- Resolve translation provider availability through central configuration before taking transaction-pool backends, and include the platform selection in the native API/MCP schema.
- Keep publication diffs, reviewed app staging and reactivation usable with one backend per database login; reuse the same locked snapshot/transaction, preserve domain/PII rights and align activation with the native tenant/app package fence. Retain these actual flows in required transaction-pool acceptance.
- Add real PostgreSQL/HTTP collection, process-restart and selective-publication regressions. This section describes development; it is not a public deployment receipt.

## Public connected workspace acceptance — 2026-10-20

- Record actual configured-model context/guidance recall, native editable-grid handoff, current-stock work cards, one approval completing two private category steps and saved progress after reload.
- Accept generated care-note app composition, private installation, ordinary English/German record persistence, selected package-only publication and central region configuration after reload. Keep test records/categories private and capture the real Studio views.
- Update the concise README, website feature description, connected-workspace guide and canonical status with current public evidence. Preserve the earlier checkout, provider and broader migration acceptance boundaries.
- Add a bounded Qdrant startup health check to the existing deployment maintenance job after reproducing two initial-network failures; retain all native database/namespace checks and fail closed on unavailable dependencies.

## Native optional record titles — 2026-10-20

- Keep native App Studio forms usable when a saved record has no optional translated title. Fall back to its record ID, preserve the original revision and save only explicitly entered translations. Reproduce the public preview crash and cover record selection, editing and persistence in the shared renderer.

## Validated agent plans and recoverable app proposals — 2026-10-20

- Describe category create/save with the canonical native DTO and validate reviewed category inputs against current shop configuration before queuing. Preserve nested revision checks and stable create IDs; malformed model output cannot become an approved task.
- Follow the current scoped saved task after approval and fence historical or late poll responses when conversations, tasks or accounts change.
- Repair a rejected app-generation proposal once with its native validation error under the same provider, schema, original manifest and authority; preserve all native validation and conflict checks. Register immutable `app-generation@3` provenance and test actual private record persistence after a repaired proposal.

## Strict-provider optional fields — 2026-10-20

- Restore strict OpenAI wire placeholders for omitted optional, non-null fields to absence before native validation. Real public model replies exposed `operations: null` and `lifecycles: null`; required values, explicit nullable fields and intentional dynamic JSON remain unchanged.
- Add failing-first schema coverage and actual local OpenAI HTTP regressions for merchant planning and complete app composition/private record persistence. Preserve domain authorization, review and publication contracts.

## Connected agentic workspace — 2026-10-20

- Preserve bounded editor/selection context across merchant conversations and retries; discover relevant installed apps with cursor search and safe native reads rather than alphabetical sampling.
- Approve bounded private configuration work through the existing Rust task worker, with current authority, exact argument/CAS review, durable action progress and transactional managed-app receipts.
- Keep work approval and native command execution usable through a one-backend transaction pool; preserve stable category IDs and token-bound completion receipts after cancellation or lease expiry without reviving stopped work.
- Compose complete native app extensions (models, settings and views), preserve accepted contracts and try the proposed version in the actual actor-private runtime before adoption.
- Open reviewed natural-language criteria in the existing editable native grids. Show bounded current-right work suggestions and save explicit private, versioned merchant preferences through Shop knowledge.
- Update the handbook, website navigation, README and operation-generated contracts. Local fixtures and current public activation remain distinct in the status/evidence guide.

## Bounded service integrations — 2026-10-20

- Add app-owned Vercel, Klaviyo, HubSpot, Contentful and Algolia protocol adapters to the existing Rust connector, encrypted settings and durable queue, with explicit current permissions and honest asynchronous receipts.
- Add localized connection/operation controls and ten integration routes through existing Apps consent. Keep Nexus as a documented HTTP-action recipe and preserve inward Shopify/WooCommerce migrations.
- Add Shopware 6 OAuth/currency/language/product intake and native reviewed private import; retain explicit domain, translation, tax/channel, stock and cutover limits.
- Provide a stateless Vercel Store API/native checkout handoff client and public-route rewrite example; no public Vercel deployment or Nexus marketplace approval is claimed.

## Guided design setup and current product comparison — 2026-10-20

- Guide first-time shop design through existing private workspaces and actual per-package consent, then resume the chosen tool/home section. Explain missing rights and support cancellation/retry without implicit publication.
- Show original, natively mapped and currently stored product fields through an explicit bounded read-only inspection; preserve role/tenant checks, exact native money formatting and values-free default evidence.
- Keep comparison results transient and discard stale target/source/access responses. Explain separate image, stock and publication checks; retain the existing native importer, app storage and selected release path.
- Add connected UI and real PostgreSQL/HTTP/MCP regressions. These changes are locally verified development; the separately prepared hosted migration service remains stopped pending its user-owned gateway-key entry.

## Current migration target checks and durable continuation — 2026-10-19

- Merge PR #168 after full green verification and deploy the identical Core/Studio source after a successful snapshot and additive migration 106. Publish the independent source-pinned Rust image. Keep hosted migration-service configuration and public end-to-end acceptance explicitly open in the status/evidence; a healthy Core is not a completed migration journey.

- Support explicitly public frozen exports without forwarding source/export credentials; protected exports stay authenticated by default. The public synthetic GitHub sample now passes an actual pinned HTTPS read through Rust.

- Atomically store successful native job completion and authenticated private evidence under current creator, package, lease, cancellation and CAS fences. Ordinary saved success flags and edited seals cannot advance migration progress. Preserve evidence across job archival and actual service restart.
- Share native CRM address creation planning with reconciliation, preserving identical address rows and first-address defaults; enforce PII permission on full commerce-settings order projections.
- Build and smoke-test a separate non-root Rust migration image with immutable source tags; public deployment remains a distinct acceptance step.

- Compare actual native mapped target fields across all eight supported import domains. A successful replay no longer establishes parity: edited prices/text, missing records and disconnected image associations remain visible. Explicit reconciliation jobs are read-only and retain current creator, package, lease, digest, target and paired read/PII checks.
- Save exact reviewed page intents and bounded results in existing private app records. Continue plans in dependency/cursor order after reload, technical job archival or service restart; preserve deliberate per-page approvals, conflicts and app quotas.
- Close an older settings projection that returned full historical orders to settings/order readers without the separate PII right. Add actual restricted-role, changed-target, readonly-write denial, eight-domain archival/restart and delayed UI-rights regressions. [Scope and current deployment status](docs/agentic-migration.md).

## Saved migration work plans — 2026-10-19

- Connect a named source/domain/private-preview work plan to existing leased jobs through a non-authoritative group label. Plans use native logical records, revisions and current app rights; they never approve a source page or authorize cutover.
- Page native job history beyond its previous latest-100 window, retaining tenant/app scope and current action/PII redaction. An archived page anchor now reports an explicit restart conflict instead of silently hiding older jobs.
- Validate planned domains on the native save action and defensively in Studio. Keep current role/shop/plan changes fenced against stale asynchronous UI replies. [Workflow and remaining limits](docs/agentic-migration.md).

## Frozen source-export intake — 2026-10-18

- Add independent Rust streaming export packages with original source context, immutable page hashes and exact counts. Protect export files, reject duplicates/shallow references, and preserve original identities across export hosting.
- Add separately encrypted export credentials and pinned HTTPS intake to the existing migration settings, review UI and saved native jobs. No source API secret is forwarded to an export server and no parallel queue/table is introduced.
- Verify actual two-page 52-product private native import, stable replay, tampered-page failure before writes and retained result evidence. Full-shop orchestration/reconciliation/final delta/cutover and hosted acceptance remain open. [Guide](docs/agentic-migration.md).

## Source pagination completeness — 2026-10-18

- Stop on malformed or contradictory source totals, short nonterminal offset pages and missing Shopify root/nested completeness metadata. Preserve the cursor rather than silently skip source records.
- Four actual HTTP counterexamples now reject; complete native migration and five-provider CRM/history fixtures continue to pass. Whole-shop reconciliation/cutover remains open.

## Original CRM and historical source fidelity — 2026-10-18

- Carry billing, shipping and additional original addresses through one native CRM transaction, including source subdivisions/contact fields, exact replay and rollback on an invalid address. Historical intake suppresses ordinary address-change events; manual editing retains them.
- Resolve Shopware 5 detail records and PrestaShop customer/address/country/state/currency dependencies through fixed, owned and bounded source reads. Preserve Magento shipping assignments and current Shopify address/email fields; require actual all-order access for full Shopify history.
- Show original CRM/address/order-item evidence before approval. Actual five-provider HTTP fixtures reach native CRM/history; this is not real-source admission, hosted deployment or whole-shop final cutover. [Coverage](docs/agentic-migration.md).

## Reviewed source tax basis and five-provider native intake — 2026-10-18

- Preserve original source amount/basis and convert declared net prices with the existing native tax calculator and currency precision. Known-basis mismatch/missing confirmation is rejected; legacy undeclared requests retain gross compatibility. Studio makes unknown basis explicit and clears approval on change.
- Confirm the resolved source-tax warning while keeping unrelated gaps blocked. The frozen native job narrows a reviewed warning union to exact per-record warnings, preserving the ordinary native validation and replay identity.
- Exercise all five actual local provider HTTP protocols through saved inspection, reviewed jobs and native private product creation; include zero-/three-decimal price controls. [Coverage and limits](docs/agentic-migration.md).


## Complete concrete variants and durable source inspection — 2026-10-18

- Preserve original WooCommerce variable parent/child identities, complete declared axes/options, child images and explicit private visibility through native selected publication and simulated checkout. Missing/foreign/duplicate/wildcard families and unsupported visibility stop explicitly.
- Move source inspection onto existing permission-fenced native jobs/outbox. Slow sources no longer wait in the five-second app gateway request. Saved evidence can reopen after reload; inspection remains separate from import approval. Current PII revocation, cancellation during source reads and byte-bounded rich-document results have actual HTTP controls.
- Preserve explicit source publication/active status across Shopify, PrestaShop, Magento and Shopware 5. Shopify requests online-store publication separately from ACTIVE; unsupported direct/search/catalogue visibility stops before import.
- Keep both original per-action job events and an opt-in generic queued event; callback metadata/checkpoints retain their original limits. No new runtime, queue, provider role or per-shop table. [Coverage and remaining work](docs/agentic-migration.md).


## Reviewed inward migration foundation — 2026-10-18

- Add an independent Rust migration application with Shopify, WooCommerce, PrestaShop, Magento 2 and Shopware 5 source profiles, exact canonical money, explicit locale/timezone mapping and bounded variant slices.
- Add generic native intake for private products, credential-free CRM profiles and immutable historical orders without payment, stock, ordinary-purchase or new-invoice effects.
- Reuse native app jobs, encrypted installed settings, package/creator/lease fences and exact reviewed record hashes. Persist coarse checkpoints, retain private targets across source pages and protect small connection pools. Add an app-owned EN/DE/FR/ES Studio workflow and contextual shared agent drawer.
- Copy bounded original source images through exact reviewed byte digests into the native asset store, preserve source order/manual slots and recover partial association failures without duplicate files. Native selected publication now orders parents/products before image assets, rejects missing attachments/protected downloads atomically and captures exact persisted live baselines for later releases.
- Import historical reviews through native moderation with explicit source labels and current product/PII read checks; never forge verified purchases. Import supported WooCommerce coupons as inactive native promotions with exact remaining-use limits, immutable currency/provenance and explicit activation review. Reject malformed limits and unsupported restrictions; source-currency checkout and role-revocation controls cover the independent review findings.
- [Current coverage](docs/agentic-migration.md) explicitly excludes private/provider-specific media mappings, complete complex-variant mapping, target migration of additional domains and automatic final cutover. Local implementation is not public whole-shop acceptance.

## Inward agentic commerce — 2026-10-18

- Add UCP Cart Transfer through the native expiring single-use checkout handoff and independent optional buyer-consent negotiation. Native cart, consent and currency changes commit together; current privacy policy, revocation, required contact data and immutable order snapshots remain shared across transports.
- Add app-owned Shopify CSV and read-only Shop MCP catalogue adapters. Review drafts in the existing private catalogue intake, start stock at zero, retain provenance and explicitly publish selected changes. No outward Shopify checkout or automatic supplier stock/order sync.
- Add permission-scoped AI channels/imports controls, shared storefront UI/WebMCP cart commands, lifecycle cleanup and stale-shop protection. Browser agents can open buyer checkout review but cannot silently place orders.
- Show structural design comparisons with desktop/mobile preview and actionable app declaration diagnostics using the existing editor and assistant. [Integration and acceptance boundaries](docs/agentic-commerce.md).

## Render Mermaid throughout the public handbook — 2026-10-18

- Load a pinned, self-hosted Mermaid renderer only on diagram pages, with strict SVG rendering, contained scrolling, fit-to-width and an expandable source fallback. Diagram controls share the existing four-language handbook vocabulary. Keep package integrity, bundle digest and upstream MIT attribution with the unchanged browser distribution; build checks reject missing assets or a disconnected loader.
- Repair invalid semicolons in B2B/UCP and shipping sequence labels. Verify all 33 actual handbook diagrams in the browser, including the visitor-behavior guide; ordinary code examples retain their code formatting.

## Original embedded checkout accepted on current public images — 2026-10-18

- [Complete controlled-Chrome purchase](docs/evidence/storyfront-checkout-hosted-2026-10-18.md): native iframe review, German simulated order RAC-3b2e5dfc, verified original-bag clearing, same-Experience return and empty bag after reload passed without a manual user test. Confirm current Core/Experience delivery and retain earlier paused-document observations as historical evidence. No additional runtime patch, security bypass or redundant service rollout was needed; real-provider acceptance remains separate.

## Native receipt PDF punctuation — 2026-10-17

- [Public release and original-invoice comparison](docs/evidence/receipt-pdf-hosted-2026-10-17.md): full required CI, fresh snapshot, healthy new Core and actual parsed PDF preserve the existing invoice/order while correcting the lost dashes.
- Encode the declared WinAnsi font correctly: typographic quotes, en/em dashes, bullets, ellipses and Windows-1252 letters now survive PDF text extraction alongside euro signs and Latin-1 accents. PDF string escaping and pagination remain shared by merchant, customer and B2B document downloads.
- Add an actual renderer regression and extend the registered HTTP/PostgreSQL receipt journey to parse the issued PDF through the native bounded extractor. This preserves authorization, invoice identity and duplicate protection; it does not add arbitrary Unicode fonts or fiscal printer certification.

## Actionable receipt setup guidance — 2026-10-17

- [Public delivery and acceptance](docs/evidence/buyer-pos-hosted-2026-10-17.md): complete required CI, preserved own-account/cart entry, German simulated purchase, POS invoice retry without duplicate, actual parsed PDF and version-bound guarded completion. Known PDF punctuation and embedded-browser limitations remain explicit.
- Explain the native missing-seller refusal in EN/DE/FR/ES: complete and save Company details, then retry only the receipt. The recorded POS sale must not be submitted again. Native receipt validation, permissions and idempotency remain unchanged.
- Check the exact generated source inventory before expensive CI work. Include the previously omitted native-workflow caption module; keep the full structure and coverage gates.

## Business-account entry uses the buyer's own identity — 2026-10-17

- Remove the shared demo-credential login from the storefront header. Business account opens the existing customer workspace, prompts unsigned buyers to sign in explicitly and retains the company-purchasing destination after authentication. Already signed-in buyers use their own current session.
- Ordinary My account still opens the overview. Merely opening or cancelling either entry does not submit credentials, rotate a cart or select a purchasing unit. Company access, quotes, approvals and pricing remain under the native current-membership checks.

## Native workflow captions and hosted model acceptance — 2026-10-17

- Reuse native B2B state captions in the visual lifecycle editor and AI proposal review instead of raw requested/rejected IDs; merchant content and stored IDs remain unchanged.
- Record actual configured-model acceptance: unchanged natural-language request, HTTP 200, exact preservation of existing package sections, explicit private install and selected publication of 0.1.3, with the old native order unchanged. Earlier failed attempts retain their own evidence.

## Native workflow context and visible assistant failures — 2026-10-17

- Reproduce a public configured-model refusal on the workflow-proposal release. Feed the actual native graph, per-domain guard/replacement restrictions and registered team scopes into the shared generation schema, which is also used by app editing and coding-agent task exports. The versioned `app-edit@3` prompt consumes that context; earlier templates remain immutable, and rendered-system provenance binds the actual context.
- Distinguish invalid action labels/IDs, unknown rights, unsupported guards and forbidden native transitions. Show the localized failure inside the open assistant dialog while preserving the unfinished prompt.
- Extend the versioned adversarial corpus with quote replacement and oversized-action failures; keep the prior corpus unchanged. No new route, storage table or native financial permission.

## Review native workflow proposals from the App Studio assistant — 2026-10-17

- Let ordinary bounded AI edits add a missing native order or quote workflow. Preserve existing domains and reject changes to their states, edges or guards atomically; explicit capability consent, current rights, immutable versions and selected sandbox publication remain mandatory.
- Show translated action paths, fixed guards and additional permission scopes in the proposal review; explain protected-workflow failures in EN/DE/FR/ES. Version the prompt as `app-edit@2` without changing its predecessor.
- Exercise the actual model HTTP → private install → selected release → native simulated order path. A versioned six-case adversarial provider-output corpus rejects weakened or executable contracts without saved partial builds. Local fixture evidence is separate from hosted model quality and real payment acceptance.

## Native app lifecycles — 2026-10-17

- App-owned order and RFQ review states, fixed native guards and current extra scopes share native transitions, API/MCP/Flow, history and the existing outbox.
- New native objects pin their accepted app version and digest; package upgrades and selected sandbox releases preserve running work.
- App Studio edits the same translated lifecycle contract. Native grids and customer accounts show accepted labels, while public customer projections exclude private policies.
- Require native labels in the configured main language on build, install, settings edits and selected release. Serialize native base edits with app installation; forced database races reject incompatible pairs. Order and RFQ action-authority denials consistently return 403.
- Reproduced and fixed a native B2B customer/unit deadlock: the non-financial last-payment preference no longer updates while checkout holds purchasing locks. A deterministic real-database interleaving preserves the failure and regression.
- Migration 105 admits bounded namespaced RFQ preparation states; offer pricing, buyer acceptance, stock and financial invariants remain native. [Hosted acceptance](docs/evidence/native-app-workflows-hosted-2026-10-17.md) records private installation, selected publication, two guarded native purchases and old/new workflow retention across the version upgrade. Payments remain simulated.

## Hosted native product-app lifecycle — 2026-10-17

- Deliver the verified native-field and POS/startup repairs after a fresh database snapshot, successful migration and healthy restart. Publicly accept visual app creation, native product writes, compatible upgrade with retained data, exact grid filters and selected package/record publication. Repeat the original Storyfront embedded simulated purchase, return and cleared bag; add source-bound screenshots and current status. Real-provider acceptance remains separate.

## Native app object fields — implementation, 2026-10-17

- Preserve actual model labels on generated native anchors; newly bound visual apps now pass full immutable-build validation. Repeat real frontend templates for all four object bindings through server admission/private previews, and illustrate actual browser creation, private installation and native-product writes.

- Fix a reproduced POS status race: payment, latest job and native order are read from one database snapshot, after existing cashier/cart admission. A forced provider-commit interleaving checks coherence and preserves one completion event. Retry transient initial database connections for at most 90 seconds; malformed configuration and authority checks still fail closed.
- Add versioned private product/customer/order/company bindings over the existing four shared app tables; keep native foreign keys, uniqueness, current native/PII/custom scopes, CAS, history and outbox. Preserve legacy package serialization and reject incompatible installed bindings.
- Connect native detail forms, optional existing-grid columns and exact indexed product/customer/order filters before pagination. Reuse HTTP/MCP owners, generate request contracts from the registry, and give reviewed grid plans scoped field metadata plus versioned prompt provenance. Project namespaced graph context without claiming public buyer facts.
- Clone and selectively publish product/company extension configuration; exclude operational customer/order data. Reuse the extracted release predicate, existing schema migration and sandbox publication owners. Add an app-owned four-object example and real PostgreSQL/current-role/native-MCP/sandbox regressions. Hosted acceptance remains distinct in status.md.

## Distinguish an empty product preview from sign-in — 2026-10-16

- A connected merchant with no selected product now receives a product-selection explanation in EN/DE/FR/ES. Only a disconnected session receives sign-in guidance. Preserve native request authorization and pricing; cover both session states in the actual preview component.

## Hosted planning-agent controls and repeated public journeys — 2026-10-16

- Record snapshot-backed migration 104, strict Core readiness, personal stop/re-enable and an actual simulated purchase while merchant agents were stopped. Repeat fresh SaaS AI-product/image creation, Studio handoff, password-session lifecycle and original embedded Storyfront purchase/return/bag clearing. Keep conservative allocations, synthetic payments and unfinished programme boundaries explicit in the canonical status and source-bound receipt.

## Actionable agent admission messages — 2026-10-16

- Explain an administrator's agent stop, revoked access, an unbudgeted integration key, model mismatch and stale stop revisions in EN/DE/FR/ES. Distinguish the persistent token/USD allowance from a transient HTTP 429; waiting cannot replenish it. Keep the structured backend admission and permissions unchanged.
- Show the existing localized Studio error directly, rather than hiding the next step under “Technical details”. Regress actual Studio transport and structured allowance metadata in every interface language.

## Bounded planning-agent delegation and live-shop stop — 2026-10-16

- Reuse existing integration identities for personal, planning-only agent delegation: exact provider/model, explicit lifetime token and integer USD allocation limits, current-role intersection and revocation with retained counters. Generic integration credentials no longer start unbudgeted native AI work.
- Reserve full text-model envelopes durably before egress across replicas/restarts, retain uncertain allocations, and skip query embeddings/reranking for budgeted agents. Allocations are not provider invoices. Typed exhaustion is non-retryable; no short retry hint.
- Bound authority-scope futures before polling so the new context does not multiply large native HTTP/POS frames; test context cleanup and a large child, retain full instrumented HTTP/POS acceptance and export the provider fixture’s server log with CI evidence.
- Use non-key live-root locks for allocations/admission/stop, preserving serialization while allowing commerce foreign-key references; retain a real held-reference regression that fails with the conflicting lock.
- Isolate tasks, request replay and conversations between distinct agent keys sharing one human creator. Add personal revision-bound live/sandbox stop, durable worker cancellation and late-result fences, matching HTTP/MCP/Flow events and generated request contracts. Operational controls never enter sandbox publication or rollback.
- Add explicit four-language controls and fence late key/status responses when changing shops. Exercise actual two-replica allocation races, restricted signed SQL logins, revocation, foreign-shop denial and in-flight worker stop with local synthetic providers. Deployment and real-provider acceptance remain separate in the current status.

## Hosted configuration details and embedded checkout repeat — 2026-10-16

- Record the deployed shared configuration summary in native checkout, confirmation and merchant orders, including public simulated order RAC-75415aa4. Repeat original embedded Storyfront checkout, return and original-bag clearing in native Chrome and Safari; preserve tab-debug-controlled loading failures separately. Refresh current status and reviewed module counts without changing the historical published proof report.

## Clear recovery for an open tab across releases — 2026-10-16

- Distinguish a missing/interrupted lazy module from an API failure in the shared workspace boundary. Explain the version/connection boundary in EN/DE/FR/ES and offer an explicit full-version reload; never silently reload unsaved work, leak the failed URL or loop a rejected cached import. Existing ordinary render retry and permission-aware shell remain unchanged.
- Regress the actual rejected React lazy import for Chrome, Firefox, Safari and chunk errors, plus a normal network-error counterexample.

## Frozen configuration details throughout purchase — 2026-10-16

- Show accepted material, dimensions and localized choices consistently in checkout, confirmation, native order details and app purchase history. Freeze only declared public labels and values with the accepted configuration, preserving the shop main-language fallback and explicit source currency. Later package or material edits do not rewrite completed orders. Existing snapshots remain readable without a current package lookup.
- Extend the actual B2B/material/order-list/reorder integration to verify changed field labels and material names against immutable original receipts. Cover false/zero, a fifth content language, private-library exclusion, escaped text and zero-decimal currency in the shared display.

## Hosted hardening and app workflow acceptance — 2026-10-16

- Record the actual snapshot-backed migration 103, healthy strict Core restart, new SaaS AI catalogue/images, Studio handoff, original embedded Storyfront purchase/bag clear and privately tested/published app with a configured public purchase. Keep simulated payment, local B2B approval/reorder and the newly found purchase-summary gap distinct. Refresh the canonical status instead of adding PR notes to README.

- CI integration now owns a uniquely named disposable database, including the
  rollback-only outbox migration rehearsal. Its production-database refusal stays
  intact. Subscriber migration/lock checks run before the slower provider fleet;
  a regression check prevents the workflow from reusing its named bootstrap DB.

## Workspace-wide coverage accounting — 2026-10-16

- Include all workspace packages when collecting Rust reports after the crate extraction. Report unmeasured Rust files in extracted libraries and app packages alongside the root, retaining the existing coverage floors and the distinction between unmeasured files and covered behavior.

## Stable customer lookup regression — 2026-10-16

- Search for the fixture customer’s complete name in the role/B2B acceptance test. A seeded random customer number can legitimately contain the short substring `Ada`; this must not be mistaken for a tenant/privacy or filtering failure. Keep exact identity and minimized-field assertions.

## Checkout and subscriber lock ordering — 2026-10-16

- Reproduce a two-replica checkout deadlock between product locks and an event producer touching a locked subscriber schedule. Create the four schedules with the tenant instead of on every commerce event. A held-scheduler regression fails before the repair and commits the event afterwards; existing delayed/quarantined migration state and late commits remain covered.

## Compiler boundaries, native tools and independent subscribers — 2026-10-16

- Extract real kernel, runtime, commerce, app sandbox and cognition-provider crates into a Cargo workspace. Keep existing native handlers as composition owners; dependency checks reject reverse domain imports. This is an initial compiler boundary, not a complete rewrite of every root handler.
- Use native OpenAI Responses/Chat, Claude and Ollama read tool calls with exact tool aliases, correlation IDs, bounded private continuation and current authorization. Preserve durable native task checkpoints and proposal review.
- Version four central prompts and record template/rendered digests in model usage. Generate request OpenAPI, TypeScript and WIT from the compiled operation registry; output DTO completion remains open.
- Add independent cognition/apps/flows/audit outbox checkpoints, isolated retry/quarantine and fresh-snapshot aggregate acknowledgement. Correlate native requests, SQL transactions, tasks, model calls and deliveries without logging bodies or capabilities. Migration 103 is not publicly applied by this documentation update.
- Remove binary multiplication from the final decimal-to-minor-unit currency boundary and test signed halfway/overflow cases. The broader floating-point pricing migration remains open.
- Replace the oversized README with a concise entry point, add the canonical status page and documentation hygiene checks, and move detailed instructions into scoped AGENTS files.
- Renew public original Storyfront iframe acceptance with simulated order RAC-b359e75d, German product labels, verified completion and a cleared original bag. Record the controlled-tab document pause separately; no real payment/mail/refund claim. Public Google sign-in/reload/logout passed; Apple's new callback remains rejected by its provider configuration.


## Connected furniture configuration — local implementation, 16 October 2026

- Connect an app-owned material library and dimensional surcharge to native company approval, checkout, private/shared saved-input lists, current-price reorder and selected package release. Preserve original accepted material snapshots and explicit source-currency fees on completed orders.
- Execute frozen positive/negative configuration examples before immutable save or installation. Share form/HTTP/MCP cart admission, enforce current channel and order-read authority, and publish minimized changes through the existing outbox/Flow consumer.
- Add the editable App Studio pattern, paginated material choices, localized expectation/purchase cards and native order navigation. Fix seeded-record staging clones and filter configured purchases before pagination.
- Preserve configuration controls and confirmation during repricing; refresh catalogue stock/prices after cart changes and purchase. Product detail and listing share the active configuration quote; completed-cart choices do not change prices for a new purchase.
- Use the common content-language selector and translation fields in installed app data: regional language codes, non-English main-language inheritance and untouched translations are preserved. Failed purchase-history pagination retains its current page.
- Local Chrome completed a German walnut/special-dimension simulated purchase for EUR 517 and showed an empty cart. Automated and local browser tests are separate from pending hosted and real-provider acceptance. Generalized entity/lifecycle extension, replay, source hosting, Crater, Shopware porting and Enterprise-cell gates remain open.
## Proportionate prototype verification — 16 October 2026

- Run PR verification once, cancel superseded revisions of the same PR, and distinguish documentation, ordinary presentation and full-system changes through a conservative complete Git diff. Retain full verification for backend, authentication/checkout, CI-policy, unknown or unavailable changes; renamed/deleted backend paths cannot hide in a documentation change.
- Keep the required check, unchanged frontend coverage floors and full-module gates. Nightly/manual runs retain the complete suite; fast paths do not claim new Rust/Python coverage. Add real-Git routing regressions and visible per-suite timing/unbuffered integration output.

## Public Studio and Experience acceptance — 16 October 2026

- Deploy Core PR 141 and private Experience PR 73; verify current public Shop Knowledge, illustrated app creation and native preview controls. No design test changes were saved or published.
- Complete a fresh Safari simulated purchase inside original Storyfront's native checkout: RAC-c10e5d2f, 24.90 EUR, German product name, confirmation and original bag clearing. Record controlled Chrome's paused iframe and visible timeout/retry separately; no real payment or external delivery is claimed.
- Make the embedding-contention fixture acquire its real lease atomically with bounded waiting instead of asserting after a racy idle snapshot; leave production admission and other owners' leases untouched.

## App documentation reconciliation — 16 October 2026

- Add one delivered/partial/open app-system map, with source owners and dated acceptance; connect it from README, handbook navigation, website and machine-readable discovery.
- Correct obsolete per-app-table and migration instructions to the fixed shared storage contract. Update durable-agent and enforced-database status without declaring the full business-capability concept complete.
- Put the latest recorded 16 October hosted acceptance before older release history; preserve earlier receipts and distinguish embedded simulated purchase acceptance from real settlement, restore or capacity evidence.
- Keep isolated source compilation, complete B2B configurator, generalized entity/lifecycle extensions, historical replay, managed runtime, fleet compatibility, Shopware porting and Enterprise-cell operation explicitly open until their actual acceptance succeeds.

## Connected merchant price boundaries — 2026-10-16

- Replace the clipped knowledge tab strip with grouped navigation and a labelled mobile selector.
- Rebuild AI price boundaries around approval modes, searchable native products, ordinary money/percentage units, progressive margin/cost controls and clear sandbox/revision feedback. Preserve native price-only limits and explicit per-product boundaries.
- Connect saved policy to product editing, the shared assistant, Rules & flows, settings and staging; respect current permissions and guard pending edits within knowledge navigation.
- Add a bounded, cursor-paged policy projection to the existing authorized commerce read operation. The merchant planner can read exact saved boundaries without an oversized whole-settings response. No new policy database, pricing engine or worker.
- Verify money scales, invalid inputs, stale revisions, read-only admission and connected actions in frontend tests; exact native pagination in Rust; policy read/model transcript and current guardrail execution in provider fixtures.


## Merchant-context assistant and reviewed catalogue intake

- Remove shopper/hard-coded-SKU welcome prompts from merchant Studio. Give the existing planner explicit merchant, current workspace, sandbox, main-language and current-rights context; offer source-driven catalogue setup rather than generic buyer advice.
- Add actual CSV upload, accessible product/shop URL extraction and described fictional products with editable previews, selected sandbox-only creation and optional existing media jobs. CSV remains deterministic; model output and sources are untrusted.
- Reuse Rust native creation/history/knowledge/outbox, shared inference quotas and the canonical API/MCP contract. Add bounded input, line-specific localized CSV errors, public DNS-pinned egress, stable creation IDs, exact retry reconciliation and locked settings-revision admission. No new tables, runtime or queues.
- Correct direct product navigation across an explicitly chosen sandbox without retaining a target on another shop. Add native CSV/release, model/image, durable-worker and browser/component regressions. Local synthetic verification is distinct from real-model quality and public deployment.


## Understandable app ideas and explicit agent handoff

- Replace the technical-first business-goal screen with a plain-language idea brief, example starting points, optional requirements, visible agent/design next steps and a three-step private-preview guide. Keep inherited fields visibly editable.
- Reuse the existing agent drawer and composer for an explicit editable handoff. Bind pending requests to the current app/sandbox, consume once, and do not automatically invoke inference, export a task or change a Manifest. Codex/Claude retain the existing task and reviewed-import path.
- Collapse optional pure-rule checks, distinguish frozen expectations from actual execution results, and explain an empty set without implying that the whole app failed. Existing rights, frozen cases, private versions and native runtime stay authoritative.

## Guided app creation

- Put app name and compact content-language context first. Group native placements by shop, purchase/account, administration, POS and B2B; illustrate each with a location sketch and specific icon. Keep a removable selected-area summary and explicit zero/six-selection guidance.
- Collapse generated identifiers and explicit agent access into technical options; open invalid identifiers for correction. Reuse normal Manifest compilation, private editing and immutable sandbox versions. Correct missing borders and dark appearance by using Studio theme tokens.

## Direct shop-design interactions

- Insert illustrated built-in and installed-app elements at visible preview boundaries; reorder via captured mouse/touch drag or native drag fallback, section arrows, and page-tree controls. Remove sections with in-canvas bin controls and undo/redo using the same private draft. Published storefronts receive no editor controls.
- Make reference URLs and design/screenshot upload visible in the existing agent rail. Bound and reduce large images locally, preserve earlier references on failure, keep source-copying opt-in, and fence delayed proposals against newer edits and workspace changes. Existing Rust inference, revision-bound tasks, rights, app storage and selective sandbox publication remain authoritative.

## Browser continuation follow-up

- Add explicit same-account browser continuation for interrupted Studio editors. Recheck the native session, current shop membership, candidate proof and editor generation before accepting; retain private drafts and never replay failed writes.
- Ignore delayed 401 responses from older accepted browser proofs and fence pending initial profile reads against explicit sign-in. Preserve refusal of cross-account browser adoption.

## Hosted acceptance follow-up

- Complete the coordinated hosted shared-app-storage cutover after a fresh backup and stopped old Core. Retire eight verified legacy tables; confirm four fixed forced-RLS tables after new installations, private page publication and three public simulated checkout flows. Record results and explicit acceptance boundaries separately from local verification.
- Show the supplied shop name in an unconfigured standard storefront instead of its technical address. Reuse the existing tenant-scoped public company projection; preserve explicit brand translations, legal identity, settings revisions and receipt issuer snapshots.

## Shared managed app storage

- Replace per-shop/app/model SQL tables and indexes with four fixed shared tables, logical model versions, typed JSONB records, bounded lookup/unique projections and real tenant-aware references.
- Preserve existing API/MCP/Flow/UI, CAS/history, native hook/configuration pricing, public pages/forms and selected sandbox publication. F5 resets only scoped private rows.
- Add verified maintenance migration of populated existing models/relations with original IDs/revisions, quota/document retention and safe abort controls; old Core writers must be drained. Production cutover is not implied by local verification.
- Keep existing package/model/field/index/row/byte caps; table count does not prove unlimited throughput.
- Correct a reproduced planner conflict exposed by the full CI run: checkpoint validation re-admits the exact supplied document evidence rather than re-running an availability-dependent search. Real embedding-admission changes no longer stop unchanged work; archiving a supplied private source still stops before an executable proposal.

## Durable merchant planning — published, 15 October 2026

- Extend native tasks/conversations with private context and completed inference checkpoints, actor/scopes/credential-kind ceilings, fenced leases, uncertainty, cancellation and explicit revision-bound continuation. Do not store bearer credentials or introduce a second queue, planner or approval path.
- Recheck current membership, session/key, shop/stage and previously read evidence before continuation. Kill/restart a real Rust worker during a synthetic provider call; completed steps are reused and revoked/withdrawn inputs stop late results. Only native approval changes the product.
- Submit Studio chat in the background and restore run progress on reload. Fence late responses by account/shop/stage/conversation; show localized progress and explicit uncertain-call controls. Accepted sends are not restored as retries after a separate refresh failure.
- Share HTTP/MCP run operations through the native capability registry. Deduplicate same-actor request IDs, including parallel retries at the final daily quota; preserve synchronous planning errors. Keep read-only metadata conservative and private checkpoints out of API/events.
- Add the Rust `agent-worker` role, bounded per-tenant admission and migration 100 on existing operational tables. PR 135 passed both exact-head verification runs and is publicly deployed. A real read-only task finished after a browser reload and returned the current stock. Arbitrary app effects are not resumable.
- Keep new/resumed run quota admission and task persistence in one transaction; verify the full durable worker flow through a real one-backend transaction pooler. Propagate tenant scope into native collector children and recheck live shop status before service egress. The connector no longer reads Core tables directly.

## Browser session boundary — published, 15 October 2026

- Adapt existing merchant/platform and separate tenant customer ledgers to host-only HttpOnly cookies, exact origins and per-tab anti-CSRF/session fences. Explicit API/MCP bearer contracts remain compatible; browser authentication JSON contains no opaque bearer.
- Keep passive session/profile responses free of cookie mutations and pin customer response handling to the originating tenant and session generation. Late successes/errors cannot overwrite or clear a newly accepted identity. Legacy credentials leave browser storage and remain memory-only until the next explicit sign-in/handoff.
- Use the shared transport for platform administration, private previews, native MCP, binary documents, refunds and final checkout. Failed sign-out stays visible instead of faking success.
- Restrict scripts on every response from the merchant credential origin to build-owned assets; preserve the existing renderer framing policy and separate-shop autocomplete. Shared checkout retains manual address entry. Add real HTTP/MFA/customer/negative cases and delayed-response frontend regressions.


## Authenticated database authority — production enforced, 15 October 2026

- Separate restricted tenant/system connection pools within the existing process and fleet budget. Ordinary serving no longer requires the migration credential.
- Bind transaction-local tenant, actor and personal-session context to the actual SQL login through short-lived signed tickets; keep tickets out of SQL query text. Add restrictive policies alongside existing row/actor checks, narrowly admitted identity reads and canonical language registration.
- Keep app model changes in the native system owner; tenant SQL cannot own tables, disable RLS or create schema objects. HTTP and MCP developer staging share trusted native admission. The subsequent migrations 101–102 replace the earlier per-model tables with the fixed shared store; see the shared-storage release above.
- Add migration-only configure/activate/status/rotate commands, staged rollout, startup role/policy audits, minute refresh and retiring-key overlap. No production credential is created by migration or application startup.
- Repeat actual two-replica runtime, restart, current-rights, inventory, documents, app and selective release flows with separate logins. Add actual tenant-connection attacks, private actor substitution and signing-key rotation tests. SQL/cryptographic integration remains tested, outside the selected pure Lean proofs.
- Complete the approved hosted cutover: restricted distinct logins, effective PUBLIC TEMP removal, signed pools, connector upgrade and removal of its obsolete Core-table grant. Activate database enforcement and restart without the staged exception. Native status reports `enforced=true`; the temporary maintenance administrator reference is removed. A new simulated checkout, Studio session reload/order read and saved agent task passed. The new embedded-browser checkout check remains blocked in Browser Use and is not counted as a pass; the prior release's embedded check remains historical evidence.

## Product content and inventory concurrency — published, 15 October 2026

- Preserve aggregate product revisions and add a content clock through additive migration 098. Existing replicas advance it during rolling releases; stock-only purchases/releases leave it stable.
- Native HTTP/MCP content-only saves preserve current stock under the existing row lock. Explicit quantities and legacy clients still require the current aggregate revision; stale content reports the appropriate revision pointer.
- The Studio omits untouched quantities and refreshes current stock after saving. History restoration and selected sandbox publication retain live inventory and exclude operational clocks from configuration digests.
- Exercise actual two-replica purchase/content-save/cancellation/MCP and stale-write rejection, existing catalogue/history/staging/currency/translation paths and the real product editor. This does not add a second inventory ledger or change checkout money representations.

## Business goals and executable app examples — merged, 15 October 2026

- Extend the existing Manifest with optional versioned, localized intent/assumptions and bounded frozen pure-commerce cases. Keep legacy serialization unchanged.
- Run declared examples in the actual isolated WIT component before development save and native installation; traps/mismatches block mutation with a precise case pointer. Preserve cases across AI presentation edits, staging and selected release.
- Bind Studio connection presentation to the current shop/sandbox during render, avoiding premature failure messages and the preceding scope’s connected view before replacement requests start.
- Add a compact Business goal tab to App Studio, keeping the contextual agent drawer and the same visual/coding definition. Cards distinguish expected outcomes from verification claims; content inherits the configured shop language.
- Version the snapshot-pricing example package as 1.1.0 with five deterministic cases, including JPY and validation. Actual checkout, tenant isolation and publication regressions retain their native consumers. Human confirmation provenance, historical replay, managed source builds and fleet compatibility remain open.

## Shared operations and reliability — released, 15 October 2026

- Move native input schemas, discovery and bounded agent-read policy into one immutable operation registry; retain boxed domain dispatch and current domain/object/PII rights. Reject duplicate native names and remove duplicate B2B registrations.
- Share native/app tool metadata; support optional bounded declared app result contracts without changing legacy package digests. Reject invalid results without exposing payloads or suggesting automatic replay of ambiguous writes.
- Add typed safe error kinds, explicit scope/JSON Pointer/current app-record revision and distinct JSON-RPC request/method/parameter/server errors. Enforce native MCP schemas including nullable values.
- Escape quoted SQL field names in release builds. Add durable per-tenant outbox scheduling fairness while preserving existing events, retries, poison-event isolation, Flow/app consumers and forced RLS.
- Record remaining security, money, storage, agent-run and compatibility work explicitly. Adopt the connected business-capability direction without claiming managed microVM/build hosting or fleet-wide replay has already shipped.

## 15 October 2026 — connected App Studio workbench

- Multi-select assistant placements create ordinary editable surfaces in one app; native checkout mounts join global header, homepage, product, cart, account and page elements.
- Illustrated toolbox, stack/grid drag/drop, bounded resizable panels, directly editable form-field captions and a contextual AI drawer reduce hidden designer behavior. The drawer retains unfinished prompts; advanced schema/import tools stay collapsed.
- UI behavior reuses the existing Flow topology over the bounded AST; the existing Flow Builder remains the server automation owner.
- Versioned setting declarations configure installed apps through the existing encrypted digest/CAS-bound secret store. Credentials remain live-only, redacted on reads and absent from agent exports/public payloads.
- Searchable, grouped permissions and properly spaced key forms support explicit non-expiring keys for current personal administrators. Creator membership intersection and immediate revocation remain in force; integrations cannot create permanent children.
- New package IDs and declared indexes have bounded schema admission. The new permanent-credential decision is extracted to Lean; SQL, cryptography, remote providers and UI behavior remain outside that proof.


## Visual elements and one agent workspace — 15 October 2026

- Replace the sprawling inspector with Edit / Elements / Agent / History, a compact page-and-section tree and graphical page templates. Shared Tiptap controls now have small icon buttons and a single extra-formatting menu in every host.
- Add searchable illustrated component cards. Installed apps declare `storefront.block` native surfaces; pages store stable `{app,surface}` references and reuse existing public registry, localization, action grants and native renderer. No app source is copied into host directories.
- Use shared agent controls in App Studio and Shop design. Native AI retains the centrally configured inference service; Codex/Claude Code use credential-free task export and returned-result review, not background execution. New HTTP/MCP task/propose contracts share current sandbox, rights, revision checks, proposal/apply and publication owners.
- Server-narrowed read-only preview grants reject writes. Real PostgreSQL tests cover app-owned elements, own/foreign/private/inactive admission, selected release, explicit review and stale revisions. Browser acceptance includes inserting/saving a real Care knowledge app element and preparing a Codex task; native AI inference uses synthetic model fixtures.
- Public native app elements follow the editor’s selected content language instead of the browser preference; a fifth-language regression preserves the independent interface setting.
- Align all-source coverage accounting with app-owned test directories; retain runtime coverage floors and negative architecture controls.

## Preview-first shop design — 15 October 2026

- Show the existing native storefront immediately and select saved home pages automatically; remove the blank new-page prerequisite and oversized introductory layout.
- Use shared native header/hero/product/footer views in an isolated responsive canvas, with contextual properties, on-demand page navigation and persistent save controls. The design preview starts no cart, checkout, tracking or AI session.
- Open publication review in the actual editor sandbox; keep native app saves/history/release, fork inherited home pages only on edit, preserve actual locale text and product-media selection, and correct the rich editor's language-code-as-prose fallback.
- Keep session-bound merchant previews on their shared origin instead of redirecting away from the host-bound cookie. Add app-owned UI regressions and channel/locale transport checks.

## Hosted runtime separation — 15 October 2026

- Switch hosted Core `5e4c18b` to a restricted, non-owner PostgreSQL login with mandatory RLS, separate runtime/listener connections, migration-only owner access and disabled bootstrap authentication.
- Preserve the existing platform encryption key when splitting secret groups; remove the temporary diagnostic job from the new Core-only secrets.
- Verify actual runtime flags and database identity, direct SQL tenant denials, personal sign-in, native shop provisioning, simulated checkout, stock/cart effects, Admin order/customer projection and completed default order Flow. Paid provider settlement and exhaustive security/failover checks remain separate.
- Document managed database administrator/table-owner separation and the hosted transition checklist.

## Personal workspace and visual standard-shop design — 15 October 2026

- Personal, revisioned work areas with role-aware presets, movable cards, safe pinned grid filters, goals and existing proposal review. Goal-to-Flow creates an inactive native draft.
- App-owned standard storefront editor with one preview/published renderer, localized Tiptap sections, products, theme inheritance, pages, articles and forms; original private Storyfront stays original.
- Public app publication projections enforce channel, status and start time. Private append-only form intake validates the published definition and native cart, then uses existing outbox/Flows; responses require customer PII rights and never become release units.
- Shared bounded app-record history with original read scopes, actor/source, CAS restore and current-field projection. Package-before-record fences protect concurrent saves/releases.
- Central inference prepares source-aware design alternatives as existing review tasks; explicit sandbox approval, revision checks, reference egress/image bounds and enforced style/content/structure selections.
- Native PostgreSQL, synthetic-model, browser and frontend regression evidence and illustrated tutorial added. Real providers, production settlement and whole-business autonomous goal completion are not certified by these fixtures.

## Channel and Storyfront setup — 15 October 2026

- Type-first responsive channel cards, relevant visibility fields, inline validation,
  readable review and an explicit post-save next step; shared localized content fields.
- Marketplace Studio opens inside the current workspace, uses native app consent and
  preselects the originating channel. Installed-app deep links no longer open the library.
- Storyfront self-service connects an existing Core shop/channel through the private
  Experience service and original Studio; current rights, enabled languages, revisions,
  durable retries and publication admission remain explicit. No duplicate commerce shop.
- Illustrated setup guide and local browser/HTTP/queue regression boundaries documented.


## 14 October 2026 — coherent settings and native Admin creation

- Group and search shop settings by foundations, markets/pricing, checkout/fulfillment and customers/business; keep domain-specific shortcuts permission-aware.
- Repair currency card padding, scope/language toolbar, responsive navigation and catalogue-job permission visibility. Load translated-field and language-picker styles from their shared owners so direct editor entry looks the same as navigation through settings. Give shared B2B customer pickers the complete form width, separate name/email and remove default fieldset frames.
- Create CRM profiles and default billing/shipping addresses atomically through native Rust owners, with history/outbox and idempotent retries; no customer credentials are issued. Keep auto-filled address company names complete while preserving explicitly different recipient data.
- Build actor-private manual-order quotes from bounded customer/product lookup, addresses, channel language/currency and native coupon/method pricing. Explicit review binds the exact total and revision before shared checkout.
- Enforce final manual/simulated payment mode under native locks, preserve original customer binding, block stolen private tokens from checkout/logout/downloads and serialize settings/channel/customer/cart changes and same-customer orders.
- Document configuration gaps and the financial/operational sandbox boundary; add real API/MCP/PostgreSQL and UI regressions plus an extracted small admin-payment admission proof.

## 14 October 2026 — hosted AI/source catalogue onboarding

The separately deployed hosted SaaS wizard now offers a reviewed initial AI or
URL-imported catalogue alongside empty and sample shops. Shared preview/approval,
translation, native import and optional media jobs keep commerce data in Rust;
ordinary creation does not initialize Storyfront. Document limits, ownership,
retry checkpoints, explicit native money/stock and actual fixture proof boundaries.


## AI-first website and connected handbook — 14 October 2026

- Add seven ordered handbook paths, chapter/outline navigation and ranked search over every published Markdown source.
- Keep Markdown and the existing verified Pages publisher authoritative; the website consumes that public publication through its isolated apex-only facade.
- Localize handbook interface and reading-path descriptions in English, German, French and Spanish; retain and label original English technical articles.
- Refresh README screenshots from the actual blue Veyndo UI and explain the synthetic/local-model capture boundary.

## Unreleased — EDI identity and hosted RLS evidence

- EDI exports fingerprint the actual serialized document and native source identifiers; operational notes no longer change an identical export's identity. The regression uses the existing native order-note API, and the implementation stays app-owned.
- The 14 October read-only audit found no mandatory RLS switch or separate hosted runtime credential. The authorized 15 October hosted transition closes that dated gap; see the entry above for its targeted live verification and limits.

## First visitor and contributor entry — 14 October 2026

- Add one connected first tour, an agent workshop and a scoped public roadmap.
- Add an isolated loopback-only container tour without a local Rust/Node toolchain.
- Publish the existing Rust image from protected main after the required PR verification and an actual container/HTTP smoke check; preserve immutable source tags.
- Make actual recordings and first contribution tasks visible from the README and docs homepage.
- Add first-tour feedback and a private local GitHub traffic snapshot tool.

## Historical customer ownership — 14 October 2026

- Remove email-only account ownership for old guest orders. Account history,
  issued PDFs and paid download consumers share the native immutable customer-ID
  predicate; a newly registered email cannot claim historical guest purchases.
- Preserve admitted CRM lookup and exact original cart-token paid downloads.
  Do not guess legacy identities or rewrite old financial snapshots.
- Add real failing-before/passing-after registration/order cases and actual
  historical paid-file/PDF denial, guest-capability and merchant-access regressions
  in the existing isolated suite registry. Keep SQL safety and partial proof limits.
- Prevent a typed guest email from forging verified-purchase badges or reserving
  another buyer's review identity. Review-count rules consume stable account
  submissions; append-only migration 093 withdraws unverifiable historical
  email-derived badges while retaining text, rating and moderation.

## Repeated cross-component audit and history discovery — 14 October 2026

- Align advertised MCP history tools with the native entity read/write/PII
  conjunctions. Write-only roles no longer see unusable restore commands and
  PII-denied customer/order/B2B readers no longer see private history operations.
  Actual snapshot access remains guarded by its existing native owner.
- Share the canonical history entity registry and PII classification with the
  schema and invocation. Add failing-before/passing-after narrow-role HTTP/MCP
  counterexamples without another identity, history or release subsystem.
- Refresh the complete component and version/sandbox status matrix, 49 isolated
  suite checks, private Experience's 230-test check and explicit open boundaries.
- Correct the documented integration registry to 85 suites; distinguish provider
  fixtures, build warnings, selected proofs and source tests from hosted acceptance.
- Give the anonymous hosting verifier bounded diagnostics for non-JSON/wrong-status
  replies. Preserve failure rather than claiming an edge denial proves native
  application admission; add actual failure-preservation tooling regressions.
- Correct the registration probe to reach the native closed-signup policy with
  the proper DTO shape but deliberately invalid email/empty password, preserving
  its inability to create a shop. The public anonymous smoke check passes.

## Shared agentic Studio grids — 14 October 2026

- Replace fixed order/product/customer lists with one configurable grid: draggable
  and keyboard-orderable columns, visibility, density, server search/filter/sort
  and stable cursor pages. Preserve criteria through native detail navigation.
- Add reviewed natural-language filter planning via the central model and the same
  HTTP/MCP contract, with current domain/PII rights and replica-wide admission.
- Reuse the visual shell in declarative app tables, preserving native write forms.
- Add real isolated Store API/PostgreSQL/model wire regressions and translated controls.
- Support strict OpenAI nullable optional fields through the same validated planner;
  preserve false-valued filters and reject unknown null identity fields. Verify
  real HTTP/MCP provider response handling across a native restart.
- Add illustrated usage/ownership documentation, touch-safe popovers, false-valued
  filter chips and an always-accessible details action when the main column is hidden.

## System consistency and narrow-role boundaries — 14 October 2026

- Use knowledge scopes for source-document stage diffs/publication, protecting
  private source changes from catalog-only readers and enabling knowledge-only editors.
- Align automation import HTTP rights and MCP discovery with native scopes;
  write-only roles need no unrelated reads and channel roles cannot invoke rule writes.
- Add real HTTP/MCP/PostgreSQL regressions and an audit separating connected
  foundations from incomplete history, Storyfront, AI and release scope.
- Correct outdated group, event, scope, SKU/SEO and shipping documentation.
## Shopware-blue Veyndo identity — 14 October 2026

- Replace the lime logo/favicon/README artwork with #189EFF and share one blue UI palette.
- Apply readable blue actions and cool neutral light/dark themes across Studio, customer account, storefront and operator console; remove duplicated Studio palette overrides.
- Keep canonical vector copies synchronized and document the central token owner.
- Make the order workflow card use those theme tokens too, preserving readable
  status, cancellation and action text in dark Studio.

## Partial packages and provider-neutral shipping apps — 14 October 2026

- Split open physical packages through one native HTTP/MCP operation with current
  rights, tenant scope, order revision, stable replay and a shared fulfillment guard.
  Conserve line quantities, immutable price/taxes and stock; order completion waits
  for all packages. Delivery notes print only the selected package.
- Reuse private order receipts for immutable carrier PDFs, aggregate app quotas,
  customer-owned return downloads, tracking, activity and document/split Flow events.
- Freeze native package intent before an external effect. Unknown outcomes block
  allocation, dispatch and cross-provider substitution across process restart.
- Add specific delivery/document callback consent and own-job status reads without
  leaking inputs or leases. Manager lists redact results after action-right loss.
- Connect order-bound Flow actions to current personal identity and stable job keys;
  update the shipping App Studio assistant/example to this same generic contract.
- Keep provider protocols, credentials and UI in their app packages. This release
  deliberately ships no carrier adapter. Local fixtures verify the actual native
  job/PDF/tracking/Flow path without paid bookings or external credentials.
  [Usage, ownership, configuration and limits](docs/shipping-workflows.md).

## Personal account security — 14 October 2026

- Add native authenticator enrollment, expiring bounded challenges, replay-safe TOTP,
  one-use recovery codes and immediate personal-session/handoff revocation.
- Keep verified email recovery, credential revisions, private Experience continuations,
  operator/merchant sign-in and new-shop creation behind the same factor admission.
- Recheck private Experience cookies against native proof; refresh retry proof before
  brand/model work. Recover interrupted Studio handoffs without repeating credential changes.
- Keep credentials outside sandbox/release/history restoration. Use existing encrypted
  state and outbox for secret-free security-change events; extend selected Lean admission
  coverage without claiming cryptography, SQL or provider correctness is proved.
- [Configuration, source ownership and synthetic end-to-end tests](docs/account-security.md).

## Studio setup and reusable roles — 13 October 2026

- Fix POS/marketplace wizard validation across interface and content languages. New channels start in the shop main language; missing fields have targeted errors and accessible invalid states.
- Add an explicit App Studio overview return that retains the current draft and closes private previews.
- Persist localized tenant roles with standard defaults, CAS/history, immutable owner authority, reference-checked custom deletion and immediately current session/key/worker grants. Team delegation and acceptance serialize with role changes; retained overrides also require current delegation authority.
- Add domain scopes and shared readable permission selectors. Filter Studio navigation, direct workspaces and startup data; preserve normal reauthentication drafts. Protect full CRM/order/history/PDF data with the separate PII grant, and redact arbitrary Flow results for limited readers.
- Add central versioned B2B feature settings, an explanatory module landing, atomic guided company/unit/customer creation and bounded indexed customer search.
- Add real PostgreSQL concurrent-demotion, privacy, MCP and rollback tests, plus visible wizard, role-editor, App Studio return and limited-navigation regressions. [Usage, ownership and limits](docs/studio-access-and-setup.md).

## UCP B2B offer negotiation — 13 October 2026

- Advertise the versioned Veyndo B2B negotiation extension alongside UCP checkout, with a namespace-bound composed schema and configured hosted endpoint.
- Route buyer RFQs, counterproposal messages, original-cart offer acceptance/release and purchasing approval requests to existing B2B owners; retain the merchant Studio quote inbox, APIs, MCP, history and transactional Flow events.
- Select exact platform capability versions through bounded public HTTPS profiles, or an explicit vendor client shortcut. Profile compatibility never grants identity; current customer/unit permissions, foreign-object denial, CAS, expiry, budgets and final checkout guards remain native.
- Expose current purchasing blockers, original-cart quote reads, scoped continuation/order URLs and terminal quote state. Add real PostgreSQL/UCP purchase and denial regressions; preserve the selected-protocol and simulated-payment boundaries.
- Document the sequence, native operations, extension version and ownership; regenerate the Developer API catalogue and complete rendered source inventory.


## New feature video tours — 13 October 2026

- Add three silent 1080p tours with English captions: POS/shared orders/B2B, visual apps/working preview/Flow canvas/selected release, and marketplace content/consented visitor statistics/semantic journeys.
- Add an on-demand chapter gallery to the public website, linked README posters and complete transcripts/capture boundaries. Preserve the six existing workflow clips and original Experience/SaaS tours.
- Extend the existing player for independent tab groups, one active video and chapter seeking; verify complete rendered documentation, media hashes and caption timing. [Tours and provenance](docs/video-tours.md).

## MCP dispatcher stack repair — 13 October 2026

- Reproduce a real worker-stack overflow in Linux coverage CI on `pos.cart`. Select and return only the chosen boxed domain future before polling it; inactive domain futures no longer inflate the shared asynchronous dispatcher frame.
- Retain native permission checks and HTTP/MCP/agent contracts. Real POS and B2B PostgreSQL suites pass with a 1.5 MiB worker stack locally, without increasing the production stack limit. Coverage CI remains the release gate; future-size inspection alone did not detect this poll-frame failure.

## Connected feature audit and repairs — 12 October 2026

- Require each selected release unit's native rights; validate current Flow action permissions and rebind its publishing actor. Share native channel validation and initialize selected POS cash/pickup defaults.
- Reject direct analytics capture from staging/preview. Add inherited versioned enable/retention/intake settings, current-consent disclosure and matching report/Storefront admission.
- Expose B2B entity history over the shared MCP schema and company/unit Studio controls. Restore configuration with current revision and native allocation/hierarchy validation; financial history remains inspection-only.
- Clone/publish selected B2B company/unit policies and catalog selection through shared transactional writers, preserving live employees/spending and denying hidden/unauthorized changes.
- Include B2B method/currency dependencies and monetary-storage guards in existing configuration/release owners. Add actual PostgreSQL/HTTP and UI regressions; no new commerce ledger or plugin source relocation.
- Refresh owner documentation, README and complete rendered documentation. Audit matrix and boundaries.

## Visitor behavior intelligence — 12 October 2026

- Native consent-bound guest/customer observations reuse the PostgreSQL event ledger, authenticated identity and native orders; no parallel analytics service or tracker identity.
- Channel/window reports, coarse browser/device/language/referrer and separate visitor/destination countries connect to current semantic product relationships. Studio provides charts, linked graph and permission-gated timelines in EN/DE/FR/ES.
- HTTP and MCP share report/PII permissions; repeated events, cross-shop IDs, forged customer/purchase events, consent withdrawal, bounded intake and expiration are tested. Trusted geography remains an optional operator-configured ingress.
- Native storefront capture is included; headless/Storyfront adapters must explicitly adopt the consent-bound contract. No automatic model training or causal conversion claim. [Guide](docs/behavior-intelligence.md).

## Marketplace channels and independent Rust app — 12 October 2026

- Add a private integration channel type, native tenant-scoped product/channel projections and authorized paid-order intake. Reuse exact minor currency amounts, native guest customer snapshots, stock allocation, order history, outbox and invoice/PDF owners.
- Add app-owned Amazon Listings Items/current Orders 2026 API, eBay inventory/offer reconciliation and Kaufland signed product/unit/order-detail adapters. Preserve stable SKU identities and paginated retrieval.
- Add multilingual connection, offer, mapping-preview and structured source-order review UI. Per-offer translated contents, media, prices, category policies and explicit data-only attributes inherit from one native catalogue.
- Reuse current-consent app callbacks and native leased jobs; add bounded external responses, heartbeat, CAS transmission uncertainty fences, actor rights and no blind listing retries.
- Add a non-root Rust-only service image, operator setup, native App Studio sales-channel references, API/MCP/Flow action contracts and registered local-provider/PostgreSQL/UI regressions.
- This is not live seller certification, automatic full-catalogue stock propagation or complete marketplace accounting/fulfillment/refund synchronization; prerequisites and remaining scope are explicit in the marketplace guide.

## Focused cashier workspace — 12 October 2026

- Add dedicated register/fullscreen controls, bounded product/customer search, customer-number card scanning, visible addition feedback and native customer-price rendering.
- Add revision/actor/current-PII-bound customer selection with shared billing/group repricing; stale/deactivated identities are rejected at settlement.
- Add reasoned percentage/fixed cashier adjustments through the native tax allocator in both quote and commit, transactional audit and pre-order Flow events.
- Add read-only advice through the existing merchant chat and safely escaped 58/80 mm print layouts from issued immutable invoices. No physical printer, terminal, loyalty wallet or fiscal certification is claimed.
- Reject malformed scalar/array discount bodies with 400 before trusted-actor injection; preserve the authoritative cart and server process.
- Fix duplicate customer/discount controls after parking and resuming a cart; add a multi-cart regression and keep tender/completion visible while tools scroll.
- Fix stack exhaustion found in real MCP POS calls by bounding domain futures; preserve existing checkout replay fingerprints when the new optional fields are absent.
- Add isolated PostgreSQL/current-role/foreign-tenant, discount/commit/document/Flow tests, cashier UI regressions and one scoped extracted Lean guard.

## B2B creation and purchase acceptance — 12 October 2026

- Fix company and purchasing-unit reference generation: digit-led UUIDs no longer produce an ID rejected by the native organization API. One shared factory preserves the lowercase-first-letter, 32-character contract.
- Exercise both complete editor creation request paths with a digit-led UUID and the native identifier rule. All 447 frontend tests in 81 files pass.
- Forward the current tenant-scoped customer session on the final checkout command through the same shared identity helper as the Store API. This closes an actual browser-observed B2B purchase rejection without weakening server approval or identity checks. Guest/logout and foreign-tenant sessions have regressions.
- Request approval after native checkout review, refresh it without rewriting the cart and block purchase while approval is pending or the unit budget is exceeded. Changed totals/revisions invalidate review; direct form submission cannot bypass it. A complete local buyer/approver browser run saved RAC-f0646e6d (134.83 EUR), consumed the approval, allocated budget once and retained Bag 0 after reload.
- Publish an actual hosted company/unit capture after saving, reloading and reopening currency, budget, approval threshold, cost center and required purchase-order policy. This does not claim external EDI transport or a real payment.

## Modular B2B and independent EDI — 12 October 2026

- Add tenant-bound companies, unit hierarchy, current employee grants, private catalogs, exact-currency period budgets and original-quote purchase approvals.
- Add SKU quick order, owned/shared lists, RFQ negotiation, original-cart offers, unit order history and shared invoice/PDF access. Reuse native currency/tax, checkout, stock, payment, audit and outbox owners.
- Integrate Studio/account UI, content-language inheritance, private app references/surfaces, API/MCP and ten Flow events; extend the shared coding-agent schema and App Studio recipe picker.
- Keep EDIFACT/UBL/cXML codecs, partner mappings, native requisition import and immutable document export in an independent Rust app package. No second pricing, order or queue owner.
- Fix capability-dispatch stack exhaustion exposed by the POS/MCP regression; box new domain futures without increasing worker stack limits.
- Add native HTTP/PostgreSQL/tenant and app/gateway restart regressions, UI cases and two scoped Lean policies. Advanced B2B chains, partner-profile certification and network transports remain open, explicitly documented.

- Complete App Studio action/surface permission choices for B2B, POS and customer PII; test against the central native registry and preserve restrictive action allowlists.

## Native POS channel — 12 October 2026

- Add authenticated, cashier-bound POS channels and touch/scanner register UI, native variants, parked carts, currencies and coupons.
- Reuse atomic checkout, stock, orders, customer snapshots, shared payment-provider onboarding/jobs and immutable invoice/PDF owners. Cash tender/change use reviewed integer currency units; pending provider attempts remain pending until confirmed.
- Emit transactional POS events through existing Flow/app workers; expose private catalog/cart/receipt app surfaces to the same visual/coding-agent contract and POS tools to MCP.
- Recheck pause/location, role and cart ownership; deny public and generic-MCP bypasses. Add real PostgreSQL/provider regression cases and a scoped Lean cash policy.
- Document setup, architecture, ownership, permissions and limits. Offline sales, terminals, shift accounting and fiscal certification remain outside this release.

## App lifecycle, reference services and Experience admission — 12 October 2026

- Fix transient Studio login errors during loading while retaining conversation drafts.
- Filter selected-app versions, reconnect exact restored builds and allocate unused patch versions.
- Deduplicate validated native Save controls; support named order cases and confirmed status transitions. Hydrate standalone inputs before interaction and refresh the shared app registry with the workspace.
- Add generic app-owned workflow declarations with transactional immutable fields and current-package fencing.
- Share process/tenant/app network admission across actions, events, UI bundles and payment adapters; bound opaque guest bridge concurrency and stale completions.
- Complete the Returns lifecycle and an independent Rust ERP reference adapter with app-only forced-RLS receipts, signed intake, deduplication, cold restart and explicit uncertainty reconciliation.
- Project order callbacks from immutable integer currency/scale totals and native line items.
- Companion private Experience release normalizes reference URLs, validates all saved wizard steps before quota admission and returns structured localized errors with Retry-After. Public creation reached the original Storyfront Studio on 12 October; no new images or real charge were used.
- Refresh workshops, package deployment guides and trust boundaries. This does not establish whole-system proof, full coverage, every ERP integration or live payment-provider settlement.

## Illustrated app workshops — 12 October 2026

- Add five step-by-step tutorials: product advisor, private returns workspace,
  customer preferences, scheduled review flow and ERP handoff.
- Include twelve unretouched English browser captures, exact input values,
  coding-agent prompts, permission reviews, expected/denied cases and the shared
  private preview → immutable version → staging → selective release workflow.
- Keep examples linked to existing app-owned packages/assistants; no second
  runtime, service queue or core app implementation is introduced.
- Refresh README, feature/editor/reference guides, release inventories, homepage
  entry and machine-readable documentation links. Preserve dated evidence and
  explicitly distinguish native previews from live external integrations.

## 2026-10-12 — App-owned packages and readable designer

- Move editable returns/advisor/ERP patterns to ordinary plugin manifests.
- Keep Email/Google Analytics/Gmail/Slack business modules in their app folders;
  compile shared connector hosting only in its separate binary.
- Keep Storyfront bridge UI/styles/translations and GA storefront tracking in their
  app folders; include them in architecture, localization and coverage checks.
- Group the legacy PayPal adapter with its package; preserve existing payment and
  webhook behavior and explicitly retain its host-native compatibility boundary.
- Show passive translated table/form/control previews, semantic toolbox icons and
  distinct navigation icons, retaining selection, geometry and F4/F5 behavior.
- Document all-app ownership and prevent known source leakage in the CI structure gate.


## Connected workbench — 12 October 2026

- Standalone native inputs edit a unique form for the same model and record; ambiguous/unrelated bindings and protected references do not join. Typing remains local until the validated Save action runs.
- Native runtime raster rows grow to fit editor content instead of hiding short controls behind internal card scrolling; tables retain bounded scrolling.
- Native input controls reload persisted values on explicit refresh and clear stale record values; typing still makes no write.
- AI edits target the existing Manifest through bounded JSON Patch; host-assigned versions, atomic application, no-op rejection and unchanged schema/access guards replace whole-app regeneration. A real local Qwen task produced translated, order-bound controls; broader model quality remains unbenchmarked.

- Add editable Product advisor, Returns workspace and ERP handoff patterns to the existing visual App Studio.
- Preserve host-object filters when adding or rebinding visual data controls; missing context prevents unfiltered requests. The actual order-bound case save is browser-verified.
- Review model proposals and coding-agent imports before replacing the canvas; stale drafts/environment changes prevent acceptance.
- Expand native generation controls and the local app output ceiling; retain existing storage/access/service/event contracts.
- Route approved whole-catalogue translation proposals into the existing durable draft queue, with a direct review link and idempotent replay.
- Explain consent-bound personalization and prevent cross-shop/cart state or delayed-response reuse.
- Companion private changes checkpoint completed imports and protect payment referral replay/disconnect state.
- Architecture, usage, tests and precise remaining boundaries. Local fixtures are not live-provider or hosted acceptance.

## Storyfront connection consent — 2026-10-09

- Fixed the Storyfront workspace's Add integration button: it now uses the same
  package-permission review as Apps rather than sending an unapproved installation
  that the core correctly rejected. Successful installation or activation refreshes
  the shared app-surface registry immediately.
- Installation errors remain in the review dialog for retry. Activation errors keep
  the existing control available. Installed connectors without a configured service
  explain the missing setup in English, German, French and Spanish instead of
  repeatedly offering installation. Managed Experience discovery stays unchanged.
- Added regressions for complete consent, cancellation, rejected installation,
  revision-based reactivation, read-only access and workspace switching.

## Checkout continuity — 2026-10-09

- Public mobile acceptance: RAC-faa7dde0 / 44.80 EUR, German saved product name,
  cancellation preserving the original Bag and confirmed Bag 0 after reload.
- Refresh public release documentation and actual embedded-checkout/Studio screenshots.
- Return native checkout close/Escape cancellation to its registered Experience parent;
  keep ordinary checkout local and preserve the cart on cancellation.

- Reuse the native checkout inside registered Storyfront shop domains.
- Save localized parent/variant product labels in immutable order snapshots.
- Send shopper-only completion receipts for server-verified original bag reconciliation.
- Add actual PostgreSQL origin/isolation and localized order regression checks.
- Companion private integration adds recognized-account sign out and localized original Studio overview states.
- Real payment redirect/3DS acceptance remains separate from simulated checkout tests.

## Original public Storyfront acceptance — 9 October 2026

- Replace the reduced hosted Experience editor with the original private Storyfront Studio, Cinematic renderer and workers on the existing Experience service. Keep private source and provider credentials out of public Veyndo.
- Record a fresh AI demo catalog with three generated product images, original review/build/Go live, persisted brand edits, a real German product-answer scene and a 390px responsive check.
- Verify original Bag → canonical checkout → saved simulated order RAC-4aed0976 (54.70 EUR). Return-to-shop uses canonical hosted navigation instead of retaining the standard SPA; local navigation remains unchanged.
- Document canonical Core ownership, mounted public API admission, one-use checkout handoff, source pins and actual browser screenshots. Preserve dated legacy observations and explicit upstream localization, provider and production-capacity limits.

## Native Experience checkout destination — 9 October 2026

- Keep one-use checkout transfers on the shared Core `/checkout` page through cart consumption, payment and receipt. Canonical shop redirects previously sent the transferred customer back into a mounted Storyfront instead of opening checkout.
- Preserve existing tenant/channel scope, ticket expiry, single-use consumption and cart-token rotation. Legacy transfer URLs remain supported; ordinary product URLs still upgrade to their shop subdomain.
- Exercise the actual HTML entry and PostgreSQL handoff in the existing integration suite, plus frontend redirect regressions. This routing repair does not implement or validate a live payment provider.

## Hosted public frontend API routing — 9 October 2026

- Delegate the reserved `/api/v1/...` public frontend namespace only on an operator-mounted shop hostname. Original hosted Storyfront commerce/session APIs previously returned an unregistered-Core-API 403 before reaching their renderer.
- Preserve central tenant/channel, paused-shop, private-preview and resource admission; registered Core routes and merchant credentials remain isolated. Real HTTP/PostgreSQL regressions exercise GET/POST bodies, query strings, forged scope, unmounted hosts, paused shops and read-only private previews.

## Native Storyfront release packaging — 9 October 2026

- Fix the production image build: historical app manifests used by the canonical upgrade/approval contract are now copied into the Rust build stage. They are existing reference inputs, not a restored Python runtime or a second app registry.
- Add a CI dependency-closure check for literal Rust compile-time includes, with a negative control reproducing the eight missing manifests from the failed public build.
- The older publicly deployed Core lacked the confirmed-claim intake/compile endpoints required by the private original Storyfront adapter. Update the tested Core through the existing backup/migration/release workflow before claiming native public integration.

## Connected intelligence, app ontology and acceptance — 9 October 2026

- Automatic tenant-bound embedding intake/model rebuilds, pooled Qdrant, lexical/dense fusion, optional reranking and self-hosted OpenAI-compatible serving. Forced-RLS lexeme projections narrow current candidates without bypassing source admission.
- Authorized agent read rounds, native SSE progress, shared AI admission, source-bound reviewed claims, signed public facts and saved fact-based categories. Product answers recheck all supplied sources; buyer advice rechecks channel-visible native facts and explicit preference consent after inference.
- Price guardrails/daily autonomy budgets, fixed-horizon layout experiments and opt-in document-event extraction reuse existing approval, Flow, outbox and knowledge owners. Broader autonomous writes, token streaming and continuous extraction remain open.
- Optional app-owned ontology maps share one visual/coding-agent manifest and current API/MCP/planner grants. Added the multilingual ontology-care example. No parallel app knowledge database.
- Private Experience pins this merged Core and consumes confirmed public claims through the original Storyfront compiler; original native worker/provider and free-prose binding gaps remain separate.
- Refresh README, release/testing/formal guides and public site; publish exact formal/coverage evidence and a detailed acceptance record. Correct stale core-RLS and module/suite-count descriptions.
- Fix merchant-registration slug validation for modern browsers; add valid/invalid slug regression coverage. Repeat the full original Storyfront suite and actual product history/app publish journeys.
- Fix the real mail/Flow regression fixture to honor the existing native PostgreSQL selector instead of hard-coding Docker; the same fixture retains Docker CI support.

Detailed changes, tests and limitations. Historical recordings and performance measurements keep their original source/date.

## Request hotpath and delivery — 8 October 2026

- Reuse one fresh server-owned domain/tenant/staging/status/channel snapshot per request, with current personal credentials and immutable hosted mount binding. No status or permission TTL cache.
- Remove native public-asset identity SQL; ship deterministic gzip/Brotli build variants and secret-free API compression with correct negotiation, ranges and stream exclusions. Hosted/private assets retain admission.
- Borrow decoded settings through immutable Arc handles; batch inventory deduction/allocation/release using persisted quantities and sorted locks.
- Consolidate dashboard facts and bound parallel reads to three branches. Historical currency separation and cancellation idempotence retain their contracts.
- Publish a matched 9,000-request local comparison with zero errors, raw samples and unchanged business fingerprints; no universal speedup or production-capacity claim. See [the measurement and scope](docs/read-performance.md).
- Add two Lean properties for native-asset admission and explicit review locks for embedded SQL/build inputs. SQL, providers and browser behavior remain unproved.

## Rust standard services — 7 October 2026

- Ported bundled Email Delivery, GA4, Gmail, Slack and OAuth/export state to an independent Rust service; existing app, Flow Builder and MCP contracts are preserved.
- Replaced local SQLite with encrypted tenant/app-bound PostgreSQL records, forced RLS, distributed lease-fenced claims and per-tenant/app quotas. Ambiguous external delivery is never automatically resent.
- Added compiler-typed mail configuration, verified SMTP STARTTLS/TLS and Resend/SendGrid delivery, atomic offline migration, actual multi-process/provider regressions and the extracted Lean retry predicate.
- Archived the previous Python implementation as a migration comparison oracle. Python remains in development tools and independent app examples, outside the first-party central runtime. See [the architecture and language audit](docs/rust-services.md).

## Veyndo identity — October 2026

- Renamed the public repository, Rust crate/binary, frontend package, Docker images, MCP identity and documentation to Veyndo.
- Added the original Veyndo V/dune vector mark, light/dark wordmarks, shared Studio/operator branding and favicons.
- Preserve existing shop identities, browser sessions and database volumes; fresh installations use Veyndo names.
- Recaptured current English README views and added a public-brand consistency check.

## Unified content translation editors

- One shared content-language picker and one field per value across product/SEO,
  attachment, category, tax, method, rule/campaign/channel and graphical flow editing.
- Main-language inheritance for simple and graphical flow instructions and file
  titles, dynamic enabled content locales and localized storefront file labels.
- CI rejects new stacked language fields; regression checks cover preservation,
  explicit blanks, Spanish inheritance, Italian and regional variants.
## 0.5.0 — prototype release

This release packages the current experimental commerce slice. It is not a
production-readiness or complete Shopware-compatibility claim.

- Modular Rust commerce core and multilingual storefront/Veyndo Studio.
- Personal users, independent workspaces, invitations and merchant roles.
- SKU variants, quantity prices, review moderation and configurable demo checkout.
- Durable PostgreSQL storage with Apache AGE and pgvector.
- Merchant-approved proposals, local inference and optional cloud adapters.
- Partial MCP/UCP bindings and bounded Wasm B2B purchase policies.
- Original Shopware pricing/context/tax comparisons and first-start policy fix.
- Versioned app examples, shop intelligence, separate worker roles and a PayPal Sandbox adapter.
- Sandbox verification uses local contract fixtures; live Sandbox traffic is unverified.
- Clear commerce-first quickstart, searchable guides and contributor information.

Payments are simulated, manual or Sandbox; no real money is charged. See [feature overview](docs/features.md),
verification record and current CI for exact scope.
