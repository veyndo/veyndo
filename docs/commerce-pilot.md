# From a business brief to a measured change

The durable object is a reviewable business definition. A merchant or model can author it. The compiler builds native products, an app, buyer guides and expected baskets from the same source. The shop owns execution and transaction boundaries. Market simulation can propose the next version. Each new version has to earn a fresh release.

| Decision | Owner | Evidence |
| --- | --- | --- |
| What should exist? | Merchant and optional model | Format 3 source, explicit gaps, settings and workflow review |
| What is allowed? | Existing shop and compiler | Permissions, package lock, target, private installation |
| Does the offer work? | Durable worker in a private fork | Per offer line, minimum quantity, currency, scale and exact gross amount |
| What changes in the parent? | Merchant using the pilot CLI and the staging transaction | Selected units, baseline revision, completed trial and release receipt |
| What happened? | Parent report and catalogue | Window, current availability and aggregate product quantities |
| What deserves another trial? | Offline World experiment and merchant | Paired markets comparing a single proposed tier to unchanged prices |

A successful trial authorizes nothing by itself. The [CLI](../sdks/cli/src/commerce/pilot.rs) binds its request ID to server, shop, sandbox, staging revision, compiled package and selected units. It recomputes the preview and checks the completed report before showing a separate release digest. The server checks grants, revision and unit selections again under its native release transaction. This is a guided CLI path. Other authorized staging clients can still publish without this experiment. Digests identify what was reviewed and do not replace authentication or a signature.

## Run with a private test shop

Build the [server and CLI](commerce-ir.md#try-it-without-a-shop). Select the parent using the [CLI](cli.md) and a personal session with the relevant permissions. Use a disposable parent for this exercise. Run a worker, configure private checkpoint storage and use the same model configuration on every replica. Model calls can incur charges. The server checks provider configuration on mission admission and before a new decision reservation. This cannot guarantee that a model loads or that a provider responds.

```sh
cli=sdks/cli/target/debug/veyndo
"$cli" --json commerce bootstrap 'Pilot'
# Set stage to the returned sandbox. Pick one source.
cp evaluations/pilot/berglicht.json source.json
# Alternatively, generate a new file instead of copying the saved draft.
# "$cli" commerce design "$stage" evaluations/pilot/berglicht.txt source.json --provider openai --model gpt-5.4-mini
"$cli" --json commerce launch "$stage" source.json
```

Check the proposed workflow, public copy, locale, terms, permissions, products and unresolved requirements manually. Even an empty gaps array can hide a misunderstanding. Use a compatible parent and a fresh set of IDs. In each step below inspect the preceding output and set the variables yourself. Never automatically feed an approval back into a write.

```sh
"$cli" --json commerce launch "$stage" source.json --approve "$launchDigest"
"$cli" --json commerce pilot "$stage" source.json
# trialDigest is result.reviewDigest. The next command returns result.taskId.
"$cli" --json commerce pilot "$stage" source.json --approve "$trialDigest"
"$cli" --json commerce status "$stage" "$task"
# Wait for ready and trialReport.passed. Inspect the selected rows and evidence.
"$cli" --json commerce pilot "$stage" source.json --task "$task"
# releaseDigest is the new top level reviewDigest. This writes to the parent.
"$cli" --json commerce pilot "$stage" source.json --task "$task" --approve "$releaseDigest"
"$cli" --json commerce observe source.json > observation.json
```

Initial publication selects a new app, its new products and matching guide records. Other staged work stays private. The buyer trial quotes carts without placing orders. Inventory is separate. A new product starts with zero parent stock. Supply inventory through normal operations before taking orders. A conflicting parent change requires a fresh review. For an ambiguous response inspect release history before taking another action.

## Compare a change

`observe` uses the current parent report and current product reads. A product outside the top twenty has unknown reported quantity. Sales may include several historical prices. The reads do not constitute a single database snapshot. Treat this local file as trusted operator input for simulation only.

```sh
python3 scripts/world.py source.json --optimise round2 --observation observation.json --shop "$shop"
```

World uses current availability and a bounded fourteen day replenishment target derived from aggregate units. It does not infer demand elasticity from sales. The default experiment compares 95%, 100% and 105% of list prices across four training seeds. It challenges the winner against unchanged prices on eight separate seeds, replaying each ledger. It keeps list prices unless the lower end of the paired bootstrap interval is positive. Rust checks the proposed minimum baskets again. See [market assumptions](world.md). There is no automated price write.

Inspect `round2/review.json` and compare the candidate to the original. For unchanged prices stop here. Otherwise create a fresh fork of the current parent with `commerce bootstrap`. Stage each changed product separately. The example uses the lamp ID.

```sh
candidate=round2/candidate.json
"$cli" --json commerce reprice "$fresh" "$candidate" desk_lamp
"$cli" --json commerce reprice "$fresh" "$candidate" desk_lamp --approve "$priceDigest"
"$cli" --json commerce pilot "$fresh" "$candidate" --prices-only
```

Repeat the trial, status and release sequence above using the fresh scope and candidate. Include `--prices-only` on every pilot invocation. Each offer in this mode must have a price change and no other product delta. Advanced pricing is excluded. Stock stays with the parent. After release use the new source for observation.

## Reproduce the local evidence

The [recorded inputs and outcomes](../evaluations/pilot/) contain synthetic business data. The two saved drafts came from Qwen 3.6 and GPT 5.4 mini respectively. Both reached a local parent through native carts and PostgreSQL. Radlicht also illustrates the limits of structural validation. Its intent reads `commerce-business@1` and the model added an initial workflow state. A merchant would still need to check the brief.

```sh
fixtures=evaluations/pilot
python3 scripts/world.py "$fixtures/radlicht.json" --optimise baseline
python3 scripts/world.py "$fixtures/radlicht.json" --optimise measured \
  --observation "$fixtures/observed.json" --shop pilot-shop --include-simulated
python3 scripts/testing/commerce_ir.py
# With the disposable PostgreSQL fixture described in docs/testing.md
python3 scripts/verify_integration.py --only app_generation durable_agents staging sdk_smoke agent_gateway --keep-going
```

* Without observation the synthetic experiment proposed €56.05 from €59. The local price release changed one product and preserved its one remaining unit.
* In a separate experiment the simulated checkout of two units for €118 left one unit in stock. Replenishment became one lot. The interval was [0, 0] and the price stayed at €59. Simulated sales require an explicit flag.
* The [mission record](../evaluations/pilot/results.json) covers one constrained choice between one and two bags under €120. Qwen 3.6, Qwen 2.5 Coder, Shopware v5 and GPT 5.4 mini each completed three runs choosing two for €118. Six other jobs ended uncertain. Three hit an unreadable local GPT OSS model and three reached a replica without OpenAI configuration. Those jobs were not retried. Fresh jobs used a configured process. This observation preceded the provider checks. The regression fixture uses a local HTTP provider.
* The database test queues a trial with workers stopped, resumes after a process restart, checks replay and selective release, submits the same synthetic order twice and verifies stock and aggregate quantities. It exercises a stale fork and a new price trial. This covers queued recovery, not every possible interruption during a remote action.

No customer traffic, real payment, independent author trial or comparative model quality claim is part of this evidence.
