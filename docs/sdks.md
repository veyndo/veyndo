# Component contracts and generated SDKs

Every Veyndo component has a machine-readable contract, and three client SDKs are
generated from those contracts: TypeScript, Python and Rust. Nothing here is written
by hand that the server already declares, and nothing is published from the monorepo
yet. Versions and the release flow are in [component mirrors](component-mirrors.md#versions-changelogs-and-the-dry-run-publish).

## The contracts

`python3 scripts/sdks/contracts.py` writes `contracts/http/<component>.openapi.json`
for each of the 22 components in `components.json` and the combined
`contracts/http/veyndo.openapi.json` (OpenAPI 3.1). Its inputs are all checked
against the compiled server elsewhere:

| Part of the contract | Source |
| --- | --- |
| Paths and methods | the `.route(...)`/`.secure_route(...)` declarations in `src/`, the same scan as `scripts/api_catalogue.py`; the generator fails if its list differs from `frontend/src/kit/api/generated/routes.ts` |
| Permission per method (`x-veyndo-permission`, `security`) | the rights list each `secure_route` registers (`public`, `read`, `platform` or a scope such as `catalog.read`) |
| Error envelope (`Problem`, `ErrorEnvelope`) | `Problem`, `Kind` and `Failure::problem` in `components/core/src/failure.rs` |
| Typed request and response schemas (`x-veyndo-tools`) | the native operation registry, `extensions/sdk/generated/operations.json`, which `scripts/testing/operation_contracts.py --check` keeps equal to `veyndo --operation-contracts` |
| Typed operation facts (`x-veyndo-tools[].facts`, `cost`, `requiresApproval`) | the same registry export; see [the typed operations graph](business-capabilities.md#the-typed-operations-graph). A newly required permission or approval is a major release change |
| Owning component | `contracts/ownership.json`, longest path or name prefix |
| Version (`info.version`) | `components.release.json`, derived from contract changes |

Ownership is declared, not guessed: an unowned new route or operation fails the
generator, and a handler that names a component crate (`veyndo_orders::http::…`) must
agree with the declared owner. Components without routes or tools (core, automation,
inference, connectors) still get a contract, with empty `paths`, so their version can
follow the rest.

**What is typed and what is not.** Most HTTP handlers take and return
`serde_json::Value`, and the workspace has no `schemars`, so
HTTP request and response bodies are declared as open JSON. The typed schemas are the
native MCP tools ([API reference](reference/README.md)): their input schemas are the ones the
server validates before executing. Every tool also declares its output, most of them as an
open object that names the common members. One read route borrows the schemas of the tool that reads the same data
(`GET /api/apps/system-index` and `merchant.operations.index`). A typed HTTP body
needs a typed Rust DTO first; the generator will not invent one.

## The SDKs

`python3 scripts/sdks/generate.py` regenerates the contracts and all three SDKs;
`--check` fails on any drift and runs in `scripts/structure.py`, the quick CI path
(under one second). Generated code is committed.

| | TypeScript | Python | Rust |
| --- | --- | --- | --- |
| Folder | `sdks/typescript` | `sdks/python` | `sdks/rust` (workspace crate `veyndo-sdk`) |
| Package | `@veyndo/commerce-client`, ESM | `veyndo-commerce-client` | `veyndo-sdk` |
| Runtime dependencies | none (`fetch`) | none (`urllib`, dataclasses) | `reqwest`, `serde`, `serde_json` |
| Client | `new VeyndoClient({ baseUrl, auth, tenant })` | `VeyndoClient(base_url, auth=..., tenant=...)` | `Client::new(ClientOptions { .. })` |
| One API object per component | `client.catalog.postStoreProduct(...)` | `client.catalog.post_store_product(...)` | `client.catalog().post_store_product(...)` |
| Authentication | `Auth.personalSession(token)`, `Auth.integrationKey(key)` | `Auth.personal_session`, `Auth.integration_key` | `Auth::PersonalSession`, `Auth::IntegrationKey` |
| Typed errors | `VeyndoError` (`status`, `kind`, `problems`, `retryable`), `McpProtocolError` | same names | `Error::Api(ApiError)`, `Error::Mcp`, `ProblemKind` |
| Pagination | `paginate(cursor => ...)` async iterator | `paginate(...)` generator | `collect_pages(...)` |
| MCP | `client.mcp.call("catalog.search", { limit: 2 })`, typed by `ToolInputs` | `client.mcp.call(CatalogSearchInput(limit=2))` | `client.mcp().call(&CatalogSearchInput { .. })`, output type from the `Tool` trait |

Method names come from the method and path: `GET /api/merchant/products/{id}` is
`getMerchantProductsById`, a `/store-api/...` route keeps a `Store` prefix. Every
client sends the shop as `x-tenant`, the sales channel as `sw-sales-channel-id` and a
storefront context as `sw-context-token`; `with(...)`/`with_options(...)` returns a
client with another credential or context. Both credentials are bearer tokens; keep
integration keys on your server.

Pagination follows the server's cursor convention: a page carries `nextCursor` (and
often `hasMore`), and the next request passes it as the route's cursor field, `after`
for catalogue, product and customer lists. The helpers take a function from cursor to
page so they work for every list route.

A failure is the envelope `{"errors":[{"kind","code","status","detail","retryable",
"scope"?,"pointer"?,"currentRevision"?,"approval"?,"documents"?,"reasons"?}]}` on HTTP,
and the same problems inside
`structuredContent.errors` of an MCP tool result with `isError: true`; the SDKs raise
both as the same error type. JSON-RPC protocol errors (for example an unknown tool,
`-32602`) are a separate type.

The TypeScript SDK runs unbuilt on Node 22.18 or newer (type stripping) and builds to
`dist/` with `tsc -p tsconfig.build.json`. Hand-written and not generated: each SDK's
`examples/` and smoke test, and this page. `sdks/typescript/examples/graphql.ts` is a typed client for
the [GraphQL endpoints](reference/graphql.md), with result types written against the committed SDL in
`contracts/graphql/`. The handbook's [API reference](reference/README.md)
shows a call for every route and tool in all three SDKs and curl, rendered from the same
contracts with these method names.

The [`veyndo` command-line client](cli.md) is built on the Rust SDK and talks only to
these public contracts.

## Kernel verbs and the action space

All three SDKs carry a client for the [business models](modular-business-models.md) a shop
publishes: `client.eis` in TypeScript and Python, `client.eis()` in Rust. It lists the kernel
verbs, reads the action space of an actor (what may be done and why the rest is blocked),
executes or queries one verb and returns its receipt. A write needs an idempotency key and
passes the same [mandates and approvals](kernel-authority.md) as every other channel.
`sdks/typescript/examples/modular-app.ts` plans, compiles and runs a model over the MCP tools
of the same client.

`sdks/headless` is a separate, hand-written browser client (`@veyndo/headless`) for the same
verbs, with receipts, the caller's session and the display of minor units. The native frontend
uses it. It calculates no price and refuses fields that would override one. It is source only:
the generators, the package names and the recorded SDK versions do not cover it.

## API v1 clients

The versioned API under `/v1` ([style guide](api-style.md), [reference](reference/api-v1.md))
has its own contract, `contracts/http/v1.openapi.json`, rendered by `scripts/sdks/v1.py` from
the route table the server embeds (`src/api_v1/routes.json`). Unlike the component contracts,
it is typed end to end:

- request bodies, responses and list items are named schemas;
- query parameters are typed per route, with `sort` and `expand` as enums;
- headers, `Idempotency-Key`, `If-Match`/`ETag` and Problem JSON answers are declared.

The SDKs turn it into typed clients:

| | TypeScript | Python | Rust |
| --- | --- | --- | --- |
| Entry | `client.v1` (`V1Api`) | `client.v1` (`V1Api`) | `client.v1()` (`V1Api`) |
| A list | `await client.v1.merchantProductsList({ limit: 50, sort: "-price" })` → `Page<MerchantProduct>` | `client.v1.merchant_products_list(limit=50, sort="-price")` → `Page[MerchantProduct]` | `merchant_products_list(&MerchantProductsListQuery { .. }, V1Options::default())` → `Page<MerchantProduct>` |
| A write | `merchantCategoriesUpdate({ categoryId }, body, { ifMatch: 4 })` | `merchant_categories_update(category_id, body, if_match=4)` | `merchant_categories_update(id, &body, V1Options { if_match: Some(4), .. })` |
| Types | interfaces in `src/v1.ts` | dataclasses in `veyndo_sdk/v1.py`, decoded from JSON | serde structs in `src/v1.rs` |

Every POST sends an `Idempotency-Key`: a random one unless you pass your own
(`idempotencyKey` / `idempotency_key`). Reuse a key only to retry the same request.
Filters keep their declared names (`{ "price.gte": 10 }` in the TypeScript query,
`filter_price_gte=10` in Python and Rust). The clients send the v1 header names
(`Veyndo-Shop`, `Veyndo-Channel`, `Veyndo-Context`, `Veyndo-Customer`), which they read
from the route table. Failures raise the same `VeyndoError` / `Error::Api` as the
component clients: every v1 problem also carries the shared envelope's `errors` list.

## Package names and versions

The registry names (npm `@veyndo/commerce-client`, PyPI `veyndo-commerce-client`,
crates.io `veyndo-sdk`) are an owner decision and live only in `sdks/packages.json`.
The generators, the API reference and the dry-run publish read them from there. To
rename a package, change that file and run `python3 scripts/sdks/generate.py` and
`python3 scripts/api_reference.py`; renaming the crate also renames its dependency key
in `sdks/cli/Cargo.toml`. Nothing is published yet.

The SDK version is semantic and derived when a release is recorded
([component mirrors](component-mirrors.md#versions-changelogs-and-the-dry-run-publish)).
A change to the v1 contract counts like a change to the combined contract: a new route
is minor, and a removed route or narrower input is major. Each recorded version gets a
section in `contracts/changelogs/sdk.md`. `python3 scripts/component_mirrors.py --publish --dry-run`
prints the npm, PyPI and crates.io commands without running them. v1 routes follow the
[deprecation policy](api-style.md#versions-and-deprecation): at least 12 months, with
`Deprecation`, `Sunset` and `Link` headers.

## Smoke test against a real server

The HTTP suite `sdk_smoke` runs all three SDKs against the suite server:

```bash
cargo build --workspace --bins
```

```bash
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only sdk_smoke
```

Each SDK checks health, reads the demo catalogue page by page and compares it with
the unpaged list, reads it again through its typed v1 client (cursor pages, a `/query/limit`
problem pointer and an idempotent cart replay), gets typed `validation_error` (HTTP and MCP, with the JSON pointer),
`authentication_required` and `permission_denied` failures and a JSON-RPC protocol
error, registers a synthetic merchant account (personal session), creates an
integration key limited to `catalog.read`, lists and calls merchant tools with it, and
is refused an identity route the key does not cover. The tooling suite
`testing/sdk_contracts_test` holds the generators' negative controls.

## Not covered yet

- Typed HTTP bodies and query parameters of the component (non-v1) routes (see above;
  the [v1 clients](#api-v1-clients) are typed) and streaming routes (`/api/agent/chat/stream`), which the SDKs return as text.
- Runtime-discovered app routes (`/api/apps/{id}/http/{route}` covers them generically).
- Publishing to npm, PyPI or crates.io; the dry run in
  [component mirrors](component-mirrors.md#versions-changelogs-and-the-dry-run-publish)
  lists what would be pushed.
