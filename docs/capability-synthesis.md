# Deriving work from contracts

The [strategic plan](plans/2026-12-12-agentic-platform.md) lists the milestones, acceptance criteria and next work packages.

A caller specifies outcomes and constraints. A capability owner declares obligations and guaranteed results. The [composer](../crates/commerce-ir/src/synthesis.rs) connects them without knowing any operation names, merchants, product models, prompts or transport details. Callers can supply new rules to the same algorithm. The existing owners decide what counts as a compatible result and which programs they will accept.

## One calculation, two consumers

* The [program adapter](../crates/commerce-ir/src/program/derive.rs) reads the existing operation catalogue. It requests a whole resource from a single producer when an argument must be bound. It compiles each candidate with the native compiler. Connected requests only consider visible operations and plans eligible for the durable private worker.
* The [package adapter](../src/capabilities/extension/wiring.rs) resolves imports against installed and proposed providers through the existing version resolver. It asks the same composer for the installation graph, treating installed dependencies as fixed inputs. The installer checks admission in order, guards existing bindings and reviews the final provider selection. Its review lock now includes the derivation. Review older pending proposals again.

The [installed reference adapter](../src/capabilities/extension/projection.rs) connects these vocabularies for approved identifier projections. The connected host resolves an installed port, validates its schema and exposes only the reviewed identifier as a typed output. Authority stays with the gateway and the native operation owner.

## Model

Each rule has an identity, a revision, a set of required facts and a set of provided facts. A root or a node needs **all** its inputs. Each input can choose **one** compatible provider. Reusing an existing provider adds an edge at zero extra calls. Introducing a new one expands its obligations once. The search visits states in order of distinct calls. It checks dependencies for cycles, orders nodes deterministically and asks the host to validate a complete graph. Rejected graphs leave other branches open. All accepted alternatives at the minimum call count are retained within bounds. Cost here measures calls only.

The digest of a node commits to its scope, rule identity, revision, input edges and predecessor digests. Native revisions include the contract and supplied arguments. Package revisions include the manifest, contract and resolved imports. The graph digest commits to the output origins and the sorted map of node digests. Comparing maps identifies the changed subgraph including removals and downstream consumers. This comparison never skips a call or reuses a grant, receipt or side effect.

## Native interface

Use `target/debug/veyndo --commerce derive INTENT.json` for native offline derivation. Submit a document under `program` in `merchant.operations.run` for private review. Only this connected path supports installed projections. A request still needs a unique request ID. The CLI uses the existing run flow.

| Format 6 field | Meaning |
| --- | --- |
| `scope`, `maxCalls` | Required scope and call count from 1 to 50. Connected runs also obey existing sandbox limits. |
| `instances` | Named invocations of an operation. Each key begins with `@` and names one invocation with optional `revision`, `inputs` and `after`. |
| `providers` | Connected review only. Each key names one installed reference, resolved by the authenticated host before planning. |
| `calls` | Unordered set of operation names to include. Dependencies are inferred. Naming a call does not assert a runtime result. |
| `resources` | Array of bundles. Each maps exact semantic types in one family to string or integer wire types. Only mandatory unambiguous outputs qualify. A bundle has a single origin. |
| `expect` | Observations to check. Each item names one read through `operation`, one mandatory `field`, a typed `equals` value and optionally a list of prerequisite operation names in `after`. The planner adds these dependencies. |
| `basis` | Optional list of at most eight scoped source references. Each reference binds one existing operation to a specific passage and purpose. |
| `arguments` | Optional object from operation name to literal arguments, used if that operation appears. A credential must be bound. |
| `allowWrites` | Names the planner can consider for mutations. Defaults to empty. Confers no approval. |
| `select` | Optional digest of one proposed graph in the current result. The host rejects a stale choice. |
| `previous` | Optional earlier stamp map for structural comparison. Excluded from approval. |

Supply 1 to 16 targets across calls, resources and expectations. The document is bounded at 64 KiB. Read `choices` for generated version 1 programs, reports, graph edges, stamps and eligibility. The index in `selected` is zero based. A tie needs an explicit choice. With no solution, no selected alternative or truncated search, the connected preview has no approval digest. Diagnostics cover explored branches, including discarded alternatives. Their missing inputs are not necessarily required by a successful branch. A limit of 2,048 created states or 16 retained candidates stops native selection conservatively. The package adapter uses 512 states for at most eight candidates.

Approval repeats synthesis and binds the intent, selected graph and compiled program through the existing batch source lock. The worker executes the frozen native program using the existing rights, scope, revision and receipt checks. It never silently substitutes a new route. A graph is evidence of a possible composition under the supplied contracts. Only runtime observations can establish actual success.

## Multiple objects and installed providers

Name invocations separately from operations. Refer to the invocation by its full name in `calls`, `arguments`, `allowWrites`, `basis`, `after` and `expect`. An explicit origin maps a resource family to the provider of every matching field. The native compiler still checks schema, ordering, resource version and the single origin of a bundle. A revision constraint applies to the observed result and is checked on replay. Unused named invocations cannot implicitly provide inputs. An explicit `after` orders calls without asserting that any expectation has passed.

The following fragment illustrates the connected input format. Each binding must correspond to an actual authorized record in the reviewed scope.

```json
{
  "format": 6, "scope": "sandbox", "maxCalls": 2,
  "providers": {
    "installed.reference": {
      "port": "registry.sources", "version": "^1", "record": "row1", "revision": 3,
      "field": "document", "semantic": "source.id", "expectedId": "doc1"
    }
  },
  "instances": {
    "@read": {
      "operation": "knowledge.source.detail", "revision": 8,
      "inputs": {"source": "installed.reference"}
    }
  },
  "expect": [{"operation": "@read", "field": "revision", "equals": 8}]
}
```

The provider reference must be a required string on a private declarative list explicitly exposed for assistant reads. A reviewed mapping can assert `source.id` or `product.id` only. Both the current row and the gateway response must agree with the exact identifier supplied for review. The workflow never infers business meaning from a field name. The gateway must return the record on its bounded first page. Raw rows stay outside the program and sealed receipts retain only the identifier. A projection cannot mint credentials or confer write access.

Up to eight providers are accepted. Approval binds the precise provider, action, version, record, field, target, manifests and dependency contracts. Current authority and the selected providers are checked on each step including replay. When a dependent write is admitted, the worker holds package and record locks and checks the versions of previously read documents and products. A lost dependency stops the batch. The caller can plan unaffected goals separately under current authority. Stamps establish structural equivalence only.

## Bind a plan to a source

For each item in `basis`, specify `scope`, `operation`, `purpose`, `documentId`, `revision`, `contentHash`, `locale`, `start`, `length` and `passageDigest`. The range uses zero based Unicode scalar offsets in the original document content. It must select 1 to 1,200 characters. Compute the passage digest as SHA256 of the UTF8 JSON string, including the surrounding quotes, using the canonical value digest. The content hash comes from the source owner. Do not copy document text into the purpose field.

A reference cannot introduce a new call. It must bind exactly one step. The reference changes that node's stamp and propagates to consumers. The connected private runner checks source scope, identifier, active state, revision, locale, content hash and selected passage before review, again on approval, before each dispatch or replay and before reporting. Each check reads current data. A change blocks the remaining batch, including independent branches. For a supported write the worker rechecks and locks the source row before recording the pending effect. Locks span the native dispatch using a separate database connection. This requires connection capacity and provides no distributed transaction guarantee for external systems.

Offline compilation and synthetic replay can validate reference shape and commitments only. They cannot establish currency. A passage reference establishes provenance. Its truth and relevance to the purpose still require separate verification.

## From an observation to an outcome

A goal can consist entirely of expectations. Its lowered program binds them to the reviewed digest. The compiler requires one unambiguous read per operation and one comparison per field. A comparison accepts a Boolean, a safe integer or a member of a closed enumeration. Optional fields, open text, credentials, personal data and write responses are excluded. Explicit `after` constraints must hold in the compiled order. The comparison describes the observation at that step, without claiming that the value will remain stable.

Both fresh and replayed observations pass through the [same cursor](../crates/commerce-ir/src/program/outcome.rs). The worker reports the check index, step index and match verdict. It keeps observed values inside the sealed receipt. All comparisons are conjunctive. This is a result check, never authority to run a later step.

| Evidence state | Interpretation |
| --- | --- |
| `unknown` | Missing, pending or untyped evidence. A failed result check on shape aborts the call. |
| `observed` | Validated observations with no declared postcondition. |
| `satisfied` | All declared comparisons held. |
| `unmet` | The observations were valid but at least one comparison failed. |

The ordinary worker now returns `passed: null` for completed programs with no postcondition or legacy journey check. Clients must test for an explicit true value before claiming success. Old programs without expectations retain their digest. An interrupted write without a receipt stays in the existing task state `uncertain` with no success report. A saved receipt is bound to the task, review, step and arguments. Only a matching receipt is replayed.

## From a missing interface to an installed provider

A format 4 source may include `targets`, an array of up to eight objects containing `name` and a compatible `version` range. Start with empty `modules` and `checks` to query an existing private catalogue. A missing interface is returned as `missingPort`. Add record histories and independent positive and negative checks to propose a provider. The compiler selects the requested histories and their declared dependencies. A versioned port is a private list action over a generated workspace. Arbitrary code generation and autonomous sourcing of histories are outside this capability.

Use the existing package review and launch operations. A proposal with `ready` still requires a different reviewer and the precise permission set. The installer reads persisted manifests and active contracts inside the installation transaction and compiles the original request again. Failure rolls back the transaction. A successful response includes the resolved providers. Submitting the initial goal again should produce `satisfied` with an empty installation order. This means the scoped interface is available. The program cursor must separately check actual results. Omitting `targets` retains the previous all-modules workflow.

Run `python3 scripts/verify_integration.py --only capability_runtime` with a disposable test database to exercise both paths, including worker interruption at database commit boundaries.

## From a frozen comparison to an observed release

A decision binds an explicit model to a private environment and its live parent. It compares subsets of pending native changes or eligible reversals. The [evaluation kernel](../components/studio/src/domain/decision.rs) has no database, clock, random input, language model or action executor. The [adapter](../components/studio/src/service/staging/comparison.rs) reads the existing configuration owners on the primary in one scoped PostgreSQL transaction at repeatable read isolation. It rolls back before evaluating any alternative.

A caller with a personal session can submit the following shape to `POST /api/environments/{id}/compare`. Replace the two identifiers with pending units from the environment diff. Here both units have pending activation changes. The second requires the first. The control and both branches use the same observations and goals.

```json
{
  "model": {
    "inputs": {
      "first": { "unit": "product:a", "field": "/active" },
      "second": { "unit": "product:b", "field": "/active" }
    },
    "rules": {
      "ready": { "op": "and", "left": "first", "right": "second" }
    },
    "expect": { "ready": true },
    "variants": { "one": ["product:a"], "both": ["product:b"] },
    "requires": { "product:b": ["product:a"] }
  }
}
```

* An input denotes a permitted scalar in the native release projection. Use the actual language ID for `/translations/{language_id}/name`. The adapter rejects unlisted paths. Document text, credentials, operational stock and customer data have no input path.
* Declare constants in `assumptions`. Named rules can use `equal`, `less`, `atLeast`, `and`, `or`, `add`, `subtract` and `multiply`. Arithmetic accepts exact integers in the safe JSON range. Unknown operands, missing values and overflow propagate as unknown. Every changed unit must contribute an input to a goal. This is a structural check. Review the full native diff for each unit, including fields outside the observation set.
* The request admits up to 16 alternatives, 50 units in total, 64 observations, 64 assumptions, 64 rules and 32 goals. Identifiers are unique across inputs, constants and rules. Cycles fail admission. Every alternative overlays only its dependency closure on the same live control. There is one pending version per unit per environment.
* Compare `control` with each branch's `delta`, `result.checks` and `result.unknown`. Only `passed: true` permits proceeding. The change digests identify the corresponding native reviews. External consequences have no model here and remain `externalOutcome: null`.
* Retain the encrypted `ticket` with the decision. Send only `{"ticket":"…"}` to the same comparison endpoint for historical replay. Randomized encryption changes ticket bytes across captures. Compare the snapshot, model and variant digests. The ticket requires the original actor, effective rights, tenant, environment and platform key. It contains no continuing authorization. Key rotation or loss of access can prevent replay.
* Send `{"approve":true,"comparison":{"ticket":"…","variant":"both","digest":"…"}}` to `POST /api/environments/{id}/release` using the selected branch digest. The server derives the units from the sealed model. Mixing manual selections with a comparison is refused. The existing manual review path remains available separately.

The publisher checks current write permissions, captures the decision inputs again under native locks and replays the chosen branch. A change to a source, an observed live version, a selected pending change or the shared configuration and provider context requires a new comparison. The shared context is conservative and may invalidate multiple alternatives. Native validators and the final readback must succeed in the same transaction. The release response includes the observed evaluation. Only a confirmed PostgreSQL serialization abort (SQLSTATE `40001`) permits the comparison publisher to repeat the whole transaction, up to three attempts in total. Each attempt rechecks the decision. An ordinary conflict, a transport error or an ambiguous commit never triggers that retry. For a reversible presentation change, supply `undo` as a map from unit to the last release ID in a new comparison, with explicit restoration goals and a new approval.

The Lean claims `decision_exact` and `decision_unknown_denied` cover only the Boolean admission predicate. Projection, permission resolution, serialization, model fidelity, SQL isolation and native side effects remain tested code. Run `python3 scripts/verify_integration.py --only staging tenant_isolation` with a disposable PostgreSQL fixture. No experiment here measures downstream business impact.

## Boundaries and verification

One rule identity denotes at most one invocation. The search uses monotone dependencies and one canonical topological order per graph. Automatic discovery of the number of instances, arbitrary state predicates, negative facts, temporal planning and optimization over runtime prices or risk remain open. A native compiler rejection of that order can hide a feasible alternative order. Ambiguous writes still require the existing reconciliation process.

Run `cargo test --locked -p veyndo-commerce-ir --lib` for all 512 three node dependency matrices with one output per node and seven nonempty target sets. The independent forward oracle compares reachability and minimum calls. Separate cases cover alternative producers, partial resource identities, cycles, bounds, stale selection and selective invalidation. For named invocations the CLI suite also builds all 64 forward edge subsets on four ordered nodes. Each of the 256 single revision changes must invalidate exactly the changed node and its reachable successors according to a separate traversal. The tests do not constitute a formal proof.

After building both binaries, `python3 scripts/testing/commerce_ir.py` derives targets from the native export, independently recomputes graph commitments, recompiles generated programs and checks signed module order. The PostgreSQL suite `app_generation` covers the private review and worker path. The current Lean extraction covers existing policies only.

### Registry baseline on 14 December 2026

Of 232 single operation requests with empty inputs and no write allowance, 28 produced a unique read plan. All 28 used one call. In a separate set of 102 dependency and result queries with writes permitted for offline planning only, five selected plans had typed data transfers and five requests by result type produced a unique plan. These sets can overlap. No caller rights or real outcomes follow from these counts.

A disposable PostgreSQL run submitted one read goal without steps, reviewed and executed the generated program and resubmitted the same request. The worker completed one call under the original task ID. A missing resource produced no approval token. Changing the scope or widening the write allowance invalidated the approval. The extended integration suite covers two independently versioned references, withdrawal of an installed provider between steps, replay of an authenticated receipt, row contention and a source archived after interruption.

To disable native synthesis, stop submitting format 6. Explicit programs remain supported. To revert package planning, restore the previous resolver and repeat outstanding reviews. No database migration or new worker is required.
