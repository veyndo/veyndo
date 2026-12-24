# Capacity, fairness and protection for high traffic

This page is for operators who size and scale a Veyndo deployment. It covers the
database connection budget, rate limits per shop and per client, what happens when a
replica starts or stops, the Northflank autoscaling settings with their cost, and the
measured capacity of one Core vCPU. The settings it describes are environment
variables of the Core process; nothing here changes a running deployment by itself.

## Connection budget

Every Core process opens at most `DB_POOL_MAX` pooled connections plus two LISTEN
connections (outbox cache invalidation and settings eviction). With authenticated
database scope the pool is split into a system share of `clamp(DB_POOL_MAX / 3, 2, 4)`
and a tenant share of the rest, so the total stays `DB_POOL_MAX`. The whole fleet
(every HTTP replica at its autoscaling maximum and every worker) has to fit into one
budget, and the budget has to fit into the server:

```text
DB_MAX_PROCESSES × (DB_POOL_MAX + 2 [+ DB_READ_POOL_MAX when DB_READ_ON_PRIMARY=true])
    ≤ DB_CLUSTER_CONNECTION_BUDGET
    ≤ max_connections − superuser_reserved_connections − reserved_connections − DB_CONNECTION_HEADROOM
```

| Variable | Default | Meaning |
| --- | --- | --- |
| `DB_POOL_MAX` | 20 | Pooled connections of one process |
| `DB_MAX_PROCESSES` | 1 | HTTP replicas at the autoscaling maximum plus all worker processes |
| `DB_CLUSTER_CONNECTION_BUDGET` | 80 | Connections the whole Core fleet may hold; same value on every process |
| `DB_CONNECTION_HEADROOM` | 10 | Connections left free on the server for operators, migrations, setup jobs and other services |
| `DB_CONNECTION_CHECK` | `warn` | `strict` refuses to start when the budget exceeds the server allowance |
| `DB_READ_POOL_MAX` | 8 with `DATABASE_READ_URL` | Read-replica pool; counts against the primary only with `DB_READ_ON_PRIMARY=true`. A replica server has its own `DB_READ_CONNECTION_BUDGET` |

Three checks enforce it:

1. **Configuration.** The first inequality is checked when the process reads its
   configuration; an invalid combination stops the start.
2. **Server.** At startup the process reads `max_connections`,
   `superuser_reserved_connections` and `reserved_connections` and compares the
   budget with the allowance. The default logs one line
   `connection_budget_warning DB_CLUSTER_CONNECTION_BUDGET … exceeds the server allowance …`;
   `DB_CONNECTION_CHECK=strict` refuses to start. Switch to `strict` once the numbers
   below are set, so a later plan change cannot silently overbook the server.
3. **Fleet.** Each process holds a database lease of `DB_POOL_MAX + 2` slots against
   the budget, renewed every minute and valid for 310 seconds. A process that cannot
   get its lease does not start; a process whose lease expired, or that could not renew
   it for 240 seconds, stops instead of exceeding the budget. A single failed renewal
   (a saturated pool, a database hiccup) is logged as `connection_budget_renewal_retry`
   and retried, so an overload does not stop every replica at once.

The headroom must include every other client of the same PostgreSQL server: the
connector service (its pool has 16 connections), setup and migration jobs (one
connection each), operator sessions and, on the production addon, the other databases
it hosts (Experience, Storyfront, Payments, Knowledge).

**Example for production.** Two HTTP replicas that may autoscale to four, plus one
worker, with `DB_POOL_MAX=16`: `DB_MAX_PROCESSES=5`, fleet need `5 × 18 = 90`, so
`DB_CLUSTER_CONNECTION_BUDGET=90`. The server then needs
`max_connections ≥ 90 + 3 (superuser) + headroom`, with a headroom of at least
`16 (connector) + 2 (jobs) + 5 (operators) + the other databases' pools`. On a server
with `max_connections=100` this does not fit; either lower `DB_POOL_MAX` to 10
(`5 × 12 = 60`) or choose a database plan with more connections. Read the server value
with `SHOW max_connections;` in the `postgres-check` job, or from the startup warning.

### Pool wait and saturation metrics

`GET /api/platform/metrics` (operator session; `?format=prometheus` for text) reports
per process and per pool (`primary`, `system`, and `read` for a replica pool):

| Metric | Meaning | Act when |
| --- | --- | --- |
| `veyndo_db_pool_acquire_seconds` | Histogram of the time from requesting a connection to an open scoped transaction (includes the `BEGIN` round trip) | p95 above 10 ms: requests queue for connections |
| `veyndo_db_pool_timeouts_total` | Acquisitions that exceeded `DB_POOL_WAIT_MS`; the request answered 503 | Any increase under normal traffic |
| `veyndo_db_pool_waiting` | Callers currently waiting | Persistently above zero |
| `veyndo_db_pool_in_use`, `…_max_connections` | Connections in use at the last 250 ms sample, and the maximum | `in_use` near the maximum |
| `veyndo_db_pool_saturated_samples_total` / `…_samples_total` | Share of samples with every connection in use | Above 5 % over five minutes |

Saturation with low database CPU means the pool is too small for the request
concurrency; saturation with high database CPU means the database is the bottleneck and
more connections will not help. Autocommit statements in session pooling mode count in
the occupancy samples but not in the wait histogram, which times scoped transactions.

## Rate limits per shop and client

Every request to the Store API (`/store-api/…`, `/ucp/…`, the personal-agent OAuth
endpoints `/oauth/agent/…`), the Admin API (`/api/…` except `/api/auth/…` with its own
sign-in throttles and the operator control plane `/api/platform/…`) and MCP (`/mcp`,
`/onx/mcp`) passes two token buckets before it takes a concurrency slot. `/graphql` and
`/v1/…` count as the Store API or Admin API route they call.

- **the shop bucket** of that surface: requests per second (`rate`) and the burst it
  can absorb (`burst`), for all clients of the shop together;
- **the client bucket** of that surface (`clientRate`, `clientBurst`) for one client of
  the shop. The client is, in this order, the agent key, the app, the presented bearer
  credential (an integration key or a session; only an in-memory hash, never stored), the
  signed-in user, the operator, or a public client address. A private address (a load
  balancer or a proxy that is not in `TRUSTED_PROXY_IPS`) is no client identity: such
  buyers count only against the shop bucket.

A request refused by its client bucket takes no token from the shop bucket, so one
noisy integration cannot spend its shop's budget. Requests without a validated shop
(workspace lists, identity) only have a client bucket.

### Plans

A shop without a stored plan uses `RATE_LIMIT_DEFAULT_PLAN` (default `standard`).
Values are fleet-wide requests per second; burst in requests.

| Plan | Store API shop / client | Admin API shop / client | MCP shop / client |
| --- | --- | --- | --- |
| `starter` | 50 (burst 100) / 10 (40) | 10 (30) / 5 (15) | 5 (15) / 3 (10) |
| `standard` | 200 (400) / 20 (80) | 40 (120) / 20 (60) | 20 (60) / 10 (30) |
| `growth` | 1 000 (2 000) / 30 (120) | 100 (300) / 40 (120) | 50 (150) / 20 (60) |
| `enterprise` | 4 000 (8 000) / 50 (200) | 300 (900) / 100 (300) | 150 (450) / 50 (150) |

The campaign load profile (3 050 storefront requests per second on one shop) needs
`enterprise` or an override; a shop expecting a campaign gets its plan raised before it.

### Operator overrides

```http
GET /api/platform/shops/{id}/rate-limits
PUT /api/platform/shops/{id}/rate-limits
{"plan": "growth", "overrides": {"store": {"rate": 1500, "burst": 3000}}, "revision": 1}
```

`overrides` may set `rate`, `burst`, `clientRate` and `clientBurst` of `store`, `admin`
and `mcp` (each 0.1 to 100 000, burst at least the rate); unset values come from the
plan. The answer contains the plan, the overrides, the effective limits, all plans and
the new revision. A stale revision answers 409; every change is written to the
operator audit trail (`shop.rate_limits_changed`). The data lives in
`tenant_rate_limits` (core migration `0007-rate-limits`). The replica that saved the
change applies it at once, the others within 30 seconds. `overridesExpireAt` ends the
overrides at a time within the next 90 days. In the console the same settings are in the
[shop controls](operations-console.md#shop-controls).

### Headers and refusals

Every response of a limited surface carries
[RateLimit headers](https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/)
for the tighter of the two buckets:

```http
RateLimit-Limit: 400
RateLimit-Remaining: 391
RateLimit-Reset: 1
RateLimit-Policy: 400;w=2;name="shop-store"
```

A refusal is `429` with `Retry-After` (seconds until the next token) and the usual
problem body; `kind` is `rate_limited`, `retryable` is `true`, and the detail names
whether the shop or the client limit was reached:

```json
{"errors":[{"kind":"rate_limited","retryable":true,"code":"429","status":429,
  "detail":"Rate limit exceeded for this shop; retry after the indicated delay"}]}
```

### Several replicas

Buckets live in each process. A process enforces `limit / live HTTP replicas`; the
replicas register themselves in the database (lease class `http-replicas`, renewed
every 15 seconds) and read the count on each renewal, so the fleet total stays at the
plan while the load balancer spreads requests evenly. A replica that crashed counts
until its registration expires (60 seconds), which makes the limits briefly stricter,
never looser. A single replica always keeps at least one request of burst per bucket.

`RATE_LIMITS=enforce` (default) refuses, `observe` only sends the headers and counts
would-be refusals (`veyndo_rate_limit_requests_total{outcome="shop_limited"}`), `off`
disables the buckets. The integration test server runs in `observe` because its suites
replay many requests from one credential.

### Fair share of the database

Rate limits bound the request rate; the existing admission bounds concurrency: a shop
has at most `TENANT_CONCURRENCY` (default 16) requests in flight across the fleet
(database lease per request), each process at most `HTTP_CONCURRENCY` (128), and
checkout has its own `CHECKOUT_CONCURRENCY` (32). As long as
`TENANT_CONCURRENCY < DB_POOL_MAX × HTTP replicas`, one shop cannot hold every pooled
connection; the `capacity_limits` suite shows a flooding shop being refused while
another shop keeps its latency.

## Autoscaling readiness

### Health semantics

| Probe | Path | Answers |
| --- | --- | --- |
| Readiness | `GET /health` | 200 with version and commit when PostgreSQL answers; **503** while the replica drains or the database is unreachable |
| Liveness | `GET /health?probe=live` | 200 while the process runs; never touches the database, so a database outage does not restart every replica |

A replica becomes ready only after its migrations check, the database scope audit,
its connection-budget lease and its replica registration succeeded.

### Graceful shutdown

On `SIGTERM` (what Northflank sends) a replica:

1. turns readiness to 503 and keeps serving for `SHUTDOWN_DRAIN_DELAY_MS`
   (default 5 000), so the load balancer stops routing new requests to it;
2. stops accepting connections and waits up to `SHUTDOWN_TIMEOUT_SECS` (default 25)
   for in-flight requests;
3. removes its replica registration, drains the app worker, flushes channel metrics,
   releases the request leases and its connection-budget lease, and closes the pool.

The log shows `shutdown_draining delay_ms=…`, `shutdown_requests_drained` and
`shutdown_complete`. Ctrl-C (local development) skips the delay. Keep the platform's
termination grace period above delay plus timeout (30 seconds covers the defaults).
Workers (`PROCESS_ROLE=*-worker`) stop their loops, release their leases the same way
and never receive HTTP traffic.

### Separate worker role

`PROCESS_ROLE=http` serves HTTP only; background work runs in six worker roles. Every
background job belongs to exactly one of them (`src/workers/jobs.rs`), so leaving a role
out leaves its jobs undone. Run each one at least once when you separate them:

| Role | Work |
| --- | --- |
| `memory-worker` | Outbox delivery, search index, storefront listing, product feeds, order totals, billing periods and late obligations, expired reservations, compaction of completed carts, shop moves |
| `app-worker` | App deliveries, app schedules and flows |
| `payment-worker` | Payment operations and reconciliation |
| `translation-worker` | Translation jobs, catalogue imports and bulk exports, price jobs and the hourly refresh of exchange rates |
| `media-worker` | Product image jobs |
| `agent-worker` | Saved agent runs; the limits of the autopilot and of experiments |

Durable leases coordinate several workers of one role. Autoscale only the `http` service;
workers scale by queue length, not by storefront traffic, and each counts once in
`DB_MAX_PROCESSES`.

## Capacity report

Measured on 30 November 2026 with `veyndo-load` against a release build.
Read the numbers with their limits: they come from one shared development machine
(Apple M3 Ultra, load average 25–40 from other work) and a PostgreSQL container in a
Docker VM that was already at 167 % CPU when idle. **Latencies and database cost from
this machine are not SLO evidence**; the Core CPU per request is, because it is counted
in CPU seconds of the Core process and does not depend on waiting.

### Method

- Core: `target/release/veyndo`, `PROCESS_ROLE=http`, `TOKIO_WORKER_THREADS=1`
  (one worker thread ≈ one vCPU; one run with 2), `DB_POOL_MAX=20`,
  `TENANT_CONCURRENCY=16` (production default) and one run with 64, rate limits
  enforced with the `enterprise` plan, so the token buckets never refused.
- Dataset: `builtin-demo` (the bundled Nord Atelier shop, 12 products). The `M`
  dataset could not be used: the pending `orders/0006` index build was killed by the
  Docker VM's memory limit. Read cost on large catalogues is in [read performance](read-performance.md).
- Load: profiles `normal` (312 requests/s at scale 1) and `campaign` (3 050/s at scale
  1, ramp over 120 s), open model, 60 s and 150 s per step.
- Core CPU: CPU seconds of the Core process during the step (`ps`), divided by the
  HTTP requests the harness sent.

### Results

| Step | Profile | Scale | Threads | Tenant concurrency | Offered req/s | Sent req/s | Accepted req/s | Refused (429) | Core vCPU used | Core CPU ms / request | Product detail p95 ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| smoke | normal | 0.1 | 1 | 16 | 31 | 32 | 32 | 0 % | 0.12 | 3.75 | 113 |
| n015 | normal | 0.15 | 1 | 16 | 47 | 48 | 45 | 5 % | 0.10 | 2.18 | 291 |
| n025 | normal | 0.25 | 1 | 16 | 78 | 79 | 74 | 6 % | 0.19 | 2.37 | 244 |
| n050 | normal | 0.5 | 1 | 16 | 156 | 159 | 103 | 35 % | 0.25 | 1.55 | 256 |
| n100 | normal | 1.0 | 1 | 16 | 312 | 311 | 110 | 65 % | 0.28 | 0.90 | 247 |
| n100tc64 | normal | 1.0 | 1 | 64 | 312 | 303 | 104 | 66 % | 0.32 | 1.07 | 1 273 |
| c003 | campaign | 0.03 | 1 | 16 | 60 | 62 | 53 | 14 % | 0.12 | 1.90 | 277 |
| c003t2 | campaign | 0.03 | 2 | 16 | 60 | 62 | 51 | 17 % | 0.13 | 2.18 | 309 |
| c010 | campaign | 0.1 | 1 | 16 | 199 | 200 | 78 | 61 % | 0.20 | 1.02 | 316 |
| c020 | campaign | 0.2 | 1 | 16 | 397 | 391 | 44 | 89 % | 0.18 | 0.47 | 609 |
| c030 | campaign | 0.3 | 1 | 16 | 596 | 592 | 36 | 94 % | 0.21 | 0.36 | 375 |
| c030t2 | campaign | 0.3 | 2 | 16 | 596 | 596 | 93 | 84 % | 0.43 | 0.71 | 257 |

All refusals were the existing concurrency admission
(`Resource concurrency limit reached`, `Workspace concurrency limit reached across
service replicas`), none were token-bucket refusals and none were server errors.

### Findings

1. **One shop is capped at about 100 accepted requests per second, whatever the number
   of instances.** Accepted throughput plateaus at 100–110 requests/s while the Core uses
   0.2–0.3 vCPU. Every request of a shop claims a database lease through
   `claim_resource_lease`, which takes one advisory lock per shop and class, deletes
   expired rows and sums the shop's leases, then deletes its row at the end. The claims
   of one shop run one after another, so the latency grows with the load and Little's law
   (`TENANT_CONCURRENCY / latency`) caps the shop. A direct probe with 96 parallel
   product-detail requests on one shop accepted 192 of 1 500, at p50 1.24 s. Raising
   `TENANT_CONCURRENCY` to 64 did not help (more waiters on the same lock, p95 1.3 s).
   This is the first thing to change before a campaign: give each replica a local share
   of the shop's concurrency (`TENANT_CONCURRENCY / live replicas`, as the rate limits
   already do) and keep database leases for checkout relay and AI only. The cluster
   lease is a tested contract (`core_hardening`), so the change needs its own reviewed
   step. The server still claims one lease per request.
2. **A Core request costs about 2 ms of CPU** on this machine (1.9–2.4 ms in the steps
   with few refusals; refusals cost little, so the heavily refusing steps show less).
   Assuming a Northflank vCPU is about half as fast as one M3 Ultra performance core,
   plan with **4 ms of CPU per request, i.e. 250 requests/s per vCPU at full load or 150
   requests/s at the 60 % autoscaling target**. A second worker thread scaled the
   accepted throughput only where admission let more requests through.
3. **The database is the next limit, not the Core.** The steps above could not size it
   (shared, already busy container). The hot-path analysis counts about 23 scoped
   transactions for a cart change and several for each read; each starts with the scope
   `BEGIN`. Until staging is measured, plan the database at one vCPU per 1.5 Core vCPU
   (a provisional ratio, to be replaced by the staging measurement).
4. **A lost connection-budget renewal does not stop the process.** Under load a renewal can
   time out; it is retried while the 310 s lease is valid
   (see [Connection budget](#connection-budget)).

### Limits per client, measured from eight addresses

Measured on 22 December 2026 with [`scripts/load_network.py`](../scripts/load_network.py): the
release image of commit `25af7a7e` with production defaults and the restricted database
login, PostgreSQL 17.11 and eight client containers, `203.0.113.3` to `.10`, on one Docker
network of an Apple M3 Ultra. The profile `client-limits` offers 152 requests/s for 60 s:
seven clients at 8/s and one at 96/s, on the `standard` plan (20/s and a burst of 80 per client).

| | Limits enforced | `RATE_LIMITS=observe` |
| --- | --- | --- |
| Requests of the noisy client | 5 685 | 5 685 |
| admitted (80 + 20/s × 60 s = 1 280 allowed) | 1 277–1 279 in six runs | 5 685 |
| Refusals of the other seven by their own limit | 0 | 0 |
| Product detail p95 of the whole shop | 18–372 ms | 44 354 ms |
| Refused by the shop's concurrency admission | 0–34 % | 52 % |

- **The per-client limit works per address and is exact.** It is what keeps one noisy
  buyer from taking the shop's concurrency from the other seven.
- **What the server has left depends on the disk below it.** With limits enforced the same
  77 admitted requests/s met every SLO without an error in one of six runs. The other five
  exceeded 1 % refusals by the shop's admission, three of them with a p95 above 130 ms. The Docker VM
  they shared with other work waited for its disk about half the time (45–65 %, measured in a
  separate run). An otherwise empty VM waited 2 % and still refused 2.4 %. Every request writes its
  lease, so while a disk sync hangs the shop's 16 places fill up and the next request is refused.
  This is finding 1 again, now with the client limit taken out of the numbers.
- **`hot-sku` does not meet its limits at the default `TENANT_CONCURRENCY`**: of 500 buyers
  within two seconds, 55–87 % were refused at their first step. Stock and orders were
  correct in every run. With `TENANT_CONCURRENCY=256` and matching pools 421 buyers got to
  the race and exactly 100 bought.

The release image of commit `1215955a` gave the same picture on 22 December 2026, this time on a
Docker VM that waited for its disk less than 1 % of the run: `client-limits` met every SLO with
1 279 of the noisy client's 5 685 requests admitted and none of the other seven refused by their
own limit; `hot-sku` failed at the default concurrency (64 % refused at the first step, 99 units
sold) and with `TENANT_CONCURRENCY=256` sold exactly 100 units to 379 competing buyers.

These are results of one machine that also carries the clients, without network latency. They
are no acceptance for two hosts and do not size a deployment; the staging measurement below does.

### Required instances and database (extrapolated)

| Load | Requests/s | Core vCPU at 60 % | HTTP instances | Database (provisional) | Pool and connections |
| --- | --- | --- | --- | --- | --- |
| Normal day (`normal`) | 312 | 2.1 | 2 × nf-compute-100-2 (1 vCPU / 2 GB) | 2 vCPU (nf-compute-200) | `DB_POOL_MAX=12`, fleet ≤ (6 + 1) × 14 = 98 |
| Campaign (`campaign`) | 3 050 | 20 | 10 × nf-compute-200 (2 vCPU / 4 GB) | 8 vCPU (nf-compute-800-16) | `DB_POOL_MAX=8`, fleet (10 + 1) × 10 = 110 |

The campaign row assumes finding 1 is fixed and the shop has the `enterprise` plan (or a
store override of at least 3 100 requests/s); without both, one shop stays near 100
requests/s however many instances run. The Northflank default quota is 10 instances per
service, so the campaign needs the 2-vCPU plan rather than 20 single-vCPU instances.

### Recommendation (numbers only; nothing was provisioned)

- **Staging (`veyndo-staging`)**: keep one `staging-core` instance on its current plan
  between load tests. For a load test, temporarily run 2 × nf-compute-100-2 (+$0.067
  per hour for both) and measure `normal` and `campaign` with the `M` dataset using
  `veyndo-load` from the `staging-load` job; that replaces findings 2 and 3 with
  staging numbers. The template and plan stay unchanged until you decide.
- **Production (`vendune`)**: the current 2 × 1 vCPU / 2 GB covers a normal day by
  CPU (2.1 vCPU at 60 %). Turn on autoscaling with minimum 2, maximum 6 for normal
  operation; raise the maximum to 10 and switch to nf-compute-200 only for an announced
  campaign, after finding 1 is fixed. Set `DB_MAX_PROCESSES` to the maximum plus the
  worker processes and check `max_connections` before raising the maximum.

### Northflank autoscaling settings

| Setting | Value | Why |
| --- | --- | --- |
| Minimum instances | 2 | One replica can drain or restart while the other serves |
| Maximum instances | 6 (normal), 10 (campaign) | Default quota is 10 per service |
| CPU threshold | 60 % | Leaves headroom for the 15 s check interval and the start time of a new instance |
| RPS threshold | 150 per instance on nf-compute-100-2, 300 on nf-compute-200 | From 4 ms CPU per request at 60 % (finding 2); replace with the staging value |
| Memory threshold | off | Memory follows the bounded caches, not the load |
| Readiness probe | HTTP `GET /health`, every 5 s, timeout 2 s, 2 failures | Turns 503 while draining |
| Liveness probe | HTTP `GET /health?probe=live`, every 10 s, timeout 2 s, 3 failures | Never restarts replicas because of a database outage |
| Termination grace | ≥ 35 s | Drain delay 5 s + in-flight timeout 25 s + cleanup |
| Environment | `DB_MAX_PROCESSES` = maximum instances + workers; same `DB_CLUSTER_CONNECTION_BUDGET` everywhere | The budget is checked against the maximum, not the current count |

Northflank checks every 15 seconds, uses the highest instance count any metric asks
for (`ceil(current × metric / target)`) and scales down over a 5-minute window. It has
no built-in p95 latency trigger; a latency trigger needs a custom Prometheus metric, for
example `veyndo_http_request_duration_seconds` from `/api/platform/metrics`, which today
needs an operator session (there is no scrape token).

### Cost per step

Northflank list prices (30 November 2026, 720 hours per month): $0.01667 per vCPU-hour,
$0.00833 per GB-hour, disk $0.11657 per GiB-month.

| Step | Per hour | Per month |
| --- | --- | --- |
| One more nf-compute-100-2 HTTP instance (1 vCPU / 2 GB) | $0.033 | $24 |
| One more nf-compute-200 HTTP instance (2 vCPU / 4 GB) | $0.067 | $48 |
| Production normal: 2 → 6 × nf-compute-100-2 at full scale-out | +$0.133 | +$96 if it ran all month |
| Campaign: 10 × nf-compute-200 | $0.667 | $480 if it ran all month; a 48-hour campaign costs about $32 |
| Database nf-compute-200 (2 vCPU / 4 GB) | $0.067 | $48 + disk |
| Database nf-compute-800-16 (8 vCPU / 16 GB) | $0.267 | $192 + disk |
| Disk, 100 GiB | — | $11.66 |
| Staging load window: 2 × nf-compute-100-2 for 4 hours | $0.27 total | — |

Autoscaled instances are billed by the second, so a campaign maximum costs only while
the instances run. The database plan is a fixed monthly cost and cannot follow the load
automatically.

## Tests

`python3 scripts/verify_integration.py --container <pg> --only capacity_limits` starts
real Core replicas and checks:

- Store API burst, then `429 rate_limited` with `Retry-After` and `RateLimit-*`
  headers; another shop is unaffected; the bucket refills after `Retry-After`;
- Admin API limits one API key per credential while another credential of the same
  shop continues; stored overrides apply within 30 seconds; MCP has its own bucket;
- the operator API: plan and overrides with revision conflict, validation, audit and
  immediate effect;
- fairness: one shop flooding with 16 parallel clients is refused beyond its limit while
  a second shop gets only `200` answers;
- graceful shutdown under load: two replicas behind a load balancer that follows
  readiness, eight parallel clients, `SIGTERM` to one replica: no failed request, the
  stopped replica drains and releases its registration and budget lease.

Unit tests in `components/core/src/rate_limit/tests.rs` cover the bucket arithmetic,
replica shares, plans, override validation and client identities.

`python3 scripts/load_network.py` runs the per-client limits, a stock race and one cart
confirmed eight times against a release image, from eight source addresses
([several source addresses](benchmarks.md#several-source-addresses)). It is started by hand.
