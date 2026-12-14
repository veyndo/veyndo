# CommerceIR in Veyndo

The [platform plan](plans/2026-12-12-agentic-platform.md) separates three decisions. What can this shop do? How do the results of one operation become inputs to another? Who can actually run the resulting work? The operation catalogue answers the first question. The [Rust compiler](../crates/commerce-ir/src/lib.rs) answers the second. The existing domain handlers and approval workflow retain the third.

For unordered goals, provider selection, dependency graphs and invalidation see [deriving work from contracts](capability-synthesis.md).

For a connected journey with independent trial and publication approvals, follow [the commerce pilot](commerce-pilot.md). It also covers feedback and a second release scoped to prices.

## Try it without a shop

Build the server and client separately from the repository root. Both executables are named `veyndo`. These commands produce local reports without submitting work.

```sh
cargo build --locked --bin veyndo
cargo build --locked --manifest-path sdks/cli/Cargo.toml
examples=sdks/cli/examples/commerce
target/debug/veyndo --commerce compile "$examples/operations.json"
target/debug/veyndo --commerce replay "$examples/offer.json" "$examples/offer_results.json"
target/debug/veyndo --commerce package "$examples/workspace.json"
sdks/cli/target/debug/veyndo commerce doctor
python3 scripts/testing/commerce_ir.py
```

The [six step program](../sdks/cli/examples/commerce/operations.json) reads an order and a knowledge source, prepares separate updates, creates a task and looks up that task. The dependency sets are `[[], [], [0], [1], [], [4]]`. The planner reports `executed=false` and `sandboxEligible=false`. No model is called. Change the order revision binding to read from step 1 and compilation fails even though both revisions are integers.

The [workspace source](../sdks/cli/examples/commerce/workspace.json) generates related plans and contracts, two admin views, list and save actions, permissions and tool metadata. Only listing plans is exposed to agents. Contract activation requires a draft and the original plan. Each declared example runs against the native lifecycle rules during compilation. The compiler also supports product and order extensions in format 1. See the [examples](../sdks/cli/examples/commerce).

## From a brief to a private business

Try the [interactive offline walkthrough](business-demo.html). Select a shop, compare a second revision and follow the workflow buttons. The page embeds six native compiler results. Its German briefs describe authored fixtures. The page simulates movement along emitted edges locally. Rebuild the snapshots with `python3 scripts/testing/business_demo.py` after building the host.

| Business source | Buyer and staff experience | Change in the second compilation |
| --- | --- | --- |
| [Trade Roast](../sdks/cli/examples/business/trade_roast.json) | Coffee cases, sample tracking and a shop wide quote review | Espresso goes from 12 to 24 bags at €18.50. The minimum gross total becomes €444. Internal sample access disappears from MCP. |
| [Studio Oak](../sdks/cli/examples/business/studio_oak.json) | Dining tables, linked builds and inspections, order review | Shorter delivery, internal inspection reads for authorized agents and removal of the additional order review |
| [Camera Exchange](../sdks/cli/examples/business/camera_exchange.json) | Buyer advice, immutable serial numbers, testing and repair | Calibration becomes mandatory before readiness. Advice remains visible on product pages and the MCP read is removed. |

Format 3 describes an addition to an existing Veyndo shop. A single source yields catalog writes, public product guides, private records, Studio views, workflow rules, optional native review gates and app tools. The compiler accepts one to twenty products, one to six processes and one configured shop locale and currency. Prices use integer currency minor units. Taxes use basis points. The host checks gross amounts at the minimum purchase quantity with the pricing component. Discounts, channel adjustments, shipping and the final tax assessment remain checkout concerns.

Each process declares fields and states. The first state is initial. Empty successor lists denote completion. Every state must be reachable and have a route to completion. The compiler exercises initial values, every ordered status pair and mutations of immutable fields through native lifecycle validation. References link private records. Workflows require staff action. A product purchase does not automatically open a process record. The optional order and quote reviews apply to **all** respective transactions in the target shop. Private processes currently use `orders.read` and `orders.write`. Only opted in list actions become agent tools.

### Review and create

In App Studio select the platform model, choose **Create a new business**, select the private environment and describe the offers, buyer guidance, constraints and processes. A provider proposes structured data under the shop's language and currency. One repair attempt is allowed. The original source and compiler lock are retained in the development build. Reopen that build for the original draft. Editing the JSON in review invalidates approval and does not rewrite the saved version. Read all generated content and verify prices, tax, inventory, grants and shop wide effects. Enter unresolved questions under `gaps` to block launch.

Alternatively run these commands from the repository root. The first example needs no credentials. Connected commands require an authenticated parent shop, a private sandbox and an appropriate personal session. Design uses a configured provider and can incur model costs. You can also skip design and review an authored file directly.

```sh
target/debug/veyndo --commerce package sdks/cli/examples/business/trade_roast.json
cli=sdks/cli/target/debug/veyndo
"$cli" commerce design "$SANDBOX" brief.txt candidate.json --provider "$PROVIDER" --model "$MODEL"
"$cli" commerce compile candidate.json review
"$cli" commerce verify review
"$cli" commerce launch "$SANDBOX" candidate.json
# After inspecting the preceding preview, supply its exact reviewDigest.
"$cli" commerce launch "$SANDBOX" candidate.json --approve "$REVIEW_DIGEST"
```

`commerce compile` includes the release in `business.json`. Local lock verification checks consistency, not publisher identity. A plain app install only handles the manifest. Use `commerce launch` for the whole business. The CLI binds its approval to the parent and host in addition to the native review. Studio uses the native digest directly. The host recomputes the lock and target including the settings revision. It checks personal authorization, environment ownership, compatibility, exact grants and empty gaps. App creation, the native product editor and guide writes share one database transaction. An existing app or product collision must abort creation. This path provides neither upgrade nor live rollout. A lost response requires inspection of the sandbox before retrying.

The test in `scripts/app_generation.py` requires PostgreSQL, local HTTP listeners and a synthetic model. It exercises generation, a collision on the second product, replay, the private cart and live isolation. The offline checks in `scripts/testing/commerce_ir.py` cover deterministic compilation, host validation, independent digest checks, malformed sources, missing release files and changed prices. They cannot establish transaction behavior.

## The integration boundary

1. The host resolves native operations from the same registry used by discovery and SDK generation. Authenticated requests use current permissions and shop specific installed tools. Offline compilation can only inspect native contracts and conveys no rights.
2. `merchant.operations.compile` accepts `{"program": …}`. Version 1 accepts one scope, a call budget and up to 50 steps in topological order. Each binding names a zero based earlier step and two declared JSON pointers. A declared prerequisite, a suggested compatible type and an actual binding have distinct meanings. Bindings cannot transfer an approval. A digest covers the program and resolved contracts.
3. Studio can request this report on a work proposal. Approval of supported Studio work binds the actual steps and app versions to an `executionDigest` in the existing task queue. The worker recompiles the native part and compares the digest on entry, including resume. The domain handlers still check permissions and revisions. The worker does not accept arbitrary compiled graphs.
4. `merchant.operations.simulate` requires a privileged human, a matching digest, explicit confirmation and a private sandbox. It runs up to 16 eligible steps in sequence through the original handlers. The cursor checks actual results before binding them. Sandbox cart changes can persist. On a failure inspect the sandbox before retrying. This is neither an atomic transaction nor a live deployment path.
5. `merchant.operations.package` takes `{"source": …}`. It returns a manifest, a tool contract and a lock after native host validation. For format 3, the connected report includes the target and review digest for the separate private creation operation. A lock detects mismatched files. Publisher identity requires independent trust.

## Connected use

For a goal with several roles, conditions and independent success criteria, see [commerce missions](commerce-missions.md). Format 5 compiles each alternative into a native program and uses the same approval and recovery path.

Use the [CLI](cli.md) with a selected parent shop and credentials. `commerce bootstrap NAME` creates a private sandbox on that server. Replace the sample scope with the returned ID. `commerce plan FILE` previews the plan. Review the server, shop, effects, steps and eligibility before supplying `--approve REVIEW_DIGEST`. The CLI binds the server and parent shop to the program digest. Simulation excludes agents, apps, external effects, stock and personal data. Writes are limited to reversible shopper cart changes.

`commerce compile SOURCE NEWDIR` builds a package through the host. `commerce verify DIR` checks the local lock. `commerce diff BASE CANDIDATE` compares the generated results of two source files. `commerce merge BASE LEFT RIGHT NEWDIR` takes three source files, merges independent edits and recompiles. Offers and processes merge by ID. Independent additions at the end use a stable ID order. Other arrays, including state sequences, stay atomic. Resolve conflicting commercial terms, incompatible ordering and agent exposure changes explicitly. This versions package definitions only. It never merges orders, stock or live shop data.

`commerce submit FILE` previews a task or scenario. Use a unique request ID, a specific model and at most six runs. Inspect [world.json](../sdks/cli/examples/commerce/world.json) and substitute the target identifiers. Approval uses the returned digest and requires a ready synthetic sandbox with simulated payments. Model usage can incur costs. Use `commerce status SANDBOX ID` with `--scenario` for a cohort. `commerce inspect PLAN MANIFEST` checks TRANSCEND export metadata and exits with code 10 on unresolved entries. It cannot certify native behavior.

## Run buyer trials and reviewed programs

A format 3 source also describes its own buyer trials. The compiler constructs an empty cart, a replacement at minimum quantity and a fresh quote for every offer. Each replacement binds both the token and revision of its own cart. A trial requires exactly one matching line, quantity, currency, scale and gross total. An unexpected discount can produce a mismatch worth reviewing. Final shipping, provider charges, stock reservation, payment and checkout are outside the trial.

Run this example locally. The adapter holds carts and receipts in memory. It uses the checkout component's quantity and quote logic with the selected settings. After every accepted call it discards the execution cursor and rebuilds it from receipts. It fails on repeated dispatch. This tests program recovery independently of PostgreSQL, network transport, active promotions and credential storage.

```sh
target/debug/veyndo --commerce trial sdks/cli/examples/business/trade_roast.json fixtures/demo-settings.json
```

For a connected trial install the business in the private environment first. In Studio choose **Review buyer trials**, check the target and call count, then **Start approved trials**. A run creates temporary shopping activity in that sandbox. Studio follows the task by ID. The CLI can test an existing installation or run an eligible version 1 program in the same worker.

```sh
cli=sdks/cli/target/debug/veyndo
source_file=sdks/cli/examples/business/trade_roast.json
"$cli" commerce run "$SANDBOX" "$source_file" coffee_01
"$cli" commerce run "$SANDBOX" "$source_file" coffee_01 --approve "$REVIEW_DIGEST"
"$cli" commerce status "$SANDBOX" "$TASK_ID"
```

Use one stable request ID per intended run. If a submission response is lost, repeat the identical approved request. A changed document, shop, actor, channel, settings revision, call budget or contract invalidates the approval. Choose a new ID only for a new run. CLI review also pins the host and parent. A request requires a personal session, assistant access, environment management and current operation permissions. Configure `PLATFORM_SECRET_KEY` for encrypted checkpoints. Keep the key stable while work is pending.

The MCP operation `merchant.operations.run` accepts a request ID and exactly one of `program` or `source`. A preview never queues work. Submission adds the returned digest and explicit approval. The existing task owner reserves a quota attempt and records the request fingerprint. It allows up to 16 steps in a supplied program or up to 20 three call buyer journeys subject to the 32 KB task envelope. Eligible actions are scoped low risk reads with declared outputs and constrained cart operations. The path excludes provider calls, order placement, stock writes, app commands and arbitrary merchant writes. A trial verifies observable cart behavior for the supplied products. It does not certify the installation or identity of an entire app.

For each step the worker rechecks authority and target, authenticates any saved projection against the task, plan, step and resolved input, or dispatches the native handler. Cart mutations mark an in flight effect before dispatch. Interrupted writes without a confirmed receipt stop as `uncertain`. Inspect the sandbox and reconcile before starting new work. Automatic resume and manual replay of an uncertain commerce task are blocked. Cancellation stops further work and cannot undo already admitted cart changes. Status exposes counts and final comparisons. Cart tokens and offer signatures stay out of public progress. A completed run can report `passed=false`. A custom program with no price assertions checks typed completion only.

## Upgrade and verification

Deploy the host before enabling new clients. No database migration is required. Existing queued work without a digest retains its prior checks. Drain pending reviewed tasks before downgrading the worker. To disable simulation, withhold `environments.manage` from the relevant principal or deny the simulation tool at the host. Keep app installation behind its existing review.

Run `python3 scripts/testing/operation_coverage.py` to measure graph coverage and `python3 scripts/structure.py` to check generated clients and module ownership. The core CI partition also runs the compiler conformance script above. It verifies native validation, matching client and server digests, lifecycle counterexamples, tampering, binding errors and synthetic replays. A live acceptance run still needs two isolated shops, a real PostgreSQL worker restart, a revoked grant, a changed contract, fresh model trials and inspection of committed events.

## Shop versions and limited rollout

A merchant can change prices while another person or an agent works on a sandbox catalogue. The reviewer sees the current price in the proposed result. The next publication compares the draft with its own last published draft and live with its own last published result. This matters when those versions differ. The draft can still contain the former price. Publishing a later description must preserve the newer price.

1. Clone the shop with `veyndo sandbox create`. Use the live parent for review. Each sandbox owns a private snapshot of publishable content. Existing forks remain readable without a migration.
2. Run `veyndo sandbox diff ID --json`, or open the same sandbox in Studio. The server returns `reviewVersion: 1`, a permission filtered lock, forward changes, optional reversals and operational exclusions. The lock lists content fingerprints and app schema and permission hashes. Private app records and B2B rows stay outside the unit index. Visible actionable digests contribute to the review revision.
3. Inspect the proposal and select up to 50 units. Pass `--revision REVISION` to bind a CLI release to the entire review. Studio does this automatically. A changed review or missing read or write permission prevents publication. Clients that submit only key and digest keep per unit checks. Refresh older preupgrade diffs because digest semantics changed.
4. `product:<id>` separates name, description and each translation by language ID. Commercial terms, categories and other product fields form one coupled definition. `experience` keeps the headline with its locale. Flow and rule labels are distinct from their definitions. All other units stay atomic. A collision, a removed live unit or conflicting insertion requires review. Resolve by editing the draft or preparing a fresh fork. There is no force switch.
5. The publisher recomputes the proposal under the existing native locks, validates the final aggregate, reads back canonical values and commits with the release event. Stock changes stay with the inventory owner. A new product enters live with zero inventory. The release API does not delete products.
6. Review reversals independently. The last publication per unit can restore existing product copy, translations or a storefront experience. A new language, an added unit or a nonpresentation publication has no automatic inverse. The server retains only the previous presentation and its published values in the fork. Changes to the same part since then invalidate the reversal. A reversal creates another release and preserves unpublished work. Use native release history for older events.

### Testing a page before switching everyone

In the page designer, create a variant, choose its share and duration, prepare the design in a sandbox and review both pages with the experiment. Publishing registers a draft. The merchant must start it separately in the live workspace. Choose 1, 5, 10 or 25 percent for a limited rollout. The default 50 percent retains the original randomized experiment. Shares are probabilities for eligible consenting carts, not hard quotas or access controls on the published variant URL.

Assignment uses the existing secret keyed cart allocation and persisted experiment row. A limited assignment is refreshed every minute while active in the storefront. A missing variant, failed product request or render error falls back to the control for that visit. A failed refresh clears the assignment. Stop the experiment to end new assignments. Already loaded clients observe the stop on their next successful refresh or revert on a failed refresh. No client error can stop traffic for the entire shop. Limited runs never claim causal uplift or automatically promote a page.

Run `cargo test --locked -p veyndo-studio --lib`, `cargo test --locked -p veyndo-intelligence --lib` and the CLI and frontend suites. The database and HTTP scenarios live in `scripts/staging.py` and `scripts/site_commands.py`. Use disposable shops. The review lock is a consistency check. It conveys no authority and it cannot be used as a financial restore point.

## Build connected extensions

One merchant request can use existing operations and compose multiple app packages. The [example](../sdks/cli/examples/commerce/extension.json) connects two separately versioned workspaces. Dispatch reads the quality register via `supply.quality` in the range `^1.0`. It can list inspections. It cannot certify a batch or automatically block shipping. Cross-record enforcement needs its own domain contract.

### From a brief or example histories

Use **Build connected extensions** in App Studio or the CLI. Configure a model for drafting only. For a first offline run use the checked in request.

```sh
server=target/debug/veyndo
cli=sdks/cli/target/debug/veyndo
sample=sdks/cli/examples/commerce/extension.json
"$server" --commerce resolve "$sample" > report.json
"$cli" commerce design "$stage" brief.txt proposed.json --extensions --provider "$provider" --model "$model"
```

The developer endpoint accepts `mode=extension`. Its structured response can suggest processes, field types, immutable fields, sample values and paths. The host chooses permissions, sets private visibility and leaves the acceptance set empty. Each unsupported requirement stays in `unresolved` and blocks a handoff. A provider draft receives the brief and available native operation names. Keep credentials, customer records and independent tests out of that brief.

A format 4 source gives the goal, the exact operation names, up to eight modules and a separate list of checks. Supply synthetic records. Each path starts at the same state. The compiler infers scalar types, required fields and directed transitions from adjacent observations. Each module compiles through the native workspace compiler. Labels use the shop's main locale. Agent read access defaults off. The generated list port is read only and saving requires native actor permissions.

Write acceptance cases independently. Never copy a training record into a check. Include a successful state change and a denied operation on well shaped records per port. For instance, a different lot may move from inspected to failed. It may never skip directly from received to passed. The compiler only receives the positive traces. The separate evaluator uses native field and lifecycle validation. The hash of the whole acceptance set is fixed before compilation. This separation cannot establish who authored a test or that all requirements are covered.

### Rebuild and distribute

Use the [static catalogue and CLI](extension-exchange.md) to distribute and combine independently signed sources. A local mirror is an array of signed source bundles in the request. This example uses jq. Configure the signing seed as a private base64 encoded Ed25519 seed file. Only the publisher uses it.

```sh
jq '.modules[1]' "$sample" > quality.json
echo '{"publisher":"collective","keyId":"first","license":"LicenseRef-Veyndo-SUL-1.0","host":">=0.1.0, <2","upgradeNotes":"First release"}' > metadata.json
"$server" --commerce sign quality.json metadata.json < "$seed_file" > signed.json
jq --slurpfile signed signed.json '.mirror=[$signed[0].bundle]' "$sample" > request.json
"$server" --commerce resolve request.json trusted-publishers.json > rebuilt.json
python3 scripts/testing/commerce_ir.py
```

The publisher name must own the app ID prefix. Establish trust in the public key independently. The operator's trusted file has shape `{"collective":{"first":"BASE64_PUBLIC_KEY"}}`. Only the offline command takes a key file. The running host uses its configured `APP_PUBLISHERS`. Removing a key prevents future mirror admissions after configuration reload. It does not uninstall apps. A signed lock commits to source, compiler recipe, workspace, unsigned manifest and contract. The installer also checks the native package and port signatures. No registry network is required. The offline report cannot check a shop's current grants or installed packages.

### Review and hand off

Run these commands with an authenticated parent shop and a shared sandbox. Adapt the locale in the unsigned example before signing. Configure the server's existing secret storage to seal handoffs. The author runs the first command. A different merchant with the required installation rights runs the other two after receiving the private handoff and inspecting its contents.

```sh
"$cli" commerce extend "$stage" request.json --handoff review.json
"$cli" commerce extend "$stage" review.json
"$cli" commerce extend "$stage" review.json --approve "$approvalDigest"
```

The second command prints an approval digest bound to the server and review. Edits require a new handoff. The ticket expires after 24 hours. Review includes the actual shop, versions, permissions, source, derived screens, dependencies and failed cases. The planner checks exact installed ports first, then matching mirror entries, then locally compiled proposals. It rejects implicit upgrades, rewiring existing consumers, missing dependencies and cycles. A fully reused request requires no installation. Use `commerce extend SANDBOX NEW --against OLD` to compare proposals in one sandbox. Both Studio and CLI use `merchant.operations.package` and `merchant.operations.launch`. The latter rebuilds under the installer lock and installs all new packages in one sandbox transaction. Nothing is published. With the example installed, POST an empty object to `/api/apps/collective_dispatch/ports/supply.quality` in the sandbox to read the provider's page.

[Python](../sdks/python/examples/extension.py), [TypeScript](../sdks/typescript/examples/extension.ts) and [Rust](../sdks/rust/examples/extension.rs) clients show review only. Supply VEYNDO_URL, VEYNDO_SANDBOX and VEYNDO_SESSION through a private environment. Pass the JSON on stdin for Python and Rust or in VEYNDO_SOURCE for TypeScript. The [integration test](../scripts/testing/extension_handoff.py) runs in the app package suite with disposable accounts.


## Test behavior across markets and platforms

[World](world.md) compares strategies at equal budgets using native cart prices and replayable synthetic markets. [Portable extension comparisons](portability.md) check external translations against native configuration and record rules. Each path keeps its own evidence category. Neither path publishes a shop or changes permissions.
