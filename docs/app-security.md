# App isolation and operator setup

This guide records the enforced boundaries of the app platform. Read it
before adding runtimes, stores or credentials. [Architecture](app-platform.md) and
[Studio](app-studio.md) describe the same production owners.

## Known attacks and their protection

| Attack or fault | Owner and protection | Regression |
|---|---|---|
| Memory or table bomb | `extensions/services/app-storage/runtime/`, verified resource adapter in `crates/apps`: preflight, element/memory limits, pooling, fuel, epochs | Rust oversized private table/growth/host-loop tests; `app_components` |
| Reading records of another app or shop | `components/apps/src/store/records.rs`, apps baseline: fixed tables, full logical keys, signed RLS, managed unique/reference projections and own-version compatibility | `app_shared_storage`, `apps`, `app_schema`, `tenant_isolation` |
| Posing as an approved service | `components/apps/src/domain/approval.rs`: exact Rust-canonical approved digest; reserved names include Payments | `apps`, `app_surfaces`, `payment_providers` |
| Webhook for the wrong shop | `components/apps/src/domain/webhook_scope.rs`, auth middleware: route tenant admission, reject conflicting header | `app_secrets` strict non-owner RLS |
| A slow receiver blocks events of others | `components/apps/src/service/event_delivery.rs`, `src/workers/app_lane.rs`: eight lanes, bounded batches, lease fences, retry and replay | `app_events`, `services`, `rust_connectors` |
| Events with more data than allowed | `components/apps/src/domain/event_projection.rs`: family/own scopes plus minimized payloads | `app_events`, Rust projection tests |
| Bypassing the action list of a view | `components/apps/src/http/surface_grants.rs`: actor/package/context/action-bound five-minute grant | `apps`, `app_surfaces`, `app_assets` |
| Oversized input, storage or drafts | `components/apps/src/domain/input_schema.rs`, the apps storage quotas and developer drafts (`developer_drafts`): recursive bounds, database quotas, actor-private CAS autosave | `apps`, `app_preview`, frontend safety tests |

## Who decides and who executes

The Manifest compiler, the package signature format, the stores for versions, drafts,
history, settings and jobs, and the component runtime live in
`extensions/services/app-storage/`. They bring no authority of their own:

- Every one of them requires its decisions from the host: current identity and rights,
  consent, publisher keys, environment ownership, references and encryption. There is no
  approving default and no plaintext fallback.
- The component runtime has no SQL, network, identity or WASI access. It returns an
  outcome; the outcome does not authorize a write.
- They work on the transaction of the caller. A failed check rolls the whole change back,
  including events and history.
- Package policies freeze the version and digest of an app, never the rights of a person.
  Rights are checked on each call.
- A record keeps the read rights it had when it was stored, and the current rights apply
  in addition. Raw history rows, internal job rows and stored prompts are never returned
  as they are.
- An unknown external outcome is never retried automatically.

The parts that run [in your own process](app-platform.md#app-functions-in-your-own-process)
check each request through token introspection, take the shop from the identity and never
from the request, and use restricted database logins.

## Operator service configuration

Take the digest of the canonical package from the server binary:

```sh
cargo run --bin veyndo -- --app-digest extensions/apps/service-example/manifest.json
python3 scripts/build_app_ui.py service-example --output .run/service-example.html
```

The UI builder embeds the SDK into one self-contained HTML bundle and emits its
SHA-256. Store that bundle on the configured service. Configure the **reviewed**
manifest digest and exact UI path/digest server-side:

```json
{
  "workshop_notes": {
    "url": "https://apps.example.test",
    "uiUrl": "https://apps.example.test",
    "token": "SERVER_SECRET_INJECTED_BY_OPERATOR",
    "approvedDigests": ["RUST_CANONICAL_PACKAGE_SHA256"],
    "uiDigests": {"ui": "SELF_CONTAINED_HTML_SHA256"},
    "sandbox": {
      "url": "https://sandbox.apps.example.test",
      "token": "ANOTHER_SERVER_SECRET",
      "approvedDigests": ["RUST_CANONICAL_PACKAGE_SHA256"],
      "settings": {"api_token": "TEST_ACCOUNT_VALUE"}
    }
  }
}
```

The outer key is the app ID, the key in `uiDigests` the `uiPath` of the surface. The optional `sandbox` object is the only endpoint a private stage can reach; see
[service apps in a sandbox](app-platform.md#service-apps-in-a-sandbox).

`APP_SERVICES` is operator-owned. A merchant cannot replace its URL or become that
service by choosing its app ID. The shipped manifests of bundled packages, earlier
versions included, are approved; altered content requires an explicit pin. Private origins
need exact `APP_SERVICE_PRIVATE_ORIGINS` approval. Ordinary public egress uses HTTPS, blocks
private/reserved addresses and mixed DNS answers, pins DNS and rejects redirects.
Ambient proxy variables are ignored. A trusted private origin intentionally grants
private-network access; it must never be merchant-controlled.

Register Ed25519 public keys in `APP_PUBLISHERS` as
`{"publisher":{"key_id":"BASE64_PUBLIC_KEY"}}`. Only signatures using registered
keys can occupy `publisher_app`. `veyndo --sign-app MANIFEST.json` consumes a base64
32-byte seed from stdin and returns the signed manifest and public key. Private
seeds do not belong in app packages, environment JSON, logs or Git. A publisher
signature does not automatically authorize an operator service or a changed UI bundle.

## Credentials and surfaces

Per-shop/app service, incoming webhook and outgoing signature secrets reuse platform
AES-GCM encryption. Authenticated associated data binds tenant, app, kind, digest and
revision. Rotation uses a current personal team-manager identity, explicit approval
and optimistic revision; GET returns metadata only. Once configured, an invalid or
stale tenant secret fails closed rather than falling back to a global token. The
operator's own secret applies only where no tenant secret was configured.

App callback credentials store only hashes, never raw tokens. Keys bind creator,
tenant, app, package, scopes and expiry. Current membership is checked on every call;
revocation, permission loss or package changes remove authority. App capabilities are stored separately from their mapped core rights: `products.read` cannot imply `assets.read`, and `jobs.read` cannot imply `jobs.write`. Core callbacks
project personal data only with separate `customers.pii` consent. Surface grants are
short-lived browser capabilities with an even narrower action/context boundary.

Pinned iframe HTML is limited to 1 MiB, UTF-8 and expected content type. The host
first authorizes the surface and returns an `/app-ui/{app}/{digest}` document path.
This path serves only operator-pinned, secret-free static UI code, with no actor
context or credentials passed upstream. The document enforces `sandbox allow-scripts`
in its HTTP CSP as well as the iframe attribute, including when opened directly.
Its isolated response allows inline bundle code; the credential-bearing Studio
keeps its stricter external-build-script policy. `srcdoc` is not used because it
inherits Studio's CSP and prevents the approved guest code from starting.
Unpinned or changed bytes fail closed. Document reads have an eight-request process
bulkhead, bounded transport and no-store/no-referrer responses. The host
sets an opaque script-only sandbox with restrictive CSP and communicates through
source/nonce-checked SDK messages. Direct fetch and form submission are blocked.
This is not a proof of zero exfiltration from hostile browser code: self-navigation
and browser behavior remain a trust boundary. Review sensitive permissions and UI
publishers, or prefer host-native views. No popup permission is implemented by default.

## Limits and failure behavior

- Wasm: 1 MiB linear memory, 10,000 table elements, bounded stack, four core instances
  per component, 64 pooled runtime instances/memories/tables per process. Typed hooks
  use 100,000 fuel, five 10 ms epochs and 128 read-only host calls.
- Compile: four admitted blocking compiles/process, 32 fixed deduplication stripes,
  128-entry digest-checked LRU cache, 32 KiB source. Five-second response deadline.
  A timeout cannot cancel the already-running compiler thread; its admission permit
  stays held until it exits. This is a bounded compiler gate, not OS process isolation.
- Service calls: eight slots/tenant-app, sixteen/tenant and 64/process, five-second
  request deadline and 64 KiB bounded JSON input/output; excess gets 429. Tenant
  and app limits also use PostgreSQL leases across replicas; the process cap is local.
- App storage: database trigger enforces 100,000 rows and 64 MiB/tenant-app, including
  relation writes and rollback. Files use existing product asset quotas; file callback
  is explicitly requested and uploads are limited to 8 MiB. Inline previews ≤256 KiB.
- Input: depth twelve, 2,048 nodes, 1,000 array entries and bounded strings/properties;
  closed supplied schemas support nested object/array/number validation.
- Preview: one private environment per person with one-hour access and at most twenty
  apps; no service or provider effects. It counts toward the ten private environments of
  a shop. Expiry denies access; storage cleanup is an operator concern.
- Jobs: fenced 60-second claims with explicit bounded lifetime, cancellation ACK and
  uncertain status after lease loss. Retrying requires review of external effects.

A validation failure rolls back the relevant transaction. SQL quotas also cover
concurrent writers, unlike client-only checks. External sends remain at least once;
no local transaction proves an external effect occurred only once.

## Schema and deployment

The apps baseline (`components/apps/migrations/0001-baseline.sql`), applied by the
setup job with the dedicated provisioner, holds managed app data in four fixed shared
tables, with delivery fences, quota accounting, grants, drafts, activity, callback
keys, encrypted secrets, private previews, multi-relations, recovery and jobs. Later
schema changes are forward migrations next to it. Strict serving uses separate restricted tenant/system logins, role-bound signed
contexts and startup audits. Managed app installation never creates SQL objects.

A service receiver has to validate complete event batches. After a changed package,
rebuild and pin the custom UI, pin the new package digest and review callback keys and
tenant secrets. Private Payments and Storyfront implementations are deployed separately.

Lean proves selected extracted admission decisions. SQL/RLS correctness, encryption
integration, Wasmtime, compiler limits, browsers and remote services rely on concrete
regressions and trusted infrastructure. No complete-core certification, universal
extension compatibility or production-scale guarantee is claimed.

## Shared network limits, frames and record writes

Network admission is shared by service actions, event deliveries, pinned UI
fetches and remote payment adapters: 64 per process, 16 across a tenant, and eight
per tenant/app. PostgreSQL resource leases enforce the tenant/app limits across
replicas. Rotating app IDs cannot evade the tenant aggregate. Active counters
are never discarded during idle-key cleanup. The `app_events` suite
holds 16 calls across two replicas and app IDs, rejects a seventeenth before the
provider receives it, and confirms another tenant can still proceed.

Opaque guest frames additionally bound pending bridge calls to eight, IDs to
100 characters and serialized inputs to 64 KiB. Duplicate pending IDs are not
forwarded. Package/context changes remount the frame; old nonce/source windows
and late responses cannot act in its replacement. These are bridge/admission
bounds, not a proof of CPU isolation for arbitrary browser JavaScript.

Managed record writes acquire the existing shared tenant/app package fence and
compare the installed current digest inside their transaction. Package upgrades
use the matching exclusive fence. A queued old-contract write returns conflict
without changing records/outbox. Generic workflow declarations validate initial
states, edges and immutable fields in this same write path; app-specific states
remain in the app Manifest, not Commerce domain directories.

The ERP reference adapter is an independent non-root Rust process with app-only
forced-RLS receipt tables. It reuses current scoped Core order callbacks and the
shared event signature wire contract. Its own durable receipt joins manual and
event entry points and preserves uncertain outcomes through restart. See the
[app-owned implementation and deployment boundary](../extensions/apps/erp-handoff/README.md).

## Additional action rights

`Action.requiredPermissions` contains up to eight known team scopes which must
**all** be granted in addition to `permission`. Public actions cannot declare
private additional rights. HTTP/native UI calls, MCP discovery/invocation, AI
plans and job enqueue/claim/progress/retry use the same current actor check.
App Studio visual recompilation and AI edits preserve these requirements.
Service callback credentials retain their own independent scope and consent
checks; a powerful service key never grants the calling user additional rights.
For example, marketplace order import requires `orders.write`, `payments.manage`
and `customers.pii`; `orders.write` alone cannot import a paid customer snapshot.

## Installed settings and permanent integration credentials

App settings require a personal administrator and the active package digest.
Secrets are write-only in the Studio form, encrypted with the existing app-bound
secret owner, and omitted from read responses. Reads expose only nonsecret fields,
configured-key names, revision and digest. Stale package digests require explicit
review/re-entry. PUT rejects undeclared keys, wrong types, foreign tenants, stale
revisions and sandbox writes. Private service actions receive a server-owned
`_appSettings` object; input cannot override it. Public actions and native browser
views receive none. Values are not sandbox/release/history-restore units.

Permanent integration keys are an explicit option for current personal
`team.manage` sessions. Their scopes remain intersected with current membership,
revocation still applies, and integration credentials cannot mint permanent child
keys. `persistent_key_admissible` has exact generated Lean claims and negative
mutations; the proof covers that pure two-boolean predicate, not SQL, encryption,
UI correctness or a service provider.

## Reviews before a version goes live

A version made in App Studio reaches the live shop only with five passed
[reviews](app-studio.md#five-reviews-before-a-release) of exactly its digest. The database
refuses the author of a version as its reviewer. A foreign package from a file or the
catalogue is the decision of the shop owner; the consent dialog shows its permissions.

## Agent facts, ports and package contracts

Package contracts (`components/apps/src/domain/package_contract.rs`) describe
tools, ports and rollbacks; they never grant a right. Tool facts follow the native
operation-facts invariants: the Manifest fixes audience, permissions and whether a
tool writes, handlers add their effects (`service` stays an external call), and
declarations are raised, never lowered, to the native rules. Undescribed writes
are irreversible and high risk, so they require approval. The gateway's
current-rights, tenant, quota and egress checks run for every MCP, HTTP, agent
and port call. A port call runs the provider action with the caller's own rights;
a consumer gains no provider permission.

A signed Manifest requires a contract signed with the same registered publisher
key over the canonical Manifest digest plus the contract digest; tampering with
either is refused with 403 (`app_agent_packages`). Stored contracts are only
trusted when they name the stored version; otherwise conservative defaults apply. Rollback reinstalls an exact stored version under the ordinary
installation sequence and requires the current actor to hold that version's
rights. The Sandbox endpoint returns metadata only: permissions, origins, model
shapes, port wiring, effects, call status/time and record IDs/revisions.
