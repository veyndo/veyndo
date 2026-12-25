# Run Veyndo on your own server

Veyndo comes as a Docker Compose package: the server with website and Studio, the
connector service, the page builder, PostgreSQL and Qdrant on one Linux host of yours.
[Prepare the host](#prepare-the-private-host-configuration), then
[start it and create your operator account](#start-the-backend-and-your-operator-account).
If you only want to look around, take the [first tour](first-tour.md) on your own machine.

Veyndo is a prototype. Do not run real money or real customer data on it
([status](status.md)). There is no automatic backup.

**Other ways to run it:** the frontend can also stand
[on Vercel](#deploy-the-frontend-on-vercel) in front of your server. The hosted system uses
Northflank, documented in [managed hosting](managed-hosting.md). The live checks recorded
there do not cover the Vercel setup or real payment settlement.

## Prepare the private host configuration

Use a Linux host with Docker Compose, a public DNS name pointing to it and
reachable ports 80/443. PostgreSQL/Qdrant stay on the private Compose
network. The repository does not purchase a server or reuse unrelated services.

From the repository root:

```sh
python3 scripts/prepare_host.py --domain commerce-api.YOUR-DOMAIN --admin-email YOUR-OPERATOR-EMAIL
```

This creates ignored `deploy/.env` with mode 0600, independent generated database,
instance and operator credentials and the keys the parts of the installation share.
It refuses to overwrite an existing file and
never prints secret values. A file from an earlier release lacks newer keys;
`python3 scripts/prepare_host.py --add-missing-keys` appends only those and changes
nothing else. Configure the private inference endpoint and optional
provider/app endpoints there. Transfer this private file securely to the selected
host; do not commit it or paste resolved Compose configuration into logs.

Public Compose enforces `SEED_DEMO=false`, `ALLOW_PUBLIC_SIGNUP=false` and
`ALLOW_BOOTSTRAP_AUTH=false`. It creates no known demo customer accounts.

## Start the backend and your operator account

```sh
docker compose --env-file deploy/.env -f deploy/compose.yaml up -d --build --wait
docker compose --env-file deploy/.env -f deploy/compose.yaml --profile operator-setup run --rm operator
```

This starts the shop server with its workers, the connector service, the page
builder and the page verifier. The commerce service runs with `INSTALLATION=complete`:
it refuses to start and names the setting when one of these is missing.

| Setting | Shared with | Purpose |
| --- | --- | --- |
| `PLATFORM_SECRET_KEY` | every commerce process | Encrypts app secrets, signs recovery links. 64 hexadecimal characters |
| `GLASS_QA_SIGNING_KEY` | page verifier | Signs measurements of generated pages |
| `CONNECTOR_SERVICE_URL` | | Address of the connector service; every app it hosts is offered from there |
| `CONNECTOR_GATEWAY_TOKEN` | connector service | Admits calls from commerce |
| `COMMERCE_PUBLIC_ORIGIN` | | Address under which browsers reach the installation |

Leave `INSTALLATION` unset for a partial installation, for example a development
server. A part without its setting then answers with its own error.

The image builds the real Rust binary and frontend, including the shared analytics
SDK. Rust runs as UID 10001. The one-shot operator service receives the initial
operator password; the long-running commerce service does not. After successful
setup, remove `PLATFORM_ADMIN_PASSWORD` from the private file (retain your password
in your own password manager). Sign in at `https://YOUR-BACKEND-DOMAIN/#platform`.
No instance token should be entered in the browser. Use the console to create
empty or example-catalogue shops, then invite individual merchant team members.

Caddy terminates HTTPS and proxies to the internal Rust service.
[Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https) requires a
reachable configured domain. Persistent volumes retain PostgreSQL, uploaded
binary product assets (stored in PostgreSQL), connector state and certificates.
Automatic backup/restore/failover is not implemented.

Setup applies the checksummed component baselines and forward migrations
([schema baselines](rust-services.md#schema-baselines)). `BOOTSTRAP_MODE=migrate` performs
setup or the upgrade without workers; `serve` requires every migration it ships to be
recorded. Run the migration-only job, then `veyndo --provision`, then start
`serve` replicas; forward migrations are expand/contract, so the previous release keeps
serving meanwhile ([forward migrations](rust-services.md#forward-migrations)). The job
never stands in the queue of a table for more than two seconds at a time.
`BOOTSTRAP_LOCK_SECONDS` (1 to 86400, default 900) limits the time it may lose to locks
altogether; when it is used up, the job prints one sentence that begins with `Setup stopped.`
and exits with code 1. End the session it names, or wait for it, and start the job again.
Its log names the state and age of every session it waits for if the migration owner has
`pg_read_all_stats`. Setup
refuses a database of the pre-baseline incremental release
([release notes](current-release.md#what-operators-must-know)).

## Provision roles and database authority

A fresh installation and every later release need no hand-written SQL. The database
manager (your provider console, or `deploy/sql/provision-runtime.sh` in the bundled
Compose stack) creates the logins and their passwords; the product never creates a
login or sees a password. Then run, on the migration-owner connection:

```sh
BOOTSTRAP_MODE=migrate DATABASE_URL=<migration owner> \
DB_RUNTIME_ROLE=veyndo_runtime DB_CONNECTOR_LOGIN=<connector login> \
DB_SYSTEM_LOGIN=<runtime/system login> DB_TENANT_LOGIN=<tenant login> \
  veyndo --provision
```

| Variable | Default | Meaning |
| --- | --- | --- |
| `DB_RUNTIME_ROLE` | `veyndo_runtime` | Group granted `SELECT,INSERT,UPDATE,DELETE,REFERENCES` on every non-`connector_` table, only `SELECT,INSERT,REFERENCES` on append-only tables, `SELECT` on views and `USAGE,SELECT` on every sequence; connector tables are revoked from it. Must exist. |
| `DB_CONNECTOR_LOGIN` | `veyndo_connectors` | Connector service login granted DML on `connector_` tables, `USAGE,SELECT,UPDATE` on their sequences and `SELECT` on `commerce_migrations`. An explicitly named login must exist; the default is skipped when absent. |
| `DB_SYSTEM_LOGIN`, `DB_TENANT_LOGIN` | unset | Both set: `--database-authority configure` with these logins, then `activate`. Both unset: an existing configuration is re-applied, a missing one is reported and left alone. |
| `PLATFORM_ADMIN_EMAIL`, `PLATFORM_ADMIN_PASSWORD` | unset | Both set: the first operator is bootstrapped as by `--bootstrap-operator` (also set `SEED_DEMO=false` and `ALLOW_BOOTSTRAP_AUTH=false`). |

The command is idempotent. It then verifies and prints the coverage of each role
(`granted/total` tables and sequences), the system login's reach through the runtime
group, the tenant login's scoped tables, that the tenant login cannot create temporary
objects, and the authority `status`. Any gap fails the command with the role and the
count; it prints no secrets.

Every `BOOTSTRAP_MODE=migrate` run applies the same grant part after the baselines:
the runtime group (when it exists) and the connector login (`DB_CONNECTOR_LOGIN`, or
the default when it exists) receive the current tables, and an existing authority
configuration is re-applied so the tenant login reaches tables a release adds. It
never activates a staged authority. Set `DB_RUNTIME_ROLE` and `DB_CONNECTOR_LOGIN` on
the migration job when your names differ from the defaults. Each migration also grants its
new tables in its own transaction, so the release that still serves reaches them at once.

Ollama is an operator-controlled private service. Compose does not download a
model or reserve a GPU. Optional OpenAI/Anthropic credentials stay in Rust.
The [connected-app service](connected-apps.md) starts with the installation;
configure private Google/Slack clients before a merchant connects those apps.
Storyfront remains independently deployed;
configure its admitted tenant mappings and `APP_SERVICES` as in
[Storyfront setup](storyfront.md). Creating a commerce shop does not automatically
provision those external services or enable real payment credentials.

## Deploy the frontend on Vercel

Only after the backend is reachable over valid HTTPS:

```sh
python3 scripts/hosting_check.py --origin https://YOUR-BACKEND-DOMAIN
python3 scripts/prepare_vercel.py --backend https://YOUR-BACKEND-DOMAIN
```

Create the dedicated `veyndo` Vercel project from this GitHub repository.
Select `frontend` as root, Vite, `npm run build`, and `dist`. **Enable including
source files outside the root directory**: the frontend imports files from `components/`,
`extensions/`, `fixtures/` and `sdks/headless/`. The script writes `frontend/vercel.json`,
which this repository ignores. Keep it in the deployment checkout, or configure the same
rewrites in the deployment's own configuration, before a Git-based build. Do not import a
project with placeholder rewrites and call it a working deployment.

Set `COMMERCE_PUBLIC_ORIGIN` on Rust to the HTTPS origin of the Studio browser.
MCP validates this configured origin; a proxy Host header cannot grant browser access.
For a separate Vercel Studio, use its real public origin rather than the internal Rust host.

The generated configuration sends every path the backend serves there, from the APIs, MCP and
sign-in of agents to product pages, feeds and health, and everything else to the SPA. The list comes from
the server's own routes; generate the file again after an update. Build the frontend from the
commit the backend runs: the backend writes the product pages and the checkout page, and they load the
scripts of the interface by the names of its build. The file contains
no credentials. Vercel supports [external rewrites](https://vercel.com/docs/routing/rewrites)
and [Vite deployments](https://vercel.com/docs/frameworks/frontend/vite). Private
API responses are marked non-cacheable. Authenticated/personalized results must
never be shared across tenants by CDN rules. Run the HTTPS check against the
Vercel preview too, then verify operator sign-in, creation of an isolated shop,
customer registration/address checkout and own order access before promoting it.

Use `?shop=SHOP_ID` and optionally `&channel=CHANNEL_ID` for storefronts.
`/#platform` opens the operator console; `?shop=SHOP_ID#merchant` opens a shop's
merchant studio. Staging previews use the existing private merchant session.
`SHOP_DOMAIN_SUFFIX` supports operator-configured shop subdomains with trusted
host-to-tenant binding; see [managed hosting](managed-hosting.md). Automatic
DNS/certificate provisioning for arbitrary merchant domains remains unimplemented.

## Local release checks

```sh
docker build -f deploy/Dockerfile -t veyndo:platform .
# With the existing local Compose PostgreSQL container and private DATABASE_URL:
python3 scripts/hosting_container.py
```

This creates and removes only a uniquely named synthetic test database/container,
checks the built frontend, non-root Rust process, personal operator login,
actual shop creation and closed signup/bootstrap gates. It is distinct from a
public HTTPS/Vercel deployment. `platform.py` and `platform_setup.py` are mandatory
HTTP/PostgreSQL CI tests.

Additional public deployments need their own host/domain and operator identity.
Billing your own merchants, automatic backup and restore and measured failover are not part
of the product. The [operator guide](platform.md) describes exactly what the dashboard
measures. The Northflank topology, cost model and migration boundaries are in
[managed hosting](managed-hosting.md).

## Central provider secrets and shop domains

With wildcard DNS/TLS and `SHOP_DOMAIN_SUFFIX=veyndo.ai`, new shops use
`SHOP.veyndo.ai`; `admin.veyndo.ai` is the public service directory. Set
`COMMERCE_PUBLIC_ORIGIN=https://app.veyndo.ai` for the shared merchant Studio.
Browser sessions are admitted only on that origin. A refused browser request names it
in the `x-veyndo-studio-origin` header, so the directory links both sign-ins there and
`/#platform` or a merchant sign-in opened on another host moves to it; the operator
sign-in reports such a host separately from an account without platform access.
Provision `PLATFORM_SECRET_KEY` as a persistent runtime-only 64-character random
hex key before saving provider API keys in the operator console. All replicas and
AI workers need the same key; back it up separately. Do not rotate it without
re-encrypting existing credentials. `INFERENCE_ALLOW_LOOPBACK` stays false in
public deployments. [Control-plane behavior and boundaries](platform.md).

Set `SOVEREIGN_AI=true` to admit only self-hosted models for every shop; the
operator console then shows the mode as fixed. `SOVEREIGN_MODEL_HOSTS` lists
model hosts you operate under a public name. A cluster-internal model address
such as `http://ollama:11434` comes from `OLLAMA_URL`, because the console
accepts only HTTPS endpoints. [Sovereign AI mode](sovereign-ai.md).

## Addresses of your installation

The server and the browser code contain no host name of ours that an installation
depends on. Without these settings every page stays on the address that served it.

| Setting | Default | Meaning |
| --- | --- | --- |
| `COMMERCE_PUBLIC_ORIGIN` | loopback address | Studio, sign-in and links in mails |
| `SHOP_DOMAIN_SUFFIX` | unset | Domain below which every shop gets its own host |
| `STUDIO_FRAME_ORIGINS` | your own Studio and `HOSTED_FRONTEND_ORIGIN` | Pages that may show a shop in a frame, separated by spaces |
| `EXPERIENCE_ORIGIN` | unset | A separate page designer. Without it Studio says that self-service hosting is not configured |
| `DOCUMENTATION_URL` | the handbook files in the source repository | Folder of the handbook that Studio links to |
| `IDENTITY_RECOVERY_URL` | unset | Entry of your own identity service, see [account security](account-security.md) |

`python3 scripts/distribution_inventory.py --addresses` reports every address of our
services in a shipped source. Each remaining one is listed with its reason in
[`deploy/addresses.json`](../deploy/addresses.json): links a person may open,
identifiers that programs compare and origins of build dependencies.

## Personal agents and agent signatures

Account linking for personal agents needs no external account or secret and is
off per shop until a merchant switches it on. Two optional settings:
`WEB_BOT_AUTH_DIRECTORIES` (`on` by default; `off` stops fetching agent key
directories) and `AGENT_IDENTITY_KEYS` (agent keys for every shop). See
[personal agents](personal-agents.md#for-operators).

## Optional private experience service

The generic trusted broker, one-use Studio handoff and hosted frontend mount are opt-in. Configure the exact private service issuer/origin and matching runtime-only shared keys; see [experience integration](experience-integration.md). The private service and Storyfront never belong in this public build or repository.

### Storefront product addresses

Public storefronts use `https://SHOP.veyndo.ai/`. The shared Studio deliberately remains at
`https://app.veyndo.ai/?shop=SHOP#merchant` so merchant login stays on its original domain.
Legacy product bookmarks discard stale `studio` parameters and move to the shop domain.
Product links use `/products/SKU/LOCALIZED-SLUG` (or `/products/SKU` without a slug),
with the selected content language and sales channel retained. SKU identity prevents two
same-name products from colliding; translated slugs inherit through the existing language
chain. The server admits direct HTML requests through the same tenant, active-product
and sales-channel checks as the Store API. Browser navigation and Back/Forward retain
cart state, and reloads serve the application at that URL. Older slug addresses still find
the SKU and canonicalize to the currently saved slug. The served HTML already contains the
product title and a summary with name, description, picture and price, so a crawler or a
visitor without JavaScript sees the product. The canonical tag is set in the browser.
There is no sitemap and no redirect by an old slug alone.

## Strict runtime and real transaction pooling

The production Compose template separates migration owner, commerce runtime and
connector credentials. Migrations finish before `veyndo --provision`; commerce starts
in `serve` with strict RLS, no bootstrap auth and no demo fallback.

`DB_CLUSTER_CONNECTION_BUDGET` is shared by all HTTP/worker processes. Each reserves
`DB_POOL_MAX + 2`; set `DB_MAX_PROCESSES` (HTTP replicas at their autoscaling maximum plus
workers) and the same budget on every replica. Startup compares the budget with the server's
`max_connections` minus reserved slots and `DB_CONNECTION_HEADROOM`
([formula and example](capacity.md#connection-budget)); `DB_CONNECTION_CHECK=strict` refuses
to start instead of logging `connection_budget_warning`.
Transaction pooling requires PgBouncer 1.21+, protocol prepared-statement support
and a **direct/session** `DATABASE_LISTENER_URL` under the non-owner login. Set
`DB_POOLER_MODE=transaction`; statement pooling is unsupported. [Security boundaries](security.md).

## Production image compile-time dependencies

Run `python3 scripts/testing/image_context.py` before building an image.
This CI gate reads literal Rust `include_str!`/`include_bytes!` dependencies and
checks them against the Rust stage COPY set of every image: all sources for
`deploy/Dockerfile`, and the workspace packages its binary compiles for each other
one. For the interface stage it follows the imports of every file that the build
type-checks or bundles. Its negative controls remove a COPY line and must find the
missing inputs. Tests against a full checkout alone cannot detect their absence from
a container build. The final image still contains no Python interpreter. A green
dependency check does not replace an actual image build.
