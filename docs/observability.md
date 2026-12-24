# Observability: route metrics, rejection logs and slow queries

This page is for operators of a Veyndo deployment. It describes what the Core
measures about its own HTTP traffic, what it writes to the log when a request is
rejected, and how to read slow PostgreSQL statements. None of these signals
contain customer data, request bodies, query strings or object IDs.

## Route metrics

Every Core process counts its HTTP responses per **method and router template**
(for example `GET /api/products/{id}`, never `/api/products/8f3…`). Requests that
match no template (static assets, hosted frontends, unknown paths) share the
template `<unmatched>`. For each template the process keeps:

| Field | Meaning |
| --- | --- |
| `count`, `status` | Responses, split into `1xx` … `5xx`. |
| `buckets`, `latency` | Histogram of the time until response headers, with bounds `bucketsMs` (1 ms … 30 s, plus one bucket for slower). `p50Ms`, `p95Ms` and `p99Ms` are interpolated inside the bucket and never exceed `maxMs`. |
| `responseBytes` | Response body bytes actually written, after compression. |
| `dbTransactions` | Scoped database transactions begun inside the request task (every direct query opens one). Statements inside an explicit transaction and work handed to background tasks are not counted, so this is a lower bound of SQL work, not a statement count. |

The counters live in memory (atomic counters behind a read lock; no database write
per request) and start at zero when the process starts. Each replica has its own
numbers: the JSON field `instance` names the replica that answered. Templates are
capped at 2048 per process; any excess is counted as `<overflow>`, not dropped.

**Reading them.** `GET /api/platform/metrics` requires a personal platform-operator
session, like the rest of `/api/platform/` (anonymous callers get 401, shop members
403). It returns JSON by default; `?format=prometheus` returns the Prometheus text
format (`veyndo_http_requests_total`, `veyndo_http_request_duration_seconds`,
`veyndo_http_response_bytes_total`, `veyndo_http_db_transactions_total`,
`veyndo_http_rejection_lines_suppressed_total`).

```bash
curl -s -H "Authorization: Bearer $OPERATOR_SESSION" https://<core>/api/platform/metrics | jq '.routes[:10]'
```

The same response carries a `database` object with this process's pool usage
(`primary`, and `replica` when `DATABASE_READ_URL` is set: lag, admission, marked
reads served by the replica and primary fallbacks by reason). Prometheus adds
`veyndo_db_pool_connections`, `veyndo_db_replica_lag_milliseconds`,
`veyndo_db_replica_admitting` and `veyndo_db_marked_reads_total`; see
[read-side scaling](read-side-scaling.md#metrics).

The same endpoint also reports, per process, the SQL pools (`pools`: acquire-wait
histogram, timeouts, waiting callers and sampled saturation), the fleet connection budget
(`connectionBudget`), the rate limiter (`rateLimits`), the live HTTP replica count and
whether the replica is draining. In Prometheus text these are
`veyndo_db_pool_acquire_seconds`, `veyndo_db_pool_timeouts_total`,
`veyndo_db_pool_waiting`, `veyndo_db_pool_in_use`, `veyndo_db_pool_saturated_samples_total`,
`veyndo_rate_limit_requests_total{surface,outcome}` and `veyndo_http_replicas`. What they
mean and which values call for action is in [capacity](capacity.md#pool-wait-and-saturation-metrics).

The per-shop channel counters in the operator console (`/api/platform/infrastructure`,
shop dossier) are a separate, persisted aggregate.

The response also counts the work of the gateway for [personal agents](personal-agents.md):
checked signatures, key directories, account links, tokens and purchases of this process.

## Rejection logs (4xx)

A client error (status 400–499) that passes the shop middleware writes one line to
standard error:

```text
http_rejection trace=3f… tenant=acme method=PUT route=/api/company status=400 kind=validation_error pointer=/address/city detail="Structured address requires city and country" suppressed=0
```

- `trace` is the request's `x-request-id` response header, so a merchant's report can be matched to the line.
- `kind` and `pointer` are the structured error fields the API already returns (`validation_error`, `permission_denied`, …; `request_rejected` for framework rejections such as malformed JSON).
- `detail` is the error message after redaction: quoted segments become `"…"`, anything containing `@` and tokens longer than 48 characters become `<redacted>`, tokens with four or more digits become `<number>`, control characters are removed and the text is cut at 240 characters. The same rules apply to the pointer. The unit tests in `components/core/src/observability/diagnostics.rs` and the `platform` suite assert that a submitted e-mail address never reaches the log.
- **Rate limit:** at most 120 lines per process per minute and 20 per route template. Suppressed lines are counted in `suppressed=` on the next line and in `veyndo_http_rejection_lines_suppressed_total`.

Server errors (5xx) write an `http_response tenant=… channel=… route=… status=…` line. Errors returned inside an MCP tool result (HTTP 200 with `isError`) are not
HTTP rejections and are not logged here.

## Background event backlog (outbox)

`GET /api/platform/outbox` (personal platform-operator session, like the route metrics) reads
the database, not the answering process, so every replica returns the same fleet-wide view:

- `lanes`: per subscriber lane (`cognition`, `apps`, `flows`, `audit`) the undelivered events it
  has not acknowledged (`pending`, counted up to 100,000), the age of its oldest one
  (`oldestPendingSeconds`), failed events waiting for their backoff (`retrying`) and events it
  quarantined after its eighth attempt (`quarantined`).
- `held`: events held for an explicit dispatch retry.
- `quarantined`: the newest 50 quarantined events of all shops (`?limit=` up to 200) with shop,
  event ID, kind, lane, attempts and times — never the payload.

`?format=prometheus` returns the same counts as gauges: `veyndo_outbox_pending_events`,
`veyndo_outbox_oldest_pending_seconds`, `veyndo_outbox_retrying_events`,
`veyndo_outbox_quarantined_events` (each with a `subscriber` label) and
`veyndo_outbox_held_events`. Alert on the oldest pending age, not the count: a lane that stops
shows a growing age while the count may stay small.

Replay is explicit. An operator replays one event with
`POST /api/platform/outbox/{shop}/{eventId}/replay`; the action is recorded in the platform
audit trail as `outbox.replayed`. A merchant sees the own shop's quarantined events with
`GET /api/runtime/outbox/quarantine` (`settings.read`) and replays one with
`POST /api/runtime/outbox/{eventId}/retry` (`settings.write`). Delivered or retired events
cannot be replayed; a replay retries only the quarantined lanes, so other lanes never project
an event twice.

`?shop=` limits the quarantine list to one shop. `POST /api/platform/outbox/{shop}/replay` with a
reason and the typed shop ID replays up to 200 of the shop's quarantined events at once
(`outbox.replayed_shop` in the audit trail; `more` says whether more are waiting).
`GET /api/platform/backlogs` reports the age of the oldest due item per lane, flow run, app
delivery and unpublished import row. The operator console's views are described in
[operations and performance](operations-console.md).

## Work that has become due

The same Prometheus output reports what the worker does by itself: `veyndo_due_work_pending`,
`veyndo_due_work_oldest_seconds` and `veyndo_due_work_failing`, each with a `step` label for billing periods and late
obligations. `GET /api/platform/backlogs` returns the same counts in `due`, and a merchant sees those of the own shop in
`GET /api/merchant/health` and on the health page in Studio. Alert on the oldest age: it grows when no worker runs the
step or when the step keeps failing. See
[billing periods and late obligations](modular-business-models.md#billing-periods-and-late-obligations).

## Fraud and risk

`GET /api/platform/risk` (personal platform-operator session) returns the fleet-wide risk
counts from the database: decisions of the last 24 hours, open reviews and the oldest one,
payments the risk gate still holds without a decision, decisions with a failed source and
risk jobs by state; `?format=prometheus` returns the `veyndo_risk_*` gauges. A failed risk
source writes `risk_source_failed tenant=… source=… detail="…"` to standard error. Thresholds
and actions are in [fraud and risk](risk.md#monitoring).

## Product feeds

`GET /api/platform/feeds` (personal platform-operator session) reports product feed syndication
across all shops: feeds per shopping surface, enabled, rebuilding, failing and retrying feeds,
failed runs in the last 24 hours, the age of the oldest push publication and the queue of product
changes not yet applied. `?format=prometheus` exposes the same values as `veyndo_feeds_*` and
`veyndo_feed_changes_*` gauges. No shop IDs, items or credentials are listed. See
[product feeds](product-feeds.md#monitoring-and-limits).

## Slow queries

`deploy/sql/slow-queries.sql` is a read-only report (it runs in a `READ ONLY`
transaction and rolls back). It prints the relevant settings and the top 20
statements **of the commerce database** by total and by mean execution time.
`pg_stat_statements` stores normalized statements (`$1`, `$2`), so no parameter
values appear; transaction-control and `SET` statements are excluded.

```bash
python3 scripts/slow_queries.py --container veyndo-postgres-1   # local
python3 scripts/slow_queries.py --northflank-cmd               # prints the CMD override
```

On Northflank, paste the printed command as the per-run CMD override of the job
`postgres-check` (image `postgres:17`, linked addon URI) and read the job log.

The operator console reads the same extension live: `GET /api/platform/statements?order=total|mean&limit=`
returns the slowest normalized statements, never parameter values. `collecting` and
`availability` say whether the extension is installed and collecting in the commerce
database; the view reports what is missing instead of showing an empty list.

### Enabling pg_stat_statements and the slow-query log

`pg_stat_statements` only collects when it is in `shared_preload_libraries`, which
needs a server configuration change and a restart. That is a property of the
PostgreSQL server, not of the Veyndo schema, so there is **no migration** for it:
a migration cannot preload a library, and the release must not fail on a managed
server that does not allow the extension. The report says which part is missing
(`available`, `preloaded`, `installed`).

1. Run the report once (above) and note `shared_preload_libraries` and whether the extension is available.
2. Add `pg_stat_statements` to `shared_preload_libraries` through the database provider (on Northflank: the addon's PostgreSQL configuration or support, if the addon does not expose it) and restart the addon in a quiet window.
3. As the database owner, once per database: `CREATE EXTENSION IF NOT EXISTS pg_stat_statements;`
4. Slow-query log: `ALTER DATABASE commerce SET log_min_duration_statement = '500ms';` as a role allowed to set it (it is a superuser setting; on managed servers use the provider's parameter setting instead). New connections log every statement above the threshold with its duration. Those duration lines include the bound parameter values of prepared statements (customer data) unless `log_parameter_max_length = 0`; set it together with the threshold, and do not enable the threshold where that is impossible: `pg_stat_statements` alone is enough to find slow statements.
5. Run the report again; `statistics_since` shows when collection started.

Viewing other roles' statement text needs superuser or membership in
`pg_read_all_stats`; without it the text shows `<insufficient privilege>`.

Related: [read performance](read-performance.md), [scalability](scalability.md),
[benchmarks](benchmarks.md), [deployment](deployment.md).
