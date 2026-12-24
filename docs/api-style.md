# API v1 style guide

Veyndo's versioned HTTP API lives under `/v1`. It is one contract for storefronts,
merchant tools and integrations: resource paths, one pagination shape, one error
format, idempotent POSTs and optimistic locking with ETags. This page is the rule
book. `scripts/api_style.py` checks every `/v1` route against it in CI, and the
[v1 reference](reference/api-v1.md) lists the routes.

The older paths (`/store-api/…`, `/api/merchant/…`, `/api/…`) keep working
unchanged. v1 routes are no second implementation. Each one is a thin adapter on
the existing route.

## How a v1 route is served

`src/api_v1/routes.json` declares every v1 route, the existing route it
delegates to, its query, body and response schemas, and its idempotency and
revision rules. The server embeds the file. `src/api_v1/` translates a v1 request
into the existing method, path, query and body, then sends it through the same
router. Authentication, permissions (`secure_route`), tenant checks, rate limits,
request profiles and the public response cache therefore apply exactly as they
do on the old path. Afterwards the adapter reshapes the answer: lists, Problem
JSON, the ETag and the version header.

```
client ─/v1/…─▶ api_v1::front ─translated request─▶ existing router (auth, permission, tenant, limits, cache) ─▶ owner
       ◀─v1 shape────────────── response::shape ◀──────────── existing answer ◀──────────────────────────────┘
```

The same table produces the OpenAPI contract `contracts/http/v1.openapi.json`, which
every server answers at `GET /v1/openapi.json`, and the typed v1 clients of the [SDKs](sdks.md#api-v1-clients). To expose a new
feature under v1, extend its owner and add one route entry. A v1 route never holds
business rules. Two routes compose existing calls: the product price and stock
subresources described below.

## Paths

- Storefront routes start with `/v1/storefront/`, merchant routes with `/v1/merchant/`.
- Segments are lower-case kebab-case nouns, and collections are plural:
  `/v1/merchant/customer-groups`, `/v1/storefront/cart/line-items`.
  A singleton the caller owns stays singular: `/v1/storefront/cart`,
  `/v1/storefront/account`, `/v1/merchant/settings`.
- Path parameters are `{camelCase}` and name their resource: `{productId}`, `{orderId}`.
- Actions are resources too. You create an order transition
  (`POST …/orders/{orderId}/transitions`). There is no `/cancel` verb.
- `GET /v1` returns the route index, the header table and the API version.

| Method | Meaning | Rule |
| --- | --- | --- |
| `GET` / `HEAD` | read one resource or a list | never changes state |
| `POST` | create a resource or start an action | `Idempotency-Key` required |
| `PUT` | replace the writable fields of a resource | `If-Match` required where the resource has a revision |
| `DELETE` | remove a resource | `If-Match` required where the resource has a revision |

Every answer carries `Veyndo-Api-Version: 1.0.0`.

## Headers and aliases

| Role | v1 header | Older alias, still accepted |
| --- | --- | --- |
| Shop | `Veyndo-Shop` | `x-tenant` |
| Sales channel | `Veyndo-Channel` | `sw-sales-channel-id` |
| Cart context | `Veyndo-Context` | `sw-context-token` |
| Customer session | `Veyndo-Customer` | `x-customer-token` |

Either name works. If both are sent with the same value, the request passes. If
they carry different values, the request is refused with `400` and the pointer
`/headers/Veyndo-Shop` (or the header concerned). A route that needs a cart
context or a customer session answers `401` with that header's pointer when it
is missing. The names are defined once, in the `headers` section of
`src/api_v1/routes.json`. The SDKs, the contract and this check read them from
there.

`Authorization: Bearer …` carries a personal session or an integration key, as on
every other route.

## Lists and cursor pagination

Every list answers with the same shape:

```json
{ "data": [ … ], "page": { "nextCursor": "…", "hasMore": true, "limit": 24 } }
```

- `limit` takes `1` up to the route's maximum (shown in the reference). Without it,
  the owner's default applies. `page.limit` appears where the owner or the request
  names a limit.
- `cursor` takes the previous page's `nextCursor`. A cursor is opaque: do not
  parse it or build one.
- `nextCursor` is `null` and `hasMore` is `false` on the last page.
- A list may declare extra top-level members next to `data` and `page`, for
  example `facets` on storefront products and `availableLocales` on customer groups.
  These are listed in the reference.

## Query syntax

| Parameter | Syntax | Example |
| --- | --- | --- |
| Search | `q=<text>` | `q=mug` |
| Filter | `filter[<name>]=<value>`, `filter[<name>][eq|gte|lte|in]=<value>` | `filter[price][gte]=10`, `filter[id][in]=a,b` |
| Sort | `sort=<field>` ascending, `sort=-<field>` descending | `sort=-price` |
| Expand | `expand=<relation>[,<relation>]` | `expand=facets` |
| Fields | `fields=<member>[,<member>]` | `fields=id,name,price` |

Each route declares which filters, sort fields and expansions it accepts. Those
lists are in the reference. An unknown parameter, an unknown filter, sort field
or operator, a repeated parameter or a value of the wrong type is refused with
`400`, and the pointer names the parameter: `/query/filter[price][gte]`. `sort` takes
one field, and `[in]` takes 1 to 100 values.

`fields` keeps only the listed top-level members of each item (or of the single
resource), and always its `id`. The answer is still the full owner answer reduced afterwards, so
selection saves bandwidth, not server work.

## Errors: Problem JSON

Every failure is `application/problem+json` (RFC 9457):

```json
{
  "type": "urn:veyndo:problem:validation_error",
  "title": "The request is invalid",
  "status": 400,
  "detail": "limit must be an integer from 1 to 100",
  "instance": "/v1/merchant/products",
  "kind": "validation_error",
  "retryable": false,
  "pointer": "/query/limit",
  "errors": [ { "kind": "validation_error", "code": "400", "status": 400, "detail": "…", "pointer": "/query/limit", "retryable": false } ]
}
```

- `type` is `urn:veyndo:problem:<kind>`. The kinds come from
  `components/core/src/failure.rs`: `validation_error`, `authentication_required`,
  `permission_denied`, `not_found`, `conflict`, `revision_conflict`,
  `merge_conflict`, `quota_exceeded`, `rate_limited`, `temporarily_unavailable`,
  `provider_unavailable`, `internal_error` and `output_contract_error`. The adapter
  adds `method_not_allowed`, which comes with an `Allow` header.
- `pointer` is a JSON pointer. Body fields use `/field/sub`, query parameters use
  `/query/<name>` and headers use `/headers/<Name>`.
- `scope` names the missing permission on `permission_denied`. `currentRevision`
  names the current revision on a revision conflict.
- `approval` appears on a `permission_denied` that another person can lift: it names
  the mandate, verb, subject, amount, unit and `approvalDigest` of the one action
  they approve, its `state` and when the request expires. See
  [mandates, budgets and approvals](kernel-authority.md).
- `errors` keeps every problem the owner reported, in the envelope the older paths
  use (`code` is the status as text). The first one leads the document. Two members
  appear only on these entries: `reasons` states why a conflict stands, and `documents`
  lists, on a merge conflict, every document a proposal and a person changed at the same
  place, with both values.
- Retry only when `retryable` is `true`. `429` and `503` also send `Retry-After`
  where the owner knows it.

## Idempotency-Key on every POST

Every `POST` requires `Idempotency-Key`: 1 to 200 visible ASCII characters, unique
per intended operation. A UUID is a good choice. A missing or invalid key is
refused with `400` and the pointer `/headers/Idempotency-Key`.

| What happens | Answer |
| --- | --- |
| first request with the key | runs normally; a final answer is kept for 24 hours |
| same key, same method, path and body, after it finished | the kept answer again, with `Idempotent-Replayed: true` |
| same key while the first request still runs | `409` `conflict`, `retryable: true` |
| same key, different request | `422` `validation_error` |
| answer `5xx`, `401`, `403`, `408`, `409`, `425` or `429` | not kept; the key is free again |
| request body above 2 MiB | `413`, before the write runs |
| answer above 512 KiB | the write ran; the answer is `502` and the key stays used, so read the resource instead of retrying |
| same key after the shop moved to another installation | `502`, because the kept answer cannot be opened there; read the resource instead of retrying |
| the installation has no key for encrypting answers | `503`, before the write runs |

Keys are scoped per shop and per credential: per authorization, customer session
and cart context. Another caller cannot replay or probe your key. Kept answers can
contain cart or session tokens, so they are stored encrypted (AES-GCM, bound to
shop, scope and key) in `api_idempotency_keys`, a tenant-scoped table with forced
row-level security.

Some owners already deduplicate requests themselves. There, v1 hands the key to
the owner instead of storing the answer:

- `POST /v1/storefront/orders` passes it as the order route's own
  `Idempotency-Key`, so one cart becomes one order whichever path is used.
- `POST /v1/merchant/customers` and `POST /v1/merchant/orders/{orderId}/transitions`
  pass it as the owner's `requestKey`. Field-mode keys need at least 8 characters.

## ETags and If-Match

A resource with a revision answers with a strong ETag of that revision: `ETag: "7"`.

- `If-None-Match: "7"` on a read answers `304 Not Modified` while the revision is
  unchanged.
- A `PUT` or `DELETE` on such a resource requires `If-Match: "7"`, and so do the
  POST actions that depend on one state (cart previews, order notes and transitions).
  Without it the answer is `428 Precondition Required`. Weak or list ETags are refused
  with `400`.
- The adapter passes the If-Match value to the owner as the expected revision. The
  owner's compare-and-set decides. If the resource has changed, the answer is
  `412 Precondition Failed` with the pointer `/headers/If-Match` and the current
  revision where the owner reports it.
- After a successful write the answer carries the new ETag where the reference lists one.
  Addresses, the checkout choice, order notes and order transitions send none: take their
  next `If-Match` from the `revision` member of the resource, for the checkout choice from
  the cart's.

A route without a revision check says so in the reference: for example
`PUT /v1/storefront/account`, which only the customer's own session can write.

### Products have two clocks

Product editing keeps two revisions, as [product management](product-management.md#editing-while-orders-arrive)
describes. v1 exposes them as three resources, so a client never resends a stock
quantity it only read:

| Resource | ETag / If-Match | Writes |
| --- | --- | --- |
| `/v1/merchant/products/{productId}` | `contentRevision` | content, catalogue and price fields; `commerce.stock` is refused (pointer `/commerce/stock`) |
| `/v1/merchant/products/{productId}/prices` | `contentRevision` | only price members; stock stays as stored |
| `/v1/merchant/products/{productId}/stock` | aggregate `revision` | an explicit absolute `stock` quantity |

A price or stock write reads the editor document, changes only its members and
saves it through the existing editor route. The product owner keeps both checks.

## Public response cache

Anonymous storefront reads (`/v1/storefront/products`, `…/search`,
`…/products/{productId}`, `…/navigation`) go through the same public response cache
as the Store API, with the same surrogate keys. Invalidation after a product
change therefore covers both paths. The two paths keep separate entries, because
the cache keys requests by path and body. `Vary` includes the `Veyndo-*` headers.
Requests with a session, a cart context or authorization bypass the cache.

## Versions and deprecation

The API version is `1.0.0` (semantic versioning, in `routes.json` and
`Veyndo-Api-Version`):

- Adding a route, an optional parameter or a response member is a minor change.
- Removing or renaming anything, making a parameter required or tightening a
  permission needs a new major path (`/v2`).

A route is withdrawn only after at least **12 months** of notice. During that time
it answers with:

```
Deprecation: @1798761600
Sunset: Mon, 31 Jan 2028 00:00:00 GMT
Link: </v1/merchant/…>; rel="successor-version"
```

`Deprecation` (RFC 9745) gives the date from which the route is deprecated, as a
Unix time. `Sunset` (RFC 8594) gives the earliest withdrawal date. `Link` names the
successor. The check refuses a `sunset` less than 12 months after `since`. No v1
route is deprecated yet. The older paths remain supported. Their deprecation is a
separate decision and will follow the same policy.

## Checks

- `python3 scripts/api_style.py` checks every rule above against `routes.json`
  and the route catalogue, with negative controls. It runs in `scripts/structure.py`.
- The integration suite `api_v1` (`scripts/api_v1.py`) proves v1 against the old
  paths: equal data, the aliases, the cache, idempotent replays and refusals,
  428/412 handling, both product clocks, scopes and shop isolation.
