# Rust standard services and language boundaries

VEYNDO's commerce server and the bundled connector service run in Rust. The connector
hosts email delivery, Gmail, Google Analytics, Slack, signed webhooks, Stripe, the
shopping surfaces and the other [provider packages](connector-component.md). It is a
separate process (`cargo build --locked --bin connectors`), not provider logic embedded
in checkout handlers. Both services use
PostgreSQL; connector private records are encrypted with AES-256-GCM, bound to tenant
and app, and protected by forced RLS. The shared gateway alone supplies tenant identity.
The public UI never receives gateway/provider keys. Run an ordinary database role with
`NOSUPERUSER NOBYPASSRLS` and `DB_RLS_REQUIRED=true`; startup then rejects table ownership,
owner membership, TRUNCATE privilege and unprotected connector tables. Database administrators
still hold trusted system authority. Local development can use the schema owner with this
strict switch disabled; that is not a production RLS configuration.

```mermaid
flowchart LR
    UI[Studio / storefront] --> API[Authenticated Rust API]
    MCP[MCP client] --> API
    API --> FLOW[Outbox and Flow Builder]
    API --> GATE[Permission-aware app gateway]
    FLOW --> GATE
    GATE --> SERVICE[Independent Rust standard service]
    SERVICE --> PG[(PostgreSQL: encrypted config / queue / sources)]
    PG --> WORK[Multiple Rust workers: tenant limits and fenced leases]
    WORK --> SMTP[SMTP + TLS]
    WORK --> HTTP[Resend / SendGrid / Google / Slack]
    HTTP --> EXPORT[Bounded source exports]
    EXPORT --> API
```

## Independent App Runtime

The [App Runtime service](app-runtime-service.md) is a separate Rust process in
`veyndo/apps/service`, mirrored by exact source into
`extensions/services/app-storage/service/`. It exposes authenticated HTTP/OpenAPI
and stateless MCP, with Fetch and existing SDK examples. It uses the same bounded
WIT engine without Core, SQL, a live resolver or provider execution. Current access
comes from a fixed external OAuth introspection owner; it has no user/role store and no
key issuer. Its non-root runtime image contains no Python or compiler.
[Runtime service acceptance](evidence/app-runtime-service-component-2026-11-06.md).

## Modules and ownership

| Module | Responsibility |
|---|---|
| `src/bin/connectors.rs` | Process entry only; calls the `veyndo-connectors` service crate (`extensions/services/connectors`), which composes the `veyndo-connector-runtime` crate and one `veyndo-provider-<app>` crate per bundled app |
| `extensions/services/connectors/src/server.rs` | HTTP authentication, OAuth completion, size limits, graceful shutdown |
| Host `actions.rs`, app `extensions/apps/email/src/email.rs` | App actions, events and exports behind the API, MCP and flow contracts |
| `extensions/apps/email/src/{config,templates}.rs` | Rust setting types, runtime validation, bounded multilingual templates |
| Runtime `crypto.rs`, `store.rs` (`extensions/services/connector-runtime/src/`) | Authenticated encryption and transaction-local RLS/configuration context |
| Runtime `queue.rs`, service `worker.rs` | PostgreSQL idempotency, tenant admission, fair claims, leases and outcome handling |
| App `extensions/apps/email/src/smtp.rs`, runtime `network.rs` | Pinned SMTP addresses, verified TLS, fixed HTTP endpoints, bounded responses |
| Runtime `oauth.rs`, app `extensions/apps/<app>/src/actions.rs` | Shared single-use state/token fencing over the policy the app declares; app-owned OAuth scope, protocol and field admission |
| `extensions/apps/{gmail,google-analytics,slack}/src/`, runtime `exports.rs` | Gmail incremental cursors, exact GA4 rows, Slack notification and bounded exports |
| App `extensions/apps/webhooks/src/lib.rs` | App-less webhook subscriptions: endpoint admission (public HTTPS or an exact `CONNECTOR_WEBHOOK_TEST_ORIGINS` origin), signing secrets with rotation grace, `t=…,v1=…` HMAC-SHA256 signatures, pinned delivery, retry with backoff, dead letter after eight attempts, test delivery, replay and the delivery log; commerce hands events over from the outbox apps lane ([webhooks](webhooks.md)) |
| `extensions/services/connectors/migrations/0001-baseline.sql` | Six private tenant-scoped tables and forced RLS, applied by the commerce setup in the global baseline order |

## Distributed queue semantics

A new tenant/request key and payload fingerprint are committed atomically. Reusing the
key with changed input is rejected. PostgreSQL tenant limit rows serialize daily quota
and concurrent admission. Claims use `FOR UPDATE SKIP LOCKED`; a UUID lease fences all
completion writes. A worker may finish only its current, unexpired lease.

Defaults **per tenant/app**: 10,000 new jobs/day, 1,000 waiting/running jobs, 120 dispatches
per minute, two running jobs. Set `CONNECTOR_TENANT_DAILY`, `CONNECTOR_TENANT_BACKLOG`,
`CONNECTOR_TENANT_PER_MINUTE`, `CONNECTOR_TENANT_CONCURRENCY` consistently on every
instance. Defaults are protective configuration, not measured throughput claims.
`CONNECTOR_WORKERS_PER_APP` defaults to two and accepts 1–8 per process. Scale processes
against one PostgreSQL database; preserve the same encryption and gateway keys.

Leases last 120 seconds; operations have a 60-second ceiling and mail provider calls
an 8-second ceiling. Starting another process does not steal active leases. Only expired
leases become `uncertain`. A retry is permitted after an explicit HTTP 429 rejection,
bounded to eight attempts. A timeout, lost connection or ambiguous notification-provider
failure is **not** automatically resent. Provider acceptance does not prove inbox delivery.
Stable SMTP Message-ID and Resend idempotency improve reconciliation; SMTP and SendGrid
cannot provide universal exactly-once delivery. Inspect provider records for uncertain jobs.

Email configuration changes serialize with provider dispatch. Pending jobs carry their
saved configuration revision and fail after an intervening change/disable. Credentials
are write-only and encrypted; provider/SMTP identity changes clear stale credentials.
An accepted external mail cannot be recalled. The service drains active work on shutdown.

## Deployment

1. Run the commerce setup (`BOOTSTRAP_MODE=migrate`) before starting the connector; it refuses to
   start until the ledger records `connectors/0001-baseline`.
2. Set `CONNECTOR_DATABASE_URL` (or `DATABASE_URL`), `CONNECTOR_SECRET_KEY` (32-byte URL-safe
   Base64), `CONNECTOR_GATEWAY_TOKEN` and `CONNECTOR_PUBLIC_URL`.
3. Set `CONNECTOR_SERVICE_URL` and the same `CONNECTOR_GATEWAY_TOKEN` for commerce. Every app
   of the service is then offered from there; an `APP_SERVICES` entry for the same app wins, so
   existing mappings and OAuth callback URLs keep working. `deploy/compose.yaml` builds and starts
   the Rust-only image with PostgreSQL persistence.
4. Back up the database **and** encryption key. `/health` checks database reachability
   without exposing tokens, configuration or customer content.

For production, provision a dedicated connector login (no superuser/bypass/owner
membership). Grant schema usage; SELECT on `commerce_migrations`;
SELECT/INSERT/UPDATE/DELETE on the six `connector_*` tables and the five `connector_stripe_*`
tables ([Stripe payments](stripe.md#4-database-role)); and USAGE/SELECT/UPDATE
on `connector_changes_seq_seq`. Set its URL as `CONNECTOR_DATABASE_URL` and enable
`DB_RLS_REQUIRED=true`. Trusted workers still use transaction-local system scope;
ordinary tenant actions use tenant scope. The gateway key is therefore server-only authority.
The connector does not read Core identity tables or receive the Core scope signer.
The native gateway checks the live shop before dispatch; foreign keys reject writes for
missing shops. The connector login needs no grant on `tenants`.

### Private hosted networking

The [Connector component guide](connector-component.md) covers both the Core
profile and the independent database profile. The latter uses registered shop
namespaces and scoped access. Keep the Core profile when changing only the
image for an existing service.

For Northflank, keep connector port 8797 private and configure the core with
`APP_SERVICE_PRIVATE_ORIGINS=http://veyndo-connectors:8797`. Each operator-owned
`APP_SERVICES` entry then uses `http://veyndo-connectors:8797/APP_ID` and the shared
gateway token. The allowance matches the exact origin, including its port; it does
not permit arbitrary HTTP endpoints, URL credentials, query strings or fragments.
The shared HTTP client disables redirects. HTTPS remains the default outside this
explicitly trusted private network. Keep database TLS enabled independently.

Northflank's runtime encryption key must use **padded** URL-safe Base64 encoding
(44 characters for 32 bytes), as required by the connector's decoder. Inject it as
a runtime variable, not a build argument or an unparsed `.env` file. Email credentials
are configured through the app's `configure` action and encrypted in PostgreSQL.
Configure test mode first; changing hosting does not authorize sending test emails.

State of the archived SQLite/Python worker is not imported; connector configuration is
entered through each app's `configure` action.

## Why Python still exists in the repository

| Python scope | Decision |
|---|---|
| Archived connector (`reference/connectors-python/`) | Comparison implementation for the differential fixtures; never copied into a runtime image |
| Verification, source/coverage checks, documentation generation | Keep as development/CI tools; no request processing or provider delivery |
| `scripts/connectors.py` | Local lifecycle tool; it launches the compiled Rust service |
| `scripts/mcp_stdio.py` | Optional client-side JSON-RPC bridge; hosted `/mcp` runs in Rust |
| Product Lab / service-example | Explicit independent third-party-style app examples demonstrating language-independent extensions; not a commerce runtime dependency |
| Private Storyfront/Experience apps | Separate repositories and product boundary; not imported into the public core |

Removing all Python tooling would not make API latency lower. The architectural rule is:
**first-party central runtime in Rust; protocol-based external apps language-independent;
verification tools outside production serving**. Any future bundled provider service must
follow the Rust rule and use the documented gateway, tenant ownership and durable queue.

## Schema baselines

`BOOTSTRAP_MODE=migrate` (or `auto`) runs `src/migrations.rs`, which applies the files
listed in `src/migrations/schema.rs` that the ledger does not record yet, under the setup
advisory lock, and records `<component>/<file>` with the file's SHA-256 in
`commerce_migrations`. A fresh installation applies the baselines below and then every
forward migration; a production database applies only the forward migrations it lacks
([Forward migrations](#forward-migrations)):

| Order | File | Contents |
| --- | --- | --- |
| 1 | `components/core/migrations/0000-foundation.sql` | `pg_trgm`/`pgcrypto`, the `veyndo_authority` schema with its per-database random scope key, the signed-scope functions (verbatim section shared with the app-storage host), and the trigger, history and scope functions used by several components |
| 2 | `components/core/migrations/0001-baseline.sql` | Tenants, outbox, checkpoints, leases and read-context versions, with the two built-in shops |
| 3 | `extensions/services/connectors/migrations/0001-baseline.sql` | The six `connector_*` tables |
| 4… | `components/<name>/migrations/0001-baseline.sql` | identity, pricing, catalog, inventory, shop, b2b, marketing, customers, orders, payments, checkout, intelligence, apps, studio |

The order is core first, then dependencies before their users (`components.json` `uses`,
ties by name); `scripts/components.py` refuses a list in another order or a file that
creates another component's table. Each baseline holds its tables, sequences and
functions, the rows a fresh installation starts with, then its constraints, indexes,
triggers, row security and grants. A foreign key or policy that references a later
component's table is created in that later component's file.

Readiness (`ready`) checks each migration against the process selection. A fresh process
without procurement can record five [reviewed baseline subsets](../src/migrations/selection.rs)
under distinct versions and checksums. These defer all eight procurement tables
and six foreign keys. A temporary check prevents company and unit references in
app records until the foreign keys take over. Earlier partial installations keep
their original three tables and checksums until completion.
An existing full schema stays intact. Before serving the full profile, run the current
full binary in `BOOTSTRAP_MODE=migrate` to complete the deferred statements and record
the original checksums in one transaction. The later migrations of procurement wait with its tables:
such a database neither applies nor records them, and the setup that completes the tables applies
them afterwards in their order. A full binary that serves a lock without procurement also provisions
it that way: `veyndo --serve-project LOCK --provision`. A full binary cannot serve the partial
schema. Extra migrations recorded by a newer release remain compatible with older
binaries through expand/contract. Setup refuses a database whose ledger records the
pre-baseline incremental release (`001`): there is no upgrade path from it. The demo data
runs after the schema from `fixtures/demo/*.sql` and the Rust seed, marked `demo-v1` in the
same ledger.

The registered `schema_baseline` suite sets up a new database with the built binary and
compares a normalized `pg_dump --schema-only` (every statement, sorted, owners left out)
and the starting rows with `fixtures/schema/reference.sql`, the schema of "baselines + all
forward migrations". Every forward migration regenerates the reference with
`python3 scripts/schema_baseline.py --write`, so the diff shows up in review. The `schema_upgrade` suite proves the same schema is reached by
upgrading a database that the previous release installed (see below).

Older guides, audits and the changelog name the incremental migrations 001–113 of
earlier releases (for example "migration 099"). Their schema is contained in the
owning component's baseline; the numbered files no longer exist.

## Forward migrations

Production holds real data and was set up from the baselines. Every schema change is a
forward migration that upgrades the live database:

- **File and number.** `components/<name>/migrations/NNNN-lowercase-words.sql` in the
  component that owns the changed tables (`0002` or later after the baseline, no
  duplicates within a component). The number is a release slot shared by every
  component: a component's first forward migration takes the next number above
  every applied migration, so it may skip numbers other components already used. `src/migrations/schema.rs` lists every file ordered by
  number, then by the global component order; `scripts/components.py` refuses another
  order, a duplicate number in a component, a badly named file and a forward migration that creates,
  alters, drops, indexes, triggers, writes or adds a policy to another component's table. A migration
  of another component also does not name a table of `b2b`, because an installation without company buying does not
  have it; a migration of `b2b` waits there until company buying is installed. A unit test of
  `src/migrations/selection.rs` checks both.
- **Ledger.** Each migration is recorded as `<component>/<file stem>` with its SHA-256.
  An applied file that changed is refused ("restore it and add a new migration"). A
  pending migration that sorts before an applied one is refused too: a database must
  apply migrations in the same order as a fresh installation, so a new file needs a
  number above every migration already in production (two components may share a
  number in one release). One session-level advisory lock serializes concurrent setups and
  `veyndo --provision`.
- **Transactions.** A migration runs in one transaction with its ledger row. A file whose first line
  is `-- veyndo:no-transaction` runs as steps separated by `-- veyndo:step` lines, each committed on
  its own (a batched backfill `DO` block may `COMMIT` between batches; `CREATE INDEX CONCURRENTLY`
  needs its own step). Its ledger row is written after the last step, so every step must be safe to
  run again after an interrupted setup (`IF NOT EXISTS`, backfills that only touch unconverted
  rows). An index that an interrupted `CREATE INDEX CONCURRENTLY` left unfinished needs no statement
  of its own in the file: the runner removes it before the first step and before every attempt to
  build it, and does not record a migration while one is left. Writing `CREATE [UNIQUE] INDEX
  CONCURRENTLY [IF NOT EXISTS] <name>` on one line lets it recognise the index.
- **Waiting for locks.** The setup gives way to the release that serves. A statement waits at most
  1.5 s for a lock and one transaction at most 2 s altogether, because every request on the table
  queues behind it. Then it is rolled back, the queue drains, and the same migration, the same step,
  the same shop fence or the same grants are tried again after 5, 10, 20 and then every 30 seconds;
  the last pause is shorter when less time is left.
  Building an index concurrently keeps no writer waiting, so it may wait as long as the whole setup
  may; it steps back at once when a session in front of it waits for the setup in turn. Only a lock
  timeout (`55P03`) and a deadlock (`40P01`) are tried again; every other error ends the setup at
  once. Each attempt that got nothing is one line in the log: the migration and step, the table and
  lock mode, and the process ID, state and transaction age of the sessions in front. State and age
  are visible for sessions of a login the setup's role is a member of, and with `pg_read_all_stats`;
  otherwise only the process ID is named. Query text is never logged.
- **How long altogether.** `BOOTSTRAP_LOCK_SECONDS` (default `900`, 1 to 86400) is the time one
  setup may lose to locks: attempts that got none and the pauses after them. The work itself does
  not count. When five seconds of it or less are left, the setup prints one sentence that begins
  with `Setup stopped.` and exits with code 1. What is finished stays recorded; the next setup goes
  on with the migration that waited. The same holds after a setup was killed: its database session
  ends within about a second (the server checks whether its client is still there), and an open
  transaction leaves nothing behind.
- **The strongest lock first.** A transaction that needs a table twice, first for a trigger or a new
  foreign key and then for `ALTER TABLE`, begins with `LOCK TABLE ... IN ACCESS EXCLUSIVE MODE`.
  Otherwise it holds the weaker lock while it waits for the stronger one, and PostgreSQL at once ends
  every request that has locked rows of this table and now writes them.
- **Long work.** The limits bound how long the setup waits, not how long a migration works while it
  holds its locks. A transactional migration therefore changes catalogues and small tables only; a
  backfill, an index or a validation of a table that grows with the shops belongs into steps of its
  own. A backfill commits after a bounded batch and finds the next rows by the primary key. A new
  `CHECK` on such a table is added `NOT VALID` in one step and validated in the next. A purchase
  writes several tables in one transaction, so a migration that changes several of them takes one per
  step. A unit test of `src/migrations.rs` refuses an index that is not built concurrently, unless
  the file created the table or the test names it as small.
- **Files restated before their release.** `src/migrations/restated.rs` lists migrations of the
  development branch that were divided into steps before a release contained them, with the checksum
  of their first form. A database that recorded the first form has the same schema and rows and is
  accepted. A released file never gets there.
- **Grants during the setup.** A migration grants its new tables, views and sequences to the runtime
  role, the connector login and the tenant login in its own transaction, because a trigger of the
  new schema may lead the release that still serves to them. In a file with steps, a step that creates
  one is a transaction with its grants, so it cannot `COMMIT` in between. While a database has no
  `veyndo_append_only` yet, which tells the tables nobody may change, the grants wait for
  `core/0027`, the migration that adds it. The full grants at the end of the setup set and verify
  everything.
- **Expand/contract.** The release workflow migrates while the previous release still serves, and
  both releases serve together during a rolling deploy. A migration therefore only expands: add
  nullable or defaulted columns, new tables and indexes, triggers that keep an old and a new
  representation in step, and backfills in bounded batches. Constraints on new columns (`NOT NULL`,
  `CHECK`, foreign keys), dropping or renaming columns, tightening types and removing compatibility
  triggers belong to a later release, once no binary that needs the old shape serves. Never rename
  or retype a column the previous release reads. A prepared `SELECT *` or `RETURNING *` fails on
  every open connection once its table gets a column ("cached plan must not change result type"),
  until that connection is replaced, so a prepared statement names the columns it returns. The last
  release without `core/0038-shop-moves` does not: that migration and
  `intelligence/0026-paused-agent-runs` add a column to `outbox` and `tasks`, and from then on its
  workers for events and tasks stand still until it is replaced or its connections are renewed,
  which takes up to 30 minutes. Events and tasks stay queued, and the new release handles them.
- **Proof.** `schema_upgrade` builds the previous release (the `main` a branch left; on `main` the
  commit before the newest migration file) in a temporary worktree under `target/`, installs it
  fresh, writes a shop, products, a cart, an order, a payment and purchases within a limit through its HTTP API, migrates with
  the new binary, checks the data and the new behaviour, compares the upgraded schema with
  `fixtures/schema/reference.sql` and serves one request round from the old and the new binary at
  the same time against the migrated database. `reduced_installation` adds company buying to an
  installation without it and reaches the same schema. `schema_upgrade_load` runs the setup beside a shop
  that is selling, with sessions that hold locks, a setup that is killed twice and one that runs out
  of time, and measures how long requests wait ([what it
  proves](testing.md#upgrade-while-the-shop-sells)). `schema_upgrade_large` does the same with a shop of 40,000 orders.

### An expand step that is still open: exact product prices

`catalog/0002-exact-product-prices` (no-transaction: expand step, then a backfill of 500
rows per committed batch) adds `numeric` columns `price_decimal`, `tax_rate_decimal`,
`list_price_decimal` and `regulation_price_decimal` beside the baseline's `double
precision` columns. `numeric` has no fixed scale here: a product price is the decimal the
merchant entered in the shop's main currency, and the quote rounds it to that currency's
minor unit only when it prices a line. Shops differ in their exponent (JPY 0, EUR 2,
KWD 3) and may change their main currency.

The server reads and writes only the exact columns through
`veyndo_catalog::store::exact::Exact`. The trigger `exact_prices_sync` keeps both
representations in step: a write of an exact column sets the binary64 column to the
nearest double, a write of only the binary64 column sets the exact one to its shortest
decimal. The contract step is open: `NOT NULL` and `>= 0` on the exact columns, then drop
the trigger, its function and the four binary64 columns, after the test fixtures that
insert `price`/`tax_rate` have moved.

## Typed inputs and checked queries

- Component and server functions read JSON inputs and stored documents through typed views
  (`veyndo_core::document::{view, lenient, Raw, merge}`): a lenient field reads exactly what
  the JSON accessor read for every shape, proven once in `components/core/src/document.rs`.
  `scripts/testing/typed_inputs.py` (part of `scripts/structure.py`) refuses a new untyped
  read of a JSON parameter; the remaining readers are listed by category in
  `scripts/testing/typed-inputs.json` and the list only shrinks.
- Store reads written as `sqlx::query_as!` are checked at compile time from the committed
  `.sqlx` cache (`.cargo/config.toml` sets `SQLX_OFFLINE`, so no build depends on a live
  database). After adding or changing such a query run `scripts/sqlx_cache.py --write`; it
  sets up a scratch database from the component baselines and regenerates the cache. The
  `sql_prepare` suite runs `--check` and fails when the cache no longer matches that schema. Every other
  static statement is still prepared against the schema by `scripts/sql_prepare.py`.

## Verification and remaining limits

- Rust parser/template/encryption tests include wrong tenant/app binding, tampering,
  header injection, invalid types and localized rendering.
- `scripts/rust_connectors.py` starts two real Rust services against PostgreSQL and local
  provider fixtures: raced idempotency, quotas, leases, ambiguity, OAuth callbacks,
  Gmail/GA4/Slack, knowledge/MCP ingestion, bounded source exports and non-owner/non-bypass
  service instances, plus strict unsafe-role rejection and noisy-neighbor admission.
- `scripts/email_tests.py` compares against the archived Python implementation and uses the actual
  Rust checkout → outbox → Flow Builder → Rust service → SMTP path, including consumer receipts.
- SMTP STARTTLS/TLS, HTTP wire formats and stale configuration are tested against synthetic fixtures. No real account, payment or external message is used.
- Lean covers the exact notification retry predicate only; SQL, TLS and provider protocols
  remain tested, unproved adapters. Passing tests does not mean full-system 100% coverage.

No bounce/delivery webhooks, attachments, campaign/suppression system, rotating Slack
bot tokens, unrestricted mailbox backfill or measured provider throughput are claimed.

## Runtime hardening owners

- `components/core/src/request_context.rs`, `components/identity/src/route_policy.rs`, `src/auth/identity.rs`, `components/identity/src/http/abuse.rs`, `components/identity/src/types/envelopes.rs` and `components/identity/src/store/identity.sql`: trusted Principal, explicit method rights, one current grant lookup, persistent login admission and typed auth requests.
- `crates/runtime/src/scoped_pool.rs`, `components/core/src/store/{pool,row_security,lease}.rs`, `src/runtime_config.rs`: local transaction scope, guarded session borrows, validated startup contracts and shared resource/connection budgets.
- `components/apps/src/service/{sandbox_cache,business_policy}.rs`, `extensions/apps/marketplaces/service/runtime.rs`, `crates/cognition/src/images.rs`: bounded Wasm compilation/execution cache and blocking-pool image processing.
- `components/core/src/work_signal.rs`, `src/outbox.rs`, `src/outbox/retention.rs`, `components/core/src/store/outbox_control.rs` and the core baseline: commit hints, isolated retries/quarantine, permission-checked recovery and bounded retention.
- `deploy/sql/provision-runtime.sh`, `scripts/security/core_hardening.py`, `scripts/testing/pooler.py`, `scripts/transaction_pooler.py`: least-privilege provisioning and actual two-replica/one-backend PgBouncer regression paths.

[Security boundaries](security.md).

## Related services

| Service | Guide |
| --- | --- |
| EDI parsing and export (`extensions/apps/edi/`) | [EDI](edi.md), [B2B commerce](b2b-commerce.md) |
| Marketplace gateway (`marketplace-gateway`, `extensions/apps/marketplaces/`) | [Marketplace channels](marketplaces.md) |
| UCP B2B negotiation (`src/ucp/`) | [B2B negotiations through UCP](b2b-ucp-negotiation.md) |
| Vercel, Klaviyo, HubSpot, Contentful and Algolia packages on the connector host (`extensions/apps/<app>/src/`, registered in `extensions/services/connectors/src/integrations.rs`) | [Service integrations](service-integrations.md) |
| Standalone kernel server and replay (`veyndo-kernel`, `src/bin/veyndo_kernel.rs`), for tests and diagnosis | [Component architecture](architecture.md) |
| App Data reader, writes, job supervision, package installation and settings (`extensions/services/app-storage/`) | [Reads](app-data-service.md), [writes](app-data-writes.md), [jobs](app-job-supervision-service.md), [installation](app-package-installation-service.md), [settings](app-settings-service.md) |
