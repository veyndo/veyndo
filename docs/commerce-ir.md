# CommerceIR in Veyndo

The [platform plan](plans/2026-12-12-agentic-platform.md) separates three decisions. What can this shop do? How do the results of one operation become inputs to another? Who can actually run the resulting work? The operation catalogue answers the first question. The [Rust compiler](../crates/commerce-ir/src/lib.rs) answers the second. The existing domain handlers and approval workflow retain the third.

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

Use the [CLI](cli.md) with a selected parent shop and credentials. `commerce bootstrap NAME` creates a private sandbox on that server. Replace the sample scope with the returned ID. `commerce plan FILE` previews the plan. Review the server, shop, effects, steps and eligibility before supplying `--approve REVIEW_DIGEST`. The CLI binds the server and parent shop to the program digest. Simulation excludes agents, apps, external effects, stock and personal data. Writes are limited to reversible shopper cart changes.

`commerce compile SOURCE NEWDIR` builds a package through the host. `commerce verify DIR` checks the local lock. `commerce diff BASE CANDIDATE` compares the generated results of two source files. `commerce merge BASE LEFT RIGHT NEWDIR` takes three source files, merges independent edits and recompiles. Arrays are atomic. Resolve conflicts and agent exposure changes explicitly. This versions package definitions only. It never merges orders, stock or live shop data.

`commerce submit FILE` previews a task or scenario. Use a unique request ID, a specific model and at most six runs. Inspect [world.json](../sdks/cli/examples/commerce/world.json) and substitute the target identifiers. Approval uses the returned digest and requires a ready synthetic sandbox with simulated payments. Model usage can incur costs. Use `commerce status SANDBOX ID` with `--scenario` for a cohort. `commerce inspect PLAN MANIFEST` checks TRANSCEND export metadata and exits with code 10 on unresolved entries. It cannot certify native behavior.

## Upgrade and verification

Deploy the host before enabling new clients. No database migration is required. Existing queued work without a digest retains its prior checks. Drain pending reviewed tasks before downgrading the worker. To disable simulation, withhold `environments.manage` from the relevant principal or deny the simulation tool at the host. Keep app installation behind its existing review.

Run `python3 scripts/testing/operation_coverage.py` to measure graph coverage and `python3 scripts/structure.py` to check generated clients and module ownership. The core CI partition also runs the compiler conformance script above. It verifies native validation, matching client and server digests, lifecycle counterexamples, tampering, binding errors and synthetic replays. A live acceptance run still needs two isolated shops, a real PostgreSQL worker restart, a revoked grant, a changed contract, fresh model trials and inspection of committed events.
