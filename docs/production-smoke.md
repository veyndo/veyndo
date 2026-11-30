# Production smoke checks

The **Production smoke** workflow (`.github/workflows/production-smoke.yml`)
checks the live hosted installation. It runs
`scripts/testing/production_smoke.py`. Every check is **read-only**: it
creates no shop, account, cart or order and sends no message.

## When it runs

| Trigger | What happens |
| --- | --- |
| Push to `main` | Waits up to 45 minutes until `https://api.veyndo.ai/health` reports the pushed commit, then runs every check against that release. The Northflank workflow `vendune-main-release` usually needs about 15 minutes. A newer push cancels a run that is still waiting. |
| Every 30 minutes | Runs every check against whatever release is serving. |
| Run workflow | Runs every check. An optional `expect_commit` also requires `/health` to serve that commit. |

Each failed check is retried once after 60 seconds, so a rolling deploy does not
raise an alarm. A red scheduled or release run opens the issue labelled
`production-red`, or updates its description, through
`scripts/testing/nightly_alarm.py`. It adds a comment, and therefore a
notification, only when the set of failing checks changes. The next green run
closes the issue. Manual runs do not touch the issue.

## What it covers

| Check | Request | Passes when |
| --- | --- | --- |
| `health` | `GET api.veyndo.ai/health` | 200, `status` is `ok`, PostgreSQL is reachable; when a commit is expected, `commit` matches it. |
| `api-profile` | `GET api.veyndo.ai/.well-known/veyndo` | The profile lists the Store, Admin, MCP and health endpoints. |
| `store-api` | `POST /store-api/product` with an unknown `x-tenant` | A structured `not_found` error. This proves routing, shop resolution and the database path. |
| `store-api` (demo catalog) | `GET /store-api/context` and `POST /store-api/product` for the shop in the repository variable `SMOKE_DEMO_SHOP` | Both answer 200 and the catalog has at least one product. Skipped while the variable is unset. |
| `studio-login` | `GET app.veyndo.ai/` and its application script; `GET /api/auth/session` without credentials | The sign-in application loads, and the anonymous session read answers 401 or 403 rather than a server error. |
| `start` | `GET start.veyndo.ai/` and its application script | The start page and its script load. |

It does **not** sign in, place orders, run payments, call models, send email or
check apps and connectors. Those paths need data writes. They are covered by the
nightly suites against local databases, not in production. Order checks against
production need a dedicated demo shop with simulated payments, and none is
configured.

## Build commit on `/health`

`/health` reports `commit`, the non-secret Git commit of the running build, or
`null` when it is unknown. The production image takes it at compile time from the
`VEYNDO_BUILD_COMMIT` build argument (`deploy/Dockerfile`), which defaults to
Northflank's `NF_GIT_SHA`. At runtime, the server falls back to the `NF_GIT_SHA`
environment variable. Only 7 to 40 hexadecimal digits are reported.

## Run it locally

```sh
python3 scripts/testing/production_smoke.py
python3 scripts/testing/production_smoke.py --demo-shop <shop-id> --expect-commit <sha>
```
