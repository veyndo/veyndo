# Managed PostgreSQL, private Qdrant and shop relocation

## Current implementation and test boundary

The Core now installs on ordinary PostgreSQL 17. `pg_trgm` remains a standard PostgreSQL extension. AGE and pgvector are not needed for fresh installs. Tenant-scoped SQL relations replace the graph adapter; canonical commerce and relationship updates remain in one PostgreSQL transaction. Qdrant v1.16.3 is a private, rebuildable search service. PostgreSQL stores source content, model identity, digest and vectors; a durable queue synchronizes Qdrant and removes deleted points. Query results are filtered by tenant/model and hydrated through current PostgreSQL rows. A failed search/index service retains queued changes and lexical search remains available. This is eventual index consistency, not an atomic cross-database transaction.

A collection is isolated by object kind and embedding model hash; points use deterministic tenant/kind/object UUIDs. A payload index identifies tenants. One SQL query hydrates the bounded product candidate set. Public document retrieval additionally checks publication status, product scope and source digest. Synthetic embeddings test these boundaries, not semantic quality.

Fresh installations need neither AGE nor pgvector; there is no conversion of an earlier AGE/pgvector database, because this release replaces earlier installations ([release notes](current-release.md#what-operators-must-know)).

## Northflank test topology

Frankfurt: one Managed PostgreSQL addon, one Rust Core replica and one private Qdrant replica with `/qdrant/storage` on a 6 GB persistent volume. Core port 8787 exposes the UI and same-origin APIs over HTTPS. PostgreSQL and Qdrant ports stay private. `BOOTSTRAP_MODE=migrate` runs as a controlled setup job before `serve` is started. `SEED_DEMO`, `ALLOW_PUBLIC_SIGNUP`, `ALLOW_BOOTSTRAP_AUTH` are false. Personal-only hosting needs no shared merchant token. On a fresh database, run the `vendune-setup` job once after the migration job with the command `/app/veyndo --provision` and `BOOTSTRAP_MODE=migrate`, `DB_CONNECTOR_LOGIN`, `DB_SYSTEM_LOGIN` and `DB_TENANT_LOGIN` set: grants, authority configuration and activation, verification and, with `PLATFORM_ADMIN_EMAIL`/`PLATFORM_ADMIN_PASSWORD`, the first operator ([provisioning](deployment.md#provision-roles-and-database-authority)). Initial operator credentials are restricted to that setup job; remove that password from cloud setup secrets after successful bootstrap. Merchant sessions use personal accounts.

`SHOP_DOMAIN_SUFFIX=veyndo.ai` binds shop hostnames to tenant scope. The browser code has no host name built in, so this setting and [the other addresses](deployment.md#addresses-of-your-installation) (`COMMERCE_PUBLIC_ORIGIN`, `STUDIO_FRAME_ORIGINS`, `EXPERIENCE_ORIGIN`, `DOCUMENTATION_URL`, `IDENTITY_RECOVERY_URL`) must be set on the hosted service. Unknown shops and conflicting tenant headers are rejected. `admin.veyndo.ai` opens the service directory (merchant/platform login and docs), `admin.veyndo.ai/#platform` moves to the operator console on the Studio origin (browser sessions are admitted only on `COMMERCE_PUBLIC_ORIGIN`); `SHOP.veyndo.ai` opens that shop, and `/?shop=SHOP#merchant` opens its Studio on the operator origin. Before DNS is ready the same paths work on the default Northflank HTTPS origin. Creating a shop is a database transaction, not a new container, database or certificate.

Recorded test-topology estimate (October 2026; not a live pricing quotation): Core $12, PostgreSQL $12, Qdrant $12, PostgreSQL 6 GB $0.90, Qdrant 6 GB $0.90 = $37.80 (the recorded estimate also carried a since-retired 20 GB volume at $3). Example 10 GB egress adds $0.60. Jobs/builds, backup storage, AI APIs and taxes are additional. This single-instance test topology has no HA guarantee. Qdrant's attached single-writer volume requires recreate deployment and cannot be scaled by simply increasing replicas.

## Staging environment

Staging is the separate Northflank project `veyndo-staging` (Frankfurt), created by the
team template `veyndo-staging`. The template source is
[`deploy/northflank/staging.template.json`](../deploy/northflank/staging.template.json);
paste it into the template's code editor and run it. It creates its own PostgreSQL 17
addon, a private Qdrant with a 6 GB volume, `staging-core` (built from `main` with
`deploy/Dockerfile`) and three manual jobs:

| Job | Runs |
| --- | --- |
| `staging-roles` | Database-manager step on `postgres:17` with the addon admin login: creates `veyndo_runtime`, `veyndo_runtime_login`, `veyndo_tenant_login` (NOINHERIT) and `veyndo_connectors` with their passwords, gives the migration owner `CREATE, CONNECT, TEMPORARY` on the database and `ADMIN OPTION` on `veyndo_runtime` and on the system login `veyndo_runtime_login` (authority `configure` makes the owner a member of it). Idempotent. |
| `staging-migrate` | `BOOTSTRAP_MODE=migrate` on the owner connection. |
| `staging-setup` | `veyndo --provision` with the system and tenant logins; set `PLATFORM_ADMIN_EMAIL`/`PLATFORM_ADMIN_PASSWORD` for this job only for the first operator, then remove the password. |

Run them in that order after the first build. Secrets never appear in the template:
`argumentOverrides` generate the login passwords, `PLATFORM_SECRET_KEY` and
`FACT_SIGNING_SEED` with `fn.randomSecret`, and the group `staging-shared` carries them.
The owner URI and admin login are linked only into the restricted group `staging-owner`
(the three jobs), never into Core. Core composes its connection URLs from these values
with Northflank runtime `${VAR}` references; the template writes those references through
`fn.replaceAll` and `fn.fromBase64` so the template engine does not evaluate them.

Managed PostgreSQL refuses `ALTER ROLE … NOSUPERUSER`, so the role step sets only the
attributes it may change. Each template run starts a new Core build of the same commit;
abort the duplicates.

## Restricted hosted runtime

On **15 October 2026**, hosted Core `5e4c18b` was switched to the separate
`veyndo_runtime_login` after a database backup and explicit hosting authorization.
The live infrastructure response confirms `strictRuntime: true` and
`runtimeCredentialSeparated: true`; PostgreSQL reports the Core connections under
that login. The forced-RLS preflight covered all 129 then-existing tenant tables.

The Core-only secret group supplies `DATABASE_RUNTIME_URL`, `DATABASE_LISTENER_URL`,
`DB_RLS_REQUIRED=true`, `BOOTSTRAP_MODE=serve` and `ALLOW_BOOTSTRAP_AUTH=false`.
Its `DATABASE_URL` also refers to the restricted login. The migration-owner addon
URI is absent from Core; separate setup/migration resources retain owner access.
The login has no superuser, replication, database/role creation, RLS bypass,
migration-owner membership, core ownership or core `TRUNCATE` authority. Managed
app table ownership stays with the limited app-schema group. Connector and private
Experience database users were not changed.

For the same transition on another host:

1. Back up the database and inventory all inherited variables/files, including
   non-database secrets. Preserve `PLATFORM_SECRET_KEY` exactly: a replacement
   cannot decrypt existing provider credentials.
2. Use the managed database administrator to create the limited group/login and
   grant database/schema access. Table/sequence grants and the database authority
   come from `veyndo --provision` on the actual table owner's connection
   ([provisioning](deployment.md#provision-roles-and-database-authority)); the
   administrator and the table owner may be different principals.
   Non-superuser `CREATEROLE` administrators cannot change every restricted role
   attribute; create safe defaults and audit the resulting flags rather than
   requesting superuser access. [PostgreSQL role administration](https://www.postgresql.org/docs/17/sql-alterrole.html).
3. Keep the login disabled until its rights are checked. Store its password only in
   the secret manager, URL-encode connection strings and use `psql`'s `\password`
   command instead of putting cleartext passwords in SQL/history. Keep the database
   private; never grant runtime membership in its owner role.
4. Check own/foreign/unknown scope through the restricted connection. Attach the
   complete Core configuration and detach its owner-secret group. Remove temporary
   diagnostic jobs from the new secrets. Retain separate owner migrations on later
   releases: each migration grants exactly the tables it adds to the runtime group,
   the connector login and the configured tenant login, rather than blanket default
   privileges on future tables.
5. Roll the Core and verify its actual infrastructure response/database identity.
   Test personal sign-in, provider/settings reads, shop provisioning, browsing,
   simulated checkout, Admin projections and native Flow completion.

The live follow-up completed a synthetic shop checkout for EUR 43.90, reduced the
selected variant stock from 30 to 29, emptied the cart, exposed the order/customer
in Studio and completed the default order Flow. Anonymous merchant/operator API
reads were denied. Public MCP shopper discovery remained available; a private
merchant-orders call returned `isError=true` without order data. These targeted
checks do not certify every route, paid provider, load, restore or failover.

## Growing into database islands

Start with one island and measure per-shop query latency, database CPU/IO, connection pressure, working-set size and queue lag. Add a second island when sustained load justifies it. Do not create one database per trial shop. Use a small control database directory `shop_id -> island_id, epoch, state` and keep identity/membership/control audit outside island data. The current Core targets one database with separate migration/runtime credentials; an island directory/router and automated relocation controller are design work, not implemented functionality.

Each island contains an independently sized Managed PostgreSQL and a bounded Core connection pool. Stateless HTTP replicas and durable workers can scale separately. Total pools must stay below the database's connection budget; add a verified pooler before aggressive HTTP autoscaling. An island controller admits shops based on observed capacity and promotes large shops to dedicated islands. Budget limits, minimum residency and hysteresis prevent oscillating migrations. Scaling the current $45 test budget above one Core replica requires revising the budget.

### Concrete initial relocation protocol

1. Provision the target island at the same schema version; run migrations once and verify readiness. Create a transfer record with source/target/tenant/epoch and an idempotency key. Only one transfer per tenant may run.
2. Fence **all** source writes for that tenant at the database/transaction layer, including checkout, payments, webhooks, imports and every worker; drain admitted operations. New mutating requests receive a retryable maintenance response. Durably buffer inbound provider events in the control plane. An application-only host redirect is insufficient fencing.
3. Export a consistent PostgreSQL snapshot of the tenant plus its scoped shared app models/records/indexes/references, binary assets, source vectors, jobs/outbox/receipts and settings. Maintain a schema-derived tenant-table manifest and foreign-key closure; fail on an unclassified tenant-bearing table. Preserve stable UUIDs. Global `bigserial` IDs and their references must use a collision-safe mapping or an allocated target ID range; resetting a sequence alone does not prevent collisions.
4. Restore into a staging transaction with target writes fenced. Verify per-table row counts, content digests, foreign keys, order/invoice totals, stock, permissions, pending jobs and receipt identities. Identity/control records are references to the central directory, not copied account ownership. Explicitly move payment/account settings and encrypted app credentials using the same configured encryption authority or re-encryption; do not print secrets in exports/logs.
5. Keep the same tenant ID and embedding model. Shared Qdrant points remain usable because index identity is independent of the PostgreSQL island; rehydrate from the target. If the index is also moved, rebuild from persisted PostgreSQL embeddings and verify queued synchronization without paying for new embeddings.
6. Atomically compare-and-swap the directory from `(source, old epoch)` to `(target, new epoch)`. Target writes require the new epoch and source writes stay fenced. Invalidate router caches; require workers to re-resolve ownership before commit. Resume target traffic and replay buffered events through preserved idempotency receipts.
7. Observe actual checkout/order/worker results. Keep the source snapshot fenced for a retention window. Rollback before target writes is simple; after target writes it requires a reverse synchronized transfer. Never reopen a stale source as writable. Retire it only after backup/restore and transfer acceptance.

For a first real relocation, a short per-shop write pause is the smallest reliable approach. A later online copy adds snapshot + WAL change capture, catch-up and the same fenced cutover. CDC alone does not implement multi-writer conflict resolution or move the complete tenant: shared app records, projections, assets, jobs and current identities must follow the same ownership fence.

## Importing an existing shop

Keep this separate from island relocation. Importing products, customers and content
from another platform (Shopware 6, Shopify, WooCommerce, PrestaShop, Magento or CSV) is
the job of the [Migration Assistant](agentic-migration.md): guided source inspection,
reviewed private intake, current-target comparison and resumable plans. Import into a
new unpublished shop and compare catalogue, cart totals and permissions with the
source before switching a domain. Raw passwords and active payment tokens are not
portable. Final delta import, source freeze and automated domain switch are not
implemented.

## AI execution

Qdrant searches; it does not generate embeddings or run language models. Existing model adapters call operator-configured Ollama or external OpenAI/Anthropic endpoints. The current embedding contract is an Ollama-compatible `/api/embed` endpoint returning 1024 finite dimensions. No model/GPU is hosted in the $40.80 infrastructure estimate, and live model credentials have not been verified by the synthetic transport tests.

Run embeddings and batch enrichment as durable background jobs with tenant quotas, bounded concurrency, cancellation and retry limits. Pin model identity; model changes create a separate collection and trigger controlled reindexing. Merchant AI uses canonical data + approved source documents, prepares changes and executes only through existing authorization/approval transactions. Keep private app evidence outside public retrieval. Start with external inference usage billing; introduce a separate GPU inference service only after measured usage justifies its persistent cost. Do not put an unbounded inference server inside the small Core replica.

## Platform provider key storage

Keep `PLATFORM_SECRET_KEY` (64 random hexadecimal characters) in the private
runtime secret group, never in build arguments or repository files. Share the
same key with every HTTP/worker replica that resolves central AI settings and
retain a separate protected backup. The key encrypts provider credentials saved
by operators; it grants no HTTP access. Set `INFERENCE_ALLOW_LOOPBACK=false` on
public hosting. See [the operator guide](platform.md) for inheritance, reversible
shop lifecycle and real infrastructure metrics.
