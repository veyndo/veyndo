# webhooks app

Merchant webhook subscriptions without an app. The commerce `apps` component owns
the subscription, its creator and the hand-off log; this crate is the delivery side in
the standard connector service. It stores each endpoint and signing secret encrypted in
the tenant's connector configuration, queues one job per subscription and event in the
PostgreSQL connector queue under the stable key `wh:{subscription}:{event}`, and sends a
signed POST through pinned, public-only egress.

Retries cover 408, 425, 429, 5xx and connection failures before a request was sent,
with exponential backoff for at most eight attempts; exhausted or rejected deliveries
stay `failed` (the dead letter). A request that may have reached the endpoint without a
confirmed answer becomes `uncertain` and is never resent automatically; replay creates
a new job under a `:r{n}` key. Plain-HTTP loopback receivers are admitted only when the
operator lists their exact origin in `CONNECTOR_WEBHOOK_TEST_ORIGINS`.

See [webhooks](../../../docs/webhooks.md) and the
[connector host](../../services/connectors/src/README.md).
