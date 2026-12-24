# onX: exchange orders with OMS, fulfilment and other channels

onX (Order Network eXchange) is an open, vendor-neutral protocol of the
[Commerce Operations Foundation](https://commerceopsfoundation.org/onx/). It runs on
the Model Context Protocol (MCP): a selling channel, an order management system (OMS),
a back office or a fulfilment provider calls a fixed set of MCP tools with one shared
order, fulfilment, return and inventory schema. Veyndo serves onX at **`POST /onx/mcp`**.

The adapter translates onX inputs and outputs; it owns no business rule. A captured
order goes through the same paid-order intake as a marketplace import, a shipment
through the same delivery transition as Studio, and a return opens a case in the
Returns workspace app. Stock, money, tax, permissions and tenant checks stay with
their owners.

## The specification Veyndo implements

Read on 1 December 2026.

| Item | Source |
| --- | --- |
| Version | onX **1.0.0**, status *Draft* (`docs/specification/mcp-server-spec.md`). No release tags exist. |
| Schemas | [onx-spec](https://github.com/commerce-operations-foundation/onx-spec), commit `4627dc1` (1 October 2026): entity and tool-input JSON Schemas (draft-07). |
| Reference server | [mcp-reference-server](https://github.com/commerce-operations-foundation/mcp-reference-server), commit `3038a3f`, package `@cof-org/mcp` 1.0.0 (MIT). It adds the input schemas of `create-return`, `get-returns` and `get-product-variants`, which onx-spec lacks. |
| Error model | `docs/standard/error-model.md` of both repositories |

Veyndo keeps an unchanged copy of these schemas in `fixtures/onx/1.0.0/schemas/`
(notice in [THIRD_PARTY.md](../THIRD_PARTY.md)). The server publishes exactly
these input schemas in `tools/list`, and the conformance tests check every output
against the entity schemas.

### Tools

| Tool | Kind | Input (required) | Result |
| --- | --- | --- | --- |
| `create-sales-order` | action | `order` with `lineItems[].sku`, `quantity` | `{success, order}` |
| `update-order` | action | `id`, `updates` | `{success, order}` |
| `cancel-order` | action | `orderId` (optional `lineItems`, `reason`, `notes`, `notifyCustomer`) | `{success, order}` |
| `fulfill-order` | action | `orderId`, `lineItems`, `trackingNumbers` | `{success, fulfillment}` |
| `create-return` | action | `return` with `orderId`, `outcome`, `returnLineItems` | `{success, return}` |
| `get-orders` | query | filters `ids`, `externalIds`, `statuses`, `names`, time window, `sort`, `pageSize`, `skip` | `{success, orders}` |
| `get-customers` | query | `ids`, `emails`, time window, paging | `{success, customers}` |
| `get-products` / `get-product-variants` | query | `ids`, `skus` (variants also `productIds`), time window, paging | `{success, products}` / `{productVariants}` |
| `get-inventory` | query | `skus` (optional `locationIds`) | `{success, inventory}` |
| `get-fulfillments` | query | `ids`, `orderIds`, time window, paging | `{success, fulfillments}` |
| `get-returns` | query | `ids`, `orderIds`, `returnNumbers`, `statuses`, `outcomes`, time window, paging | `{success, returns}` |

The specification's own documents disagree on the tool count: the server
specification lists ten (without `create-return` and `get-returns`), the README and
tools reference twelve. Veyndo publishes all twelve.

### Data model

- **Money** is a plain JSON number in the order `currency`. There are no minor units,
  no currency on lines, fulfilments or returns, and no rounding rule.
- **Times** are ISO 8601 UTC with `Z`; seconds and fractions are optional.
- **Statuses** (`Order.status`, `paymentStatus`, `Fulfillment.status`, `Return.status`,
  `outcome`) are free strings; the specification defines no values.
- **Tax** exists only as the order total `orderTax`; lines carry no tax or rate.
- **IDs:** `id` is the server's, `externalId` the client's ("unique within the tenant"),
  `tenantId` is read-only. Entities reject unknown fields (`additionalProperties: false`).
- **Addresses** have no required fields; `country` is ISO 3166-1 alpha-2,
  `stateOrProvince` a code such as `NY`.
- **Inventory** has `available`, `onHand`, `unavailable` per `sku` and `locationId`.

### Events, transport and errors

- **Events:** onX 1.0.0 defines none. The foundation's site names the stages
  Created, Accepted, Packed, Shipped and Delivered without names, payloads or delivery.
- **Transport:** stdio is required, streamable HTTP and WebSocket are optional.
  Required MCP methods: `initialize`, `tools/list`, `tools/call`, `ping`.
- **Authentication** is not prescribed ("SHOULD support"); Bearer or API key is suggested.
- **Errors:** protocol failures are JSON-RPC errors (`-32602` for invalid
  parameters); domain failures are tool results with `{code, message, retryable,
  details}`: 2001 validation, 3001 rate limit, 3002 timeout, 4001 adapter, 4002
  backend unavailable, 5001 not implemented. Business identifiers go to
  `details.originalError`.
- **Idempotency:** only an optional `idempotent` hint per tool; no idempotency key.

## What Veyndo implements

### Partners and their keys

A partner is connected under **Developers → API & integrations → onX partners** (team
management right `team.manage`). Connecting creates an ordinary integration key
that holds only the rights of the chosen capabilities; it never exceeds the
creator's rights, expires after 1–90 days and is shown once.

| Capability | Tools | Native rights of the key |
| --- | --- | --- |
| Read | `get-orders`, `get-fulfillments`, `get-returns`, `get-inventory`, event extension | `orders.read`, `customers.pii`, `catalog.read` |
| Fulfil | `fulfill-order`, `cancel-order`, `create-return` | `orders.read`, `orders.write`, `customers.pii` |
| Capture | `create-sales-order` | `orders.read`, `orders.write`, `payments.manage`, `customers.pii` |

A partner that captures orders is bound to one active **marketplace** sales channel
and one of its languages. The partner calls `POST /onx/mcp` with
`Authorization: Bearer <key>` and `x-tenant: <shop>`. A personal session, an app key,
a key of another shop, a paused partner and a revoked key are refused before any
tool runs. Every call still passes the native permission check of its operation.

### Tool coverage

| Tool | Veyndo behaviour |
| --- | --- |
| `create-sales-order` | Books an order already paid at the selling channel through the native external-order intake: product per SKU (the product number), channel catalogue and visibility, stock admission and allocation, buyer snapshot, receipt-ready order, `order.placed` event. Replaying the same `externalId` returns the same order; the same `externalId` with other contents is refused. |
| `get-orders` | All filters, `sort`, `pageSize` 1–100, `skip` up to 10,000. `updatedAt` is the order's latest activity. |
| `fulfill-order` | One parcel per call with at most one tracking number. The listed quantities ship from the open package that holds exactly them; a package that holds more is split first through the native split. Repeating the same call returns the first result. |
| `cancel-order` | Cancels the whole order through the native workflow, which refuses orders with captured money or shipped packages. Partial cancellation (`lineItems`) is refused. |
| `create-return` | Opens a case in the Returns workspace app (`returns_workspace`, status `new`) for quantities that have shipped. The onX return is stored with the case for `get-returns`. Refunds and restocking stay manual. Replaying the same `externalId` returns the same case. |
| `get-fulfillments` | Shipped and delivered packages, ID `<orderId>-d<index>`. Paging covers at most 200 records (`skip + pageSize`). |
| `get-returns` | The Returns workspace cases with their current status; filters apply to up to 100 cases per order. |
| `get-inventory` | Available stock per SKU at location `default`; `onHand` and `unavailable` are not reported because Veyndo keeps one stock figure. |
| `update-order`, `get-customers`, `get-products`, `get-product-variants` | Answer `5001 NOT_IMPLEMENTED`. |

### Mapping rules

Mapping code lives in `src/onx/mapping.rs`; its unit tests include conformance
against the vendored schemas.

- **Money:** an onX number becomes minor units at the currency's scale in the shop
  settings. A value with more decimals than the currency has, or a negative one, is
  refused, never rounded. Outbound amounts come from the exact stored minor amount
  where the order has one.
- **Lines:** `totalPrice` must equal `(unitPrice − unitDiscount) × quantity` when both
  are sent. The sum of lines must match `subTotalPrice`; lines plus `shippingPrice`
  must match `totalPrice`.
- **Tax (Veyndo profile):** onX has no line tax, and Veyndo never guesses tax. Each
  line carries `customFields` `veyndo:taxRate` (percent) and `veyndo:taxAmount`;
  shipping carries `veyndo:shippingTaxRate` and `veyndo:shippingTaxAmount` on the
  order. Their sum must equal `orderTax`. An order with `orderTax: 0` needs no tax fields.
- **Payment:** only `paymentStatus` `paid` or `captured` can be captured; Veyndo
  records the payment as external and charges nothing.
- **Discounts:** `orderDiscount`, `discounts` and `refunds` cannot be booked and are
  refused; send discounted line totals instead.
- **Addresses:** `address1`/`address2` become street and additional line,
  `stateOrProvince` becomes the ISO 3166-2 subdivision (`US` + `NY` → `US-NY`) and
  back. `billingAddress` defaults to `shippingAddress`. The buyer email comes from
  `customer.email`, else from an address.
- **Statuses** are the native ones: order `placed`, `in_progress`, `completed`,
  `cancelled`; payment as stored; fulfilment `shipped`, `delivered`.
- **Unsupported fields:** fields Veyndo cannot act on, such as `giftNote`,
  `orderNote`, `tags`, `customer`, `locationIdentifier` and other custom fields,
  are listed in `unsupportedFields` of the result. On a captured order they are also
  kept in `order.external.unsupported`. Unknown fields are refused by the schema.

### Events (Veyndo extension)

Because onX defines no events, Veyndo offers two extension tools. A partner
subscribes to event types in Studio: `order.created`, `order.accepted`,
`order.completed`, `order.cancelled`, `order.updated`, `fulfillment.shipped` and
`fulfillment.delivered`.

1. The existing `apps` outbox lane queues each matching order event once per
   subscribed partner, in the lane's own transaction. The lane runs in system scope, so the
   partner and delivery tables admit `rac.system` as the core outbox tables do
   (`apps/0012-onx-system-lane`).
2. `x-veyndo-get-events` hands out the oldest unacknowledged events
   (`eventId`, `type`, `orderId`, `occurredAt`, `attempts`). An event stays queued until
   it is acknowledged, so a lost response loses nothing.
3. `x-veyndo-ack-events` acknowledges events; repeating it changes nothing.
4. Studio shows each partner's event log and can queue an event again.

The partner reads the current order with `get-orders`. Push delivery to a partner
URL is not offered.

### Idempotency and isolation

`create-sales-order` uses the intake's replay key per partner, channel and
`externalId`. The other writes store their first result per partner and request
(`onx_receipts`); a repeat returns it, and a repeat with changed arguments is
refused. The native operations also receive a stable request key, so concurrent
repeats have one effect. The three tables `onx_partners`, `onx_deliveries` and
`onx_receipts` (apps migration `0011`) have forced row security and tenant-aware
foreign keys.

## Set up

### In the shop (merchant)

1. Only a partner that **captures** orders needs a channel. For it, open **Sales channels**
   and create a **Marketplace** channel. Choose its languages, catalogue and currency,
   and keep it active and public. A marketplace channel has no public Store API.
2. Optional, for returns: install **Returns workspace** under **Apps**.
3. Open **Developers → API & integrations → onX partners**. Enter a name and choose
   the capabilities. For capture, also choose the marketplace channel and the order
   language. Select the order events the partner should receive and the key
   lifetime (1–90 days).
4. Choose **Connect partner**. Give the partner three values over a secure channel:
   - the key (it is shown once),
   - the shop identifier for `x-tenant`,
   - the endpoint `https://<your Veyndo host>/onx/mcp`.
5. When the key expires, connect the partner again and revoke the old entry.

A shop without partners has no onX traffic: onX is opt-in per shop.

- **Pause** stops one partner immediately and keeps its queue.
- **Revoke key** ends the partner for good; its event log stays readable.
- Connecting partners in a staging sandbox is refused.

### At the partner

The partner configures an MCP client for streamable HTTP with two headers. The first
call is `initialize`, then `tools/list`:

```bash
curl -s https://<host>/onx/mcp \
  -H "Authorization: Bearer $ONX_KEY" -H "x-tenant: $SHOP" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get-orders","arguments":{"pageSize":10}}}'
```

A capturing partner sends the per-line tax fields described under
[mapping rules](#mapping-rules), using SKUs that equal the shop's product numbers. An
event consumer polls `x-veyndo-get-events` (for example every 30 seconds), handles
each event and then acknowledges it with `x-veyndo-ack-events`.

## Operate

| Concern | How onX behaves |
| --- | --- |
| Configuration | No environment variable or secret is needed. The partner keys are ordinary integration keys, stored only as SHA-256 digests. The endpoint is part of the API-only deployment profile (`api.<domain>`). |
| Rate limits | `/onx/mcp` counts against the shop's **MCP** surface: shop and client buckets of its plan. The client is the partner key. Override per shop with `PUT /api/platform/shops/{id}/rate-limits` (`mcp`); see [capacity](capacity.md#rate-limits-per-shop-and-client). |
| Request size | Bodies are capped at 64 KiB, and schema validation bounds nesting. Reads return at most 100 records, fulfilment paging covers at most 200, and one capture holds at most 24 lines. |
| Caching | Responses carry `Cache-Control: no-store`. Writes through onX invalidate the shop's public read cache like other merchant writes. Hosted frontends and brand redirects never capture `/onx/mcp`. |
| Metrics | Route metrics count `POST /onx/mcp` per replica (`GET /api/platform/metrics`, Prometheus `veyndo_http_requests_total`). The per-shop channel counters report the channel `onx` in the operator console. |
| Logs | Each tool call writes one line with target `onx`, holding the tool, partner ID, outcome and duration. Refusals log at `info`, server errors at `warn`. Arguments, addresses and emails are never logged. |
| Event queue | Each partner has its own queue. Studio shows how many events a partner has not acknowledged. A partner that stops polling only grows its own queue; pause or revoke it to stop queueing. |
| Errors | Domain failures follow the onX error model, with `retryable: true` only for rate limits (3001) and unavailable backends (4002). A capture that fails validation books nothing. |

### Security review

- **Authentication:** only an active partner's own integration key is accepted.
  Personal sessions, app keys, keys of another shop, paused partners and revoked keys
  are refused before any tool runs.
- **Authorization:** each tool needs both the partner capability and the native right of
  its operation, and the key never carries more than its creator holds.
- **Isolation:** the onx tables have forced row security, and the suite checks foreign
  keys, partners and orders in both directions.
- **Input:** unknown fields are refused by the published schemas, amounts are converted
  exactly, and SKUs, quantities and shipped amounts are checked against the shop's own
  records.
- **No outbound connections:** onX never calls a partner, so it opens no egress and no
  SSRF surface.

## Verify

`python3 scripts/verify_integration.py --only onx` runs the real HTTP/PostgreSQL
suite `scripts/onx.py`:

- tool schemas and outputs against the specification
- capture → ship → return with replay and concurrency
- refusals that leave stock and orders unchanged
- event hand-out, acknowledgement and redelivery
- capabilities, pause and revocation
- foreign shops, keys and partners

Unit tests:

- `cargo test --bin veyndo onx` covers mapping and conformance.
- `cargo test -p veyndo-app-platform onx` covers partner rules.

## Not covered

- `update-order`, `get-customers`, `get-products` and `get-product-variants`.
- Partial cancellation.
- More than one tracking number per fulfilment.
- Splitting an imported order's package; it has no positions, so it ships whole.
- Order discounts.
- Unpaid captured orders.
- Inventory locations, reservations and on-hand figures.
- Refunds or restocking from returns.
- Return exchanges (`exchangeLineItems` are only kept).
- Push delivery of events.
- The stdio and WebSocket transports; Veyndo serves streamable HTTP only.
- The onx-spec standalone `get-order-items` and `get-return-items` inputs, which no tool list names.

## Sources and license

The schemas are © 2025 Commerce Operations Foundation under the MIT license of
mcp-reference-server. The onx-spec README states MIT, but that repository has no
license file. The example payload on the foundation's site sends
`shippingAddress.name`, which the published schema rejects; Veyndo follows the schema.
