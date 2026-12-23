# Start here: your business as software you own

Veyndo is a commerce platform for a business that does more than sell goods from
stock. You choose what your business promises: sell, lend, grant access, book a
time, bill by use, share payments with partners. From that one description come the shop, your
team's tools, the portals and the tasks an AI agent may do.

One Rust core decides the price, the stock, the rights and the order, whoever asks: a
person in the shop, a colleague in Studio, your own code or an agent. That is the whole idea.

[![A need becomes a business model, pages and apps, goes live from a sandbox, is recorded as agreements and is measured](assets/architecture/business.svg)](assets/architecture/business.svg)

## See it yourself

1. [Start it on your machine](quickstart.md) and create a shop. All data is synthetic, payments are simulated.
2. Open **Studio → Business Models**, choose the models your shop runs and publish an offer.
   [How that works](modular-business-models.md#publish-one-offer-from-several-models-in-studio)
3. Buy it in the shop. In Studio the order now shows what each side still owes.
4. Change something in a sandbox and publish only that change. The [first tour](first-tour.md) goes through this step by step.

## What you can do with it

| | What happens | Read |
| --- | --- | --- |
| **Describe** | Combine business models into one offer, publish it as a version and change it later without touching running agreements. | [Modular business models](modular-business-models.md) |
| **Sell** | Shop, company portal and counter sell the same offer through the same checkout, and shopping agents buy through it. Partners see their shares and payouts in a portal of their own. | [What a shop sells](modular-business-models.md#what-a-shop-sells), [let an agent buy](agent-purchase.md) |
| **Run** | Studio shows the areas and steps your business has and your role allows. | [Studio interface](studio-interface.md) |
| **Ask** | State a need in a sentence. You get one reasoned answer: use, combine, install, take over, build or refuse. | [The AI workspace](agentic-workspace.md) |
| **Build** | Describe an app or a checkout rule. You and a coding agent work on the same versioned definition. | [App Studio](app-studio.md) |
| **Try** | Let simulated customers, whole businesses or a year run in a private sandbox. | [Customer scenarios](customer-scenarios.md) |
| **Take it along** | Host it yourself, and move a running shop to another installation. | [How a shop moves](managed-hosting.md#moving-a-running-shop-to-another-installation) |

## What never changes: the core decides

A model can propose. It cannot decide that a payment arrived, that someone is
allowed to do something, or that stock can be sold.

- **One owner for money and stock.** The core calculates the price,
  allocates stock and records the order in one transaction.
- **The same operations for everyone.** The storefront, Studio, the SDK, HTTP,
  MCP and UCP call the same operations with the same permission checks.
- **Review before effect.** Agents prepare changes against a known version.
  You approve them, or you set limits within which they may act.
- **The shop keeps selling.** Knowledge, reporting and model providers can be
  unavailable without stopping checkout.

[How a request travels through the core](production-architecture.md) ·
[How the parts fit together](architecture.md) ·
[What the Lean proofs cover](formal-verification.md).

## Pick your path

| You want to | Start with | Time |
| --- | --- | --- |
| Click through a complete shop | [First tour](first-tour.md) | 10 minutes |
| Run it from source | [Local quickstart](quickstart.md) | 15 minutes with Docker |
| Describe your own business | [Modular business models](modular-business-models.md) | 20 minutes |
| See an agent shop | [Let an agent buy from your shop](agent-purchase.md) | 5 minutes |
| Build and release an app | [Build your first app](build-your-first-app.md) | 10 minutes |
| Call the API from your own code | [Contracts and SDKs](sdks.md) and the [API reference](reference/README.md) | 5 minutes |
| Understand the parts | [Architecture](architecture.md) | 10 minutes to read |
| Know what is proven | [Status](status.md) | 5 minutes |

## What is ready and what is not

Veyndo is a working prototype. It is useful for trying the model and building
against it. It is not established production infrastructure.

| Works today | Not yet |
| --- | --- |
| Publish, sell and run a combined business on your own machine | Live payments with real money |
| Portals for customers, companies, partners, counter and staff | A payment, payout or refund certified with a real provider |
| Sandbox, release, simulation and the move to another installation | Capacity and recovery under production load |
| Agents that buy, and agents that prepare changes for your approval | Acceptance by somebody outside the project |

The [status page](status.md) says what was tested and what is open.
The [roadmap](roadmap.md) lists 13 stages that work locally, each with a dated record.

## How this handbook is organised

1. **Start here.** The idea and your first complete round.
2. **Agents buy.** Shopping channels, intent shopping, checkout and UCP.
3. **Agents work.** The merchant workspace, knowledge, approvals and limits.
4. **Build.** Your first app, the SDK, the components and the app platform.
5. **API reference.** Every route and MCP tool, with Try-it panels.
6. **Run the shop.** Catalog, orders, payments, countries and channels.
7. **Stay in control.** Rights, sandboxes, releases and hosting.
8. **Why you can trust it.** Architecture, tests, proofs and measurements.

Each chapter starts with the guide most people need first. Dated acceptance
records and module notes stay searchable in the complete reference.
