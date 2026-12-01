# OpenAI Agentic Commerce

Maps the neutral product feed of a Veyndo sales channel to rows of OpenAI's product feed (JSONL,
one object per line) and lets OpenAI fetch the result from the feed's signed URL. The package owns
its manifest and the row mapping in `src/provider.rs`; Core owns the neutral feed model, change
tracking, validation and the signed file ([product feeds](../../../docs/product-feeds.md)).

OpenAI ingests full snapshots through its merchant portal (manual upload, a hosted HTTPS URL or
SFTP); it documents no push API and no diagnostics API. Register the signed feed URL as the hosted
URL. Core keeps the file current from committed product changes; the default 15-minute cadence
applies to pushing surfaces and to how quickly changed items are re-mapped.

Each row carries `is_eligible_search` and `is_eligible_checkout`. Checkout is only offered when
search is on and the feed's seller privacy policy and terms of service are set. Rows without a
brand, seller name or image are kept out of the file and shown as errors in Studio.
