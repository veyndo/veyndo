# Stripe payment provider

The package owns its versioned payment manifest (`manifest.json`), the Stripe provider crate
`veyndo-provider-stripe` (`src/`) and the buyer frame script (`assets/checkout.js`). The connector
binary mounts the crate's router under `/payments/stripe`. The core reaches it only through
`PAYMENT_SERVICES` and the provider-neutral payment RPC. The crate depends on the connector runtime
alone, never on the payments ledger or checkout.

| File | Responsibility |
| --- | --- |
| `src/config.rs` | `STRIPE_PAYMENTS` per environment: keys of the matching mode, service credential, public origin, Connect mode, fee |
| `src/client.rs` | Pinned Stripe API version, connected-account header, idempotency keys, refusal vs. uncertain outcome |
| `src/onboarding.rs` | Connect Express/Standard accounts and OAuth, readiness summary without personal data |
| `src/intents.rs` | PaymentIntent creation (direct charge, platform fee), observation, checkout session |
| `src/operations.rs` | Capture and multicapture, void/cancel, refunds, inspection, instructions, saved-method revocation |
| `src/receipts.rs` | Pure mapping of Stripe objects to core receipts, including every negative control |
| `src/webhooks.rs` | Signature verification, attribution, deduplication and signed forwarding |
| `src/ui.rs` | Payment Element frame, approval link, Connect pages (EN/DE/ES/FR) |
| `src/disputes.rs`, `src/account.rs`, `src/terminal.rs`, `src/delegated.rs` | Merchant and agent contracts |

Setup, routes, mapping and verification: [Stripe payments](../../../docs/stripe.md). Tests run with
`cargo test -p veyndo-provider-stripe` and the registered `stripe_payments` suite.
