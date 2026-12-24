# Release notes

These notes describe the V5 development branch. What was tested and what is still open is on the **[status page](status.md)**.
The [changelog](../CHANGELOG.md) names the changes with their routes and migrations.

## One shop describes, sells and runs its business · V5, 24 December 2026

A shop publishes a business model, sells it, runs it, tries a change to it and takes it along. [How the parts fit together](architecture.md).

### Sell what you published

- **Published offers.** Checkout sells the version of an offer that is on sale, at its price. A cart line that differs is refused with a reason.
  An offer has a [name](modular-business-models.md#the-name-of-an-offer) in each
  language of the shop, and orders and contracts keep the name the buyer read. One that combines several models is ordered on its own;
  beside other goods the shop starts a second order for it.
  Each order becomes one agreement that keeps its own model, price, tax and due dates. A subscription starts from the
  [plan its buyer agreed to](subscriptions.md#the-plan-the-buyer-agreed-to-holds).
  [What a shop sells](modular-business-models.md#what-a-shop-sells)
- **Parts that belong together.** An offer of several models states how its parts belong together: one waits for another, the buyer chooses
  one, a part comes later by itself, two share a booking, partners get a share of what was paid, one ends with the other. Such an offer can
  be a part of another one. With a choice or with shares it also renews by a subscription plan. One part of an
  order can be ended after a preview of what goes, what stays and whose money changes. A booking that is too short for its access is refused
  before payment.
  [Relations between the parts](modular-business-models.md#relations-between-the-parts)
- **Several kinds of promise.** Delivery, rental with deposit, access, time slots, metered usage and services are steps of the
  order. Paying, delivering or returning settles the steps they belong to; a person confirms a service.
  [Merchant operations](merchant-operations.md)
- **Portals.** Customer account, company portal, partner portal, counter and staff view show the same offers and records.
  Employees of a partner with the right **Partner payouts** see its share. [Companies as partners](b2b-commerce.md#companies-as-partners)
- **Money a partner owes back.** After a refund the shop records what the partner paid back, or deducts it from the next payout.
  [Money a partner owes back](modular-business-models.md#money-a-partner-owes-back)
- **Money that is unclear.** A payment operation without an answer is not sent again. The worker asks the provider, or a person decides under
  **Payments → Unclear**. [Payments](payments.md)
- **Returns by piece.** Withdrawals and returns cover single pieces of goods. A refund settles its amount in the same books, wherever
  it came from. Goods that come back without a withdrawal are recorded at the order: which pieces, how many the stock gets, and whether their
  price goes back. This also works for a finished sale at the register.
  [Goods that come back](merchant-operations.md#goods-that-come-back-without-a-withdrawal)

### Run it in Studio

- **Navigation from your business.** The sidebar and the start page follow the active models and your rights. [Studio interface](studio-interface.md)
- **Lists from a sentence.** Describe a list, for example the rentals due today. It is stored as data and opens without a model.
  [Saved views](saved-views.md)
- **What is due happens by itself.** A worker closes the billing periods of agreements that state an interval, and marks late obligations. Flows react to both.
  [Rules and flows](automation.md)
- **Who may bind what.** Mandates limit amounts, need a second person above a threshold and count parallel actions correctly.
  The limit a customer gives a personal agent and the budget of a company unit are such mandates too. Only a person approves the
  purchase of a colleague. [Mandates, budgets and approvals](kernel-authority.md)

### Change it without breaking it

- **One release.** Model, offers, pages, apps and flows are tried in a sandbox and go live together or not at all. The release says how many
  agreements stay on the old version. What somebody changed in the live shop meanwhile stays; where both changed the same place, you decide.
  [Release a model](modular-business-models.md#release-a-model-from-a-sandbox)
- **One step back.** A preview shows what taking a release back would do. Then the shop is what it was before, without what you changed since
  being lost. Orders, payments, stock and agreements stay. [Take a release back](modular-business-models.md#take-a-release-back)
- **People and AI edit the same page.** A proposal is merged with what you changed meanwhile. Where both changed the same place, you decide.
  What you locked on the live page stays, also when another page goes online or an earlier one comes back.
  [Glass experiences](glass-experiences.md)
- **Goals with a budget.** An experiment has limits and ends as improved, taken back or not provable.
  [Goals and experiments](knowledge-workspace.md#goals-and-experiments)
- **Try a year.** An offer that lends one thing runs through up to 366 days on the clock of a sandbox, on the normal orders and bills.
  If buyers choose between parts, you state how many take which.
  [An offer through a year](customer-scenarios.md#run-an-offer-through-a-year)

### Build what is missing

- **One entrance.** A need ends with one reasoned answer: use, combine, install, take over from another shop, build or refuse.
  [One entrance for every need](durable-agent-runs.md#one-entrance-for-every-need)
- **App Studio writes checkout rules.** They are built in a locked container. Five reviews of exactly one version come before its release.
  [App Studio](app-studio.md)
- **Shops share what works.** A checked app, flow or model can be offered to the other shops of an installation.
  [Shared capabilities](shared-capabilities.md)

### Own it

- **One command.** The complete installation starts with one command and without a model provider. Until its images are public,
  build them first. [First tour](first-tour.md)
- **Take a business along as files.** A shop packs its models, offers, apps with their contracts, flows, rules and pages as signed, readable
  files without any customer. Pages made with Glass leave as sources and are built again where they arrive. Another installation reviews every permission, price and address, takes it over into a sandbox and releases it there.
  A later version of the publisher arrives the same way: your changes stay, and changed prices, taxes and terms wait for you.
  [Business packages](business-package.md)
- **Move a running shop.** It leaves with orders, open payments, deposits and usage. The target compares every row before it opens.
  [How a shop moves](managed-hosting.md#moving-a-running-shop-to-another-installation)
- **Erase a person.** Customers and guests can be erased while orders and balances stay verifiable.
  [Customer erasure](european-operation.md#erase-a-customer)

## What API clients must know

This release contains breaking changes. The changelog names them under each heading; these need a look first:

| Change | Read |
| --- | --- |
| Cart lines with an `offer` are compared with the published offer; request fields with a price that nobody reads are refused | [A shop sells what it published](../CHANGELOG.md#a-shop-sells-what-it-published--22-december-2026) |
| `GET /store-api/commerce/models` returns the version on sale, not the highest one; an order of a replaced version answers `409` | [Release from a sandbox](../CHANGELOG.md#business-models-are-released-from-a-sandbox--22-december-2026) |
| Holding capacity on the storefront needs `sw-context-token`; `paid` in a request starts no access right | [A shop sells what it published](../CHANGELOG.md#a-shop-sells-what-it-published--22-december-2026) |
| The caller of the kernel routes is who the session, key or cart token proves; naming someone else needs a right. Customers who quote or commit over EIS need a principal and a mandate | [Access rules](../CHANGELOG.md#access-rules-of-the-commerce-kernel-api--22-december-2026) |
| `accept_amendment` needs the `proposalDigest`; an action above the threshold of a mandate waits for the approval of another person | [Mandates](../CHANGELOG.md#mandates-approvals-and-amendments--22-december-2026) |
| Closing a billing period names the agreement and the period only; the tariff comes from the agreement | [Agreements carry their own terms](../CHANGELOG.md#agreements-carry-their-own-terms--22-december-2026) |
| Payments, parcels, rentals and access rights of an order are settled through the order, not through the agreement | [Steps of an order](../CHANGELOG.md#steps-of-an-order-follow-its-records--22-december-2026) |
| A payment notice to `/commerce/ops/psp/webhook` names the `effectId` and an `externalRef` the payment records know | [Unclear payments](../CHANGELOG.md#returns-refunds-unclear-payments-and-erasure--22-december-2026) |
| A cart that would hold an offer of several models beside anything else is refused with `409` on every way into it | [Names of offers](../CHANGELOG.md#offers-have-names-and-a-cart-is-checked-as-a-whole--23-december-2026) |
| A version made in App Studio needs five reviews before it goes live; `POST /api/developer/generate` answers with an `outcome` | [App Studio](../CHANGELOG.md#app-studio-writes-rules-and-five-reviews-release-a-version--22-december-2026) |
| `POST /api/merchant/commerce/optimization/evaluate` is gone; `automation.apply` needs a goal | [Goals](../CHANGELOG.md#goals-with-limits-a-budget-and-one-honest-result--22-december-2026) |

## What operators must know

- **Only databases from the baselines onward.** A database set up from the component baselines (production since
  27 November) is upgraded by `BOOTSTRAP_MODE=migrate`. A database of the incremental release before them is refused;
  there is no upgrade path from it. [Forward migrations](rust-services.md#forward-migrations)
- **Migrate first, then replace every process.** The previous release keeps serving during the job. Replace it right after the job: it goes
  on selling, but its workers for events and tasks can stand still for up to 30 minutes once the job has added columns to their tables.
  Nothing is lost, the new release handles what waited. The previous release also does not understand named inputs in a rule or flow that
  this release saved.
- **While the previous release still serves,** a payment it captures starts a subscription from the plan of that moment, not from the
  one the buyer agreed to, and a generated page it puts online asks nobody about locked areas.
- **51 new migrations.** No applied file changed. 27 run in separate steps, each other file is one transaction. At the end the job
  adds a trigger to each table that moves with a shop. The job gives way to the release that serves: it waits at most two seconds for a
  lock, then lets the requests pass and tries again. `BOOTSTRAP_LOCK_SECONDS` (default 900) is the time it may lose to that. When it is
  used up, the job ends with code 1 and one sentence that names the migration, the table and the session in front; what is finished stays
  recorded, and starting the job again goes on from there. With 82,000 orders in a database of 2 GB the job took 44 seconds while the
  shop sold, and no request waited longer than 1.3 seconds. That was one shop on one machine; a much larger database was not measured.
- **Compose needs more keys.** Run `python3 scripts/prepare_host.py --add-missing-keys` before the start. It adds what is missing of
  `PLATFORM_SECRET_KEY`, `GLASS_QA_SIGNING_KEY`, `CONNECTOR_GATEWAY_TOKEN` and `CONNECTOR_SECRET_KEY` and changes no existing key.
  Compose sets `INSTALLATION=complete`: the server then refuses to start without the settings it needs.
  [Settings](deployment.md#start-the-backend-and-your-operator-account)
- **Set the addresses.** No address of our hosted service is a default any more. Set `COMMERCE_PUBLIC_ORIGIN`,
  `SHOP_DOMAIN_SUFFIX`, `STUDIO_FRAME_ORIGINS`, `EXPERIENCE_ORIGIN`, `DOCUMENTATION_URL` and
  `IDENTITY_RECOVERY_URL` where you need them. Without them shops have no host of their own, only your own Studio and
  `HOSTED_FRONTEND_ORIGIN` may show a shop in a frame, and Studio says that the page designer is not configured. Password recovery then needs a shop that
  sends the [mail](account-security.md#recovery-by-mail). [Addresses](deployment.md#addresses-of-your-installation)
- **More containers.** The page builder and the page verifier with `GLASS_QA_SIGNING_KEY` build and measure
  generated pages, checkout rules and app views. Without them no new version of these goes live; live versions stay online.
  Compose also starts the connector service, which was optional. [Page verifier](glass-experiences.md#the-page-verifier-of-a-complete-installation)
- **Existing shops keep their old rule until you switch.** New shops write records of value only with an order or
  agreement behind them. For an existing shop: check, take over, then switch it on.
  [Records of value](modular-business-models.md#records-on-agreements-only)
- **Payment terms.** Save `netDays` and `paymentNetDays` only once every process runs this release. The previous one refuses settings
  with a field it does not know.
- **Open quotes.** A quote the previous release issued over EIS or MCP cannot be committed; the answer is `409` and the buyer requests a
  new one.
- **Blocked times.** A time the shop blocked without an ID of its own, or while both releases served, ends 24 hours after it was made.
  Check them after the rollout. [Holding a time](modular-business-models.md#holding-a-time)
- **Metered agreements of earlier releases** need one accepted amendment that fixes the tariff before their next period closes.
- **Generated pages** of the previous release stay online. Build the storefront ones again, because the
  [rules for quotes](../CHANGELOG.md#access-rules-of-the-commerce-kernel-api--22-december-2026) have changed.
- **Your own payment service** gets the question `reconcile` about a single operation.
  [Provider contract](payment-provider-api.md#answer-for-an-operation-nobody-heard-about)
- **Six worker roles.** With separate processes run each of the six [worker roles](capacity.md#separate-worker-role). Price jobs and exchange
  rates run in `translation-worker`; a role that is missing leaves its jobs undone.
- **Stripe package 1.1.0.** It adds card payments at the register, disputes, payouts and agent payments. Add an entry `stripe` `1.1.0` with
  the same values to `PAYMENT_SERVICES` before a shop installs it, and keep the one for `1.0.0` while shops or open payments use it.
- **Offers with the new relations.** Publish an offer that states more than *depends on* and *parallel*, or what becomes of access after a full
  refund, only when every server runs this release. An earlier server refuses to sell an offer with a choice, a later part, one booking for
  several parts or a stated end of access after a refund. It sells an offer with shares for partners, but pays them only when a server of this
  release handles the next payment or step. If a relation counts the start of a loan, it answers the whole list of offers of that shop with an
  error.
- **Agreements with a step both sides left out** open what waits behind that step with their next fact or change.
- **Changing the limits of a shop** needs a reason: `PUT /api/platform/shops/{id}/quotas` answers `400` without one.
- **Kernel server.** `veyndo-kernel` on its own applies nine new migrations when it starts. On an address other than the
  loopback it starts only with `KERNEL_ACCESS_TOKEN`.
- **Unchanged:** a separate migration owner, a non-owner `NOBYPASSRLS` runtime login, `DATABASE_RUNTIME_URL` and
  `DB_RLS_REQUIRED=true`. [Deploy safely](production-architecture.md#deploy-safely)

## Earlier releases

The component architecture of November, its removed parts and its checks are in the
[changelog](../CHANGELOG.md#component-architecture-release-candidate); the V4 foundation of 21 December is in its
[test record](evidence/architecture-v4/p0-foundation.md).
