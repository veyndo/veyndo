# Benchmarks you can reproduce

The [published benchmark page](https://veyndo.github.io/veyndo/benchmarks.html)
contains the current bounded million-product workloads and the earlier full-catalog
baseline comparison. Raw JSON includes every measured latency, errors, source and
binary metadata. These are local synthetic HTTP/PostgreSQL measurements, not
production capacity or an LLM speed claim. The browser clips are separate feature demonstrations.

The [read-context optimization](read-performance.md) has its own matched
debug-build comparison and raw report. It does not replace this release-build
million-product measurement; its six-product improvement percentages have not
been demonstrated at that scale.

<a id="r1-load-harness-open-model-runs-against-slos"></a>

## Load harness: open-model runs against SLOs

`veyndo-load` ([crates/load](../crates/load/src/main.rs)) is a separate Rust client that offers
load at a **fixed arrival rate**. Each stream schedules its arrivals in advance and
never waits for a response, so a slower server cannot reduce the offered load: it
shows up as latency, timeouts or errors. Arrivals beyond `--max-in-flight` are
dropped and reported (`generatorSaturated`), which invalidates the run instead of
hiding queueing. The binary has no workspace dependency and is never linked into
the server; it runs locally or as the Northflank job `staging-load`.

Everything is a file under [`fixtures/load`](../fixtures/load/slos.json):

| File | Contents |
| --- | --- |
| `scenarios/*.json` | What one arrival does: `browse` (product list, category page, detail), `search` (substring search in ID order, half with a category filter), `facets` (`search-facets`: search with facet counts; `category-facets`: a category page with facets sorted by price; both read the [listing projection](storefront-listing.md)), `navigation` (mostly `GET /store-api/navigation?parentId=<dataset category>`, the bounded subtree read the navigation SLO applies to, and sometimes the parameterless root navigation as `navigation-root`), `cart` (create, add, change quantity), `checkout` (create, add, place order with the simulated payment and an `Idempotency-Key`), `merchant` (product and order lists and the dashboard overview), `import` (replays `/api/merchant/imports` bodies), `hot-sku` (one buyer racing for the hot SKU). |
| `profiles/*.json` | Rates over time: `normal` (300 reads/s, 5 orders/s, cart edits, merchant lists, parallel import), `campaign` (reads ramp 300 → 3,000/s and orders 5 → 50/s within 2 minutes), `hot-sku` (500 buyers for 100 units within 2 s, with background browsing), `disruption` (normal load plus hooks), `soak` (normal for 4 h), `smoke` (local check), `client-limits` (eight buyers from eight addresses, see [several source addresses](#several-source-addresses)), `listing` (browse, search and faceted reads for 2 minutes), `merchant-reads` (merchant lists and dashboard for 1 minute) and `production-reads`. |
| `datasets/*.json` | The shop a run targets, named by the [dataset generator](benchmark-datasets.md) (`M`, `L`, `XL`): tenant, product id pattern or sample, categories, search terms, hot SKU and the *name* of the environment variable holding the merchant token. `builtin-demo` describes the local Nord Atelier demo and is refused for any non-local target. |
| `slos.json` | Origin p95/p99 targets per endpoint: list 50/100 ms, detail 60/120, search and search with facets 120/250, navigation 40/80, cart change 60/120, order placement 150/300, merchant lists 120/250, merchant overview 150/300. |

`veyndo-load check` validates all of them (also a unit test). A scenario whose
dataset lacks something (no categories, no merchant token, no import bodies) is
listed under `skipped` in the result instead of failing silently.

### Run locally

Build fresh, start a server on a disposable database with the default demo seed,
then run a profile. `--scale` multiplies every rate and `--duration` shortens it:

```sh
cargo build --workspace --bins
MERCHANT_TOKEN=<the server's local bootstrap token> target/debug/veyndo-load run \
  --base-url http://127.0.0.1:8787 --profile smoke --dataset builtin-demo \
  --out target/load/smoke.json
target/debug/veyndo-load run --base-url http://127.0.0.1:8787 --profile hot-sku \
  --dataset builtin-demo --scale 0.2 --out target/load/hot-sku.json
```

Measure SLOs only with a release server (`cargo build --release --bin veyndo`); a
debug server exceeds most targets. Loopback targets and the documentation addresses of
RFC 5737 (`203.0.113.0/24` and two more, which no Internet host has) are `local`;
anything else must be declared with `--environment`.

### Result and comparison

The result (`schema: veyndo-load-result/1`) records p50/p95/p99/max/mean per
endpoint, errors by class (`http-409`, `rate-limited` for a token bucket and
`overloaded` for concurrency admission, `timeout`, `connect`, `invalid-response`, …)
with the server's first explanation of each, offered, issued and achieved rates per
stream, the start lag of the scheduler, the server `commit` and `version` from
`/health`, the `datasetId`, hook timings and a correctness section. Correctness always checks
that every confirmed order id is unique; the hot-SKU profile resets the hot SKU to
its dataset stock through the merchant editor and then requires
`ordersPlaced == stockBefore − stockAfter`, no oversell and a sold-out SKU when
enough buyers competed. A run in which fewer buyers reached the race than units
existed is `conclusive: false` and fails the comparison.

```sh
target/debug/veyndo-load compare target/load/current.json --baseline target/load/baseline.json
```

prints the SLO table with the baseline p95 next to each endpoint and exits **1**
on an SLO breach, a p95/p99 regression above `--threshold` (default 15 % and more
than 2 ms), an error rate above `--max-error-rate` (default 1 %; hot-SKU refusals
excluded), a failed or inconclusive correctness check, or a saturated generator.
Endpoints with fewer than `--min-samples` (20) are shown but not judged. `run
--baseline … --strict` does the same at the end of a run.

### Several source addresses

One generator process is one buyer address: it cannot show what the
[per-client limit](capacity.md#rate-limits-per-shop-and-client) does, and that limit
caps what it can offer. `run --client 3/8 --start-at <unix seconds>` therefore drives
the third of eight equal shares of a profile. All clients start at the same instant,
each with its own `--seed` and from its own address, and their results are joined:

```sh
veyndo-load compare client-1.json … client-8.json --limited-clients 3 \
  --host-file host.json --out merged.json
```

The merged result keeps two things apart:

- **the server's capacity**: percentiles and errors over the raw samples of all
  clients, without the requests a token bucket refused;
- **each client's limit** (`clients`): address, seed, requests, admitted requests,
  refusals by its own and by the shop's limit, and the limit the server announced.

It refuses results that are not one run: another server, profile, start or number of
clients, a missing client, or two clients with one seed or one address. It fails when a
client is limited that `--limited-clients` does not name, when a named one is not, when
a limited client got more or fewer requests through than burst plus refill (5 %
tolerance), and when the shop's plan refused anything. Order ids are compared across all
clients, and the hot-SKU check adds up the sales of all clients.

[`scripts/load_network.py`](../scripts/load_network.py) sets this up on one machine with
Docker. It starts the production composition
([`deploy/compose.yaml`](../deploy/compose.yaml) with
[`compose.load.yaml`](../deploy/compose.load.yaml), restricted database login included) on
a small network of its own, adds eight client containers built from
[`deploy/Dockerfile.load`](../deploy/Dockerfile.load) with fixed addresses, and removes
everything at the end:

```sh
python3 scripts/load_network.py --server-image veyndo:<tag> --load-image veyndo-load:<tag>
```

| Run | What has to hold |
| --- | --- |
| `hot-sku` | 500 buyers from eight addresses get exactly the 100 units, within the SLOs |
| `client-limits` | One buyer reads twelve times as much as planned and reaches only its own limit; the other seven are never refused |
| `same-order` | All clients confirm one cart at the same instant, with one idempotency key and with eight: one order, one unit |

After each run PostgreSQL has to hold exactly the orders the clients were told about, and
the stock those orders leave. The subnet defaults to `203.0.113.0/26`: Docker's automatic
address pools are finite, and behind a private address a buyer has no client identity.
Without the image options both images are built; a Docker VM with 8 GB was not enough for
that next to other containers, 24 GB were. The results are in `artifacts/load-network/`,
with CPU, memory and network of the machine and the share of the run in which the Docker
host waited for its disk or a processor (`dockerHost`). Latencies of a host that waited
say nothing about the server.

Every result file states `"acceptance": {"twoHosts": false, …}` and the command ends with the
same sentence: the server, PostgreSQL and all clients share one machine, so a run here is no
acceptance for two hosts, whatever its numbers.

The server runs with production defaults; `--server-env NAME=VALUE` changes one and is
recorded in the result. With the defaults, the concurrency admission of one shop refuses most
buyers of the hot SKU before they compete
([finding 1](capacity.md#findings)), and a race that fewer buyers reached than units exist
fails as inconclusive. To judge stock and orders alone, let more buyers in:

```sh
python3 scripts/load_network.py --correctness-only --server-env TENANT_CONCURRENCY=256 \
  CHECKOUT_CONCURRENCY=256 HTTP_CONCURRENCY=512 DB_POOL_MAX=48
```

`--correctness-only` shows latencies and error rates without judging them; stock, orders
and limits still decide. CI does not run this: it needs a release server image. The
merge, its refusals and the database verdicts are unit-tested daily.

### Disruption hooks

Profiles name hooks (`worker-restart`, `cold-cache`, `db-failover`, `slow-app`)
and an offset. The command comes from `VEYNDO_LOAD_HOOK_<NAME>` in the job
environment, for example `VEYNDO_LOAD_HOOK_WORKER_RESTART`, so files never hold
environment-specific commands. Unset hooks are recorded as skipped; executed hooks
record their start, duration and exit code next to the latency samples.

### Run on staging

The staging template ([`deploy/northflank/staging.template.json`](../deploy/northflank/staging.template.json))
defines the manual job `staging-load`: built from `main` with
[`deploy/Dockerfile.load`](../deploy/Dockerfile.load) (no Python, no server code),
`nf-compute-200`, beside but separate from `staging-core`, reaching it over the
private network as `http://staging-core:8787`. Per run, set the command, for
example

```sh
run --base-url http://staging-core:8787 --environment staging --profile campaign \
  --dataset M --print-json --out /tmp/result.json
```

and `VEYNDO_LOAD_MERCHANT_TOKEN` (the token of the dataset's merchant user) as a
run variable. The result is the `RESULT_JSON` line in the job log; save it and
compare it locally. Staging hosts must contain `staging`.

### Production guard

A production target needs `--environment production` **and** `--allow-production`,
and is then limited to anonymous storefront reads (`production-reads`), at most
5 arrivals/s and 300 s, without hooks or correctness writes. Hosts of the live
shop (`veyndo.ai`, `vendune`) are never accepted as staging, and the built-in demo
dataset only runs locally.

### First local runs (30 November 2026)

Debug build of `784ce70` on a laptop, PostgreSQL 17 in Docker, the built-in demo
dataset. These check the harness, not the platform's speed.

| Run | Result |
| --- | --- |
| `smoke`, 20 s, 36 arrivals/s | 34.5 arrivals/s issued and achieved, no errors; product list p95 27.7 ms, search 29.1 ms, order placement 106.0 ms; cart add/change p95 ~260 ms and navigation/detail p99 above their SLOs |
| `hot-sku`, scale 0.2 (500 buyers at 50/s) | 100 orders for 100 units, stock 100 → 0, 37 stock refusals (409), no duplicate ids; 243 cart creations refused with `rate-limited` (shop concurrency admission of the debug server) |
| `hot-sku`, full rate (250 buyers/s) | consistent but inconclusive: 73 % of cart creations refused with `rate-limited`, only 40 units sold |

## Mixed shop traffic and worker restart

On 10 November 2026, a local debug build of Core ran with PostgreSQL, a separate
app worker and the independent Connector built from its own repository. The
isolated shop had 200,000 synthetic products. It served 240 catalog requests,
48 simulated checkout confirmations and 16 assistant requests in parallel.
The model fixture waited 80 ms per call. All mail went to a loopback SMTP sink.

| Operation | Samples | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| Catalog page | 240 | 9.94 ms | 15.21 ms | 16.30 ms |
| Checkout confirmation | 48 | 30.31 ms | 43.73 ms | 49.42 ms |
| Assistant reply | 16 | 323.70 ms | 346.42 ms | 356.55 ms |

Core accepted the first order while the worker was stopped. After restarting
the worker, the test matched one invoice and one delivered mail to each order.
Replaying each purchase returned the same order ID and stock decremented once.
The timings include test-side request overhead and the initial worker pause
coordination for checkout. Cart preparation, import, real model and payment
provider latency, and Northflank capacity are outside this measurement.

Build `target/debug/veyndo` and the independent Connector binary first. Use a
local PostgreSQL container with disposable credentials and a user that can
create temporary databases. Set `DATABASE_URL`, `DB_CONTAINER` if using a
non-default container, and `CONNECTORS_BINARY` to the absolute Connector binary
path. The test writes `mixed-commerce-load.json` in `TEST_ARTIFACT_DIR` when set.

```sh
VEYNDO_MIXED_LOAD=1 python3 scripts/email_tests.py \
  Contracts.test_independent_connector_and_worker_complete_native_checkout
```

### Run the same load through independent Checkout

A repeat using [pinned Core, Checkout and Connector builds](evidence/composed-release-rehearsal-2026-11-10.md#compare-the-two-purchase-routes-under-load)
measured checkout p95 at 55.63 ms on the native route and 2051.50 ms on
the independent route. Eight independent purchases retried after admission
refusal. Both runs verified 48 orders and their matching invoices and mails.

The [isolated Northflank comparison](evidence/composed-release-rehearsal-2026-11-10.md#hosted-paired-load)
used the running Linux executables and the same 48 purchases per route.
Checkout p95 was 430.84 ms native and 3195.01 ms independent, with 27
retries across 11 independent purchases. The test co-located the services
and PostgreSQL inside a private job.

The later [separate service comparison on Northflank](evidence/composed-release-rehearsal-2026-11-10.md#compare-the-checkout-routes-across-separate-services)
measured confirmation p95 at 589.72 ms native and 3,109.45 ms independent,
with 17 retries across 12 independent purchases. Each route ran 48 purchases
and 240 catalogue requests against 200,000 synthetic products. All 96
orders retained one stock movement, one invoice and one SMTP acceptance
per order. The in-project client measured the simulated confirmation path.

Set `CHECKOUT_TEST_BINARY` to the absolute path of the independent Checkout
binary in addition to the configuration above.

```sh
DEMO_CATALOG=legacy-furniture VEYNDO_MIXED_LOAD=1 python3 scripts/email_tests.py \
  Contracts.test_independent_checkout_and_connector_recover_order
```

Two sequential local debug runs used separate disposable shop databases, the
same 200,000 product fixture and the same load. Each prepared 48 carts, then
used twelve concurrent purchase clients, four catalog readers and one
assistant client. The separate Checkout run reused one signed-in test buyer
across 48 carts and sessions. Its client retried a confirmation only on an
explicit retryable HTTP 429 with a bounded `Retry-After`, using the original
session and reviewed order. The assistant client submitted a fresh question
if Core rejected its previous sources as stale.

| Measurement | Native Core checkout | Independent Checkout |
| --- | ---: | ---: |
| Checkout confirmation p50 | 40.83 ms | 37.65 ms |
| Checkout confirmation p95 | 51.77 ms | 10,046.54 ms |
| Purchases needing retry | 0 of 48 | 8 of 48 |
| Total confirmation retries | 0 | 12 |
| Catalog p95, 240 reads | 17.68 ms | 13.53 ms |
| Assistant p95, 16 replies | 354.69 ms | 645.88 ms |
| Assistant source refreshes | 0 | 2 |
| Worker restart to final SMTP receipt | 1.97 s | 10.30 s |

Both runs committed 48 distinct orders, recovered the same IDs on replay and
decremented stock once per cart. Each order had one invoice and one SMTP
delivery. The independent route admits four relays per shop to reserve room
for callbacks into Core. Its p95 includes the five-second waits prescribed by
the server. The time to the final mail includes orders that completed after
the worker restarted. These are local observations with simulated payments,
a model fixture and a local SMTP recipient. Hosted capacity uses a separate
test.

### Shorter wait after a refused Checkout request

Core returns `Retry-After: 1` when local or cluster admission refuses an
independent Checkout request before it reaches the Checkout service. The four
relay slots per shop still reserve Core capacity for callbacks. A lost or
uncertain confirmation still follows the original receipt recovery path.

Repeating the local debug test with the same workload brought confirmation
p95 from **10,046.54 ms to 2,040.01 ms**. Median confirmation was **39.31 ms**.
Eight orders still needed a retry, twelve in total. Each of the 48 purchases
again had one order, one stock decrement, one invoice and one SMTP delivery.

### Absorb a short burst before refusing a relay request

The next local comparison used the same 200,000-product fixture, twelve
concurrent purchase clients, 240 catalog reads, sixteen assistant requests
and an app worker restart. Both runs used debug builds, PostgreSQL 17,
simulated payments and a loopback SMTP recipient. Only Core relay admission
changed between the two runs.

| Checkout confirmation | Before | With bounded waiting and lease handoff |
| --- | ---: | ---: |
| p50 | 41.62 ms | 107.22 ms |
| p95 | 2,047.84 ms | 129.65 ms |
| p99 | 2,056.12 ms | 140.28 ms |
| Orders requiring a retry | 8 of 48 | 0 of 48 |
| Total retries | 12 | 0 |

Both runs kept one order, stock decrement, invoice and mail per purchase.
The median rose as requests waited briefly at Core. The longer waits caused
by client retries disappeared in this run. Core still caps running relays and
returns the same pre-dispatch refusal when local or cluster capacity runs out.
The native route on the updated Core completed its own 48-order run at a
47.28 ms p95 with zero retries. The recovery, worker restart, capture and
refund fixtures passed on that same Core build.
[Relay limits and recovery contract](checkout-component.md#route-a-test-shop-through-private-checkout).

The [matched Northflank comparison](evidence/composed-release-rehearsal-2026-11-10.md#hosted-relay-admission-comparison)
used the running Linux executables. Independent confirmation p95 fell from
4,078.00 ms to 1,717.01 ms. Retries fell from 30 to 9. These are measurements
from a single isolated job with simulated payments and loopback SMTP.

### Compare confirmation admission waits

A local comparison added a fixed 180 ms delay before forwarding each
confirmation to Checkout. Each arm used the same Core binary, a disposable
database, 200,000 products, 48 purchases, 240 catalogue reads and 16
assistant fixture calls. Up to 12 purchases and four catalogue reads ran
concurrently. The only setting varied was `CHECKOUT_RELAY_CONFIRM_WAIT_MS`.

| Confirmation wait | p50 | p95 | p99 | Expired local waits | Client retries |
| --- | ---: | ---: | ---: | ---: | ---: |
| 300 ms | 437.79 ms | 1795.04 ms | 1843.67 ms | 8 | 8 |
| 1000 ms | 635.87 ms | 677.35 ms | 691.62 ms | 0 | 0 |

Neither arm exhausted the local queue or cluster quota. Each produced one
order, stock decrement, invoice and loopback SMTP acceptance per purchase.
The longer wait let more requests finish on the first try and reduced tail
latency. The median in this run increased. Without the injected delay,
both settings completed with zero retries and p95 close to 123 ms.

The [matched Northflank comparison](evidence/composed-release-rehearsal-2026-11-10.md#compare-confirmation-waits-across-separate-services)
reproduced the local timeouts without injected delay. Confirmation p95 fell
from 2.99 s to 1.07 s. The median increased by 382 ms, local timeouts fell
from 16 to zero and two requests retried after cluster quota refusals.

## Isolate the database

Use a separate checkout and database. The fixture command deletes products and
translations **only in two newly registered synthetic benchmark shops**. It refuses
the default development container/port. Never point it at a production database.

Requirements: Rust stable 1.96+, Docker, Python 3.10+, Node 22+ for the storefront.
The benchmark itself uses only Python's standard library and Docker's PostgreSQL
client. No model download or payment-provider account is needed.

```sh
export DB_PASSWORD='choose-a-local-benchmark-password'
export MERCHANT_TOKEN='choose-a-local-benchmark-merchant-token'
DB_PORT=15490 docker compose -p rust-commerce-performance up -d --build --wait postgres
export DATABASE_URL="postgres://commerce:${DB_PASSWORD}@127.0.0.1:15490/commerce"
export BIND_ADDR=127.0.0.1:8791
export PUBLIC_RESPONSE_CACHE=false
cargo build --release --locked
BOOTSTRAP_MODE=migrate target/release/veyndo
BOOTSTRAP_MODE=serve PROCESS_ROLE=http target/release/veyndo
```

Keep that server running. In another terminal, in the same checkout:

```sh
python3 scripts/benchmark.py --prepare rust-commerce-performance-postgres-1 \
  --large-products 1000000
python3 scripts/benchmark.py --requests 2000 --rounds 1 --concurrency 16 \
  --arrival-rate 500 --output .run/benchmark.json
```

The fixture file contains credentials and stays in ignored `.run/`, mode 0600.
The report contains no credentials. Keep fixtures identical for a before/after
comparison; do not run `--prepare` again between builds. Stop the old server before
starting the next binary at the same address. Do not build, record video or run
other load tests during the accepted comparison runs.

Commit the source before building and measuring. The report records its revision,
binary hash and script hash. Do not use a partial diff to describe new/untracked
modules. Keep the same dataset and commercial behavior for a before/after test.

Start the independent outbox worker in another terminal with the same private
database environment before measuring:

```sh
BOOTSTRAP_MODE=serve PROCESS_ROLE=memory-worker target/release/veyndo
```

The accepted million-product measurement uses these two independent processes.
The worker consumes real committed events during the checkout workload. Diagnostic
counter writes remain enabled. The measured binary had no response cache. The server has a
[public response cache](public-response-cache.md) that is on by default; the setup above
switches it off, so that every read still reaches PostgreSQL.

## What is timed and checked

- Physical fixture: 6 and 1,000,000 root products in separate synthetic shops;
  each root has a German translation. This is not one million simulated URLs.
- Default 50-product cursor pages (the small shop returns 6); product detail;
  localized exact-SKU and common-term substring search; a validated 20-line cart;
  fresh durable order placement. Every endpoint includes actual HTTP and DB work.
- Fixed arrivals of 100 and 500 requests/second, 16 load-generator workers.
  The 100/s run uses 1,000 requests per read and 500 checkouts; the 500/s run uses
  2,000 per read and 1,000 checkouts. These offered rates are not maximum capacity.
  Latency starts at the scheduled arrival, including client queue time. Admission
  is capped at 64 pending client jobs; a client rejection is an error.
- One validated warm-up request per worker per workload, excluded from timing.
  At 100/s, each read lasts about 10 seconds and checkout 5 seconds; at 500/s,
  each read lasts about 4 seconds and checkout 2 seconds. These are bounded probes,
  not a soak or saturation test.
- Every response validates shape, translation, prices or cart totals. Checkouts
  use fresh carts and idempotency keys. Every returned order ID, including 16
  checkout warm-ups in each run, is verified directly in PostgreSQL.
- Timing includes new local HTTP connections, full response reads and JSON
  validation. Python threads share the host with the application and Docker.
- Raw samples retain successful per-request latencies and all failures. Percentiles
  use nearest rank. A failed warm-up aborts the run; errors are not successes.
- Release build, host hardware, Docker resources, PostgreSQL version/durability
  settings, source revision and hashes are recorded. No LLM or external payment
  provider is contacted. Payment is explicitly simulated.

The earlier 1,000-product comparison remains in `benchmark-before.json` and
`benchmark-after.json`. It measured full catalog responses, closed-loop traffic
and median results over three rounds. The current API returns bounded pages;
**do not treat its smaller response as a like-for-like full-catalog speedup**.
The old raw reports and failure diagnostics remain published rather than being
replaced by the new contract. That original test used body-free catalog POSTs;
the new test sends JSON criteria and validates the complete body handling.

The physical SQL-generated fixture does not measure a production bulk-import API,
variant-heavy catalogs, embeddings, AI retrieval or relevance on a real assortment.
A separate 120-variant fixture, multilingual searches and concurrent cart edits
are checked by `scripts/scalability.py` in CI against real PostgreSQL.

## Observed limits and fixes

The first 100/s million-product run exposed an OR/subquery that scanned the entire
shop for a 20-line cart. Client admission rejected 634 scheduled requests; successful
cart reads had p95 645.256 ms. The final direct indexed SKU/parent lookup reached
100/s with p95 14.693 ms and no errors on the same workload. Both raw runs are
published. Search also needed JIT disabled for application sessions and custom
plans for common/rare terms; repeated mixed queries were checked before measuring.

The final two runs contain 19,500 measured requests with no errors and 1,532 unique
persisted orders including 32 warm-ups. The higher offered rate achieved roughly
497–499 requests/s depending on workload; it is not a saturation finding.

## Limits and cleanup

The current report covers one powerful Apple M3 Ultra workstation, PostgreSQL 17
in Docker, warm caches and these bounded fixtures. It does not measure production
operations, WAN latency, cold database/machine starts, a many-shop fleet, real-money payments or LLM generation. Repeat it on your deployment
hardware and realistic workloads before making a capacity promise.

Stop only the benchmark server you started, then stop the isolated database:

```sh
docker compose -p rust-commerce-performance down
```

The volume is retained for inspection. Remove it only when its synthetic data is
no longer needed.
