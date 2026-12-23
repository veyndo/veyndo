# legal

Legal and privacy operations for shops in Europe. The configuration is part of the commerce settings and inherits
the same way. This folder registers the routes; the owners are:

- [`legal.rs`](../../components/shop/src/types/legal.rs) (shop): bounded settings and the fingerprint of the public policy.
- [`consent.rs`](../../components/intelligence/src/service/consent.rs) (intelligence): consent receipts of a cart and channel, and the check before data is processed.
- [`legal_snapshot.rs`](../../components/checkout/src/store/legal_snapshot.rs) (checkout): checks the acknowledgement during the purchase and stores the accepted documents with the order.
- [`legal_product.rs`](../../components/shop/src/domain/legal_product.rs) (shop): translated safety and sector facts of a product.
- [`consumer_requests.rs`](../../components/shop/src/store/consumer_requests.rs) (shop): withdrawals and data requests with their review.
- [`legal.rs`](../../components/intelligence/src/http/legal.rs) (intelligence): the handlers HTTP and MCP share.
- [`buyer_consent.rs`](../../components/shop/src/domain/buyer_consent.rs) (shop): contact data a marketing segment requires.

Verify real behavior with the registered `legal_privacy`, `tenant_isolation` and
`email_tests` suites. The two pure admission decisions are extracted to Lean;
surrounding SQL, provider delivery and legal sufficiency are not proved.
See [configuration, architecture and limits](../../docs/european-operation.md).

`Config.behavior_analytics` owns native observation activation, retention and cart/hour admission. Consent disclosure and capture/report/journey read this same inherited revisioned policy. Its policy fingerprint requires renewed optional consent after edits. Staging API capture is rejected, independently of UI suppression.
