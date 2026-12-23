# Independent Rust standard-app runtime

One compiled service hosts the bundled provider apps: Email Delivery, webhooks, Gmail,
Google Analytics, Slack, Vercel, Klaviyo, HubSpot, Contentful, Algolia and the product feeds for
Google Merchant Center, Meta Commerce Manager and OpenAI, plus the Stripe payment provider under
`/payments/stripe`. The list is `APPS` in [`lib.rs`](lib.rs). Every Rust source starts with a
responsibility comment.

[Architecture, deployment, language boundary and module map](../../../../docs/rust-services.md)
· [Email setup](../../../../docs/email-delivery.md) · [Connected apps](../../../../docs/connected-apps.md)
· [Services and shop imports](../../../../docs/service-integrations.md)
· [Webhooks](../../../../docs/webhooks.md).
App manifests, permissions, Flow Builder and MCP use the ordinary app contract.
Retry decisions use the extracted production kernel; SQL/provider
code is explicitly unproved. Never log request bodies, tokens or OAuth callbacks.

This directory owns HTTP routing, action, event and feed dispatch, live settings fences and
the workers. The shared runtime in `extensions/services/connector-runtime/src/` owns encrypted
persistence, the queue, OAuth, source exports and the network policy. App-specific modules live
beside their manifests under `extensions/apps/<app>/`. The service is started by
`src/bin/connectors.rs`; provider code does not run in the commerce process.
