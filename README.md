# Veyndo

**Describe what your business promises. Get the shop, the back office and the agents that keep the promise.**

Veyndo is a commerce platform for businesses that do more than sell goods from stock: sell, lend, grant access, book a time, bill by use, share a payment with partners, or all of it in one offer. One published model drives the storefront, the portals, Studio, the API and what an AI agent may do. You run it on your own server, and you can take a running shop to another one.

[![One offer with a course room, a tool case, partner delivery, a scissor lift for a day and metered power, each with its price](docs/assets/screens/combined-offer.jpg)](docs/modular-business-models.md)

*One offer, five promises: a room for a day, a tool case to keep, delivery by a partner, a lift for a day and power by the kilowatt hour. Demo shop with synthetic data.*

[**Try it**](#try-it) · [Start here](docs/start-here.md) · [Handbook](docs/README.md) · [Architecture](docs/architecture.md) · [Status](docs/status.md)

> **Working prototype.** It runs on your machine with simulated payments. It is not accepted for real money, and none of the 28 work packages of the [plan](docs/plans/agent-commerce/CHECKLIST.md) is formally signed off. [What was tested and what is open](docs/status.md).

## What you can do

| | |
| --- | --- |
| **Sell more than products** | Combine [13 business models](docs/modular-business-models.md#profiles) into one offer, [say how the parts belong together](docs/modular-business-models.md#relations-between-the-parts) and publish it as a version. Each order keeps the price and terms it was made on, also when you change the offer. |
| **Run what you sold** | An order shows what each side still owes. Handing over, taking back, metering, billing and paying out are [steps in Studio](docs/modular-business-models.md#work-with-the-records-of-your-business), and the sidebar shows the areas your business has. |
| **Give everyone their view** | [Customers, companies, partners, the counter and your staff](docs/modular-business-models.md#where-a-published-business-shows) work from the same published model, each with the records they may see. |
| **Say what you need** | The [AI workspace](docs/agentic-workspace.md) answers a need with one verdict: use what exists, combine it, install an app, take over what another shop offers, build one, or refuse with a reason. |
| **Build what is missing** | [App Studio](docs/app-studio.md) turns a description into an app or a checkout rule. You and a coding agent edit the same version, and five reviews come before a release. |
| **Try before it counts** | Change model, pages, apps and flows in a [private sandbox](docs/workbench.md), publish them together and [take a release back](docs/modular-business-models.md#take-a-release-back) in one step. Let [simulated customers, whole businesses or a year](docs/customer-scenarios.md) run on it first. |
| **Limit people and agents** | [Mandates](docs/kernel-authority.md) say who may bind how much and who has to approve. [One switch](docs/agent-authority-controls.md#stop-the-shops-merchant-agents) stops the agents that work for your shop; buyers go on shopping. |
| **Own it** | Start every part with [one command](docs/first-tour.md) from images you build yourself, without an account at a vendor. [Pack your business](docs/business-package.md) as signed files for another installation, which can take over later versions too, or [move a running shop](docs/managed-hosting.md#moving-a-running-shop-to-another-installation) with its orders, deposits and open payments. |

<table>
<tr>
<td width="50%"><a href="docs/studio-interface.md"><img src="docs/assets/screens/rental-returns.jpg" alt="Studio of a hire business: what is lent and reserved, usage and bills, partners and payouts, and staff tasks in the sidebar, rentals with their due date, what to watch and next step in the list"></a><br><em>Studio follows the business: what is lent, what was used and what partners get, instead of a fixed menu.</em></td>
<td width="50%"><a href="docs/visual-workspace-canvas.md"><img src="docs/assets/screens/shop-canvas.jpg" alt="Shop design in a private sandbox with home page, product page, category and lookbook side by side"></a><br><em>The pages of a shop side by side on one canvas, in a private sandbox.</em></td>
</tr>
</table>

## How it works

[![A need becomes a business model, pages and apps, goes live from a sandbox, is recorded as agreements in the kernel and is measured](docs/assets/architecture/business.svg)](docs/architecture.md)

1. **Describe.** A [model](docs/modular-business-models.md) lists promises and how each is charged. The compiler checks units, dependencies and rights and pins the version.
2. **Release.** Model, offers, pages, apps and flows are changes of a sandbox. They go live [together or not at all](docs/modular-business-models.md#release-a-model-from-a-sandbox).
3. **Agree.** Checkout sells the published version. The [kernel](docs/architecture.md#the-economic-kernel) records the agreement, what is owed and balanced entries in the same PostgreSQL transaction as the order.
4. **Fulfil.** Charging a card, booking a parcel or sending a mail starts from a stored event or job. What a provider does counts only when the provider confirms it; a payment you take yourself is confirmed by you or the register.
5. **Improve.** A goal has limits and a budget. Its experiment ends as [improved, taken back or not provable](docs/knowledge-workspace.md#goals-and-experiments).

An AI model proposes, the core decides: it calculates or checks price, stock, rights and orders itself. An agent changes a price on its own only [within limits you set](docs/knowledge-workspace.md#autopilot-levels-and-the-daily-limit). Selling works without an AI model.

## Try it

You need Docker, Rust 1.96 or newer, Node.js 22 or newer and Python 3.

```bash
git clone -b feature/veyndo-v5 https://github.com/veyndo/veyndo.git
cd veyndo
./scripts/dev.sh
```

The first start builds the server and the frontend. Then open:

- **Shop:** `http://127.0.0.1:8787/`
- **Studio:** `http://127.0.0.1:8787/#merchant`, then **Create shop**

[Quickstart](docs/quickstart.md) explains models, ports and restarts. The [first tour](docs/first-tour.md) starts the complete installation, including the services that build and measure generated pages, and walks through one order and one release. Its prepared images cannot be loaded without signing in and follow the main branch, so [build the three images](docs/first-tour.md#options-and-limits) from this checkout first.

Then try one of these:

- [Publish an offer that sells and lends](docs/modular-business-models.md#publish-one-offer-from-several-models-in-studio)
- [Let an agent buy from your shop](docs/agent-purchase.md) with `curl`
- [Build your first app](docs/build-your-first-app.md)
- [Use the command line](docs/cli.md) or the [TypeScript, Python and Rust clients](docs/sdks.md)

## What is in the repository

One Rust server, one connector service and one frontend on PostgreSQL and Qdrant. The code is divided into 22 components, one of them the connector service. Each owns its rules and, where it has them, its tables and screens.

| Path | What it holds |
| --- | --- |
| [`components/`](components/) | The commerce components: catalogue, inventory, pricing, checkout, orders, payments, customers, B2B, marketing, apps, intelligence, Studio and more, with their migrations and screens |
| [`crates/`](crates/) | The economic kernel, the compiler and planner for business models, automation, model providers, load tools |
| [`src/`](src/) | The server that composes them, with REST, MCP, UCP, ACP, onX and GraphQL |
| [`extensions/`](extensions/) | The connector service, bundled provider apps, the app runtime and its contracts |
| [`frontend/`](frontend/) | Shell of storefront and Studio, shared building blocks, the runtime of generated pages |
| [`sdks/`](sdks/) | Generated clients in TypeScript, Python and Rust, and the `veyndo` command line |
| [`proof/`](proof/) | Lean proofs of small money, stock and order rules, compared with the Rust code |
| [`scripts/`](scripts/) | Local start, test suites and checks. Python is a development tool here, never part of the running shop |
| [`docs/`](docs/) | The handbook |

[How the parts fit together](docs/architecture.md) · [Which file owns what](docs/source-map.md)

## Read on

| You want to | Read |
| --- | --- |
| see everything it does | [Feature guide](docs/features.md) |
| understand a purchase, security and hosting | [Production architecture](docs/production-architecture.md), [security](docs/security.md), [deployment](docs/deployment.md) |
| connect your own code | [API reference](docs/reference/README.md), [SDKs](docs/sdks.md), [webhooks](docs/webhooks.md) |
| build apps | [App platform](docs/app-platform.md), [workshops](docs/app-tutorials/README.md) |
| know how it is tested | [Testing](docs/testing.md), [what the proofs cover](docs/formal-verification.md) |
| see what changed | [Release notes](docs/current-release.md), [changelog](CHANGELOG.md) |
| contribute | [Contributing](CONTRIBUTING.md) |

<!-- roadmap:start -->
**Roadmap:** 13 of 13 stages work today. [See the stages](docs/roadmap.md).
<!-- roadmap:end -->

## License

Copyright 2026 Stefan Hamann. Veyndo is source available under the
**Veyndo Sustainable Use License 1.0**, see [LICENSE](LICENSE). You may run your own shops with it
and change it. Offering it to others as a shop platform or hosted service needs a separate
written licence. [What is allowed, with examples](docs/licensing.md).
Some packages carry their own licence file; third-party notices are in
[THIRD_PARTY.md](THIRD_PARTY.md).
