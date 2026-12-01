# Meta Commerce Manager

Publishes the neutral product feed of a Veyndo sales channel to a Meta catalog (Facebook,
Instagram and Meta's AI shopping surfaces read the same catalog) and reads batch results back.
The package owns its manifest, the Catalog Batch API mapping (`items_batch`, item type
`PRODUCT_ITEM`, Graph API version pinned in `src/provider.rs`), the CSV feed rows and the batch
status normalization. Core owns the neutral feed model ([product feeds](../../../docs/product-feeds.md));
the shared Rust connector owns encrypted configuration, jobs and egress.

Connect with the catalog ID and a system-user access token with `catalog_management`. Pushes send
UPDATE (upsert) and DELETE requests; items whose search is off stay in the catalog as `archived`.
Diagnostics combine the immediate `validation_status` of each batch with
`check_batch_request_status` for the latest handles. Without a push connection a Commerce Manager
scheduled data feed can fetch the signed CSV file instead.

Not verified against a live catalog: the availability spellings for preorder/backorder, which
differ between Meta's pages, and the current rate limits. Local tests use recorded fixtures only.
