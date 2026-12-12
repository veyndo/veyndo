# Veyndo as a programmable commerce platform

Implementation proposal · 12 December 2026 · baseline `64c4f8ad`

## Implementation checkpoint · 12 December 2026

See [CommerceIR and reproducible checks](../commerce-ir.md). The K1 and K2 baseline below records the first patch. The current native registry has 231 operations, 33 declared result projections and 45 of 91 prerequisite edges with declared producer outputs. There are 120 semantic ports across 50 operations. An output projection alone does not permit a transfer.

The [business compiler](../commerce-ir.md#from-a-brief-to-a-private-business) now connects a merchant brief to product data, buyer guides, Studio processes and scoped agent tools. [Compare six compiled packages](../business-demo.html). These synthetic cases exercise the compiler. The independent acceptance demo below is still open, including subscriptions, fresh provider trials, cross shop adoption and revocation during execution.

| Release | Implemented in this branch | Outstanding acceptance work |
| --- | --- | --- |
| 2.0 | Registry, semantic bindings, graph compilation, SDK generation, Studio preview | Remaining producers, live tenant and failure tests |
| 2.1 | Business and capability sources, products, private views, buyer guides, workflows, native pricing and locks | Broader rule language, buyer journeys and upgrade safety |
| 2.2 | Reviewed worker digest and revalidation, constrained sandbox execution | Durable execution of general graphs, interruption and recovery trials |
| 2.3 | Source diff and three way package merge | Shop history, preview environments, rollout and revert |
| 2.4 | Provider authoring in Studio and CLI, reviewed private creation path | End to end agent authoring, signed discovery and independent adoption |
| 2.5 | Synthetic cohort submission and status through the existing worker | Reproducible world state, comparative trials and controlled learning |
| 3.0 | TRANSCEND plan and manifest inspection | Foreign runtime adapters, behavioral parity and performance measurements |

The existing license is unchanged. The release gates below remain in force.

**Acceptance demo.** From a clean checkout, an independent developer starts a synthetic shop, connects an agent of their choice and asks for a new business capability. The agent finds missing operations, builds a versioned package, creates both buyer and merchant experiences, tests it against a fork and submits a review. A second shop installs that package with a different model and different permissions. Neither shop needs a core patch. Revoke a grant halfway through the demo and the affected work must stop.

Use three unrelated reference businesses to prevent a solution tailored to one demo. Start with configurable furniture and dealer approval, then digital subscriptions and a wholesale catalogue with negotiated terms. A fourth, independently chosen business stays unseen until acceptance. Each must support an ordinary browser and an external agent. Start each with synthetic data and simulated payment. A real provider journey needs separate evidence.

## How to ship

The schedule below assumes three parallel workstreams of two engineers each, with shared product, design, operations and legal support. Weeks are relative to kickoff. These are estimates for pilot gates, not release dates. Reestimate after the first two weeks using measured throughput. Keep the existing server and component ownership. Each pull request must ship a usable path, a regression test, an upgrade note and a way to disable the new behavior.

| Track | Owns | First deliverable | Depends on |
| --- | --- | --- | --- |
| A · Contracts and execution | Registry, SDKs, IR, compiler, task worker, verification | Check one typed cart journey from Rust through an SDK | Existing domain owners |
| B · Product and ecosystem | App Studio, agent UX, registry, SDK onboarding, external adapters | An external developer reproduces the journey locally | A publishes versioned fixtures |
| C · Evidence and operations | Twins, experiments, benchmarks, releases, reliability | Record exact baseline, run negative controls, test interruption | Existing sandbox, outbox and payment ledger |

**Decision boundary.** The domain components retain price, inventory, order, tax, payment and approval authority. Models suggest a typed change. Every eventual write runs through the original handler with fresh rights, tenant, revision and budget checks. No extra ledger or queue. Keep current `v1`, Store API, MCP and protocol clients working. Introduce new representations behind explicit versions and compare old and new results before switching callers.

## First ten working days

| Days | Owner | Change | Exit condition |
| --- | --- | --- | --- |
| 1–2 | A | K1. Add native cart result schemas in `src/capabilities/schema.rs`. Publish them through the registry, planner, generated clients and WIT. | Four new outputs, typed SDK call chain, rejection of malformed money and revisions, independent check for large app data. |
| 1–2 | C | K2. Record result coverage against the compiled export and run the SDK chain offline. Add a live fixture to `sdk_smoke`. | Five broken contracts fail. Run the server suite on a disposable database before merging. Distinguish generated schema coverage from runtime evidence. |
| 1–3 | B | D1. Observe three external developers starting the existing local tour. Instrument time to first MCP call, first extension and first review. | List each manual intervention, OS and failure. No paid model or external account required for replay. |
| 3–4 | A | K3. Trace `merchant.order`, `merchant.run.create` and `knowledge.source.detail` to their actual handlers. Add result fixtures for each admitted identity, redacted response and recoverable error. | Each required field is present on every successful variant. Keep private fields out of public schemas. |
| 3–5 | C | K4. Build a disposable two-shop checkout test, force a stale cart, wrong shop, lost response and revoked grant. | Assert durable database state, event count and absence of duplicate effects after recovery. |
| 4–6 | B | D2. Extend the existing CLI with a doctor command and a local bootstrap that prints a scoped connection for an external client. | Exercise macOS and Linux, fail clearly on missing dependencies, never print bearer tokens in logs. |
| 5–7 | A | K5. Add a versioned binding to the planner. Identify an earlier step, a declared result pointer, destination pointer and semantic type. Resolve and validate in memory. | Reject forward references, missing results, optional fields without guards, mixed tenants, money as a revision and a credential in an unapproved slot. |
| 7–9 | A + B | K6. Generate the same binding preview in Studio and the CLI. Keep approval separate from checking. | Preview lists affected objects, risk, missing inputs, authority and compensation. Existing planner clients retain behavior. |
| 8–10 | C | K7. Run at least three fresh model trials per scenario, plus recorded replays. Include wrong-shop intent with the same product ID in both shops. | Report per-model variance, denial quality, latency, cost and infrastructure failures. Any wrong-shop proposal blocks automatic application. |
| 10 | All | Review K1–K7 with one independent contributor. | Publish measured evidence and decide the next batch from the remaining dependency producers. |

### K1 and K2 baseline

Run `python3 scripts/testing/operation_coverage.py` from the root. The baseline has 227 operations, one declared result and 89 prerequisite edges from 54 distinct producers. The first patch raises result coverage to 5 and covers the source of 8 edges. A source schema does not establish a safe field mapping. Three cart dependencies have explicit handoff checks. The SDK example actually passes the newest cart token and revision. There is no general plan executor in this patch.

Order subsequent work by required upstream results, risk and production use. Cover the remaining 52 prerequisite producers first, then every supported write and the remaining reads. Publish exact numerator and denominator at every release. An open object with no typed properties does not count. A handler with multiple success shapes needs a discriminated contract or an explicit reason for its exclusion.

## Release train

### 2.0 · Semantic kernel · weeks 1–6 · A and C

1. Keep input, result, problem type, facts, preconditions and effect classification beside each domain operation. Extend the existing export. Generate MCP discovery, SDKs, WIT and OpenAPI from it. Map HTTP v1 operation IDs to the corresponding owner where semantics agree. Test discrepancies instead of assuming protocol equivalence.
2. Add semantic types for scoped IDs, revision clocks, money with currency and scale, credentials, approvals and provider receipts. Require a binding to match the type and the identity of the resource. Do not equate any two strings. Distinguish ordering constraints, external prerequisites and actual value transfer.
3. Introduce separate results for admissibility, complete inputs, approval and execution readiness. A name earlier in a list cannot certify successful execution. Explicitly carry unresolved requirements through planning. Never infer approval from a valid plan.
4. Ship cohorts for cart, catalogue, order, automation, B2B, payment and apps. Preserve external uncertainty. A malformed provider result after a write requires reconciliation. Never automatically repeat a payment.

**Gate.** Every dependency producer on a released journey has validated output, typed bindings and a replay fixture. All declared writes have identified irreversible effects. Negative tests deliberately change one result field, actor, currency or revision. Block breaking changes through the existing component version check. Target full native coverage before declaring stable 2.0.

### 2.1 · CommerceIR and the compiler · weeks 4–10 · A and B

Extend the canonical Manifest and package contracts. Keep source intent, normalized intermediate representation and signed executable artifact as three separate records linked by digests. The first IR supports entities, fields, references, commands, events, typed expressions, decisions, state transitions, user views, policies, tests, resources and port imports. Use explicit versioned migrations and stable identifiers. Store display labels in the existing language system.

Compiler stages in order:

1. Parse and validate a size bounded document. Resolve package versions, namespaces and imports. Reject undeclared capabilities and cycles that have no bounded execution semantics.
2. Infer types, join required permissions and affected data, calculate effect summaries and check invariants. Require explicit human review for privilege expansion.
3. Emit the existing app manifest, native views, Flow definitions, WIT hooks, app data definitions, MCP contracts, tests and a change report. Use trusted templates for generated code. Keep arbitrary builds outside the serving process.
4. Run frozen examples and negative mutations. Sign the package digest and pin its dependencies. Install through the current app gateway. Recompiling identical inputs with a pinned toolchain must yield identical canonical artifacts.

**Gate.** A developer can build a new capability, install it in two shops, upgrade it with existing data, revoke one permission and revert a compatible version. A separate reader in another language passes the same conformance corpus. Unsupported operations produce explicit diagnostics with source paths.

### 2.2 · Agent runtime · weeks 6–12 · A and C

Extend `tasks`, existing run leases, worker checkpoints, outbox and agent grants. Persist a goal with owner, tenant, permitted objects, success measure, time horizon, budget, cancellation policy and an approved plan digest. Model provider and version are logged per decision. Keep private memory scoped to actor, shop, purpose and retention period.

* Lifecycle from proposed to validated, simulated, awaiting approval, running, reconciled and finished. Include cancelled, blocked and uncertain states. Interrupt after each boundary and resume from a recorded receipt.
* Delegation intersects parent and child scopes and atomically reserves a portion of the parent budget. Revocation cascades. A reviewer cannot approve its own proposed expansion of authority.
* Implement scheduled observations using the existing durable workers. Compare two interchangeable model providers and one local replay. Only an authorized executor invokes business operations. Separate external agents from local inference budgets.

**Gate.** Interrupt every transition in the reference journeys. No duplicate charge, wrong tenant mutation or spend past the authorized ceiling. Demonstrate cancellation during an in-flight call and reconciliation of an ambiguous provider response.

### 2.3 · Forkable shops and generated workspaces · weeks 8–15 · B and C

Version configuration, apps, workflows, views, approved knowledge and synthetic fixtures. A fork records the base digest, package lock, schema versions and policy revisions. Implement a three-way merge by stable object ID. Show conflicting edits and affected resources. Existing inventory clocks and financial history stay authoritative. Never restore order history or real stock from a branch.

Generate a merchant workspace and a buyer view from typed capabilities using existing A2UI and component slots. Support saved layouts and human edits, content language inheritance, accessibility, deep links, multiple devices and scope filtering. Disallow untrusted script execution in generated views. Repeat a journey after revoking access and changing the default locale.

**Gate.** CLI and Studio show the same plan and diff. Simultaneous edits create an explicit conflict. Test one live inventory change during review. A canary routes a limited audience to reversible presentation changes and reverts on predefined errors. Schema and money changes require independent rollout rules.

### 2.4 · Agents that extend the platform · weeks 11–18 · A and B

Add a capability gap report to planning. Retrieve installed and registry candidates first. If none fit, generate an IR proposal and example inputs in a private workspace. Freeze acceptance cases independently before compilation. A separate reviewer checks permissions, migrations, UI previews, side effects and failed cases. Submit the immutable artifact through the normal approval path.

Ship local commands for creating a capability, building, verifying, diffing and installing into a sandbox. Each command calls the same owner as Studio. Provide an SDK example in Rust, TypeScript and Python. Register signed packages with source, license, publisher key, lockfile, compatible host ranges, revocation status, upgrade notes and a reproducible build recipe. Support a local registry mirror for offline installs.

**Gate.** Two third-party developers each implement a different extension without monorepo changes. One package consumes a versioned port from the other. Reject incompatible upgrades and undeclared privileged access. A user can reproduce the published result from the source bundle.

### 2.5 · Veyndo World and controlled learning · weeks 12–22 · C

Use the real Rust server and synthetic tenants as the environment. Inject a controllable clock at domain boundaries in test builds. Generate inventories, demand, competitors, failed payments, returns and delayed deliveries from seeds. Provide reset, observation, action, step, reward and trace export through a thin research client. Run ordinary agents against the same admitted operations. No production service depends on the research client.

1. Separate recorded regression tests, fresh model runs, synthetic market experiments and live causal evidence in every report. Keep benchmark labels and hidden fixtures inaccessible to agent tools.
2. Score completed goals, net contribution after returns and fulfillment, policy breaches, human interventions, latency and inference cost. Compare against a fixed policy and a human-reviewed plan with equal budgets. A policy violation disqualifies a run regardless of reward.
3. Start with one synthetic day, progress to 30 and 90 days after deterministic replay, then one year. Publish replay seeds for public cases, rotate hidden cases and version each market model. Keep a challenge set with new businesses and new model providers.
4. Extend the existing experiment owner with preregistered hypotheses, one primary outcome, allocation, stopping rules, guardrails and delayed settlement. Run a real pilot only with explicit merchant approval. Store both negative results and their assumptions. Cross-shop sharing is opt-in and limited to reviewed, non-identifying templates.

**Gate.** Repeated seeded runs reproduce state and ledger totals under recorded actions. A stopped simulation cannot send real mail, initiate real payment or move live inventory. A successful simulation alone never changes a live shop. Publish uncertainty and inconclusive results.

### 3.0 · Portable commerce capabilities · weeks 16–28 · A and B

Coordinate with [TRANSCEND](https://github.com/sthamann/shopware-transcend) through a versioned interchange specification. TRANSCEND owns parsing and compatibility hosts. Veyndo owns the target compiler, admission and runtime. Start with Shopware, then WooCommerce and Magento. Keep the Veyndo runtime useful without installing another commerce system.

| Class | Execution | Acceptance |
| --- | --- | --- |
| Native | Compiled IR and bounded WIT hooks | Equivalent domain outcomes, lifecycle and UI behavior on held-out traces |
| Hybrid | Explicit isolated residual service calls | Every residual declared, bounded and traced, failures recoverable |
| Compatibility | Original runtime in an isolated host | Named platform and version, supported entry points, measured latency |
| Unsupported | No installation | Exact missing hook, dynamic behavior or permission and a reproducible example |

Cover configuration, migrations, catalogue and tax context, cart recalculation, admin and storefront state, assets, translations, scheduled jobs and uninstall. Compare original and target systems on synthetic traces before each upgrade. Report functional coverage per entry point and affected journey. An unexecuted path remains unknown. Block native classification on any unexplained financial or authorization difference.

**Gate.** Run at least three independently authored and appropriately licensed extensions per source platform. Include one UI extension, one business rule and one integration. Publish a support matrix and measured cold start, throughput and p95 overhead against the unextended host. Opening an extension file or parsing its entry points does not count as successful execution.

## Open source and distribution · parallel from week 1

* **Weeks 1–2.** Maintainers inventory copyright, dependencies, imported snapshots, private services, assets and prior licenses. Record whether each contribution can be relicensed, needs consent or must be replaced. The current [license](../../LICENSE) stays in force until the applicable rights holders authorize a change.
* **Weeks 3–6.** Propose Apache 2.0 for cleared kernel, IR, runtime, SDKs and conformance fixtures. Publish a decision process for governance, maintainers, compatibility policy, trademarks and security releases. Offer a self-hostable reference setup with synthetic providers. Keep paid hosting, operations and support commercially separable.
* **Weeks 4–10.** Distribute signed binaries, images, SDK packages and a single local bootstrap. A new developer should reach the first agent call in under five minutes on a documented reference machine, including the first download. Report cold and warm starts separately. Avoid requiring access to private services.
* **Weeks 8–16.** Publish the registry protocol, independent mirror, extension tutorial and compatibility kit. Start with ten external teams. Track time to first working package, first upgrade, repeat contributors, independent installations and monthly active deployments with opt-in measurement. Publish the evidence before claiming adoption.

## Operating decisions and release evidence

| Risk | Required control | Stop or recover |
| --- | --- | --- |
| Correct operation applied to the wrong shop | Bind the user's intended shop and actor to plan, approval, effect and receipt | Block ambiguous targets, request clarification and discard stale approval |
| Two agents contend for a resource | Bind resource identity and expected revision, reserve budget transactionally | Replan from current state, preserve original intent |
| Response lost after a write | Durable idempotency key and effect receipt | Reconcile before resuming, never blind retry |
| A generated package requests more rights | Compare permissions and dependencies against the previous signed version | Require independent approval and pin the last safe version |
| Documentation or SDK drifts | Regenerate from compiled registry, validate negative controls and check clean diff | Fail the change and report the owning module |
| Regression in production | Shadow comparison, limited rollout, latency and error budgets | Disable new path, keep historical transactions and use forward repairs |

For every gate attach the commit, toolchain, fixture version, test command, failures, metrics, remaining exclusions and deployment scope. Test old clients against new servers and the reverse. Compare p95 and throughput under fixed load. Investigate any regression above 5% before release. Budget and latency thresholds are proposed pilot criteria.

## Reproduce the first patch

Run from the root with repository prerequisites and frontend dependencies installed.

```sh
cargo build --locked --bin veyndo
cargo test --locked --bin veyndo
cargo test --locked -p veyndo-checkout --lib
python3 scripts/testing/operation_contracts.py --check
python3 scripts/testing/operation_coverage.py
python3 scripts/structure.py
frontend/node_modules/.bin/tsc -p sdks/typescript/tsconfig.json
node sdks/typescript/tests/typed-cart.ts
python3 scripts/formal.py
python3 scripts/formal/mutations.py
```

For the server journey, follow [testing](../testing.md) with an isolated PostgreSQL fixture and built workspace binaries. Run `python3 scripts/verify_integration.py --only sdk_smoke agent_gateway` with that fixture. Check the [typed example](../../sdks/typescript/examples/typed-cart.ts) and [coverage check](../../scripts/testing/operation_coverage.py). The offline SDK test uses a stub transport and does not prove a database commit. Formal checks cover the extracted kernel policies. The new registry and result projection are tested Rust code outside that proof boundary.
