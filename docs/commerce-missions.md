# Delegate a commerce goal

A merchant can give a team several ways to achieve a goal while retaining control of which products, quantities, prices and results count. The planner proposes how to divide the work. The native worker decides whether the goal was met.

[Download the offline mission lab](mission-demo.html) and open it locally. Try the furniture studio with three budgets. At €1,650 the 220 cm table qualifies. At €1,450 the first quote fails and a second role verifies the 180 cm table. At €1,200 the worker completes with an unmet goal. These are recorded runs with synthetic products and native cart pricing.

## Run without a server

From the repository root, build the host and run three checked examples.

```sh
cargo build --locked --bin veyndo
files=sdks/cli/examples
host=target/debug/veyndo
"$host" --commerce mission "$files/missions/sourcing.json" "$files/business/trade_roast.json" fixtures/demo-settings.json "$files/missions/choices.json"
"$host" --commerce mission "$files/missions/furnishing.json" "$files/business/studio_oak.json" fixtures/demo-settings.json
"$host" --commerce mission "$files/missions/rental.json" "$files/business/camera_exchange.json" fixtures/demo-settings.json
python3 scripts/testing/commerce_missions.py
python3 scripts/testing/mission_demo.py --check
```

The [café](../sdks/cli/examples/missions/sourcing.json) requires both an opening order and an affordable replenishment quote. Its initial mix costs €347.40 against €300. A delegate checks a permitted substitute at €125.40 against €150. The supply role independently checks €125.40 against €130. The report retains the failed attempt. These are separate quotes. No balance is spent.

The test supplies two [recorded choices](../sdks/cli/examples/missions/choices.json). It reconstructs the worker from its in memory journal after each of nine native calls and two selections. The camera example deliberately returns `report.passed = false` for two bodies at €918 against €800. A smaller quantity would violate the mandate.

The local examples use `expiresAt: 0` to prevent accidental connected execution. The offline worker skips wall clock admission and has no provider, database or production credentials. Repeat `python3 scripts/testing/mission_demo.py` after rebuilding the host to refresh the 24 traces in the lab.

## Test every reachable model decision

A successful example can hide a bad alternative. Open the [mission lab](mission-demo.html) at the default €300 ceiling. Compare the original with the revised policy by selecting **Weitere prüfen**. To see the same evidence in the terminal, run these commands from the repository root.

```sh
files=sdks/cli/examples
host=target/debug/veyndo
for plan in sourcing resilient
do
  "$host" --commerce preflight "$files/missions/$plan.json" "$files/business/trade_roast.json" fixtures/demo-settings.json
done
```

| Plan | Reachable paths | Goal met | Most native calls | Model decisions per path |
| --- | ---: | ---: | ---: | ---: |
| [One selected substitute](../sdks/cli/examples/missions/sourcing.json) | 3 | 2 | 9 | 1 or 2 |
| [Check the remaining substitute if needed](../sdks/cli/examples/missions/resilient.json) | 3 | 3 | 12 | 1 or 2 |

The failure starts with `mix` at €347.40, followed by `small_mix` at €250.80 against a separate €150 limit. The second plan sets `tryRemaining: true` on the substitute task. It reserves three more calls in that role and its ancestors. After the same first two choices fail, the worker verifies `decaf` at €125.40. The independent supply check must still pass. No price or quantity was relaxed.

Preflight branches on a missing selection in the actual worker. It tries every permitted ID at that point and repeats until a complete trace is reached. The cheaper opening order skips the substitute entirely. It contributes one path even though two substitute choices exist. Counts describe possible decisions, never probabilities. Use the returned `counterexample.choices` or `witness.choices` as the decision file for the ordinary mission replay. The evidence digest covers every reached trace.

The finite analysis covers basket actions against a fixed business document and shop settings. It stops with an error for unsupported probes, failed dispatches, over 128 reachable paths or over 2,048 simulated calls. This bound includes replayed prefixes. It assumes valid selection IDs. Provider errors, timeouts, changed stock, changing prices and the effects of connected extensions remain runtime concerns. A failure to contact a provider or an ambiguous write never authorizes an alternative. The simulation makes no purchases or model calls.

## Create and review a team in a private shop

In Studio open the business review in the app builder. Select up to eight offers in one currency, describe the goal and enter a ceiling in minor units. Prepare a deterministic fallback sequence or explicitly ask the selected model to distribute work. Choosing a model during execution is a separate option. When a business document is available, Studio starts with a strict preflight enabled. It shows the path counts, a failing trace and its evidence. A failed path prevents approval under that policy. Changing the mode or source discards the old preview. Inspect the proposed document, preview it against the sandbox, then approve. The run panel supports status and cancellation. Editing the document invalidates the current preview.

For multiple required outcomes, use the [CLI](cli.md) and a [mandate](../sdks/cli/examples/missions/mandate.json). Build the client, sign in with a personal session and select the parent shop. Use an owned private sandbox with the corresponding catalogue, configured provider and encrypted checkpoint storage. Replace the example product IDs with actual sandbox IDs or launch the matching business first. Set `SANDBOX` to its scope and `MODEL` to the configured model ID.

```sh
cargo build --locked --manifest-path sdks/cli/Cargo.toml
cli=sdks/cli/target/debug/veyndo
"$cli" commerce delegate "$SANDBOX" sdks/cli/examples/missions/mandate.json proposed.json --provider ollama --model "$MODEL"
"$cli" commerce run "$SANDBOX" proposed.json cafe_01
```

Review the complete source, assigned roles, conditions, permitted actions and the returned preview. Only after approval, use the printed `reviewDigest` and the same request ID. Use the resulting task ID to read the outcome.

```sh
"$cli" commerce run "$SANDBOX" proposed.json cafe_01 --approve "$REVIEW_DIGEST"
"$cli" commerce status "$SANDBOX" "$TASK_ID"
```

`commerce delegate` requests one planning inference through the parent shop. This can incur provider charges separately from the execution budget. The provider receives the objective, option IDs, labels, costs in operation calls, outcome groups and bounds. Keep sensitive data out of prompts and labels. The planner may arrange alternatives and specify conditions using earlier outcomes. The optional merchant field `tryRemaining` applies to every model selection in a generated mandate. The host reserves all potential calls for those tasks. The host derives grants from the original action definitions, rejects repeated or missing options and preserves the merchant's outcome groups. Both clients check the proposed choices before review. No worker starts during generation.

To require the same check in the CLI add `--preflight BUSINESS` to **both** review and approval. Use the catalogue supplied to the business compiler. This example assumes the proposed mission refers to the Trade Roast catalogue.

```sh
catalogue=sdks/cli/examples/business/trade_roast.json
"$cli" commerce run "$SANDBOX" proposed.json cafe_02 --preflight "$catalogue"
"$cli" commerce run "$SANDBOX" proposed.json cafe_02 --preflight "$catalogue" --approve "$REVIEW_DIGEST"
```

Use the review digest returned by that preview. The CLI checks the catalogue digest and refuses an incomplete or failed strict report. For MCP, include `preflight` with `business` set to the document and `requireAll` set to true alongside `program`. An explicit false produces an advisory report. The host checks a matching locale and currency, caps the input business document at 128 KiB and bounds concurrent analyses. It recomputes the simulation at approval and binds its digest and policy to the reviewed task. Removing the check, changing its policy or presenting a different result requires a fresh review. The queued job retains only the preflight digest. This is a review requirement for the specified source, not a reservation of live stock.

For direct callers use `POST /api/developer/generate` with `mode` set to `mission`, `environment` set to the private scope, `prompt` set to the objective and `inference` containing an explicit provider and model. Providers are `ollama`, `openai` and `anthropic`. For `mandate`, take the example file, move `objective` to `prompt` and replace `validSeconds` with `expiresAt` in Unix seconds within the next seven days. The result contains `missionSource`. The client checks the mandate digest before writing a new file. A generated proposal still needs admission through [the existing program review](commerce-ir.md#run-buyer-trials-and-reviewed-programs).

## What the worker enforces

| Field | Meaning |
| --- | --- |
| `format: 5`, `scope`, `objective`, `expiresAt` | One reviewed goal in one private environment. A new review binds the actor, channel, settings revision, request ID, contracts, mission and budgets. |
| `agents` | One root and up to eleven descendants. Parents come first. Child operations and resources must be subsets. Each role reserves its own worst case work plus all child allocations, even for branches that may be skipped. |
| `maxCalls`, `maxDecisions` | At most 60 logical native calls and eight model selections across the tree. The limits govern work counts. An individual basket has a separate monetary ceiling. |
| `tasks` | Up to 20 ordered tasks, eight alternatives per task and 40 compiled alternatives overall. Every `when` entry must match an earlier observed result. A skipped task supplies neither true nor false. |
| `options` | A deterministic role tries alternatives until one passes. With a pinned inference route and multiple alternatives the model selects one reviewed ID. With explicit `tryRemaining`, a verified negative advances through the other options in document order until one passes. The model cannot supply operation arguments or declare success. |
| `success` | At least one task in each group must pass. For example, `[["initial","alternative"],["reorder"]]` requires the first or second task and also the third. |
| `basket` | Create a sandbox cart, replace its lines and obtain a fresh quote. Check the exact products, quantities, currency, scale and total against `limitMinor`. No checkout, payment or publication. |
| `probe` | A permitted durable read with a typed result and at most one resource ID. Only a required Boolean, integer or closed enum field can be compared. A named resource must match the returned ID. |

For example, a catalogue reviewer with `merchant.product.content` and resource `bean` may verify an expected revision without sharing free text with a model.

```json
{"kind":"probe","name":"merchant.product.content","resource":"bean","field":"contentRevision","equals":3}
```

## Recovery and trust boundary

Send the source as `program` to `merchant.operations.run` with a stable `requestId`. Admission requires a personal session with `assistant.use`, `catalog.read`, `orders.read`, `knowledge.read` and `environments.manage`, plus authority for the selected operations. Submit the same document with the reviewed digest and `approve: true`. For a lost response repeat the same approved request. Use `merchant.run.status` to inspect `preview.passed` and `preview.unmet`. A `ready` worker can correctly report a failed goal. The CLI exposes the preview as `runs[].trialReport`.

All roles share one owner and one leased task. Stopping that task stops the team at its next guard. The worker rechecks scope, authority, settings and expiry and authenticates saved decisions and projections on recovery. A reserved decision without an authenticated result needs review. Investigate uncertain external effects before authorizing further work. Cancellation cannot undo an operation already dispatched.

These roles have no independent sign in or cross shop authority. The Lean policy checks budget arithmetic and scope containment under the supplied predicates. Provider behavior, task storage and the full runtime require integration tests. The connected fixture in `scripts/app_generation.py` exercises the private shop with a test provider. It requires the database and local HTTP services.
