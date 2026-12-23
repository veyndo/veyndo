# Webhooks

A webhook subscription sends signed outbox events to a merchant's own HTTPS endpoint without an
app. It reuses the existing delivery path:

**outbox `apps` lane → `webhook_deliveries` → app worker hand-off → `webhooks` connector app →
PostgreSQL connector queue → signed request through pinned public egress.**

Checkout never sends a webhook itself.

## Subscriptions

| Request | Right |
| --- | --- |
| `GET /api/merchant/webhooks`, `…/{id}`, `…/{id}/deliveries` | `developer.read` |
| `POST /api/merchant/webhooks` `{"name","url","events":["order.placed","customer.*"]}` | `developer.manage` |
| `PUT /api/merchant/webhooks/{id}` (with `revision`, `active`) | `developer.manage` |
| `DELETE /api/merchant/webhooks/{id}?revision=n` | `developer.manage` |
| `POST /api/merchant/webhooks/{id}/rotate-secret` `{"revision","graceSeconds"}` | `developer.manage` |
| `POST /api/merchant/webhooks/{id}/test` | `developer.manage` |
| `POST /api/merchant/webhooks/{id}/deliveries/{event}/replay` | `developer.manage` |

Studio offers the same under **Developers → API & integrations → Webhooks**. Subscriptions belong to a
member's account and to the live shop; a sandbox has none. The URL carries no credentials, query or
fragment, and a subscription names 1 to 50 event kinds.

Event kinds are exact (`order.placed`) or a family wildcard (`order.*`). Subscribable families and
the rights the creator must hold beside `developer.read`, at creation and again before every
hand-off: `order`/`cart`
(`orders.read`, `customers.pii`), `customer` (`customers.read`, `customers.pii`), `product`,
`variant`, `category` (`catalog.read`). A creator who loses a right stops the deliveries
(`skipped`). At most 25 subscriptions per shop.

The signing secret (`whsec_…`) is returned once and kept only encrypted by the connector service.
Rotation with `graceSeconds` (at most seven days) signs with both secrets until the grace ends.
When the creator is no member of the shop, as after a move to another installation, the person who
rotates the secret takes the subscription over.

## Requests

`POST <url>` with `content-type: application/json` and

| Header | Value |
| --- | --- |
| `veyndo-webhook-id` | stable delivery key `wh:{subscription}:{event}` (`:r{n}` for replays) |
| `veyndo-event` | event kind |
| `veyndo-timestamp` | Unix seconds |
| `veyndo-signature` | `t=<timestamp>,v1=<hex HMAC-SHA256 of "<timestamp>.<body>">`, with a second `v1=` during a rotation |

The body is `{"id","type","eventId","tenant","createdAt","attempt","data"}`. Receivers compare the
signature in constant time, reject old timestamps and deduplicate by `veyndo-webhook-id`. `eventId`
stays the same when the shop moves to another installation. A body has at most 256 KiB, an answer is
awaited for ten seconds and redirects are not followed. A test delivery has the type `webhook.test`.

## Retries, dead letter, uncertainty

408, 425, 429, 5xx and connection failures before a request was sent retry with exponential
backoff (30 s doubling, at most one hour, `Retry-After` honoured) for at most eight attempts.
Other answers and exhausted retries end `failed` — the dead letter. A request that may have reached
the endpoint without a confirmed answer (timeout, broken connection) is `uncertain` and never resent
automatically. Replaying an event that was handed over creates a new job with a new key, at most 20
times per event; a hand-off that ended `failed` or `skipped` is queued again with its first key. `GET …/deliveries` returns the hand-offs
and the connector's attempts. Endpoints must be public HTTPS; plain-HTTP loopback receivers are
only admitted for exact origins in `CONNECTOR_WEBHOOK_TEST_ORIGINS`. `CONNECTOR_SERVICE_URL` covers the
webhooks connector; an operator who runs it elsewhere configures `APP_SERVICES.webhooks`.
