# GraphQL for storefronts and merchant tools

Veyndo serves two GraphQL endpoints beside the REST, MCP and UCP interfaces. A storefront asks
for exactly the catalogue, cart and account fields one page renders, in one round trip. A merchant
tool reads products with prices and stock, orders and customers in one query. Both endpoints are
**adapters**: every field calls the handler of the Store API route or the native operation it
names, with the caller's own identity. Prices, stock, permissions, revisions and idempotency are
therefore exactly those of REST and MCP; GraphQL adds no business rule of its own.

The field list, every type and the limits are in the [GraphQL reference](reference/graphql.md),
which is generated from the committed schemas in `contracts/graphql/`.

| Endpoint | For | Credential | Rate limits and admission |
| --- | --- | --- | --- |
| `POST`/`GET /graphql` (same as `/store-api/graphql`) | storefronts, apps, buying agents | none; `x-tenant`, optional `sw-context-token` (cart) and `x-customer-token` (account) | the Store API's |
| `POST`/`GET /api/graphql` | merchant tools and integrations | personal session or integration key (`authorization: Bearer …`) | the Admin API's |

## For developers: first query

```bash
curl -s https://shop.example.com/graphql \
  -H 'x-tenant: <shop id>' -H 'content-type: application/json' \
  -d '{"query":"{ products(input: {search: \"lamp\", facets: true}) { total elements { id name price currency } facets { properties { name values { value count } } } } }"}'
```

A cart works like the REST cart: `cartCreate` returns `token`; send it as `sw-context-token` on the
next requests. `cartSetItems` and `checkoutSelect` take the cart `revision` you read, and
`checkoutComplete(idempotencyKey: …)` places the order once per key. Customer fields need the
`x-customer-token` from `POST /store-api/account/login`; sign-in itself stays a REST route because
it carries its own throttling.

For merchant tools, create an integration key in Studio under **Developers → API & integrations**
with the permissions the tool needs (for example `catalog.read` and `orders.read`), keep it on your
server, and send it to `/api/graphql`. A field outside the key's permissions returns `null` with a
`PERMISSION_DENIED` error; the other fields of the same query still answer.

`productSave` takes the editor document from `product { document }`, changed. Prices and texts need
the `contentRevision` you read; changing `commerce.stock` needs the aggregate `revision`
([editing while orders arrive](product-management.md#editing-while-orders-arrive)). A conflict
returns `REVISION_CONFLICT` with the `pointer` of the clock and its `currentRevision`.

A typed TypeScript client is in [`sdks/typescript/examples/graphql.ts`](../sdks/typescript/examples/graphql.ts).
Code generators can read the schema from `/store-api/graphql/schema.graphql`,
`/api/graphql/schema.graphql`, introspection or the committed files.

## For operators: configuration

GraphQL is on by default with the reviewed limits. Every variable is optional; an invalid value
stops the process at startup instead of serving with a guessed limit. The limits can only be
**lowered** below the reviewed maximum.

| Variable | Default | Values | Effect |
| --- | --- | --- | --- |
| `GRAPHQL` | `on` | `on`, `storefront`, `merchant`, `off` | Which endpoints this deployment serves. A disabled endpoint, and its schema file, answer `404`. |
| `GRAPHQL_INTROSPECTION` | `on` | `on`, `off` | `off` answers introspection with `null` and hides the `schema.graphql` files. The schemas stay published in the handbook. |
| `GRAPHQL_MAX_DEPTH` | `10` | 3–10 | Deepest selection nesting. |
| `GRAPHQL_MAX_COMPLEXITY` | `5000` | 100–5000 | Highest query cost: each field 1, a list field its page size times its selection. |
| `GRAPHQL_MAX_CALLS` | `40` | 1–40 | Store API handler or operation calls one request may start; a batched relation counts once. |

No secret is involved. The endpoints need nothing beyond the existing deployment
([deployment](deployment.md)): the same database, the same `RATE_LIMITS`, `PUBLIC_RESPONSE_CACHE`
and shop-domain settings apply. A hosted shop domain (`<shop>.veyndo.ai`) serves `/graphql` like
its other Store API routes.

**Why there is no per-shop switch.** GraphQL exposes nothing a shop's REST and MCP interfaces do
not already expose to the same caller, under the same channel privacy, pause and permission rules.
A paused shop or a private sales channel is refused on `/graphql` exactly as on `/store-api/*`.
Turning the surface off is therefore a deployment decision (`GRAPHQL`), not a merchant setting.

### Setup steps

1. Leave the variables unset, or set `GRAPHQL=storefront` if merchant tools should keep using REST
   and MCP only.
2. If the deployment sits behind a CDN, allow `GET /graphql` through with the same `Vary` headers
   as `/store-api/product` ([public response cache](public-response-cache.md#cdn-options-prepared-not-provisioned)).
3. After the release, check `process.graphql` in the platform infrastructure view
   (`GET /api/platform/infrastructure`): `settings` shows what the process applies.

## Monitoring and errors

`process.graphql` in the platform infrastructure view counts, per process: storefront and merchant
requests, mutations, requests refused before execution (no single request, a mutation over `GET`,
a disabled endpoint), requests with errors, internal errors, depth or complexity rejections,
exhausted call budgets and delegated calls. Each response also reports its own
`extensions.veyndo.delegatedCalls`.

Every request runs in a `graphql` tracing span with the surface, the operation name (when it is a
plain identifier) and whether it mutates. A field that fails with an internal error is logged with
its path; its detail stays out of the log like the REST access log. The HTTP request itself is
logged and counted like any Store API or Admin API request (`channels` in the same view).

| What you see | Meaning | What to do |
| --- | --- | --- |
| `404 GraphQL is not enabled on this deployment` | `GRAPHQL` excludes this endpoint | Set `GRAPHQL` or use REST |
| `Query is nested too deep` / `Query is too complex` | The document exceeds the limits | Select fewer levels or lower `limit` |
| `QUOTA_EXCEEDED` on some fields | More than the call budget of handlers in one request | Split the query; relations are already batched |
| `PERMISSION_DENIED` with `scope` | The credential lacks the permission | Extend the integration key's permissions |
| `REVISION_CONFLICT` with `pointer` | Someone changed the record since you read it | Read again and retry with the new revision |
| HTTP `401`/`403` with REST problems | Missing credential or wrong shop for `/api/graphql` | Send the key for this `x-tenant` |
| HTTP `429` | The Store or Admin API rate limit | Wait `Retry-After`; one GraphQL request counts once |

## Security review

- **Identity and tenancy** come from the shared authentication middleware before any resolver runs;
  resolvers never read principal or tenant fields from the query. `/graphql` is rewritten to
  `/store-api/graphql` before routing, so channel admission, pause, previews, customer cookies and
  CSRF apply without a second implementation. `/api/graphql` requires a merchant credential, and
  each field runs its operation's own admission and permissions.
- **Writes**: mutations are `POST` only, so a link or an image cannot trigger one. Budgeted planning
  agents may only call `GET`, so they cannot mutate through GraphQL. Channel previews cannot `POST`
  to the endpoint at all.
- **Resource use**: one operation per request (no batches), the 64 KiB body limit, depth, complexity
  and call limits, and the rate limits of the surface. Relations are batched, so a list never fans
  out into one call per row.
- **Caching** shares only anonymous queries of catalogue, product, navigation and currency fields;
  any credential, cart or account context bypasses the cache, and a response with errors is never
  stored.
- **Not covered**: subscriptions, persisted queries and file uploads are not offered. The suite
  `graphql` checks own/foreign-shop isolation, scopes, revisions and limits on the real HTTP and
  PostgreSQL path; it is not an external penetration test.

## Verification

`python3 scripts/verify_integration.py --only graphql` compares GraphQL with the REST documents for
listings with facets, product detail, navigation, currencies, cart, order placement, account,
merchant products, editor, orders and customers; it checks scopes, foreign-shop reads and writes,
revisions, idempotency, the depth/complexity/call limits, batching and the cache. `public_cache`
checks GraphQL hits and cross-replica renewal after a GraphQL write. Unit tests cover the settings,
the counters, the alias, cache eligibility and error mapping. The dated record is
[GraphQL, 1 December 2026](evidence/graphql-2026-12-01.md).
