# Deriving work from contracts

A caller specifies outcomes and constraints. A capability owner declares obligations and guaranteed results. The [composer](../crates/commerce-ir/src/synthesis.rs) connects them without knowing any operation names, merchants, product models, prompts or transport details. Callers can supply new rules to the same algorithm. The existing owners decide what counts as a compatible result and which programs they will accept.

## One calculation, two consumers

* The [program adapter](../crates/commerce-ir/src/program/derive.rs) reads the existing operation catalogue. It requests a whole resource from a single producer when an argument must be bound. It compiles each candidate with the native compiler. Connected requests only consider visible operations and plans eligible for the durable private worker.
* The [package adapter](../src/capabilities/extension/wiring.rs) resolves imports against installed and proposed providers through the existing version resolver. It asks the same composer for the installation graph, treating installed dependencies as fixed inputs. The installer checks admission in order, guards existing bindings and reviews the final provider selection. Its review lock now includes the derivation. Review older pending proposals again.

The adapters use distinct vocabularies. A package that imports a versioned port cannot yet discharge an arbitrary native program input. Unifying those vocabularies requires a mapping backed by executable schemas and scoped runtime grants. Matching two labels is insufficient.

## Model

Each rule has an identity, a revision, a set of required facts and a set of provided facts. A root or a node needs **all** its inputs. Each input can choose **one** compatible provider. Reusing an existing provider adds an edge at zero extra calls. Introducing a new one expands its obligations once. The search visits states in order of distinct calls. It checks dependencies for cycles, orders nodes deterministically and asks the host to validate a complete graph. Rejected graphs leave other branches open. All accepted alternatives at the minimum call count are retained within bounds. Cost here measures calls only.

The digest of a node commits to its scope, rule identity, revision, input edges and predecessor digests. Native revisions include the contract and supplied arguments. Package revisions include the manifest, contract and resolved imports. The graph digest commits to the output origins and the sorted map of node digests. Comparing maps identifies the changed subgraph including removals and downstream consumers. This comparison never skips a call or reuses a grant, receipt or side effect.

## Native interface

Use `target/debug/veyndo --commerce derive INTENT.json` offline. Submit the same document under `program` in `merchant.operations.run` for private review. A request still needs a unique request ID. The CLI uses the existing run flow.

| Format 6 field | Meaning |
| --- | --- |
| `scope`, `maxCalls` | Required scope and call count from 1 to 50. Connected runs also obey existing sandbox limits. |
| `calls` | Unordered set of operation names to include. Dependencies are inferred. Naming a call does not assert a runtime result. |
| `resources` | Array of bundles. Each maps exact semantic types in one family to string or integer wire types. Only mandatory unambiguous outputs qualify. A bundle has a single origin. |
| `arguments` | Optional object from operation name to literal arguments, used if that operation appears. A credential must be bound. |
| `allowWrites` | Names the planner can consider for mutations. Defaults to empty. Confers no approval. |
| `select` | Optional digest of one proposed graph in the current result. The host rejects a stale choice. |
| `previous` | Optional earlier stamp map for structural comparison. Excluded from approval. |

Supply 1 to 16 targets across calls and resources. The document is bounded at 64 KiB. Read `choices` for generated version 1 programs, reports, graph edges, stamps and eligibility. The index in `selected` is zero based. A tie needs an explicit choice. With no solution, no selected alternative or truncated search, the connected preview has no approval digest. Diagnostics cover explored branches, including discarded alternatives. Their missing inputs are not necessarily required by a successful branch. A limit of 2,048 created states or 16 retained candidates stops native selection conservatively. The package adapter uses 512 states for at most eight candidates.

Approval repeats synthesis and binds the intent, selected graph and compiled program through the existing batch source lock. The worker executes the frozen native program using the existing rights, scope, revision and receipt checks. It never silently substitutes a new route. A graph is evidence of a possible composition under the supplied contracts. Only runtime observations can establish actual success.

## Boundaries and verification

One rule identity denotes at most one invocation. The search uses monotone dependencies and one canonical topological order per graph. Repeated instances, arbitrary state predicates, negative facts, temporal planning and optimization over runtime prices or risk remain open. A native compiler rejection of that order can hide a feasible alternative order. Ambiguous writes still require the existing reconciliation process.

Run `cargo test --locked -p veyndo-commerce-ir --lib` for all 512 three node dependency matrices with one output per node and seven nonempty target sets. The independent forward oracle compares reachability and minimum calls. Separate cases cover alternative producers, partial resource identities, cycles, bounds, stale selection and selective invalidation. The tests do not constitute a formal proof.

After building both binaries, `python3 scripts/testing/commerce_ir.py` derives targets from the native export, independently recomputes graph commitments, recompiles generated programs and checks signed module order. The PostgreSQL suite `app_generation` covers the private review and worker path. The current Lean extraction covers existing policies only.

### Registry baseline on 14 December 2026

Of 232 single operation requests with empty inputs and no write allowance, 28 produced a unique read plan. All 28 used one call. In a separate set of 101 dependency and result queries with writes permitted for offline planning only, five selected plans had typed data transfers and five requests by result type produced a unique plan. These sets can overlap. No caller rights or real outcomes follow from these counts.

A disposable PostgreSQL run submitted one read goal without steps, reviewed and executed the generated program and resubmitted the same request. The worker completed one call under the original task ID. A missing resource produced no approval token. Changing the scope or widening the write allowance invalidated the approval. Multi step execution of synthesized graphs under changed grants remains an open acceptance test.

To disable native synthesis, stop submitting format 6. Explicit programs remain supported. To revert package planning, restore the previous resolver and repeat outstanding reviews. No database migration or new worker is required.
