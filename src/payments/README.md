# src/payments

Payments at the server. The payments component owns the ledger, the provider jobs and the checks; this folder registers routes and completes orders.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`accounts.rs`](accounts.rs): Routes of the provider onboarding and listing; the payments component owns the account binding rules.
- [`app_commands.rs`](app_commands.rs): App/Flow/MCP payment actions enqueue core jobs; provider-bound attempts prevent cross-app command authority.
- [`catalog.rs`](catalog.rs): Native payment operation descriptions, composed by the canonical operation registry.
- [`contract.rs`](contract.rs): Adapt the shared provider declaration grammar; native payment authority and actual effects remain attached.
- [`details.rs`](details.rs): Route of the native payment-only history projection; no financial command is executed.
- [`diagnostics.rs`](diagnostics.rs): Safe, provider-neutral operational hints.
- [`disputes.rs`](disputes.rs): Routes of the merchant dispute workspace: list, read with suggested evidence, save the evidence draft, submit or accept; the payments component owns rights, ledger effects and provider jobs.
- [`generic_receipts.rs`](generic_receipts.rs): Provider-neutral receipt admission and atomic allocation; verified evidence owns ledger transitions.
- [`host.rs`](host.rs): The server side of the payment ledger port: adapter configuration and the POS sale completion.
- [`instructions.rs`](instructions.rs): Routes of typed recipient instructions; the payments component owns the customer and compound merchant checks.
- [`instruments.rs`](instruments.rs): Customer-owned saved instruments expose only redacted metadata; immediate revocation and provider cleanup share payment jobs.
- [`merchant.rs`](merchant.rs): Shared merchant payment operation bridge; the payments component owns the rights and durable jobs.
- [`mod.rs`](mod.rs): Provider-independent payment ledger and durable workers; the PayPal adapter supports explicit Sandbox/Live environments.
- [`operations.rs`](operations.rs): Durable idempotent payment commands, customer context binding and serial refund admission.
- [`payouts.rs`](payouts.rs): Routes of the merchant payout view: balances, payouts, one payout's transactions and its reconciliation CSV; the payments component owns rights, provider calls and money checks.
- [`provider.rs`](provider.rs): Payment provider identity, tenant account configuration and immutable wire context.
- [`provider_webhooks.rs`](provider_webhooks.rs): Version-pinned HMAC notifications enqueue reconciliation; external event payloads never write monetary state.
- [`remote.rs`](remote.rs): Dedicated payment RPC, pinned service version and operator-owned egress; never ordinary app-action receipts.
- [`risk.rs`](risk.rs): Routes of the merchant risk workspace: the review queue and one assessment, the risk policy with its Rule Builder rules, and the review decision; the payments component owns rights, decisions, payment jobs and events.
- [`routes.rs`](routes.rs): Customer payment status/capture and merchant refund operations share the durable command API.
- [`sessions.rs`](sessions.rs): Customer-bound, short-lived provider UI sessions; iframe messages are never ledger receipts.
- [`storage.rs`](storage.rs): Transactional provider receipts and order state updates; external responses cannot invent amounts or tenants.
- [`subscriptions.rs`](subscriptions.rs): Server side of core-driven subscriptions: renewal orders placed with a completed copy of the signup cart, the worker step, and the merchant, plan and customer self-service routes.
- [`worker.rs`](worker.rs): Leased payment jobs and subscription renewals; the component owns the claim, the fence, the receipt and the schedule, this file binds the server ports.

Owned by a component:

- [`receipt_guard.rs`](../../components/payments/src/domain/receipt_guard.rs): Bind integer provider receipt amounts and status to the formally checked exact-match predicate.
- [`return_urls.rs`](../../components/payments/src/domain/return_urls.rs): Provider return/cancel URLs preserve the tenant and sales channel; navigation is never payment evidence.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

Provider-specific implementation belongs to its [app package](../../extensions/apps/paypal/README.md); this folder keeps the common ledger, admission and order effects. The bundled PayPal adapter runs in the server process, not in a sandbox; every other provider app is reached through [`remote.rs`](remote.rs).
