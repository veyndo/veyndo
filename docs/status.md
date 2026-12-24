# Status: what works, what was tested and what is open

This page describes the V5 development branch, `feature/veyndo-v5`. The branch is not
merged into `main` and not rolled out: the hosted service runs an earlier release of `main`.
The [release notes](current-release.md) say what changed; dated records of earlier
releases are in [`docs/evidence/`](evidence/) and the [changelog](../CHANGELOG.md).

Updated 24 December 2026.

## In short

- **You can run it.** One shop describes its business, sells it, runs it in Studio and
  portals, tries changes in a sandbox, moves to another installation or hands its business over as signed files. The table
  [by area](#status-by-area) names the limit of each part.
- **It was tested on one machine.** 203 of 205 registered suites passed. The complete CI run on
  GitHub, a load test over several hosts and tests against real providers have not happened for this state.
- **Nothing is formally accepted.** The [plan](plans/agent-commerce/CHECKLIST.md) has seven
  phases with 28 work packages. Each needs eight fields of proof, and some need people
  outside the project. None is signed off, also where the code is finished.
- **It is a prototype.** Do not run real money or real customer data on it.

## What was tested

Run on macOS with PostgreSQL 17 and Qdrant in containers, on 23 and 24 December 2026:

| Check | Result |
| --- | --- |
| Registered suites | 203 of 205 passed. The complete run found one fault of the server: a zero character in a repayment ended as an internal error. It is repaired. Four suites stopped at a time limit or at a fault of the check itself; repeated, they passed. Two changes came after the complete run: the plan a buyer agreed to, and the locks of a page that goes online. 28 suites about payments, offers, releases, packages, pages and the kernel passed again after them |
| Rust tests | 2,336 passed, 13 ignored; Clippy without warnings |
| Frontend tests | 2,136 passed in 297 files; type check, build, localization and architecture checks passed |
| Two server replicas with separate database logins for shops and system | The HTTP suites passed |
| Upgrade of a database from the previous release | Rows kept, same schema as a fresh installation. The previous release sold a small shop during the whole upgrade: no request was lost, and the longest waited two seconds. When people buy and count the same product at that moment, the previous release sends some requests back, and one waited six seconds |
| A business as signed files | Packed on one installation, taken over, released and sold on a second one. A changed file, a missing decision or an unknown key stops it |
| Move of a running shop between two installations | Every row, balance and obligation compared; a changed byte or missing row stops it |
| A simulated year | 500 customers ask 1,500 times in 365 days, on a release build. Two runs with the same start value gave the same result. With 60 instead of 120 machines the shop refused 676 requests instead of 35, as computed beforehand |
| Combinations of business models | All 8,191 combinations of 13 profiles compile; 66 pairs and 220 triples of 12 profiles were bound, retired and settled inside the host, without a provider |
| Agent evaluation | 23 recorded scenarios and 9 negative controls, replayed without a model |
| Lean proofs against the Rust rules | 76 rules, 237,681 compared cases, no difference |

A combination that compiles is not a business that was played through.

The two suites without a result on this state:

- `component_gallery` compares pictures of the building blocks. The repository holds reference pictures for
  Linux and none for macOS.
- `unknown_models` builds ten businesses nobody in the project knows. The descriptions have to come from outside.

## What is open

### In the software

- **Offers that renew.** All [eight relations](modular-business-models.md#relations-between-the-parts) between parts are carried out. An offer that
  adds a part by a condition, shares one booking, ends parts together or states a start time cannot
  [renew by a subscription plan](modular-business-models.md#an-offer-that-renews). The shop names the reason.
- **Metered bills.** The shop records that a bill for use was paid; it does not collect it.
- **Releases from before this version** hold no recorded contents and cannot be taken back in one step.
- **Pages made with Glass** travel in a business package as sources. The shop that takes them over builds and measures them itself and needs
  a page verifier for that. A page cannot be offered to other shops on its own.
- **Money a partner owes back** is recorded or deducted from a later payout. The transfer itself happens at the bank or provider. A split that
  an earlier release refunded in full names no amount, so nothing can be recorded for it.
- **Stock.** The product row decides whether goods are available. The kernel keeps its own books beside it and compares.
- **Local models.** In the [last documented run](agent-evaluation.md#latest-local-real-model-run) `qwen3.6:35b` gave the expected verdict for
  four of six needs. The server checks every verdict against what exists; that does not make a weak model choose well.

### Before a release

- **The complete CI run on GitHub.** The required checks for pull requests pass. The complete run has not been started for this state.
- **Public images.** On 23 December 2026 the images of the one-command start could not be loaded without signing in. Until they
  are public, [build the three images first](first-tour.md#options-and-limits).
- **Migrations of a very large database.** The migration job applies 51 new files while the previous release sells. With 82,000 orders
  it took 44 seconds and no request waited longer than 1.3 seconds. This was one shop on one machine; millions of orders were not
  measured. [Read this first](current-release.md#what-operators-must-know).
- **Load over a real network.** [Measurements](capacity.md) come from one machine. The run that sells one product very fast misses its
  error limit at the default concurrency of a shop.

### From outside the project

- a Stripe test account and access to an external build sandbox
- ten business descriptions and six needs that nobody in the project has seen
- an independent reviewer for the acceptance
- a staging environment with two hosts

## Status by area

| Area | Guide | What works | Known limits |
| --- | --- | --- | --- |
| Business models | [Modular business models](modular-business-models.md) | 13 profiles, combinations, versions, published offers, release from a sandbox, one step back | Stock is decided by the product row |
| Agreements and authority | [Mandates, budgets and approvals](kernel-authority.md) | One agreement per order, amendments, ceilings for people, personal agents and company units, approval by another person, replay of the history | Agreements of earlier releases need one amendment before their next period closes |
| Checkout and orders | [Checkout](checkout.md), [merchant operations](merchant-operations.md) | Sale, rental, access, booking and usage in one order; withdrawals and returns by piece | One payment transaction per order |
| Payments | [Payments](payments.md), [subscriptions](subscriptions.md), [provider API](payment-provider-api.md) | Capture, refunds, unclear results, disputes, payouts | Tested against local fixtures, not certified with a provider |
| Portals | [B2B](b2b-commerce.md), [POS](pos.md), [features](features.md) | Shop, company portal and counter sell the published offers; customers, partners and staff see the records they may see | No live register, EDI network or seller account is certified |
| Studio | [Studio interface](studio-interface.md), [saved views](saved-views.md) | Navigation from the business and the rights, lists from a sentence, dashboards | Describing a list in a sentence needs a connected AI |
| Generated pages | [Glass experiences](glass-experiences.md) | Locked build, browser audit, protected regions that also stay when another page goes online, merge with changes of a person | Building needs the page builder and page verifier; an external sandbox is not connected |
| Apps | [App Studio](app-studio.md), [app platform](app-platform.md), [shared capabilities](shared-capabilities.md) | Apps and checkout rules from a description, five reviews, reuse between shops of one installation | No public catalogue |
| Flows and rules | [Rules and flows](automation.md) | Rules know what an order still owes; billing periods with an agreed interval close by themselves | 108 of 114 catalogued conditions are evaluated; the editor says why the other six are off |
| Knowledge and agents | [AI workspace](agentic-workspace.md), [how the intelligence layer works](cognitive-commerce.md) | One entrance for every need, saved runs with pause, stop and taking back | Quality depends on the model you connect |
| Goals and experiments | [Knowledge workspace](knowledge-workspace.md#goals-and-experiments) | Limits, a budget and one of three results: improved, taken back or not provable | Needs real visitors who consent |
| Simulation | [Customer scenarios](customer-scenarios.md) | Customers, businesses with several roles, one offer through a year | A year plays an offer that lends one thing, also with a choice or a later part; assumptions about demand are inputs, not forecasts |
| Installation and moving | [Deployment](deployment.md), [managed hosting](managed-hosting.md), [business packages](business-package.md) | One command starts every part; a running shop moves with its data; a business leaves and arrives as signed files | The images are not public yet; provider accounts, secrets and people are connected again after a move; no automatic backup, restore or failover |
| APIs | [API v1](reference/api-v1.md), [SDKs](sdks.md), [GraphQL](graphql.md), [onX](onx.md) | REST, GraphQL, MCP, UCP, ACP and generated clients | GraphQL has no subscriptions or persisted queries |
| Security | [Security](security.md), [tenant isolation](tenant-isolation.md) | Forced row security, separate logins, signed scope | Database administrators keep system authority; nobody outside the project has reviewed it |

## Hosted pilot (earlier release)

The hosted service was built from earlier releases of `main`. Its recorded journeys keep their date and scope.
They are not evidence for this branch:

| Area | Record |
| --- | --- |
| Separately hosted services composed into one shop, recovery and load | [Composed release rehearsal, 10 November](evidence/composed-release-rehearsal-2026-11-10.md) |
| Proof coverage, sovereign AI, trade network, signed offers, experiments, autopilot, shop twin, attack test | [Stages 1–3](evidence/stages-1-3-completion-2026-11-18.md) and the records of 18 November |
| PayPal Sandbox purchases and refunds through Shopware Payments | [Provider acceptance](shopware-payments-acceptance.md) |
| Separately hosted components and app storage | [Component hosting, 5 November](evidence/component-hosting-2026-11-05.md), [app storage](evidence/app-storage-component-2026-11-05.md) |
| Earlier releases up to 21 October | [Release history](evidence/release-history-through-2026-10-21.md) |

The earlier architecture plans are archived: [V4](evidence/architecture-v4/README.md) with open gaps,
[V3](evidence/architecture-v3/README.md), and [V2](evidence/architecture-v2/README.md), which was withdrawn.

## Try it

Start with the [quickstart](quickstart.md) and take the [first tour](first-tour.md).
