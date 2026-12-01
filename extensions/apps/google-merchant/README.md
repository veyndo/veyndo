# Google Merchant Center

Publishes the neutral product feed of a Veyndo sales channel to Google Merchant Center and reads
item-level issues back. The package owns its manifest, the Merchant API (products_v1) mapping, the
tab-separated feed rows and service-account authorization in `src/`, and its Studio descriptor in
`studio/connector.json`. Core owns the neutral feed model, change tracking, validation and the
signed feed file ([product feeds](../../../docs/product-feeds.md)); the shared Rust connector owns
encrypted configuration, revision fences, PostgreSQL jobs, leases and egress.

Connect with a Merchant Center account ID, an **API** data source ID and a Google service-account
key (JSON) that has access to the account. Pushes insert one product input per item
(`productInputs:insert`, `offerId` = item ID, `feedLabel` = feed country, `contentLanguage` = the
feed language's primary subtag) and delete removed or search-disabled items. Diagnostics read
`productStatus.itemLevelIssues` of processed products. Without a push connection Merchant Center
can fetch the signed TSV file as a scheduled file data source instead.

Not verified against a live account: exact enum spellings the API accepts, the delete path and
UCP checkout eligibility attributes (`native_commerce`). Local tests use recorded fixtures only.
