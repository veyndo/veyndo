# Your business model becomes software

**Target:** a merchant describes a business capability; Veyndo connects its data,
interfaces, decisions, automation and agent access, then makes changes testable,
reviewable and maintainable through the existing SaaS release path.

This is the implementation direction adopted on 15 October 2026. It does not claim
that managed build/microVM hosting, tenant-wide compatibility replay or automatic
canary rollback is already available.

The [app platform](app-platform.md) describes the delivered app contract. Existing app
record lifecycles are distinct from extensible native order/offer state machines.

## Executable first slice

The canonical Manifest now accepts optional `capability` version 1: localized
`intent`, localized `assumptions` and up to twelve frozen pure-decision `examples`.
App Studio exposes an **App idea** tab in the same editor. Its test bench edits the
situations and expected decisions; a result appears only after a real run. Goal/assumption edits use the existing content-language inheritance and
immutable version save. A package without this field retains its old serialization.

Before a development version is saved or a package is installed, declared examples
run through the existing fuel/memory/host-call-bounded WIT component. A trap or
mismatch rejects the operation with a JSON Pointer to the case; no package, schema
or build is created. Native staging and selected publication use that same
installation owner. Existing AI presentation edits preserve the complete contract
and its cases rather than rewriting expectations to obtain a pass. Ordinary
coding-agent imports can propose explicit new contracts for merchant review.

An author runs the same cases before saving: `POST /api/developer/examples`
(`developer.manage`, `{manifest}`) executes every commerce and configuration
example of a draft in its real component and returns, per case, the expected and
the observed value or the reason for no answer. It stores nothing and never changes
the gate. A component that does not compile is reported with its compiler message
under `/commerceHooks/source` or `/configuration/wasmSource`.

A model can write such a contract and its program from a description. Another run writes
the program than the contract, and the examples stay frozen for it
([how it works](app-studio.md#rules-for-the-checkout-written-from-a-description)). A version
goes live after [five separate reviews](app-studio.md#five-reviews-before-a-release).

The `snapshot-pricing` 1.1.0 package demonstrates five synthetic cases: an empty
cart, two subtotal amounts, zero-decimal JPY and zero-money validation. Its real
checkout still executes native pricing/tax and persists the component outcomes.
The manifest digest covers intent and examples along with code. Example metadata
is not included in public surface projections. Use synthetic inputs only; these
are package fixtures, not an import of customer history or credentials.

This first contract does **not** claim human-confirmed provenance, a general
historical checkout replay, full typed operation generation, native source builds,
managed I/O or Commerce Crater. Empty example lists provide no business-behavior
verification. Examples test their declared cases; they do not prove arbitrary app
correctness. The remaining ordered gates below still apply.

### Try the connected path

The merchant-facing entry uses plain language: describe an outcome, optionally add
requirements, then choose **Continue with AI or a coding agent** or **Design the
interface yourself**. Three explicit starting ideas help fill the brief. Editing a
description does not execute or generate an app by itself.

The assistant opens in the existing drawer with an editable request and the current
Manifest, including its requirements. It does not automatically call a model or
export a task. The merchant chooses Veyndo AI, Codex or Claude Code and explicitly
submits. Codex/Claude prepare the existing task handoff; returned changes still
require the normal proposal review. Pending handoffs are bound to app and sandbox,
consumed once, and do not replace a prompt belonging to another workspace.
When a goal or requirement lacks the shop main language, the brief explains the
missing content before saving and offers a direct language switch. It does not
copy a translation into another language or weaken native save validation.

![Current app description and working-pattern entry](assets/product-tour-20261102/app-assistants.jpg)

[Shared agent handoff](assets/app-idea-20261016/agent.jpg) ·
[Mobile brief](assets/app-idea-20261016/mobile.jpg)

**Optional automatic rule checks** contains existing frozen pure-decision cases.
They are collapsed initially. **Run the test situations** shows expected and observed
values side by side; every later edit of the draft discards the shown result. A display app with no cases is directed to its private
preview; absent cases still do not verify business behavior. The rule-check button
prepares an agent request, not fabricated fixtures or a replacement executor.

1. Open App Studio and edit a package carrying `capability`, such as the bundled
   snapshot-pricing lab. Pure decision packages open their App idea directly.
2. Choose the content language, edit intent or assumptions and save a new version.
   These edits use the same immutable Manifest as the visual editor and agent task.
3. Review declared synthetic cases. For example, a EUR 100.00 subtotal expects a
   EUR 1.00 adjustment; JPY uses zero decimal places. Change a situation, add one
   or run them; the module itself is edited under **Connections → Server modules**.
4. Saving executes those cases through the existing WIT component. A wrong result
   blocks the save and identifies its case. Passing cases do not prove all inputs.
5. Stage and publish through the existing selected-release review. Installation
   reruns the cases; permissions, package consent and financial invariants remain
   authoritative. Return to the app overview without losing the selected draft.

The browser acceptance on 15 October saved a translated 1.1.1 development version,
restored the draft after reload, opened the shared AI modal without discarding the
selected goal and checked 390px mobile containment. HTTP/PostgreSQL cases separately
cover wrong expectations, trapped components, immutable build admission, staging,
selected release, foreign tenants and actual checkout outcome persistence.

## One capability contract

The versioned app Manifest remains authoritative. Extend it with the merchant's
intent, assumptions, admitted data/operations, examples, decision contracts,
dependencies, migration and failure behavior. The visual editor, coding-agent
proposal and API/MCP must edit that same contract. Manual changes keep stable IDs
and revisions. App implementation remains within its package owner.

The merchant should see the intended effect and relevant permissions/costs rather
than choosing between a plugin, iframe, Wasm module or separate service. Select the
weakest supported execution tier. Unsupported requirements must be shown as missing
capabilities; never silently turn them into unrestricted service access.

Keep the compact canvas and separate contextual assistant introduced in the
[workspace update](app-studio-workspace.md). Conversation is the natural entry to
a goal and its proposed changes; the visual designer, data model and code remain
available for precise editing rather than being replaced by an oversized chat form.

## The operation registry underneath

Every capability below is reached through one native operation registry in
[`src/capabilities/`](../src/capabilities/) (the `protocols` component). HTTP, MCP,
Studio discovery and agents use the same contract, admission and errors.

### One operation, several callers

Native operations have one immutable registry in `src/capabilities/registry.rs`.
Each record binds its name, description, selected domain, input contract, conservative
safety hints, internal read-agent exposure and its typed facts (next section). MCP, native dispatch, Studio discovery
and agent reads consume it. Domain admission remains authoritative and is applied
before dispatch as well as during discovery. Domain handlers retain their own
object, ownership, revision and business checks.

The transport no longer owns a separate schema or visibility implementation. The
selected domain future remains boxed before polling; this preserves the coverage
worker stack repair. Registration rejects duplicate names.

Core tools and installed app actions share `ToolContract`. Their MCP annotations follow
the typed facts: `readOnlyHint` when the call writes nothing, `destructiveHint` for an
irreversible or high-risk write, `openWorldHint` when it reaches email, payment, an
external provider, a model or publication. App actions without declared facts keep
conservative defaults. The separate `readOnly` member still states the admission effect
(what an agent credential may run); hints confer no rights.
App actions may declare `outputSchema`, using the bounded supported schema subset.
Their results are validated by the existing action gateway across HTTP, MCP and
native consumers. Omitted output contracts do not alter old immutable package
serialization. An invalid result is a non-retryable contract error: a remote write
may already have happened and is not rolled back or automatically repeated.

The compiled registry generates request OpenAPI, TypeScript and WIT
contracts, with drift checks in CI. These describe the bounded published input
schema; broad managed-field objects and complete response DTOs still require
domain typing. Generation is not evidence that every response is already typed.

### The typed operations graph

Every agent-facing operation carries one `OperationFacts` value
([`components/core/src/operation_facts.rs`](../components/core/src/operation_facts.rs)).
Native operations declare theirs in [`src/capabilities/facts.rs`](../src/capabilities/facts.rs);
built-in Flow actions declare theirs next to their admission in
[`components/marketing/src/domain/flow_actions.rs`](../components/marketing/src/domain/flow_actions.rs).

| Fact | Meaning |
| --- | --- |
| `audience`, `permissions` | Shopper session or signed-in merchant, and every permission admission requires together |
| `writes` | Whether the call changes state. The MCP `readOnly` hint stays conservative and may still call a read mutating |
| `reversibility` | `reversible` (saving the previous values restores it), `compensatable` with the compensating operation, or `irreversible` |
| `risk` | `low`, `medium` or `high` review weight |
| `data` | Affected entities, and whether personal data, money or stock are touched |
| `effects` | Email, payment, external call, model call, publication, background job, domain event |
| `requires` | Operations whose result this one consumes: the edges of the graph |
| `conditions` | Private sandbox only, personal login only |

`cost` (free, standard, batch, provider, model) is derived from the effects, and
`requiresApproval` is true for every high-risk or irreversible write. Call
preconditions (expected revision, idempotency key, explicit `approve`) are read
from the published input contract, so they cannot drift from it.

The metadata is mandatory and checked at three points:

* **Registry assembly** refuses an operation without facts, facts for a name that is
  not an operation, duplicate facts, contradictory facts (for example a read that sends
  email, an irreversible change at low risk, a reversible payment), a compensation that
  is not a writing operation, a `requires` edge to a missing operation, and a read-only
  operation that declares writes. The server does not start and every test fails.
* **Admission parity**: a test asks current admission whether the declared permissions
  are sufficient and whether each one is necessary, for every operation. Declared
  permissions are therefore exactly what dispatch enforces, not documentation.
* **Contract generation** (`scripts/testing/operation_contracts.py`, part of the
  structure check) refuses an export with missing or malformed facts, with nine
  negative controls. A Flow action without facts fails the build through a
  compile-time check against the published `veyndo_flow_graph` catalogue.

Facts never grant rights. Admission and the domain owners stay authoritative.

**Generated surfaces.** MCP `tools/list` is generated from the registry as before;
names, permissions, schemas and annotations are unchanged. The offline export
(`veyndo --operation-contracts`), the per-component OpenAPI contracts
(`x-veyndo-tools[].facts`) and the SDK operation manifest carry the facts.
`component_releases.py` treats a newly required permission or approval as a major
change. The Flow catalogue (`GET /api/automation/catalog`) keeps its `actions` list
and adds `actionFacts` from the same declaration that admits each action. UCP
discovery (`/.well-known/ucp`) and the B2B buyer-negotiation allowlist are generated
from the UCP declarations in [`src/capabilities/surfaces.rs`](../src/capabilities/surfaces.rs);
a test proves that every operation behind a UCP capability is a shopper operation,
so the buyer protocol cannot reach merchant authority.

**Planner reads.** Three read-only native operations serve agents, MCP clients and Studio:

* `merchant.operations.list` returns the operations the caller is admitted to (or all,
  with `includeUnavailable`), each with its facts, cost, approval requirement,
  preconditions and UCP capabilities, plus the built-in Flow actions and UCP capabilities.
* `merchant.operations.check` takes a plan of up to 50 steps (`name`, optional
  `arguments`) and returns per step `allowed`, `approval`, `blocked` or `unknown`, with
  reasons (`notAuthorized`, `agentCredentialReadOnly`, `invalidArguments`, `highRisk`,
  `irreversible`, `undeclaredFacts`, `sandboxOnly`, `personalSession`), prerequisites
  the plan does not run first and the compensating operation. Arguments are validated
  against the same input contract dispatch uses. It runs nothing.
* `merchant.operations.index` returns the [system index](#capability-contracts-and-the-system-index)
  in pages of eight modules, filtered by `kind`, `module` or `operation`.

All three are budgeted-agent reads. A step that needs approval still goes through the
existing controls in [agent authority controls](agent-authority-controls.md): a person
applies the proposal or calls the native operation, and agent credentials stay
read-only. An installed app action (`app.*`) carries the facts its package contract
declares; a writing action without them is reported as needing approval.

Studio shows the facts beside every proposed step in the proposal review
(`frontend/src/shared/agents/OperationFacts.tsx`, all text through
`operation-facts-i18n.ts`); a step whose operation has no declared facts is flagged.

**Boundary.** Reversibility, risk, data and effects are reviewed declarations, checked
for consistency but not derived from the handler code. HTTP routes call their domain
handlers directly and are not generated from the graph.

### Capability contracts and the system index

Every installed package and every compiled module can be read as a set of
`CapabilityContract` values (`crates/host/src/capability_contract.rs`). They are a view:
the package and the module catalogue stay the owners.

| Route | Right | Answer |
| --- | --- | --- |
| `GET /api/apps/capability-inventory` | `apps.read` | Contracts of all packages and native modules, how each is executed (`substrate`), gaps and overlaps |
| `GET /api/apps/{id}/capability-contracts` | `apps.read` | Contracts of one app with the package binding that restores it |
| `POST /api/apps/capability-contracts/to-manifest` | `apps.manage` | The package behind such a report, compiled as for an installation |
| `POST …/to-manifest-action` | `apps.manage` | A draft with one more action, taken from a contract |
| `POST …/merge-action` | `apps.manage` | A draft whose existing action was updated |
| `GET /api/apps/system-index` | `apps.read` | Modules, owned operations, services and overlaps; `need`, `availability`, `kind` and `module` narrow the list |

**Contracts and back.** `src/apps/capability_contract_bridge.rs` issues the contracts;
rights, approval and cost come from `package_contract`, never from a second rule.
`src/apps/capability_binding.rs` restores the package. A contract holds what a planner
needs; everything else travels in the binding and is listed as a `binding_only:` gap. An
unchanged report restores a manifest with the same digest. A contract that states other
rights, approval or effects than its package is refused with the field
(`capabilityContradictsImplementation`), and one whose provider changed since it was read
with 409 (`capabilityImplementationChanged`).

**Actions in a draft.** Only a contract that stands for one package action can become an
action; workflows, lifecycles, cart hooks and native modules are refused
(`capabilityWithoutAction`). An update keeps the draft's text, rights and exposure and
reports technical differences in `conflicts` instead of overwriting them. The complete
draft passes the same compiler as an installation before it is returned; nothing is stored.

**Native modules** declare title, states and primary operation in the `capability` block
of `components.json`. `scripts/module_contracts.py` checks that every named operation
belongs to the module and every state can be reached. A module without operations has no
contract and says so (`no_callable_operation`).

**System index.** `src/apps/system_index.rs` combines the compiled catalogue with the
shop's packages through the resolver a project uses. HTTP and MCP name the same digest,
which depends only on the shop. Every entry states its `availability`: `native`, `active`,
`inactive` or `installable`. Installable entries are the packages this server ships
(`components/apps/src/domain/approval.rs`) and the shop has not installed. With `need`, the
answer also holds `shared`: matching [offers of other shops](shared-capabilities.md), after
everything else. `admitted` lists what this caller may run. A service is
`configured`, `unapproved` or `missing`; addresses stay with the operator and
reachability is not checked. Overlaps (`src/apps/action_index.rs`) name a reason and all
participants. They are candidates for review and block nothing. The planner of an agent
turn receives the entries that match the request and that this caller may run, and a
directory of everything the need may be answered with (`src/apps/need_index.rs`): native
modules, active and inactive apps, and bundled apps this caller may install. Its answer is
[one verdict per need](durable-agent-runs.md#one-entrance-for-every-need). What the planner
may prepare is described by the same operation contracts, not by a second list.

**Finding an app by need.** `need` takes a sentence such as "tell the team about large
orders", in any of the interface languages, and puts the best match first
(`src/apps/need_match.rs`). It compares words with names, purposes, actions and events.
The purposes of the bundled packages are in
`components/apps/src/domain/bundled-purposes.json`; every new bundled package needs one in
each interface language. A request that matches nothing gives an empty list.

**Licence and origin.** An entry shows what its package states about itself and whether
that is `verified`, see [publisher distribution](app-platform.md#publisher-distribution).

Studio shows both under *Developers*: *System* and, in an app draft, *App idea*. The
suite `app_capability_contracts` proves the round trip for all bundled packages, the
refusals, both transports and the isolation of a second shop.

### Actionable failures

HTTP, MCP and agent streams share a typed safe problem description. Existing HTTP
`errors[].code` and `detail` remain compatible. Added fields include `kind`,
`status`, `retryable` and, where explicitly available, `scope`, JSON Pointer
`pointer`, or `currentRevision`. Never parse prose to infer metadata or include
SQL/provider payloads in errors. Ordinary app-record CAS conflicts report their
locked current revision. Other revision owners still need the same explicit context.

MCP distinguishes an invalid request (`-32600`), unknown protocol method (`-32601`),
unknown/unavailable tool or malformed call envelope (`-32602`) and server discovery
failure (`-32603`). Business and input-validation failures remain tool results
with `isError: true`, actionable structured errors and compatible text.
Native calls validate the same published input schema before executing. Nullable
types are actually checked; required/unknown fields report escaped JSON Pointers.
Native rich-document inputs use a separate bounded depth/node profile inside that
same validator; the 64 KiB envelope cap and domain validation remain in force.
App actions retain their narrower original budgets. The validator is a restricted
schema implementation, not an
unrestricted JSON Schema engine. Raw malformed JSON still uses the HTTP extractor.

### SQL and event reliability

App storage uses fixed SQL tables and bound record values. Manifest admission
restricts logical model/field identifiers; installation and schema changes do not
interpolate app-defined tables or issue DDL. Declared equality lookups use
the fixed projection indexes. This defense does not make arbitrary caller-supplied
SQL an allowed API. See [the shared storage contract](app-data-storage.md).

The outbox leases one ready tenant per batch using persistent
least-recently-served sequence metadata. Other replicas skip its scheduling lock.
Each tenant receives at most 50 events before it rejoins the tail. A quiet shop can
advance while another still has an older backlog. The scheduler locks its own
metadata rather than the tenant root, avoiding conflicts with ordinary foreign-key
inserts. Sequence ordering survives restart and wall-clock changes.

Events, poison-event savepoints, per-event retries, quarantine, projections and
Flow/app consumers remain in the original outbox transaction. Dispatch metadata has forced tenant RLS and is operational, never a
configuration release unit. Cognition, apps, flows and audit have independent schedules. Each
subscriber acknowledges the original event using its own bit; sequence high
watermarks are diagnostic because IDs are not commit order. Schedules are created with the tenant, so checkout never waits on the scheduling
row while a consumer waits on product locks. Retry and quarantine
are scoped to the event and subscriber, allowing later healthy events and other
subscribers to progress. Authorized retry resets only the original quarantined
delivery. SQL tests cover late commits, failed consumers, restart, two replicas and
actual signed tenant/system logins.


The source-level regression set includes native schema/nullable/pointer tests,
unique operation registration, conservative read-agent exposure and safe error
metadata. `protocols` exercises actual JSON-RPC/native validation. `app_surfaces`
checks current-revision errors and declared result rejection without leaking
configured secrets. `production_foundations` includes a slowed noisy tenant and
requires a quiet tenant to finish while noisy events remain pending.

## Decisions with a controlled execution boundary

Pure extension functions consume bounded, revision-bound snapshots and return typed
decisions. Native money, inventory, tax, order, payment and permission owners validate
and execute accepted effects. A generic `before/after/replace` name is never permission
to replace authentication, settlement proof or another core invariant.

Introduce explicitly versioned domain contracts first for quote/checkout and order
transitions. Price contributions have declared phases, deterministic ordering,
dependencies and overlap diagnostics. Explanations must cite actual trace facts;
a model can phrase the explanation but cannot supply amounts or invariants.

The current Wasmtime dependency is already version 49. A numeric upgrade to “at least
46” is therefore unnecessary. Specific WASI/async/host interfaces, runtime limits
and untrusted-code hosting must be verified separately against primary documentation
and actual fixtures before being advertised.

## Data and lifecycle extensions

Namespaced typed extensions of Product, Customer, Order and Company must use the
existing tenant/app data contract and current field-level projections. Their API,
MCP, grids, search and knowledge consumers must share admission and schema versions.
Public exposure and PII access need explicit consent and current rights; installing
an extension never gives direct SQL access to core tables.

Declarative lifecycle extensions reuse existing state-machine, Flow, event and
history owners. Pure guards may narrow allowed transitions but cannot waive paid
shipping, stock or refund invariants. New business primitives such as period-based
rental availability need native domain implementation; a new form is not that feature.

## One complete proof case

The [furniture configurator](furniture-configurator.md) now implements a connected local path through native app/B2B/cart/release owners, with frozen positive/negative configuration cases. This is not hosted acceptance of the full concept or historical whole-business replay.


Use a B2B furniture configurator as the acceptance flow:

1. Describe materials, special dimensions, surcharge and purchasing approval.
2. Review the intended data, storefront configurator, company/account views,
   production workspace, rules, external handoff and required permissions.
3. Confirm positive and negative examples in plain language.
4. Run the whole capability in a private preview with simulated external effects.
5. Change a dimension rule and review deterministic quote differences and conflicts.
6. Publish the compatible package/data change through current sandbox/CAS/release.
7. Demonstrate that old orders remain immutable, reorder behavior is explicit,
   ambiguous external effects remain fenced and a compatible core update preserves
   confirmed examples.

No illustrative turnover difference, speed claim or compatibility percentage is
acceptance evidence. Record actual input revisions, component/package digests,
outputs, rejected cases and the verified execution environment.

## Compatibility and operating model

Build a “Commerce Crater” check from the existing example-app and reference suites:
structural Manifest compatibility, versioned decision ABI, confirmed examples and
replay corpora. Start with checked-in packages and synthetic fixtures; evaluating
private tenant history requires its original permissions, retention and privacy
boundary. A failure creates a reviewable repair proposal, not an unapproved migration.

Code rollback does not reverse email, payment, shipping or other external effects.
Canary publication must preserve deterministic cart/order version binding and
explicit uncertainty; it is additional work beyond the current selective release.

Managed source builds and services require a real isolated execution owner without
production secrets, digest-pinned artifacts, capability-limited egress, budgets and
observability. MicroVM/platform services, tariff quotas and cell relocation must
not be represented by a Dockerfile or UI label alone. Existing private Storyfront
and Payments product boundaries remain intact.

## Ordered implementation gates

| Gate | Required user-visible outcome |
| --- | --- |
| Contracts and decisions | Existing pricing/message/engraving examples use typed versioned decision artifacts and repeat the same frozen quote inputs deterministically. |
| Complete B2B capability | The configurator works across shop, account, administration, approval, reorder, revisioned change and native release, with trace-based explanation. |
| Operated individual software | A supported source build, guarded service runtime and core compatibility check work through their actual production consumer. |

Shopware compatibility is not a goal: no Shopware app, script or PHP plugin runs on
Veyndo. Importing data from an existing shop remains available
([bring an existing shop](agentic-migration.md)). Third-party hosting
claims still need their own runtime acceptance. The product is a publicly developed
experiment platform under the [Sustainable Use License](../LICENSE), not an
assertion of production completeness or guaranteed maintenance for every extension.

### App idea usability check — 16 October 2026

The UI follow-up retains the canonical intent/assumptions/examples fields and
native immutable save/preview/release owners. Browser acceptance uses a synthetic
local shop: choose a product-advice brief, add a private-team requirement, open the
shared assistant, explicitly prepare a real Codex task, return to the visual
editor, and save the goal/requirement in a new private version. A reload retains
both. The mobile brief remains inside its 390 px viewport. No paid model call or
public publication is implied by this UI acceptance.

The 583 frontend tests include no automatic execution on handoff, rejection of a
seed from another app/stage, regional content edits, optional-check disclosure and
preservation of frozen cases. Production TypeScript/Vite build, localization and
ownership checks pass. The registered native `app_generation` suite uses a synthetic
model HTTP fixture to exercise immutable drafts, real private preview, explicit
staging and rejected unsafe model changes. It is not a real-model quality test.
