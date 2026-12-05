# Operations and performance

The operator console (`/#platform`) has four operations views beside the shop directory.
Shop dossiers have controls for plans, quotas, cache, throttling and the event quarantine.
Merchants get **Shop health** and the **Import centre** in Studio. Every number comes from an
existing measurement. Where a source is missing, the view says so; it never shows an estimate.
This page explains what each view measures, and where that measurement ends.

Screenshots: actual local build, isolated synthetic shops created by the browser
journeys, German interface (the journeys run in `de-DE`).

## Who may see what

| Surface | Requests | Access |
| --- | --- | --- |
| Platform, Performance, Capacity, Quality, Activity | `GET /api/platform/operations`, `…/metrics`, `…/infrastructure`, `…/statements`, `…/backlogs`, `…/capacity`, `…/quality`, `…/audit` | Personal platform operator only; anonymous 401, shop owners 403 |
| Shop controls | `PUT /api/platform/shops/{id}/rate-limits`, `PUT …/quotas`, `POST …/cache/purge`, `POST /api/platform/outbox/{shop}/replay` | Operator; every write needs a reason and the typed shop ID, and is recorded in the audit trail |
| Shop health | `GET /api/merchant/health?hours=24\|168` | The shop's own members with `overview.read`; another shop's member and an API key without the right get 403 |
| Import centre | `/api/merchant/catalog-imports…` | `catalog.read` to see, `catalog.write` to upload, validate, publish or cancel |

## Platform overview

![Platform overview with every live shop, its size and status light](assets/operations-20261204/operator-overview.png)

`GET /api/platform/operations?hours=&sort=&light=&limit=` lists every live shop with products,
categories, orders, measured calls, server error share (5xx) and mean/max server time for the
window (1 hour to 30 days, default 24 hours). Sorting happens on the server (`products`,
`categories`, `orders`, `calls`, `errors`, `latency`). Unknown sorts, windows and lights return
400.

The **status light** is an indicator, not percentile evidence:

| Light | Rule (shared with Shop health) |
| --- | --- |
| idle | fewer than 20 calls in the window: the sample says nothing yet |
| healthy | 5xx share at most 0.1 % and mean server time at most 120 ms |
| degraded | 5xx share above 0.1 % or mean above 120 ms |
| breach | 5xx share above 1 % or mean above 250 ms |

Per shop, Core stores only call counts, failures, and the sum and maximum of server time per
channel and hour (`channel_metrics_hourly`), so the light uses the mean. The latency thresholds
come from the storefront read objectives in `fixtures/load/slos.json` (p95 40–120 ms, strictest
p99 250 ms). A mean above them shows that many requests missed the objective. It does not prove
that p95 itself was exceeded.

## Performance

![Route percentiles, slow shops, cache and queues](assets/operations-20261204/operator-route-table.png)

- **Routes**: p50/p95/p99 per route template from the process histogram (`/api/platform/metrics`).
  The values cover this process since its start, not the whole fleet.
- **Slowest shops**: per-shop mean and maximum from the overview; no per-shop percentiles exist.
- **Cache**: hit rate of the public response cache of this process (`/api/platform/infrastructure`).
- **Database**: pool use and the connection budget, replica lag where a replica is configured.
- **Queues**: age of the oldest due item per outbox lane, flow runs and import rows not yet
  published (`/api/platform/backlogs`; counts stop at a cap).
- **Statements**: the slowest normalized SQL statements from `pg_stat_statements`, without
  parameter values. If the extension is not installed or not collecting, the view says which
  part is missing ([enabling it](observability.md#enabling-pg_stat_statements-and-the-slow-query-log)).

## Capacity

![Instances, database size and requests per day](assets/operations-20261204/operator-capacity-stats.png)

`GET /api/platform/capacity?days=` shows live process leases and replicas, database size, and
daily persisted requests. The first HTTP replica samples database size and replica count once
per UTC hour (`platform_capacity_samples`); growth is the difference between those samples.

- **Autoscaling**: Core cannot see the hosting platform's autoscaler, so `autoscaling.reported`
  is `false`. The view shows the observed range of replicas instead.
- **Cost per million requests**: shown only when the deployment states its monthly cost in
  `PLATFORM_MONTHLY_COST` (for example `840.00 EUR`). The cost is stated, not measured. The
  request count includes tests and merchant reads.

## Quality

![Deployed commit, nightly runs and releases](assets/operations-20261204/operator-quality-deployed.png)

The deployed commit is this process's build. Nightly runs, journey runs and releases with their
production smoke result come from GitHub Actions. They appear only when the deployment sets
`QUALITY_GITHUB_REPO` (`owner/name`), plus `QUALITY_GITHUB_TOKEN` with `actions:read` for a
private repository. Each process caches the results for five minutes. Without the variables the
view shows "not configured". The browser journeys never run against production; the deployed
mode is read-mostly ([testing guide](testing.md#browser-journeys)).

## Shop controls

![Plans, quotas, cache purge, throttling and quarantine in the shop dossier](assets/operations-20261204/operator-shop-controls.png)

Every control takes effect through the existing owner: rate limits in `tenant_rate_limits`,
quotas in `tenant_resource_limits`, cache invalidation through the R2 purge notice, and events
through the outbox. Each write asks for a reason and the shop ID typed again. It writes an audit
entry with the actor, which the **Activity** view lists (filters by action and shop, pages by
ID).

![Confirmation with reason and typed shop ID](assets/operations-20261204/operator-purge-confirm.png)

- **Plan and overrides**: the plan plus per-surface overrides (store, admin, MCP) with an
  optional expiry. The expiry must lie in the future and at most 90 days ahead. Once it has
  passed, the plan applies again and the saved overrides stay visible as expired. The revision
  guards against concurrent edits.
- **Throttle**: an override at a share of the plan with an expiry, for example 25 % for two
  hours during an incident. **Pause** stays in the shop lifecycle ([operator console](platform.md#shop-lifecycle-and-dossier)).
- **Quotas**: daily AI requests and the import row limit per shop (default 2,000,000 rows).
  The import centre reads this limit; an upload beyond it is refused with 413.
- **Cache purge**: the whole shop, one sales channel, a resource kind (`lists`, `details`,
  `navigation`, `apps`) or one product. The notice reaches every HTTP replica's public response
  cache. A shared CDN in front of Core keeps its copy until the public `Cache-Control` lets it
  go (2 s for priced reads, 30 s for content). Core has no CDN purge call.
- **Quarantine**: the shop's quarantined events with their error, single replay, or replay of up
  to 200 at once (`more` says whether more are waiting).

![Activity log of operator actions](assets/operations-20261204/operator-protocol.png)

## Merchant shop health

![Shop health in Studio with requests, limits and warnings](assets/operations-20261204/merchant-shop-health.png)

Studio → **Shop health** shows the merchant's own shop for the last 24 hours or 7 days:

- the status light with the same rule as the operator overview, and its thresholds;
- requests today and this month, 5xx share, mean server time and refused (throttled) requests;
- hourly requests and, per channel, requests, failures and mean/max server time;
- the effective rate limits per surface, with the override expiry when the operator set one;
- AI requests of the UTC day against the daily quota, active and failed imports with the row
  limit, and pending, retrying and quarantined background events;
- warnings: AI quota at 80 % and 100 %, refused requests, objectives missed, quarantined events
  and failed imports.

The numbers are the HTTP calls the shop received, tests and Studio reads included, timed to the
response headers. They are not visitors or browser page timings.

## Import centre

See [catalogue imports](catalog-imports.md#import-centre).

## Category tree at 50,000 categories

See [product management](product-management.md#category-tree-at-scale).

## Verification

- `scripts/operations_console.py` covers access rules, the measured views and what they report
  for missing sources, purge validation and its audit entry, expiring overrides (expiry forced
  through SQL), the import row limit, shop-wide replay, audit paging and access to shop health.
- `scripts/category_tree_scale.py` checks the server side of the tree budget.
- Browser journeys `operator-operations`, `merchant-shop-health`, `import-centre` and
  `category-tree-drag` (`JOURNEY_ONLY=…`; `JOURNEY_CAPTURE=<dir>` saves these screenshots).
- Unit tests: `platform-operations`, `merchant-operations`, `category-tree-scale`.

Not built in this release: scheduled imports and exports (export jobs belong to their own
module), bulk edit as a job and saved catalogue views, per-shop percentiles, and a CDN purge.
