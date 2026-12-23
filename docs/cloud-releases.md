# Northflank releases and private performance tests

The product and source namespace are VEYNDO. Keep the existing Northflank resource IDs and private DNS names when moving the source repository. The Git push trigger uses [`veyndo/veyndo`](https://github.com/veyndo/veyndo) and matches `main`.

The `vendune-main-release` Northflank workflow listens to pushes to `main` only.
GitHub branch protection requires `verify`, an up-to-date branch and pull
requests; enforcement applies to administrators as well. Since 29 October,
ordinary PR/main `verify` runs short structure/governance checks. Complete tests
and coverage run daily at 02:17 UTC or on manual dispatch; a quick green check
is not a new full-suite acceptance. See [verification cadence](testing.md#daily-full-verification-and-short-per-change-checks).
The workflow queues releases, builds the exact triggering SHA, waits for a
PostgreSQL disk snapshot, deploys that exact image to `vendune-migrate`, waits
for its successful migration-only run, then deploys the same image to Core and
waits for readiness. Core's direct CD and the builder's direct CI stay disabled.
A failed backup, build or migration prevents the service deployment.

The trigger ignores a push only when all changed paths are under `docs/` or
`site/`, or are `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md` or
`deploy/composition.lock.json`. GitHub Pages still publishes documentation.
A mixed push with any runtime, build or migration change follows the full
release workflow. The lock records the accepted composition; editing it alone
does not deploy an image.

## Hosted API origin

The existing wildcard ingress serves the exact `api.veyndo.ai` host through
Core. It shares the existing shop, permissions and service connections.
Run an instance-wide API-only profile with `HTTP_PROFILE=api-only`.
[Hosted and standalone setup](hosted-component-api.md).

## Verify the hosted Lumen composition

The [composition lock](https://github.com/veyndo/veyndo/blob/main/deploy/composition.lock.json)
pins the eight running services used by the Lumen commerce pilot. It records
the owning repositories, full source commits, OCI manifest digests and exact
Northflank build or import identifiers. The contract entries link each
dependency to its integration guide. Schema entries record Git object IDs for
the migration inputs. The App Worker shares Core's database and declares
the migration boundary in its own build.

Before using this profile for a release or rollback, validate the selected
builds and compare the active deployment with the approved lock:

```sh
python3 scripts/composition_release.py
python3 scripts/composition_release.py --northflank northflank
```

The second command uses an authenticated Northflank CLI with permission to
read deployment metadata and build logs. It compares the selected and active
commits, build IDs and pushed manifests for builds managed by Northflank. For
Automation it checks the immutable import ID and the source revision tag. The
digest in the lock comes from that import's image metadata. A floating
`latest` selection, mismatched image or incomplete deployment fails the check.
The verifier also reads the current instance inventory. It requires every
configured replica to be running and checks the reported result of each
configured readiness and liveness probe. The App Worker has no configured
probe and must report its running instance. Exercise worker processing with
the separate [purchase recovery tests](evidence/composed-release-rehearsal-2026-11-10.md#run-the-recovery-checks).
The command only reads metadata. It keeps environment values, container names
and raw logs out of its output.

Checkout and Knowledge were pinned in Northflank to their already running
builds on 10 November. Pinning uses an explicit build ID. The Northflank API
accepts either a build ID or a commit selector for this operation.
[Deployment API](https://northflank.com/docs/v1/api/project/services/update-service-deployment).

When changing any component, update the lock from its selected build and
source checkout, verify storage with the existing migration and readiness
checks, and run the applicable purchase, replay and rollback tests. Use
`--source COMPONENT=CHECKOUT` to check each available source repository
and its migration inputs. Repeat it for each component, including
`app-worker` with a Core source checkout:

```sh
python3 scripts/composition_release.py \
  --source checkout=../checkout --source knowledge=../knowledge
```

The source check reads Git objects at the pinned commit, so the current
branch of that checkout can differ. A missing commit, changed schema object
or absent migration boundary fails the check. Fetch the pinned source before
running it. The lock verification confirms artifact identity. Purchase,
provider callbacks and database recovery each have their own acceptance.
[Hosted rehearsal](evidence/composed-release-rehearsal-2026-11-10.md).

### Check the shared Core and App Worker schema

The required GitHub check compares the migration files from the exact Core
and App Worker commits in the Lumen lock. The worker can lag behind Core
when its migration history is an unchanged prefix of Core's. The check
rejects rewritten or missing worker migrations, a worker ahead of Core and
a migration boundary that omits files present in the pinned source.
GitHub fetches missing source objects by exact commit.

```sh
python3 scripts/composition_release.py --shared-schema --fetch-pinned
```

Run this against a proposed lock by adding `--lock /tmp/veyndo-candidate.json`.
The check uses source history. Northflank deployment comparison, database
migrations and checkout acceptance have their own checks.

### Prepare a Core release candidate

Keep the checked-in lock as the last accepted composition. After a candidate
Core build succeeds, prepare a separate file with that build's exact commit,
build ID and pushed image digest. The command checks all eight current
deployments against the accepted lock first. It retains the other seven
artifacts, contract edges and reviewed schema inputs.

```sh
python3 scripts/composition_release.py --northflank northflank \
  --source core=. --prepare-core CANDIDATE_BUILD_ID \
  --commit FULL_SOURCE_COMMIT --output /tmp/veyndo-candidate.json
```

The same path supports every build-backed component in this profile, including
Experience, Checkout, Knowledge, Connectors, Payments and the App worker:

```sh
python3 scripts/composition_release.py --northflank northflank \
  --source experience=../experience \
  --prepare-component experience=CANDIDATE_BUILD_ID \
  --commit FULL_SOURCE_COMMIT --output /tmp/veyndo-experience-candidate.json
```

Only the selected component changes. The other seven artifacts and all
compatibility contracts are preserved. The imported Automation image keeps its
separate exact import identity; a build candidate cannot replace that protocol.
The existing `--prepare-core` command delegates to this same implementation.

The candidate source must contain the same reviewed schema objects and
migration boundary. A schema change needs a separate schema and rollout
review. Wrong source owners, unfinished builds, mismatched commits, ambiguous
manifests and drift in the active composition fail preparation. An existing
candidate file cannot be overwritten. The command only reads Northflank and
writes the new local file. It does not start a build or deployment.

After the ordinary snapshot, migration and deployment sequence, compare all
eight services against the prepared candidate:

```sh
python3 scripts/composition_release.py --lock /tmp/veyndo-candidate.json \
  --northflank northflank --source core=.
```

Once the rollout and affected purchase tests pass, promote the candidate
through a reviewed lock update. The existing Git-triggered Northflank workflow
does not invoke these two checks automatically yet. Automatic admission,
promotion and an explicit record of a failed post-migration rollout remain
deployment work. The candidate check does not claim database rollback or
atomicity across independently changing service configurations.

For Core `efe8928f`, the actual successful build `makeshift-shade-6829` was
prepared against the previous eight live artifacts before migration. The
same candidate file passed the eight-service and source/schema comparison
after rollout. The public embedded demo purchase and return also passed.
[Hosted Cart acceptance](status.md#hosted-pilot-earlier-release).

For Experience `643010e5`, `--prepare-component` checked build
`honest-holiday-8885` against the previous eight hosted artifacts and the
unchanged storage schema before rollout. Its candidate retains Core `efe8928f`
and all other peers. [Original stock refresh](status.md#hosted-pilot-earlier-release).

After a repository transfer, check the workflow trigger and the build service
separately. If the trigger still points to the previous owner, update its
repository and retain the `main` reference used by the build node. To release
a merge that happened before the repair, select its exact commit in the
workflow's **Run** dialog.

Direct CD being off does not pause this separate main-release workflow. A manual
feature-branch deployment is temporary and can be replaced by an already queued
main release. Finish the verified merge and verify the final main image before
recording the current public source. Open Studio tabs may still reference an old
content-addressed lazy chunk: the shared boundary explains that load failure and
offers explicit version reload, preserving ordinary unsaved-change checks.

`vendune-migrate` runs `/app/veyndo` with `BOOTSTRAP_MODE=migrate`, without
operator credentials or demo seeding. It inherits only the existing private
PostgreSQL URI from `vendune-runtime`. After the baselines it grants the current
tables to the runtime group and the connector login and re-applies the configured
database authority, so tables a release adds reach `veyndo_runtime`,
`DB_CONNECTOR_LOGIN` (`vendune_connectors`: set it on the job) and the tenant login
without manual SQL; a missing grant fails the job before Core is deployed. A fresh
database additionally needs one `veyndo --provision` run
([provisioning](deployment.md#provision-roles-and-database-authority)); no release
needs hand-written SQL. Migration ledger/checksums and the database
migration lock remain authoritative. The existing maintenance job now starts with
a bounded health check against its configured `QDRANT_URL` (5-second connect,
10-second request, two retries), then `exec /app/veyndo`. This follows two observed
initial network timeouts; a later retry and the unchanged native namespace/database
checks succeeded. The guard is fail-closed and uses no new endpoint, credential
or service. [20 October rollout evidence](evidence/agentic-workspace-2026-10-20.md#final-shared-renderer-rollout).
Do not edit a released migration: add a new one. Use expand/contract schema changes while the previous version is serving.
A database backup is not automatic rollback: restore is an operator decision,
and backward-incompatible changes require a staged rollout. Release backups are
additional to the daily seven-day retention schedule; manage their retention as
catalog size grows.

On 17 October the persisted daily schedule was verified as **Snapshot at 00:00 UTC, seven-day retention**. The old failing daily dump schedule was removed after explicit approval; backup history and databases were retained. The main-release workflow also uses Snapshot and waits for completion. A successful snapshot does not replace an isolated restore test.

The [29 October local recovery exercise](evidence/restore-drill-2026-10-29.md)
restored an actual custom PostgreSQL dump into a separate database, matched all
150 public tables and retained app data and orders. Simulated capture/refund,
actual local SMTP, invoice and separate cancellation completed through existing
Rust services. Separate restricted system/tenant logins and mandatory signed
scope were verified in the restored copy. This local dump drill does not replace
a future restore from the hosted disk snapshot.

The manual `vendune-benchmark` job builds `deploy/Dockerfile.benchmark`. It has
no public port or schedule. Runtime-only database linkage must never be granted
to a build. Set `BENCHMARK_ENVIRONMENT=veyndo-northflank-test` and
`BASE_URL=http://vendune-core:8787`. The bounded job creates fresh synthetic tenant
IDs and retains their fixtures for diagnosis. It never modifies another tenant.
No authentication secrets, customer sessions or connection strings are logged.

`scripts/cloud_benchmark.py` reuses the validated sampler from `benchmark.py`.
It tests 1 shop × 1,000 products, 1 × 100,000, 100 × 1,000 and 1,000 × 100.
Each case measures localized catalog pages, product details, selective and broad
keyword search, at concurrency 1/8/32, twice. Broad search is capped at 64 requests
per sample to bound expensive common-term cases; other samples default to 300.
A fixed-arrival catalog sample
includes client queue time. Cart reads and one simulated persisted checkout are
also validated. Output uses `RESULT_JSON`, `DATABASE_JSON`, `METADATA_JSON` and
`COMPLETE_JSON` lines for result extraction from Northflank job logs.

These are warm-cache private HTTP measurements on the actual small deployment.
They do not measure external TLS/CDN, storefront rendering, SaaS signup, vector
index capacity, paid embeddings/LLM calls or real payment traffic. Shared CPU and
short samples vary; report per-round values and errors, not an extrapolated shop
limit. The tenant fixtures exercise distribution in the current single island;
no automatic island allocator or relocation controller is implemented yet. People can
[move a shop](managed-hosting.md#moving-a-running-shop-to-another-installation).

Common translated terms use ordered, deduplicated candidate IDs before loading
full product rows. Effective field fallback, channel/category filters and cursor
boundaries still apply before the page limit. Candidate scans can still grow with
the number of matching translations; this is not a constant-work search claim.

## Public Studio origin

Set both `COMMERCE_PUBLIC_ORIGIN` and `PUBLIC_BASE_URL` on the runtime service to
`https://app.veyndo.ai`, then update/restart the service. Keep these runtime-only;
no database credential belongs in the builder. The origin guard intentionally
ignores Host/forwarded headers and accepts only the configured Studio origin.
Do not weaken it to repair a 403. No-Origin clients still use ordinary auth checks.
