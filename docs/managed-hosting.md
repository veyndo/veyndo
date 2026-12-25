# Managed PostgreSQL, private Qdrant and shop relocation

## Current implementation and test boundary

The Core installs on ordinary PostgreSQL 17 with the standard extensions `pgcrypto` and `pg_trgm`. Relationships are tenant-scoped SQL tables, so commerce and relationship updates share one PostgreSQL transaction. Qdrant v1.16.3 is a private, rebuildable search service. PostgreSQL stores source content, model identity, digest and vectors; a durable queue synchronizes Qdrant and removes deleted points. Query results are filtered by tenant/model and hydrated through current PostgreSQL rows. A failed search/index service retains queued changes and lexical search remains available. This is eventual index consistency, not an atomic cross-database transaction.

A collection is isolated by object kind and embedding model hash; points use deterministic tenant/kind/object UUIDs. A payload index identifies tenants. One SQL query hydrates the bounded product candidate set. Public document retrieval additionally checks publication status, product scope and source digest. Synthetic embeddings test these boundaries, not semantic quality.

AGE and pgvector are not needed. A database of the earlier AGE/pgvector installation is refused, not converted ([release notes](current-release.md#what-operators-must-know)).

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
`deploy/Dockerfile`) and three manual jobs for setup:

| Job | Runs |
| --- | --- |
| `staging-roles` | Database-manager step on `postgres:17` with the addon admin login: creates `veyndo_runtime`, `veyndo_runtime_login`, `veyndo_tenant_login` (NOINHERIT) and `veyndo_connectors` with their passwords, gives the migration owner `CREATE, CONNECT, TEMPORARY` on the database and `ADMIN OPTION` on `veyndo_runtime` and on the system login `veyndo_runtime_login` (authority `configure` makes the owner a member of it). Idempotent. |
| `staging-migrate` | `BOOTSTRAP_MODE=migrate` on the owner connection. |
| `staging-setup` | `veyndo --provision` with the system and tenant logins; set `PLATFORM_ADMIN_EMAIL`/`PLATFORM_ADMIN_PASSWORD` for this job only for the first operator, then remove the password. |

Run them in that order after the first build. Two more jobs belong to load tests:
`staging-dataset` [seeds a dataset shop](benchmark-datasets.md) and `staging-load`
[runs the load harness](benchmarks.md). The template has no connector service, page builder
or page verifier, so staging covers neither app deliveries nor a new generated page.

Secrets never appear in the template: the secret groups `staging-shared` and `staging-dataset`
generate the login passwords, `PLATFORM_SECRET_KEY` and `FACT_SIGNING_SEED` with
`fn.randomSecret`. Northflank evaluates the function once inside a group, keeps the value on later
runs and counts its length in characters; Core needs exactly 64 hexadecimal characters for the last
two. Do not generate them in `argumentOverrides`: Northflank does not evaluate the function there.
The owner URI and admin login are linked only into the restricted group `staging-owner`
(the setup jobs and `staging-dataset`), never into Core. Core composes its connection URLs from these values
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

Start with one island and measure per-shop query latency, database CPU/IO, connection pressure, working-set size and queue lag. Add a second island when sustained load justifies it. Do not create one database per trial shop. Use a small control database directory `shop_id -> island_id, epoch, state` and keep identity/membership/control audit outside island data. The current Core targets one database with separate migration/runtime credentials; an island directory/router and a controller that moves shops by itself are design work. A person can [move a shop](#moving-a-running-shop-to-another-installation).

Each island contains an independently sized Managed PostgreSQL and a bounded Core connection pool. Stateless HTTP replicas and durable workers can scale separately. Total pools must stay below the database's connection budget; add a verified pooler before aggressive HTTP autoscaling. An island controller admits shops based on observed capacity and promotes large shops to dedicated islands. Budget limits, minimum residency and hysteresis prevent oscillating migrations. Scaling the current $45 test budget above one Core replica requires revising the budget.

## Moving a running shop to another installation

A shop leaves one installation and goes on at another with everything it owes: open payments, deposits, partner payouts,
usage that is not billed yet, booked times and the history behind them. The two installations need no connection to each
other, and each keeps its own `PLATFORM_SECRET_KEY`. People carry one file and four short texts between them: the key of
the target, the fingerprint of the file and two codes.

Three people act: the **owner** of the shop, the **operator** of the target, and the operator of the source, who has
nothing to do. The owner uses *Settings → Move the shop* in Studio or `veyndo move …`; the operator of the target uses
*Moving shops* in the [operator console](platform.md#moving-shops) or the same commands ([command line](cli.md#move-a-shop)).

| Step | Who | What |
| --- | --- | --- |
| 1 | Operator of the target | Reads the key of the installation (*Moving shops* or `veyndo move key`) and gives it to the owner. |
| 2 | Owner, source | Starts the move with that key and a code of the second factor. The shop freezes and is packed. |
| 3 | Owner, source | Loads the archive and reads its fingerprint. Both go to the operator of the target, the fingerprint on another way than the file. |
| 4 | Operator of the target | Takes the archive in and names the owner's account there. The target checks everything and shows an **arrival code**. The shop stays closed. |
| 5 | Owner, source | Enters the arrival code. From here the source is locked for good and shows an **opening code**. |
| 6 | Operator of the target | Opens the shop with the opening code. |
| 7 | Owner, target | Works through the list of what stayed behind, then points the address and the webhooks to the target. |

![Settings page on which the owner starts to move the shop to another installation](assets/screens/shop-move-start.jpg)

*Step 2: the key of the target, the days the locked copy stays, and a code of the second factor. **Freeze and pack** starts the move.*

Until step 5 the owner can take the move back. The shop then opens again at the source, exactly as it was. The two codes
replace a connection between the installations: the target cannot open before the source has let go, and the source does
not let go before the target holds the shop.

![The packed shop with the fingerprint of its archive and the field for the arrival code](assets/screens/shop-move-ready.jpg)

*Steps 3 and 5 at the source: load the archive, read its fingerprint, and hand the shop over with the arrival code. **Take the move back** opens the shop here again.*

### Freezing

The status of the shop is the switch. `leaving` starts no new work and waits for what workers hold; `moving` refuses every
write in the database itself, whoever sends it. A trigger on each table of the shop checks the status, and the freeze waits
until every transaction that began earlier has ended, so a write either got its answer and is in the archive, or it was
refused. Writing requests get `503` with `Retry-After`; reading goes on.

### What moves and what stays

[`move-tables.json`](../move-tables.json) puts every table of the database into one of three classes, with a reason:
it **moves**, it **stays** (queues, leases, sessions, caches and what is encrypted with a key of the installation), or it
is **global**. `scripts/structure.py` fails for a table without a class. At run time an unknown table stops the start of a
move and an arrival by name.

IDs and numbers stay as they are, because agreements, invoices and providers refer to them. An ID or number the target
already knows stops the arrival by name. Only counters that all shops of an installation share get new values, such as the
number of an event; `outbox.first_id` keeps the first one, so a receiver recognises an event that is delivered again.

These stay with the installation or with a provider. The target lists each one under *What stayed behind* and marks it
when it is there again:

- **Provider accounts and saved payment methods.** The account stays with the payment provider and is connected again.
  Until then the target sends nothing to that provider: a payment without an outcome waits, a due subscription charges
  nobody and no payment is given up. A subscription goes on with the saved method when the same account is connected.
- **Secrets of apps and connectors, webhook secrets, integration keys and OAuth clients.** They are encrypted with the
  key of the source or give access to it.
- **People.** The owner gets an account at the target; everybody else is invited again. A mandate somebody held at the
  source is given to their new account.
- **Generated pages.** Their source moves. The target builds them, and each page goes live after its browser check there.
- **Addresses, test environments, saved views and the arrangement of Studio.**
- **Offers to other shops.** What the shop took over from others stays with it; what it offered is offered again at the target.

![List of what stayed behind after a shop has moved to a new installation](assets/screens/shop-move-left-behind.jpg)

*Step 7 at the target: an integration key and a person are still to do.*

### What the target checks before it opens

![Page on which the operator takes a shop in from another installation](assets/screens/operator-moving-shops.jpg)

*Steps 1, 4 and 6 at the target: the key of the installation, the form for the archive, and an arrived shop with its arrival code, its counted balances and obligations, and the field for the opening code.*

The arrival is one database transaction. It ends with the shop closed, or with nothing of the shop at all and a message
that names the place:

1. every piece of the file, so one changed byte names the piece and its position;
2. every row against a running hash, so a changed, missing or moved row names the table and the row;
3. the same release: the first migration that only one side has is named;
4. every table read back out of the target, with its row count and digest;
5. balances, open obligations, holds, bookings, payouts, payments without a result and unbilled usage, item by item
   against the statement of the source;
6. the history of the kernel, which has to rebuild every one of its rows;
7. the fingerprint the owner read at the source. It also stops an archive that somebody wrote anew and that agrees with itself.

Sending the same archive again changes nothing. `scripts/compare_moved_books.py` compares the two databases with plain
SQL and without any code of Veyndo, between step 4 and step 6:

```bash
BOOKS_SOURCE=postgres://… BOOKS_TARGET=postgres://… python3 scripts/compare_moved_books.py SHOP
```

### What was begun goes on once

Payment requests move with their request keys and the references of the provider. A payment whose outcome nobody knows is
**asked for** at the target and never sent again. If its buyer agreed to a subscription, the captured payment starts it from
[the plan of the order](subscriptions.md#the-plan-the-buyer-agreed-to-holds). A payout whose answer was lost is announced again
under the same key, so the receiver recognises it. A due payout, an open usage period and a rental that is still out go on at the
target. The source refuses all of it from the moment it is frozen.

### Switch the address and the webhooks

Do this after step 6 and in this order:

1. Connect the provider at the target and enter the webhook address of the target at the provider.
2. Point the domain of the shop to the target. Shoppers and agents now reach the target.
3. Remove the old webhook endpoint at the provider once its queue is empty.

A webhook that still reaches the source is refused with `503`, which makes a provider send it again. Do not switch the
endpoint before the shop has arrived: a service that does not know a payment ignores its messages, and the provider then
considers them delivered. A message that is lost all the same does no harm to a payment, because the target asks
the provider for every open one. When the time of the locked copy is over the source no longer knows the shop, so finish
the switch before that.

### The locked copy

The source keeps the shop readable and locked for the days chosen in step 2 (30 without a choice, at most 365). It is
there for questions, not for a return: a shop that has let go never opens again at the source. Afterwards the source
deletes every row of the shop and its test environments, the search vectors and, with
[media in object storage](read-side-scaling.md#3-media-from-object-storage), every object under the prefixes of the shop,
then counts again. The record of the move keeps the number of rows each table held, the number of objects, the time, and
that none is left. The same record is in the journal of the operator (`shop.move_deleted`). Backups of the source and old
versions in a bucket with versioning are outside of this record; they end with the retention the operator has set for them.

### The archive

`veyndo-shop-move/1` can be read without Veyndo; `scripts/testing/move_archive.py` does it in Python.

- The first line is JSON in the clear: `format`, `shop`, `move`, `targetKey`, `ephemeralKey`.
- Then come pieces: four bytes with the length, whose top bit marks the last piece, and up to 1 MiB of text sealed with
  AES-256-GCM. The nonce is the number of the piece (8 bytes), three zero bytes and one byte that is 1 for the last piece.
  The associated data is the SHA-256 of the first line.
- The key comes from X25519 between a key made for this archive and the key of the target, through HKDF-SHA256 with both
  public keys as salt and `veyndo-shop-move/1` as info. The target derives its secret key from `PLATFORM_SECRET_KEY`, so
  an archive cannot be opened after that key was replaced.
- The text has one line for the manifest (`M`), and for each table its name (`T`), its rows in a stable order (`R`, with the
  running hash, the renumbered columns and the row as JSON) and its row count with the last hash (`E`).

### Limits

- Both installations run the same release while the shop moves.
- The shop takes no order between step 2 and step 6. The time depends on its size and on the people; the archive is
  made and checked row by row, so measure a large shop with a copy first.
- Accounts a payment platform opened for the shop under its own contract (such as Express accounts) belong to that
  platform. The merchant opens an account with the platform of the target, and saved methods move only if the provider
  transfers them.
- The transaction numbers in the change history of a row are those of the source.
- `python3 scripts/verify_integration.py --only shop_move shop_move_screens` proves the way with two installations, a
  synthetic provider and changed archives, over the command line and in the browser. It does not replace a move between two
  real hosts by somebody who did not build this.

### Islands of one operator

Several databases of one operator can use the same way: a shop moves from one island to the other. A directory that
routes an address to its island, and a controller that decides when to move, do not exist yet. A move without a pause
would need a snapshot with change capture and the same handover at the end.

## Importing an existing shop

This is another task than [moving a shop](#moving-a-running-shop-to-another-installation) between two installations. Importing products, customers and content
from another platform (Shopware 6, Shopify, WooCommerce, PrestaShop, Magento or CSV) is
the job of the [Migration Assistant](agentic-migration.md): guided source inspection,
reviewed private intake, current-target comparison and resumable plans. Import into a
new unpublished shop and compare catalogue, cart totals and permissions with the
source before switching a domain. Raw passwords and active payment tokens are not
portable. Final delta import, source freeze and automated domain switch are not
implemented.

## AI execution

Qdrant searches; it does not generate embeddings or run language models. Existing model adapters call operator-configured Ollama or external OpenAI/Anthropic endpoints. The embedding endpoint is Ollama-compatible (`/api/embed`) or, with `EMBEDDING_PROTOCOL=openai`, OpenAI-compatible (`/embeddings`), and the dimensions follow the chosen model (1 to 8192). The infrastructure estimate above contains no model or GPU, and the synthetic transport tests do not verify live model credentials.

Run embeddings and batch enrichment as durable background jobs with tenant quotas, bounded concurrency, cancellation and retry limits. Pin model identity; model changes create a separate collection and trigger controlled reindexing. Merchant AI uses canonical data + approved source documents, prepares changes and executes only through existing authorization/approval transactions. Keep private app evidence outside public retrieval. Start with external inference usage billing; introduce a separate GPU inference service only after measured usage justifies its persistent cost. Do not put an unbounded inference server inside the small Core replica.

## Platform provider key storage

Keep `PLATFORM_SECRET_KEY` (64 random hexadecimal characters) in the private
runtime secret group, never in build arguments or repository files. Share the
same key with every HTTP/worker replica that resolves central AI settings and
retain a separate protected backup. The key encrypts provider credentials saved
by operators; it grants no HTTP access. Set `INFERENCE_ALLOW_LOOPBACK=false` on
public hosting. See [the operator guide](platform.md) for inheritance, reversible
shop lifecycle and real infrastructure metrics.
