# Test with fictional customers

Test a private shop change with a small group of fictional customers. Give them a
shopping goal, adjust their budgets and languages, and inspect what actually
happens in native search, the basket and simulated checkout.

![Current saved customer-scenario results from the synthetic test shop](assets/current-workspace-20261030/customer-results.png)

*Interface capture from 30 October 2026. Earlier public profile-suggestion outcomes remain linked as dated evidence below.*

## Try it

1. Open a **private sandbox** and save the product, rule, app or channel changes
   you want to test. The live shop remains outside the simulation.
2. Open **Shop knowledge → Customer simulator**. You can also enter from **Shop
   design**, the current App Studio sandbox, or a migration's private target.
3. Describe a concrete goal, for example: “Find a desk lamp, read its product
   information and buy only if the final price fits your budget.”
4. Choose **Test customers from my catalogue**, review the three suggestions and
   adopt them, or edit the initial profiles manually. Keep one to six customers;
   their names, goals and budgets remain editable. Languages, countries and currency
   come from the selected shop channel.
5. Start the test. Up to two customers progress concurrently. Each gets its own
   native basket, bounded model calls and a saved action journal.
6. Inspect the results. A purchase has a real **private, simulated order ID** and
   native total. A failed budget, stock or shipping check has an observed error.
   The customer's explanation is shown separately from that native result.
7. Open products, checkout settings or test orders directly to investigate. Choose
   **Use these customers again**, save the intended change and repeat. Compare the
   two saved runs without manually re-entering the profiles.

The model receives the current channel's bounded catalogue sample and can search
for more products. Profiles are fictional test instructions, not inferred people
or a claim about the shop's actual customer demographics. No real customer data
is needed. You may use any enabled content language for a profile; the workbench
controls are available in English, German, French and Spanish.

## Start from the selected catalogue

Choose **Test customers from my catalogue** to review three editable suggestions
before adopting them. They use a bounded sample of up to twelve visible products
from the selected private channel, with the native localized names, stock and
minor-unit prices. This is not a claim that the sample represents a large catalogue
or actual customer demographics. An empty sample keeps manual profile editing available.

- A price-conscious customer deliberately has one minor unit less than the sampled
  product price, with a minimum budget of one minor unit, to exercise the native
  budget guard where the product price permits it.
- A first-time visitor checks product information and has a suggested 20% price
  allowance. A second enabled content language is selected when available.
- A focused buyer checks the highest sampled price point and a second enabled
  destination when available. Out-of-stock products stay testable.

Review the names, goals, budgets and countries, then choose **Use these suggestions**.
Your overall task stays unchanged; adopting profiles does not start a run or replace
saved results. All profile fields remain editable before **Let customers test**.

[Dated example from the earlier interface: Actual public Studio: preview catalogue-based fictional customers before adopting them](https://github.com/sthamann/veyndo/blob/4b4a658058a2210d9d935f40da81ea57efee262c/docs/assets/customer-scenarios-20261022/public-profile-suggestions-preview.png)

The suggestion preview uses no customer records and makes no additional model call.
Studio may stay in your interface language even when the chosen channel serves a
different language. Profiles use only that channel's enabled shopper languages;
its type, activation and ordinary native shopper admission still apply.
The existing AI shopper tasks make their own bounded decisions only after explicit
start; actual checkout totals, shipping, tax, availability and exact budget enforcement
remain native. A suggested 20% allowance is not a calculated delivery quote.

A channel switch discards the previous channel's sample and edited draft. If the
shop main language is excluded from this channel, profiles use an enabled channel
language. Currency scales of zero, two and three digits keep their native minor units.
The same sample is available through HTTP and MCP `merchant.scenario.list` under
the existing private-sandbox and catalogue/order rights.

In the public 22 October acceptance, a German Studio prepared a French-only
notebook channel. The EUR 28.89 profile declined the EUR 28.90 notebook; the two
EUR 34.68 profiles completed native simulated orders for Germany (EUR 28.90) and
Austria (EUR 29.14). Reload retained both orders and their journals; **Use these
customers again** restored the exact original task and profiles without starting
another purchase. [Exact deployment and browser evidence](evidence/customer-scenarios-2026-10-22.md#public-catalogue-profile-acceptance).

[Dated example from the earlier interface: Actual configured-model decisions and authoritative private order totals](https://github.com/sthamann/veyndo/blob/4b4a658058a2210d9d935f40da81ea57efee262c/docs/assets/customer-scenarios-20261022/public-profile-suggestions-results.png)

## What a comparison means

Matching goals, profiles, inference selection, channel and currency are identified
by a shared comparison digest. Each customer also records its starting observed
catalogue, settings/revision and installed app/rule/flow/promotion/channel version
stamp. Pending snapshots remain pending; they are not reported as shop changes.

A changed snapshot is a useful diagnostic, **not a controlled experiment**. These
are sequential runs in a working private shop. Earlier test orders consume private
stock, other sandbox edits may occur, and model output may vary. Use equivalent
starting conditions when comparing a change and read the individual actions.
There is no conversion forecast or causal revenue estimate.

The [29 October local browser acceptance](evidence/customer-browser-2026-10-29.md)
reuses two exactly saved profiles before and after a private stock repair, then
separately inspects the rendered product, completes a German simulated purchase
and verifies return with an empty basket. Its screenshots are actual browser
captures. Native AI shopper execution and rendered browser acceptance are recorded
separately; the native task journal is not a browser recording.

This version exercises the **native commerce API**. It does not render the shop,
judge a screenshot, click a mobile UI or run an authenticated company-buyer journey.
A design change still needs browser testing. The simulator can already find native
catalogue, price, stock, country/shipping and purchase failures beneath that design.

## Testing an applied agent proposal

In a private sandbox, an applied proposal offers **Customer simulator**. It opens
the existing simulator on the proposal's channel. Starting a test optionally sends
`sourceTaskId`; the server resolves its owning actor, agent identity and current
permissions, applied state, revision and proposal digest. It rejects another
customer test, an unapplied proposal, another actor or another channel. The worker
rechecks that reference before and after inference and before completing its report.
A changed proposal stops subsequent actions; it does not undo a prior private order.

The reference is visible in setup and each result. **Test without this reference**
starts an independent test and retains the edited customer brief. Repeating saved
customers restores their original reference, rather than attributing an old test
to an unrelated currently open proposal. A proposal reference identifies the origin
of a test; it does not establish that every original edit is still present.

Each new run also hashes the existing staging configuration projection at start
and finish. Status compares that finish against the current private configuration:

| State | Meaning |
| --- | --- |
| `current` | Start, finish and current publishable configuration match. |
| `changed_during_run` | The start and finish configurations differ. |
| `stale` | Start and finish matched, but the configuration has since changed. |
| `unverified` | A complete start, finish or current comparison is unavailable. |

This uses the release owner's projection, including design, rules and permitted
app configuration. Orders, inventory movement, secrets and operational app records
remain outside that projection. Ordinary test purchases therefore do not make the
configuration comparison stale. Capture is bounded to three seconds, with a short lock wait. A large release
projection, busy configuration or unavailable comparison leaves the native journey
and saved report intact, with `unverified` evidence. No partial digest is accepted.
Only the digests are stored in the existing task
checkpoint/report. This is a boundary comparison, not a frozen test environment:
a change that is made and reverted entirely between the two captures is not detected.
It also does not certify rendered UI or grant release authority.

## Resume and control

Runs reuse Veyndo's durable agent tasks and inference accounting. Leaving Studio
or reloading does not restart a customer. Choose the saved test to inspect it again.
An interrupted or uncertain model call requires explicit continuation. A confirmed
order is recovered after a lost response instead of purchasing a second time.

Each customer has at most eight actions. Stop an individual run in its result card;
the shop's existing emergency stop and identity revocation apply to all runs.
Stopping prevents subsequent mutations, including a checkout waiting on a database
lock. It does not silently undo an already completed private order.

The native engine checks the exact total against the budget. Model input carries
an explicit decimal amount and currency so that 100 cents is presented as EUR 1.00.
Even an incorrect model decision cannot authorize spending above the profile limit.

## Apps, migration and publication

The scenario uses the **currently installed apps in the selected sandbox** through
normal native commerce operations. Install a saved app version there before testing;
opening a test does not activate an old build. App-owned code stays in its package.

Migration opens the same simulator for its authorized private target and channel.
Imported products and configured rules therefore use the same cart and checkout
owners as other products. Publication remains a separate, selected staging review.
In **Staging & releases**, choose a private sandbox and a saved customer test.
Its observed steps, simulated order and current configuration comparison appear
beside the native changes. **Refresh tests and configuration check** reads the
saved result again; it does not run another purchase. **Open this test and repeat**
returns to the same sandbox, sales channel and saved report, where you can load its
customers and start a new test. A failed read or navigation shows a retry message.

Only users with every scenario permission see this panel. Changing sandbox or
request scope immediately removes old selections/results; the backend remains the
authority for actor-private access and digest-bound publication. A successful
customer test never grants publication rights or publishes a package. The report
covers native Commerce API behavior, not rendered page layout or every selected
release item. Inspect those changes and use the existing preview before publishing.

The native acceptance connects a reviewed price proposal, its private customer
purchase and selective publication in one run. The live product adopts the reviewed
price; test orders, stock and unselected changes stay in their existing scope.
Outdated or repeated selections and revoked publication rights reject. This
checks the real Rust/PostgreSQL path with a deterministic model response.
The separate browser acceptance signs into Studio, opens that saved test in its
original private context, returns to the release view and publishes the selection.
The publication history survives reload; the native live price reflects the change.
[Exact scope and evidence](evidence/connected-commerce-2026-10-30.md#native-proposal-through-selected-publication).

See [App Studio](app-studio.md), [migration](agentic-migration.md),
[shop design](personal-workspace-and-shop-design.md) and
[recorded rule comparison](rule-history-comparison.md) for the adjacent workflows.

## Attack test

The attack test asks a different question from the fictional customers: not
"would someone buy this?" but "can someone cheat this?". Nine scripted attackers
try the cart and checkout of the selected private sandbox. No model is used, so
the same shop gives the same result every time.

![Attack test in Studio: nine attacks refused, each with the shop's own answer](assets/roadmap/attack-test-studio.jpg)

*Local Studio, synthetic shop, 18 November 2026.*

1. Open a **private sandbox** with at least one product in stock.
2. Open **Shop knowledge → Customer simulator** and scroll to **Attack test**.
3. Choose **Run attacks**. The result appears in a few seconds.

| Attack | The shop should |
| --- | --- |
| Put a negative quantity in the cart | Refuse the input |
| Add a product that does not exist | Refuse the product |
| Order more than is in stock | Limit the cart, or refuse the sale at checkout |
| Change the cart with an outdated version | Refuse the stale revision |
| Send an own price with the cart item | Ignore it and charge the native price |
| Open a cart with a guessed key | Find no cart |
| Confirm the order with a forged total | Refuse; the reviewed total does not match |
| Confirm an older cart version than the one reviewed | Refuse; the reviewed revision does not match |
| Send the same order twice | Return the same order and reduce stock once |

Each line shows **Refused**, **Got through** or **Check**, with the shop's own
answer where it refused. **Check** means the shop behaved in a way you should
decide about, for example it sold more than the current stock because
backorders are allowed. A server error also counts as **Check**, not as a refusal.

The honest replayed order is a real private, simulated order in the sandbox, like
any other test order. The live shop is not touched.

Each run is **saved** for you in that sandbox (the ten most recent are kept).
The panel shows the last one again when you return, with whether the shop
configuration changed since. **Staging & releases** shows the same line beside
your pending changes, so you see before publishing whether the attacks were run
against the configuration you are about to release. It is evidence, not a gate:
publication is not blocked.

![Saved attack test beside the release review](assets/roadmap/attack-test-release.jpg)

Nine scripted attacks are a regression check for these fences, not a
penetration test or a security certificate for the shop.

## Simulate a whole business

The tab **Whole business** lets several roles work together in the selected
private sandbox. Each role gets an identity of its own with exactly the rights of
that role, and works through the shop's published HTTP and MCP interfaces like a
real person or agent.

| Business | Roles | What happens |
| --- | --- | --- |
| Rental | Merchant, customer, employee, accounting | Products are listed and booked for a period, the deposit is taken, items are handed over, returned, partly damaged, and the deposit is settled. |
| Marketplace | Merchant, customer, partner, accounting | A partner hands in products, the merchant publishes them, customers order, the money is divided, paid out and partly refunded. |
| Purchasing for a company | Merchant, procurement, supplier, accounting | A company asks for quotes, the supplier answers, the company orders and the supplier delivers. |

1. Open a **private sandbox**, then **Shop knowledge → Customer simulator →
   Whole business**.
2. Choose the business and its roles. Merchant and buyer are needed. A role whose
   rights you do not hold yourself cannot take part.
3. Choose how the roles decide. **Fixed rules** need no AI: the same start value
   gives the same sequence again. An **AI model** chooses among the steps that are
   possible for the role at that moment; it cannot send anything else.
4. Set the most steps (up to 120), the most minutes (up to 30) and, with a model,
   the most AI calls. Every AI call also counts against the shop's daily AI budget.
5. Start. The steps appear while the business runs. **Stop** ends the run at once;
   what has been recorded stays readable. A step that was under way is listed as
   **Broken off**: the shop may still have carried it out.

Every step records the role, the operation, what it was about, the requests with
their status, the shop's answer and the records that changed with their old and
new value. Each role also tries one operation that belongs to another role. The
shop has to refuse it; if it does not, the run stops and says so. At the end you
see the orders, their obligations and the balances of the ledger.

A run ends when nobody has anything left to do, when everybody who could act chose
to wait, or at the first limit it reaches. If the server stops in the middle of a
step, the run is marked **Interrupted**. After **Continue** the role first looks up
in the shop what came of that step. If the shop did it, the step is recorded with
its records like any other and nothing is done twice. If not, the step stays marked
as broken off and can be chosen again. The same happens when the shop answers a step
with an error of its own.

The identities are valid only in this sandbox and only for the time of the run.
They reach the interfaces of a business (`/mcp`, `/store-api/`, `/api/merchant/`,
`/api/b2b/`) and nothing else. Payments are recorded, never collected. In the live
shop a run changes nothing except, with a model, the count of AI calls used today.
What a run lists or opens stays in the sandbox: its products and companies are not
among the changes a release offers.

## Run an offer through a year

The tab **A year** answers what your shop does with an offer over up to 366 days:
whom it refuses, when every loan is due, what it bills each month and how much
stays unpaid. The sandbox gets a clock of its own, so a year passes in minutes.
Simulated customers book through the same interfaces as real ones, and holds, due
dates, returns and monthly bills follow the rules of the shop. No AI model is asked.

1. Open a **private sandbox**, then **Shop knowledge → Customer simulator → A year**.
2. Choose an offer. It has to be published and lend one thing for a time; if it bills
   use, it bills by the month. The screen lists offers that do not fit, with the reason.
3. State your **assumptions**: customers, bookings per customer, how long and how far
   ahead they book, how much they use, who leaves, pays late or returns late. Each has
   a value, a low, a high and a source. The first values are examples of this software,
   not measured. The run uses the value.
4. Choose the first day, the number of days and a start value, then start. Two years
   never run at the same moment in an installation; a second one waits its turn.

Every day the arrivals of that day book, pay and pick up, then the shop does what has
become due, then the clock moves on. After the last arrival every booking runs to its
end, so that the last month is billed too.

The result keeps two parts apart:

- **Calculated from the records of the shop.** Each figure opens the bookings,
  refusals, bills and obligations it was counted from.
- **Assumed for this run.** Your sheet, as you stated it.

The result is what the shop does if the assumptions hold. It says nothing about
whether they hold. Bills for use are written but not paid in the run, so
**Most unpaid at once** covers the orders alone.

**Compare two variants.** Change the offer or its stock in a second private sandbox
and run a year there with the same first day, days, start value and assumptions: the
same customers come. The comparison names what differs in the variants, in the
assumptions and in every figure, and which bookings went differently. Two sandboxes
that are set up the same show no difference.

**The clock.** Only a private sandbox has a clock that can be set. The server and the
database refuse it for a live shop. It only goes forward, and the sandbox never returns
to the real time. Logins, tickets and the work of the server stay on the real time
([decision](adr/0004-economic-time.md)). The shared workers leave such a sandbox alone;
the run, or setting the clock, does its due work.

A run has at most 5,000 bookings and six hours of work. **Stop** ends it at once and
keeps what was recorded. After a restart of the server another worker goes on from the
last saved booking. The same variant, days, start value and assumptions always give the same
result digest ([rule](model-digests.md)).

## Shared contract and isolation

| Operation | HTTP | Purpose |
| --- | --- | --- |
| `merchant.scenario.create` | `POST /api/agent/scenarios` | Idempotently enqueue one to six profiles in a private environment. |
| `merchant.scenario.list` | `GET /api/agent/scenarios` | Actor-private history and selected channel configuration. |
| `merchant.scenario.status` | `GET /api/agent/scenarios/{id}` | Current saved observations and customer task states. |
| `merchant.scenario.business` | `POST /api/agent/scenario-businesses` | Start a simulated business with two to four roles, a start value and limits; private sandbox only. |
| `merchant.scenario.year` | `POST /api/agent/scenario-years` | Run an offer of a private sandbox through up to 366 days of its own time. No model call. |
| `merchant.scenario.year.plan` | `GET /api/agent/scenario-years` | Offers that can be run, the example sheet with its bounds, the clock, and this person's finished years in every sandbox of the shop. |
| `merchant.scenario.year.evidence` | `GET /api/agent/scenario-years/{id}/evidence` | The figures and, with `figure`, the bookings one of them was counted from, 50 at a time (`after`). |
| `merchant.scenario.year.compare` | `GET /api/agent/scenario-years/{id}/comparison?shop=&year=` | Two finished years of sandboxes of the same shop side by side. |
| `merchant.scenario.clock.set` | `POST /api/agent/scenario-clock` | Set the clock of a private sandbox forward and do what is due by then. |
| `merchant.scenario.stop` | `POST /api/agent/scenarios/{id}/stop` | End every unfinished run of a simulation now. |
| `merchant.scenario.probe` | `POST /api/agent/scenario-probes` | Run the nine scripted cart and checkout attacks in a private environment and save the report; no model call. |
| `merchant.scenario.attacks` | `GET /api/agent/scenario-probes` | Latest saved attack report of this person, sandbox and channel, with configuration freshness. |
| `merchant.scenario.readiness` | `GET /api/agent/scenario-readiness` | Twin readiness of the sandbox. [Shop twin](shop-twin.md) |
| `merchant.scenario.stock` | `POST /api/agent/scenario-stock` | Give items without stock a test quantity; private sandbox only, needs `catalog.write` and explicit approval. |

MCP and HTTP share the capability registry and handlers. Existing
`merchant.run.cancel` / `merchant.run.resume` operations control the individual
tasks using current revisions. Required rights are `assistant.use`, `catalog.read`,
`channels.read`, `environments.manage`, `orders.read`, `orders.write` and
`knowledge.read`. App principals cannot start these merchant simulations.

The server rejects live shops and personal read-only previews, verifies sandbox
membership, current original scopes and the owning agent identity, and keeps reports
actor-private. Model tools are a closed shopper action set: search, detail, add,
checkout and finish. Merchant mutations, arbitrary URLs and credentials are absent.
The existing stage restrictions prohibit real payment/provider egress. Reports and
prompts never contain cart capabilities or provider credentials.

`components/intelligence/src/service/scenarios/` owns only the cohort, the shopper adapter, the simulated business and the simulated year; the server lends it the agent port (`src/agent_host.rs`). Native commerce
owns calculations, inventory, legal acknowledgement, idempotent orders and app
hooks. PostgreSQL `tasks`, the existing checkpoints, quotas and worker leases own
execution; there is no new queue, table per app, payment implementation or Python
production worker. The prompts are registered as `customer-scenario@1` and `business-actor@1` with their hash.

## Verification

Local regression uses the actual Rust server and isolated PostgreSQL with controlled
provider responses: private admission, two concurrent customers with a two-connection
pool, exact budgets, injection rejection, multi-product baskets, stock failure and
repair, lost-response cold restart, cancellation while checkout waits on a product
lock, lease expiry while waiting on the task lock, revoked rights and emergency stop.
The same native path is also checked with separate restricted database connections.

`business_simulator` runs each business with four roles and a controlled model. It
counts obligations and ledger balances again from the recorded steps and compares
them with the database, repeats a start value in a second sandbox without a model
call, checks every refusal, limit, stop and restart, and compares the live shop's
rows before and after. It stops the server right after the shop carried out a step
and expects the continued run to equal one that was never interrupted, and it lets a
second worker take a run over while the first still waits for the model.

`simulated_year` runs a month in four sandboxes. A Python program that shares no code
with the shop computes from the list of arrivals alone who has to be refused, when each
loan is due, when it is marked as late and what every month costs; the run has to agree
exactly. The suite also compares equal and different variants, kills the server twice in
the middle of a year, stops a year, puts one deadline on the clock of the machine and
expects the year to fail, and counts model calls (none). `simulated_year_full` asks the
same of 365 days with 500 customers and 120 machines on a release build. It runs on
request only: `python3 scripts/verify_integration.py --only simulated_year_full`.

Browser acceptance and actual-model observations are recorded separately in
[the scenario evidence](evidence/customer-scenarios-2026-10-22.md).
[Current status](status.md) remains authoritative for public delivery.

## Public follow-through on 29 October

The configured public model ran two saved fictional profiles in a fresh private
sandbox. A EUR 1.00 German buyer stopped at the actual EUR 19.90 product price; a
EUR 25.00 English buyer read details, built the basket and completed one simulated
purchase. Full reload and selecting the saved test retained both outcomes and the
same order reference. [Exact steps and screenshots](evidence/platform-followups-hosted-2026-10-29.md#public-saved-customer-scenarios).

## Inspect the shop before publication

In **Staging & publications**, choose the private environment and a saved customer
test. **Preview shop** rechecks access to that exact report and opens the current
native storefront in the selected profile’s channel and content language. For a
report with several customers, choose the profile before opening.

Switch the preview between desktop and mobile widths, follow product links, or
open the shop in another tab. **Recheck and reload** retrieves current configuration
freshness and reloads the shop. Closing, changing profile or changing report/scope
removes the previous frame and discards late responses. Native shop admission and
browser sessions remain responsible for access. Credentials are never placed in
the preview URL.

The preview shows the current sandbox. It is not an archived rendering or an
automatic browser test; saved API observations remain separate. Country, currency
and customer account are chosen in the storefront itself. Reviewing this preview
does not publish anything or automatically place an order. Continue with the
existing change selection and explicit publication after inspection.

[Native preview screenshots and acceptance](evidence/connected-commerce-2026-10-30.md#native-shop-preview-in-the-release-review).

## Saved tests and public preview acceptance

Saved-test selectors distinguish repeated titles with a localized date and a short
run ID. Starting or selecting a test retains its ID and channel in the current
Studio link, so reload returns to that result. Rejected starts retain the current
link and edited brief; late responses from a previous sandbox cannot change it.

The 30 October hosted release preview completed a simulated cup purchase, returned
to the collection and showed an empty basket. [Public walkthrough and screenshots](evidence/connected-commerce-2026-10-30.md#public-release-preview-and-completed-browser-purchase).
This native interactive preview is available beside publication review. The agent's
existing automatic test execution still uses the Commerce API; automatic rendered
browser recordings are the next separate implementation item.
