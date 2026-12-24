# App data without table proliferation

Managed apps share four fixed PostgreSQL tables. Installing an app, adding a shop,
creating a model, declaring an index or opening a sandbox creates logical rows;
it does not create another physical table or index. Native commerce tables,
existing app history and the independent connector database contract stay separate.

| Table | Responsibility |
| --- | --- |
| `app_models` | Shop/app/model definition and installed schema version |
| `app_records` | Original record ID, CAS revision, schema version and typed JSONB fields |
| `app_record_indexes` | Declared scalar lookup/unique values using fixed bounded-size digest indexes |
| `app_record_references` | Ordered app relationships and fixed native product/customer/order/channel/B2B/asset references |

Settings, schema evolution planning, event privacy and delivery, schedules, webhooks, object
bindings, the AI graph, placements and named HTTP routes are contracts of the same shared
package. None of them brings a table, queue, event ledger or graph store of its own: durable work
uses the native outbox, leases and replay receipts, graph output is derived from admitted current
rows, and a registered route grants no data access. The boundaries are recorded for
[settings and evolution](evidence/app-evolution-settings-2026-11-05.md),
[events and triggers](evidence/app-event-contracts-2026-11-05.md),
[objects and graph](evidence/app-object-graph-contracts-2026-11-05.md) and
[placements and routes](evidence/app-surface-contracts-2026-11-05.md).

## One contract across every consumer

The canonical Manifest still defines types, required fields, translation, choices,
validation, relationships and actions. Rust validates the same fields for Studio,
API, MCP, Flows, callbacks, AI proposals and selected sandbox releases. Apps cannot
send SQL or create PostgreSQL objects. `components/apps/src/store/records.rs` is the shared internal
storage adapter; app-specific behavior remains under its package directory.

The low-level record and job SQL belongs to the independent
[`veyndo-app-storage` package](https://github.com/veyndo/apps). Core imports an exact
source snapshot in `extensions/services/app-storage/` and passes its existing
scoped transaction to it. `Scope` and `RecordKey` are admitted storage keys, not
credentials. Current identity/package checks, model rules, CAS, projections,
history and publication remain in the native host. There is no second
store and no SQL access for plugins.
[Extraction tests and remaining standalone host work](evidence/app-storage-component-2026-11-05.md).

The package also owns the shared record mutation and page-query sequence. Native
writers keep package/model/reference/language checks, then call the common
record lock, revision check, exact replay and atomic event path. Mandatory host
hooks enforce lifecycle rules and retain bounded history in that transaction.
List queries bind filter values and publication field names; the native host
still admits declared indexes and projects only currently visible fields.
[Record operation acceptance](evidence/app-record-operations-2026-11-05.md).

The full identity is `(tenant, app, entity, id)`. Sandboxes use their admitted
private tenant and existing personal ownership/expiry checks. Equal app names,
record IDs or different schema versions in unrelated shops cannot collide.
Public reads project current declared fields only; storage metadata, removed fields,
private form answers and credentials do not become public data.

## Package compiler before installation

The shared compiler checks metadata and declared limits,
capabilities, models/index budgets, configuration and action cross-references,
closed schemas, action privacy/effect rules, legacy slots and event names before
installation. Required host extension validators and reference/scope/Wasm-kind
policies preserve the remaining native checks. This does not create SQL objects,
replace runtime rights/reference ownership, or authenticate a caller.
[Compiler evidence](evidence/app-package-compiler-2026-11-05.md).

## Atomic package installation

The shared `installation` module orchestrates the package transaction
through required host hooks. Its tenant installation lock prevents competing
installs from exceeding the 128-package quota. Its exclusive app lock matches the
existing shared writer fence. Package/version persistence and `app.installed`
share the transaction with native compiler/commerce/schema/model/configuration
and schedule work. Hook failures propagate; the host rolls back every effect.
Published version immutability and host-checked schema/downgrade rules remain in
force; private preview must be admitted by the host before mutable version mode.
[Independent and integrated evidence](evidence/app-installation-component-2026-11-05.md).

## Current authority and package identity

Explicit host authority ports share the action/right/callback rules. The storage package owns the original scoped active-package shared lock
and read. Native writers keep the full typed digest comparison and hold the lock
until their transaction ends; installs/upgrades use the same exclusive lock.
This preserves package-before-record ordering and permits unrelated tenants to
continue. The host still authenticates callers and authorizes full packages.
[Package fence and consent evidence](evidence/app-admission-component-2026-11-05.md).

## Shared model compiler

`veyndo-app-model` accompanies the storage package. Native app
entity/field types, declaration grammar, bounded input schemas, typed field values,
enabled-language checks, publication declarations and record workflows use this
pure package. Required policy ports reuse the host currency, rich-content, relation
shape and native reference guard. Actual referenced-object ownership, current
rights, package consent, history and SQL isolation remain native host checks.
The model package has no SQL/network access.
[Wire compatibility and integrated acceptance](evidence/app-model-component-2026-11-05.md).

## References, uniqueness and concurrency

PostgreSQL maintains lookup values and references in the record transaction.
Ordinary database roles cannot edit the projection tables directly. Fixed composite
foreign keys preserve tenant/app/entity containment, prevent deletion of referenced
native objects and permit cyclic app imports through deferred app references.
Deleting a source removes its outgoing references; target protection remains.

Declared `indexed` fields use shared scalar lookup rows, not per-field indexes.
The existing bounded keyset/equality API remains. Values retain their JSON types;
text decimal/date representations are not silently normalized. Unique fields work
even without `indexed=true`, with database-enforced concurrency. Digests bound index
key size; read filters additionally compare the original value. A theoretical hash
collision conservatively rejects a unique write, never overwrites another record.

Package fences still precede record locks. Record locks include the complete logical
identity. Schema changes retain explicit rename/remove/convert/fill plans, immutable
package digests, record revisions and bounded recovery history. They do not execute
app-supplied DDL. A changed F5 model clears only that preview/app's rows.

## Capacity and explicit limits

Entities can declare `operational: true` for execution receipts, locks and other
runtime records. These rows remain in shared storage but are excluded from sandbox
cloning and configuration snapshots used by selected publication. An installed
operational entity cannot become publishable by removing or disabling that flag.
Operational data stays separate from the configuration selected for publication.

Limits: 128 registered packages/shop, 12 models/package,
16 fields/model, 64 declared indexed/unique fields/package, 100,000 accounted rows
and 64 MiB of logical storage per shop/app. Accounting includes ordered relation
rows and app-owned native document artifacts. Counters are updated transactionally;
conflicting or quota-rejected writes roll back their projections and events.

The byte counter is not total PostgreSQL disk usage: shared indexes, MVCC/WAL and
retained history have their own costs. Fixed table count is not an unlimited-throughput
claim. Sandbox cloning and release snapshots have their own record limits, and there is no
automatic sharding.

## Setup

The fixed app tables, their projections and policies are part of the apps
baseline (`components/apps/migrations/0001-baseline.sql`), applied by the normal
setup job; later changes are numbered [forward migrations](rust-services.md#forward-migrations)
in the same folder. A database from before that baseline is refused; set up a new one.

## Verification

`app_shared_storage` exercises actual HTTP installations across eight shops and
32 packages, asserting no physical table/index growth, typed filters, same-ID
isolation, concurrent unique writes, protected projections and exact F5 cleanup.

Existing app/schema/relations/components/preview/Studio/staging/page/form suites
exercise the shared consumers. Signed-runtime and transaction-pool tests remain
required for deployment.
The [dated local evidence](evidence/shared-app-storage-2026-10-15.json) records actual
results, source hashes, the resolved local oracle prerequisite and deployment limits.

The [hosted acceptance](evidence/shared-app-storage-hosted-2026-10-15.json)
records the earlier release's public journeys with four physical app tables.

[App platform](app-platform.md) · [Authenticated SQL authority](authenticated-database-scope.md) · [Testing](testing.md)

## Native object extensions

[Typed product/customer/order/company extensions](app-core-extensions.md) reuse these same four fixed tables and their existing native reference and unique projections. They do not add native columns or app-specific indexes.

## Shared encrypted configuration

The package owns the queries and the rotation transaction of the fixed `app_service_secrets`
table. The required host crypto port keeps keys and authenticated encryption
with the native owner. There are no per-app storage objects and no
second key store. Native current authority/consent and secret-safe
projections remain attached. [Accepted boundary](evidence/app-encrypted-configuration-component-2026-11-06.md).

## Record history component

The package shares the `app_record_versions` persistence and restoration
orchestration. This is one fixed table with logical tenant/app/entity/record keys,
not a table or index per app/model/shop. Capture retains historical
read scopes and actor/source metadata. The original transaction-scoped app lock
bounds retention to 20 revisions per record and 16 MiB per tenant/app using actual
`pg_column_size`. In the native host a merchant can name a stored version; a named version is a
copy in `app_record_named_versions` (at most 50 per record), so retention never removes it.
Restoration uses the normal admitted CAS writer, its history and
atomic outbox. [Independent and composed evidence](evidence/app-record-history-component-2026-11-06.md).

## Schema conversion and recovery ownership

The storage module `schema_upgrade` captures old declared values and manifest in
`app_schema_history`, converts the affected records and writes model/revision/event
changes on the complete installer's original transaction. The limits are
2,000 records per affected model, 4,000,000 serialized bytes per snapshot and
16,000,000 retained bytes per tenant/app. Retention uses the original PostgreSQL
JSON text accounting plus incoming serialized bytes; no history is silently pruned.
Required same-transaction host validation keeps native field/content/language
checks. Final reference/index projection and complete installation still run
before commit. Schema recovery capture differs from managed single-record restoration: a saved
snapshot does not authorize a blind schema downgrade or replay of old business
effects. [Schema recovery evidence](evidence/app-schema-recovery-component-2026-11-06.md).

## Independent App Data reader boundary

The [independent reader](app-data-service.md) uses a dedicated versioned fixed
schema, a SELECT-only nonowner login and the same original signed database scope
protocol as native Veyndo. Its current OAuth merchant/action admission is checked
for every request; source/body fields cannot choose a shop. Serving code owns no
migration connection and exposes no write/install operation. Native task scope,
object/privacy policies, package lifecycle and write transactions keep their
existing owners. The shared SQL verifier is checked against the native one. [Evidence](evidence/app-data-reader-component-2026-11-06.md).

## Managed portable App records

The [optional App Data write profile](app-data-writes.md) adds approved
package-bound record changes, original state/history rules and atomic events via
HTTP/MCP/SDK. Default reader permissions remain separate; native field/reference/
language/commerce policies retain their owners. [Settings](app-settings-service.md),
[installation](app-package-installation-service.md) and
[job supervision](app-job-supervision-service.md) are further optional profiles; hosting of
native resources and publication is tracked in the
[component plan](commerce-components.md).
