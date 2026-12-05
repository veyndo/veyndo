# Operations and performance screenshots

Captured **4 December 2026** in headless Chromium (1280 × 720 viewport). They come from the
local debug build of this branch with an isolated, freshly migrated database. The browser
journeys `operator-operations`, `merchant-shop-health`, `import-centre` and `category-tree-drag`
took them at named checkpoints (`JOURNEY_CAPTURE=<dir>`, see
[`browser_journeys.mjs`](../../../scripts/testing/browser_journeys.mjs)).

The shops, accounts, products and categories are synthetic and were created by the journey
setup. The interface is German because the journeys run in `de-DE`. Request counts, latencies
and status lights are the local server's own measurements during the run, not production
figures. Quality shows "not configured" because `QUALITY_GITHUB_REPO` was not set.

| File | Shows |
| --- | --- |
| `operator-overview.png` | Platform overview: shops by size, status light summary |
| `operator-route-table.png` | Performance: route percentiles, slow shops, cache, queues |
| `operator-capacity-stats.png` | Capacity: processes, database size, requests per day |
| `operator-quality-deployed.png` | Quality: the local build carries no commit ("unknown"); CI source not configured |
| `operator-shop-controls.png` | Shop dossier controls: plan, quotas, purge, throttle, quarantine |
| `operator-purge-confirm.png` | Confirmation with reason and typed shop ID |
| `operator-protocol.png` | Activity log with the recorded purge |
| `merchant-shop-health.png` | Studio shop health |
| `import-centre-prepared.png` | Import centre with a prepared import and its rejected row |
| `category-tree-moved.png` | Category tree after a drag and drop move |
