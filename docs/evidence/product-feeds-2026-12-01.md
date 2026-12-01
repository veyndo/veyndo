# Product feeds to shopping surfaces: local record, 1 December 2026

**Scope:** local source build on a development machine, PostgreSQL in Docker, isolated synthetic
shops created by the suite, two Rust connector processes on a restricted database role, and one
local fixture server standing in for Google's token endpoint and Merchant API, Meta's Graph API
and the model provider. Nothing here is deployed to the hosted pilot. No Google, Meta or OpenAI
endpoint was contacted.

## Checks

- `python3 scripts/verify_integration.py --only product_feeds catalog_management storefront_listing tenant_isolation`
  on the real HTTP and PostgreSQL path. `product_feeds` covers:
  1. Feed configuration refused for a disabled currency or language, an http origin, an invalid
     country, a cadence below 5 minutes, push on the pull-only OpenAI surface and a foreign channel.
  2. Items from five synthetic families: variants grouped under their root with localized option
     names, per-field language fallback, list price as regular and current price as sale price,
     identifiers from EAN, manufacturer and properties, a product hidden in the feed's channel left
     out, a wrong GTIN check digit and a missing image reported as errors.
  3. The three apps map the same items to OpenAI JSONL, Google TSV and Meta CSV, served from the
     signed URL and equal to `fixtures/product-feeds/`; surface requirements (brand for Meta and
     OpenAI) keep rows out of the file.
  4. Signed URLs: wrong signature, another shop's path and a disabled feed answer 404; rotation
     invalidates the old URL; a stale revision conflicts.
  5. A committed price change appears alone in the delta export, a stock change within stock adds
     nothing, a deleted variant becomes a tombstone and leaves the file.
  6. Push: a service-account JWT is exchanged for a token, product inputs and the Meta
     `items_batch` equal the recorded requests; the run is recorded.
  7. Diagnostics: Google item-level issues and Meta batch status come back per item (with a
     pending answer while the Meta job is still queued) and count as surface errors.
  8. Decisions: exclusion deletes the item at Google; stale, variant-level and invalid-GTIN
     decisions are refused; checkout without the seller's policies is switched off.
  9. Enrichment: an invented value without evidence is refused, three proposals wait for review,
     approval sets only the feed override (product data unchanged) and the item is published.
  10. Tenant isolation: another shop gets 404 for the feed, its items, decisions, export,
      suggestions, rotation, sync and enrichment, and cannot delete it.
- Rust unit tests in the catalog domain/service, the connector runtime and each provider crate;
  frontend unit tests for the editor helpers and the item preview; type check, localization,
  architecture and format checks; clippy with `-D warnings`.

## Not covered

- Real merchant accounts. Enum spellings the Merchant API accepts, its delete path, Merchant
  Center UCP checkout attributes, Meta's preorder/backorder availability values and current rate
  limits, and OpenAI's acceptance of the hosted JSONL URL are taken from the public documentation
  read on this date and must be confirmed with the owner's accounts.
- Image size rules of the surfaces; Studio screenshots in the hosted pilot.
- Load beyond the suite's handful of items; the bounds (20 items per call, 100,000 rows per file)
  follow from the gateway limit and were not measured at scale.
